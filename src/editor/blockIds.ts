// R1：块身份的徽记与全量文本变化仲裁。
//
// 文件是真相：ID 是块末尾的 `^xxxxx`。这里只负责显示与把任意一次事务的文本
// 变化整理回 spec §2.3 的规则，不写入第二份状态，也不全量替换文档。
//
// 关键语义：块 = Markdown 块（段落/标题/列表项段/引用段），不是行。
// - 段落内的单个换行是软换行，仍属同一块，ID 必须留在块末（最后一行）；
// - 空行才分隔块；Enter 在普通段落里写入块分隔，Backspace 在块首删除分隔；
// - 拆分：ID 留给第一段；合并：保留前块 ID，删除后块 ID；
// - 粘贴带入的 ID 保留；与文档其它块重复时删除后出现的那个；
// - 纯删除：ID 随文本消失，不自动补写。
//
// 块边界使用与编辑器同一套 Markdown 解析器（Lezer），避免行级启发式与
// Rust parser 的块语义漂移（AGENTS 规则 6 / architecture R2）。

import {
  Annotation,
  ChangeSet,
  EditorSelection,
  EditorState,
  Facet,
  Prec,
  RangeSetBuilder,
  StateEffect,
  StateField,
  Transaction,
  type Extension,
} from "@codemirror/state";
import { isolateHistory } from "@codemirror/commands";
import { ensureSyntaxTree } from "@codemirror/language";
import { imeGraceActive } from "../shared/ime";
import { completionStatus } from "@codemirror/autocomplete";
import { gfmParser } from "./markdownParser";
import { detectFrontmatter } from "./dialect";
import { findLongformRanges } from "./longform";
import { Decoration, EditorView, WidgetType, keymap, type DecorationSet } from "@codemirror/view";

const ID_BODY = "[a-z0-9]{5}";
/** 行尾 ID：一个 ASCII 空格/制表符 + `^` + 5 位 base36，后接可选行尾空白。 */
const ID_RE = new RegExp(`[ \\t](\\^${ID_BODY})[ \\t]*$`);
const BLOCK_NODE_RE = /^ATXHeading[1-6]$/;
const TEXT_BLOCK_RE = /^(ATXHeading[1-6]|SetextHeading[12])$/;
/** Lezer 默认语法不含脚注扩展；按 comrak 口径排除脚注定义段。 */
const FOOTNOTE_DEF_RE = /^ {0,3}\[\^[^\]]+\]:/;

export type TerminalId = {
  id: string;
  /** 相对行首，含 `^` */
  start: number;
  /** 相对行首，开区间 */
  end: number;
};

/** 返回行尾 ID；没有前置空白或不是 5 位 base36 时返回 null。 */
export function findTerminalId(line: string): TerminalId | null {
  // spec v0.33：行尾属性块（`… {#sec:id}`）对行尾 ID 判定透明——
  // `标题 {#sec:id} ^id` 与 `标题 ^id {#sec:id}` 双向容忍，
  // 与内核 `parser.rs::split_trailing_attrs` + `find_inline_id` 同语义。
  const stripped = line.replace(/[ \t]*\{[^{}\n]*\}[ \t]*$/, "");
  const m = ID_RE.exec(stripped);
  if (!m) return null;
  const start = m.index + m[0].indexOf("^");
  return { id: m[1].slice(1), start, end: start + 6 };
}

/** 供测试与调试：判断一个字符串是否是合法 ID 形态。 */
export function isValidBlockId(id: string): boolean {
  return new RegExp(`^${ID_BODY}$`).test(id);
}

/** 行内是否含指定 ID token（`^id` 前必须是行首或空白）。 */
function hasIdToken(line: string, id: string): boolean {
  const token = `^${id}`;
  let from = 0;
  while (from <= line.length - token.length) {
    const at = line.indexOf(token, from);
    if (at < 0) return false;
    if (at === 0 || line[at - 1] === " " || line[at - 1] === "\t") return true;
    from = at + 1;
  }
  return false;
}

/** 删除行内第一个指定 ID token；行尾 token 连同前置空白一起删除。 */
function removeIdToken(line: string, id: string): string {
  const token = `^${id}`;
  let from = 0;
  while (from <= line.length - token.length) {
    const at = line.indexOf(token, from);
    if (at < 0) return line;
    if (at > 0 && line[at - 1] !== " " && line[at - 1] !== "\t") {
      from = at + 1;
      continue;
    }
    const end = at + token.length;
    if (/^[ \t]*$/.test(line.slice(end))) {
      let cut = at;
      if (cut > 0) cut -= 1; // token 前必有空白
      return (line.slice(0, cut) + line.slice(end)).replace(/[ \t]+$/, "");
    }
    // 非行尾：保留分词空格；两侧都是空白时折叠一个。
    const before = line.slice(0, at);
    let after = line.slice(end);
    if (/[ \t]$/.test(before) && /^[ \t]/.test(after)) after = after.slice(1);
    return before + after;
  }
  return line;
}

function removeAllIdTokens(line: string, id: string): string {
  let next = removeIdToken(line, id);
  while (next !== line) {
    line = next;
    next = removeIdToken(line, id);
  }
  return line;
}

/** 删除行尾 ID（含前置分隔空白）。 */
function removeTerminalId(line: string): string {
  const found = findTerminalId(line);
  if (!found) return line;
  let cut = found.start;
  if (cut > 0) cut -= 1;
  return (line.slice(0, cut) + line.slice(found.end)).replace(/[ \t]+$/, "");
}

/** 把 ID 放回行尾；空行保留为一个带前导空格的行，避免拆分时丢 ID。 */
function withTerminalId(line: string, id: string): string {
  const body = removeTerminalId(line).replace(/[ \t]+$/, "");
  if (!body.trim()) return ` ^${id}`;
  return `${body} ^${id}`;
}

type TextBlock = {
  /** 0 基行号，含 */
  startLine: number;
  /** 0 基行号，含；块范围最后一行（setext 标题为下划线行） */
  endLine: number;
  /** 行内 ID 所在行（setext 标题为下划线前的最后一行） */
  idLine: number;
  /** idLine 上的有效行尾 ID */
  id: string | null;
};

function lineStarts(text: string): number[] {
  const starts = [0];
  for (let i = 0; i < text.length; i += 1) {
    if (text.charCodeAt(i) === 10) starts.push(i + 1);
  }
  return starts;
}

function lineIndexAt(starts: number[], pos: number): number {
  let lo = 0;
  let hi = starts.length - 1;
  const target = Math.max(0, pos);
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (starts[mid] <= target) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}

/** 非文本容器：其内部段落使用 trailer ID，不参与行内 ID 徽记。 */
const NON_TEXT_ANCESTORS = new Set([
  "FootnoteDefinition",
  "Table",
  "TableRow",
  "TableCell",
  "FencedCode",
  "CodeBlock",
  "HTMLBlock",
]);

/** Lezer 节点的最小结构面（`SyntaxNode` / `SyntaxNodeRef` 都满足，免去额外类型导入）。 */
type TreeNode = { name: string; from: number; to: number };

/**
 * 内核 `is_trailer_block`（`parser.rs`：Code / Math / Table / Html / Footnote）
 * 的 Lezer 侧映射。
 *
 * Lezer 的 GFM 语法（`markdownParser.ts`）**没有 math 也没有脚注扩展**，所以两类要
 * 从节点文本识别：
 * - 多行 `$$…$$` 在 Lezer 里是一串 Paragraph，用 `findLongformRanges` 的
 *   `math-block` 区间覆盖（v0.11.22，和 comrak `MathBlock` 同口径）；
 * - `[^1]: 注` 被解析成 `LinkReference`（内核 `NodeValue::FootnoteDefinition`）。
 */
function isTrailerBlockNode(
  node: TreeNode,
  text: string,
  mathBlocks: Array<{ from: number; to: number }>,
): boolean {
  switch (node.name) {
    case "FencedCode":
    case "CodeBlock":
    case "Table":
    case "HTMLBlock":
      return true;
    case "Paragraph":
      return mathBlocks.some((r) => node.from >= r.from && node.to <= r.to);
    case "LinkReference":
      return text.slice(node.from, node.to).trimStart().startsWith("[^");
    default:
      return false;
  }
}

/** 内核 `valid_id_token`（`parser.rs:451`）：`^` + 5 位小写 base36。 */
function isTrailerIdToken(token: string): boolean {
  if (!token.startsWith("^")) return false;
  const rest = token.slice(1);
  return rest.length === 5 && /^[a-z0-9]{5}$/.test(rest);
}

/**
 * trailer 行的 ID token 定位。**不要求 token 前有空格**——内核对 trailer 的判据是
 * 「整段以 `^` 开头且 trim 后是合法 ID」（`parser.rs:566`），而 `findTerminalId`
 * 要求行内 ID 前必须有空格 / 制表符（对应内核 `find_inline_id`，`parser.rs:467`）。
 * 两者是不同场景，不能互相替代：trailer 整行只有一个 token，前面没有空格。
 */
function findTrailerId(line: string): { id: string; start: number; end: number } | null {
  const m = /^\^([a-z0-9]{5})/.exec(line);
  if (!m) return null;
  return { id: m[1], start: 0, end: 6 };
}

/**
 * 内核 trailer 判定的 Lezer 侧同构实现（`parser.rs:544-593`）。
 *
 * 返回 true 表示「这个 Paragraph 是前一块的 trailer，内核会把它从 blocks 移除」。
 * 四条判据逐条对齐内核：
 * 1. 前一兄弟是 trailer 块（`isTrailerBlockNode`）。内核另有一条
 *    `blocks[i].block_id.is_some()` 即跳过（math 块带**内部** trailer 行时已占位）——
 *    这一条在 Lezer 侧由判据 1 顺带满足：带内部 trailer 的 math 段整段文本不再满足
 *    `is_math_block`（trim 后不以 `$$` 结尾），`isTrailerBlockNode` 直接返回 false。
 * 2. 段落从行首开始，不接受缩进（内核 `candidate.start_byte != line_start`）；
 * 3. 与前一块之间只有空白（内核 `between.chars().all(char::is_whitespace)`）；
 * 4. **整段**以 `^` 开头且 trim 后是合法 ID token
 *    （内核 `candidate.text.starts_with('^') && valid_id_token(text.trim())`）。
 *
 * v0.11.4 之前这里用扁平变量 `prevSiblingName` 跟踪「前一兄弟」，但它在 `enter` 里对
 * 每个节点赋值、`leave` 不复位——实际是「DFS 先序里上一个进入的节点」，即前一兄弟的
 * 最深末后代。围栏代码块末节点是 `CodeMark`、表格是 `TableDelimiter`，都不在
 * `NON_TEXT_ANCESTORS` 里，于是 5 类 trailer 只有 HTML 会触发。
 */
function isTrailerParagraph(
  node: TreeNode,
  prev: TreeNode | null,
  text: string,
  mathBlocks: Array<{ from: number; to: number }>,
): boolean {
  if (node.name !== "Paragraph" || !prev) return false;
  if (!isTrailerBlockNode(prev, text, mathBlocks)) return false;
  // 判据 2：从行首开始（不接受缩进）。
  if (node.from > 0 && text[node.from - 1] !== "\n") return false;
  // 判据 3：与前一块之间只有空白。
  if (text.slice(prev.to, node.from).trim() !== "") return false;
  // 判据 4：整段以 ^ 开头且 trim 后是合法 ID token。
  const body = text.slice(node.from, node.to);
  return body.startsWith("^") && isTrailerIdToken(body.trim());
}

/** 非文本块 trailer 的 ID 落点：徽记仍要画在这一行，但该段不是文本块。 */
export type TrailerId = { idLine: number; id: string };

/** 一次扫描的两个产物：文本块表（与内核 blocks 对齐）+ trailer ID 落点（供徽记）。 */
export type BlockScan = { blocks: TextBlock[]; trailers: TrailerId[] };

/**
 * 文本块 = 段落 / ATX 标题 / Setext 标题；块末行上的行尾 ID 才是有效 ID。
 *
 * **与内核 blocks 对齐（v0.11.4，AGENTS 铁律 6）**：内核（comrak）把围栏代码 / 公式 /
 * 表格 / HTML / 脚注定义块之后独立成行的 `^id` 视为**前一块的 trailer**，并把该
 * Paragraph 从 blocks 中移除；本函数同样跳过它（判定见 `isTrailerParagraph`）。
 *
 * 该段落的 ID 落点仍要画徽记，所以扫描同时产出 `trailers`——`buildDecorations` 消费
 * 两者，`reconcileAfterEdit` 只消费 `blocks`（内核不对非文本块的 trailer 做仲裁）。
 */
export function scanBlocks(text: string): BlockScan {
  return scanBlocksFromTree(text, gfmParser.parse(text));
}

/** 同一扫描的预解析入口（IR 构建器传入唯一一次 parse 的树，避免二次解析）。 */
export function scanBlocksFromTree(
  text: string,
  tree: ReturnType<typeof gfmParser.parse>,
  options: { frontmatterEnd?: number } = {},
): BlockScan {
  const lines = text.split("\n");
  const starts = lineStarts(text);
  // frontmatter 区间不产生文本块（v0.7.1 S2）：内核以 `body_offset` 之后为正文，
  // 编辑器此前把 frontmatter 的 `---` / YAML 当 hr / 段落 / Setext 参与块 ID 判定。
  // 定界口径与内核一致（含「内核不剥 BOM」）。
  const fmEnd = options.frontmatterEnd ?? detectFrontmatter(text).range?.to ?? 0;
  const mathBlocks = text.includes("$$")
    ? findLongformRanges(text, tree)
        .filter((r) => r.kind === "math-block")
        .map((r) => ({ from: r.from, to: r.to }))
    : [];
  const blocks: TextBlock[] = [];
  const trailers: TrailerId[] = [];
  const stack: string[] = [];
  tree.iterate({
    enter: (node) => {
      const insideNonText = stack.some((name) => NON_TEXT_ANCESTORS.has(name));
      stack.push(node.name);
      if (insideNonText) return;
      if (node.from < fmEnd) return;
      if (node.name !== "Paragraph" && !TEXT_BLOCK_RE.test(node.name)) return;
      const startLine = lineIndexAt(starts, node.from);
      // 公式块内的 Paragraph 不是文本块（内核是 BlockKind::Math）。
      // 无空行时 Lezer 会把闭合 `$$` 与 `^id` 留在同一段落里：段落起点在
      // math 区间内、终点越界，尾部 trailer 仍要交给徽记。
      if (node.name === "Paragraph") {
        const math = mathBlocks.find((r) => node.from >= r.from && node.from < r.to);
        if (math) {
          if (node.to > math.to) {
            const endPos = node.to > node.from ? Math.min(node.to - 1, text.length) : node.from;
            const endLine = lineIndexAt(starts, endPos);
            const found = findTrailerId(lines[endLine] ?? "");
            if (found) trailers.push({ idLine: endLine, id: found.id });
          }
          return;
        }
      }
      if (node.name === "Paragraph" && FOOTNOTE_DEF_RE.test(lines[startLine] ?? "")) return;
      // P2-4（C22）：trailer 段落——内核把它从 blocks 移除，这里同样不计入文本块，
      // 但把 ID 落点记进 trailers 供徽记使用。
      if (isTrailerParagraph(node, node.node.prevSibling, text, mathBlocks)) {
        const endPos = node.to > node.from ? Math.min(node.to - 1, text.length) : node.from;
        const endLine = lineIndexAt(starts, endPos);
        const found = findTrailerId(lines[endLine] ?? "");
        if (found) trailers.push({ idLine: endLine, id: found.id });
        return;
      }
      const endPos = node.to > node.from ? Math.min(node.to - 1, text.length) : node.from;
      const endLine = lineIndexAt(starts, endPos);
      let idLine = endLine;
      if (node.name.startsWith("SetextHeading")) {
        // Lezer 的节点包含下划线行；ID 落在下划线前的内容末行。
        while (idLine > startLine && /^\s*[=-]+\s*$/.test(lines[idLine] ?? "")) idLine -= 1;
      }
      const found = findTerminalId(lines[idLine] ?? "");
      blocks.push({ startLine, endLine, idLine, id: found?.id ?? null });
    },
    leave: () => {
      stack.pop();
    },
  });
  blocks.sort((a, b) => a.startLine - b.startLine || a.endLine - b.endLine);
  trailers.sort((a, b) => a.idLine - b.idLine);
  return { blocks, trailers };
}

/**
 * 扫描的 2-entry 缓存（P2-1 增量解析第一步）。
 *
 * 每击键 3+ 次全量 parse 的主要浪费是 `reconcileAfterEdit(before, after)` 的
 * `before` 与 `buildDecorations` 的 `after` 是同一份文本——缓存后每击键 parse
 * 从 3 次降到 ~1 次。JS 字符串按值比较，`===` 即内容相同。
 */
const scanCache: { key: string; value: BlockScan }[] = [];

function scanBlocksCached(text: string): BlockScan {
  // 命中缓存（检查最近 2 条）
  for (const entry of scanCache) {
    if (entry.key === text) return entry.value;
  }
  const result = scanBlocks(text);
  // 2-entry LRU：新的放前面，超出 2 条淘汰尾部
  scanCache.unshift({ key: text, value: result });
  if (scanCache.length > 2) scanCache.pop();
  return result;
}

/** 只要文本块表（`reconcileAfterEdit` 用；徽记走 `scanBlocksCached` 的两个产物）。 */
function textBlocksCached(text: string): TextBlock[] {
  return scanBlocksCached(text).blocks;
}

type Hunk = {
  bStart: number;
  bEnd: number;
  aStart: number;
  aEnd: number;
};

type LineDiff = {
  /** 内容相同且位置对齐的行：旧行号 → 新行号 */
  oldToNew: Map<number, number>;
  hunks: Hunk[];
};

/**
 * 行级 LCS。只在中段做；超过上限时退化为「按索引配对」，
 * 保证大段选择替换不会因 O(n·m) 拖慢输入，也不会让存活 ID 被整段吞掉。
 */
function lcsPairs(
  b: string[],
  b0: number,
  b1: number,
  a: string[],
  a0: number,
  a1: number,
): Array<[number, number]> {
  const n = b1 - b0;
  const m = a1 - a0;
  if (n === 0 || m === 0) return [];
  if (n * m > 250_000) {
    // 大段替换的保守 fallback：按区域内行号一一配对。前缀/后缀已经匹配过，
    // 这里只处理中段；相比返回空配对，能保留逐行移动的 ID。
    const count = Math.min(n, m);
    const pairs: Array<[number, number]> = Array.from(
      { length: count },
      (_, index) => [b0 + index, a0 + index],
    );
    return pairs;
  }
  const width = m + 1;
  const dp = new Int32Array((n + 1) * width);
  for (let i = n - 1; i >= 0; i -= 1) {
    for (let j = m - 1; j >= 0; j -= 1) {
      dp[i * width + j] =
        b[b0 + i] === a[a0 + j]
          ? dp[(i + 1) * width + j + 1] + 1
          : Math.max(dp[(i + 1) * width + j], dp[i * width + j + 1]);
    }
  }
  const pairs: Array<[number, number]> = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (b[b0 + i] === a[a0 + j]) {
      pairs.push([b0 + i, a0 + j]);
      i += 1;
      j += 1;
    } else if (dp[i * width + j + 1] >= dp[(i + 1) * width + j]) {
      // 平手时优先跳过「新」行，让重复的空行匹配尽量靠前的旧行，
      // 避免跨块配对把两个旧块的编辑吞进同一个 hunk。
      j += 1;
    } else {
      i += 1;
    }
  }
  return pairs;
}

function diffLines(b: string[], a: string[]): LineDiff {
  const oldToNew = new Map<number, number>();
  let prefix = 0;
  while (prefix < b.length && prefix < a.length && b[prefix] === a[prefix]) {
    oldToNew.set(prefix, prefix);
    prefix += 1;
  }
  let suffix = 0;
  while (
    suffix < b.length - prefix &&
    suffix < a.length - prefix &&
    b[b.length - 1 - suffix] === a[a.length - 1 - suffix]
  ) {
    oldToNew.set(b.length - 1 - suffix, a.length - 1 - suffix);
    suffix += 1;
  }
  const bEnd = b.length - suffix;
  const aEnd = a.length - suffix;
  const pairs = lcsPairs(b, prefix, bEnd, a, prefix, aEnd);
  for (const [oldLine, newLine] of pairs) oldToNew.set(oldLine, newLine);

  const hunks: Hunk[] = [];
  let bi = prefix;
  let ai = prefix;
  for (const [mb, ma] of pairs) {
    if (mb > bi || ma > ai) hunks.push({ bStart: bi, bEnd: mb, aStart: ai, aEnd: ma });
    bi = mb + 1;
    ai = ma + 1;
  }
  if (bi < bEnd || ai < aEnd) hunks.push({ bStart: bi, bEnd, aStart: ai, aEnd });
  return { oldToNew, hunks };
}

function inMergeableContext(names: string[]): boolean {
  return names.some(
    (name) =>
      name === "FencedCode" ||
      name === "CodeBlock" ||
      name === "Table" ||
      name === "HTMLBlock" ||
      name === "ListItem" ||
      name === "Blockquote",
  );
}

type SyntaxChainNode = { name: string; parent: SyntaxChainNode | null };

function syntaxNames(state: EditorState, pos: number, side: -1 | 1 = -1): string[] {
  // P2-2：改用 CM6 增量树；ensureSyntaxTree 保证覆盖到 pos，超时（返回 null）或 state
  // 没装 language 扩展时回退**全文档解析**——正确性优先于性能。
  //
  // v0.11.4：此前是 `ensureSyntaxTree(...) ?? syntaxTree(state)`，注释写着「失败回退
  // 全量 parse」但代码回退到 `syntaxTree(state)`——那是**部分树**（CM6 按视口增量解析）。
  // 长文档大段粘贴后、50ms 预算内解析没追上光标时，`resolveInner(pos)` 只拿到顶层节点链，
  // names 不含 Paragraph/heading → insertBlockBreak / mergeBlockBackward 都 return false
  // → 退回 CM6 默认键位：Enter 写入软换行而非 spec §3.1 要求的块分隔，Backspace 变成行
  // 合并而非块合并。同仓 linkCompletion.ts:83-85 / linkHover.ts:18-20 早已写明这个口径
  // 并给出理由，本轮在 blockIds 补齐。
  const tree =
    ensureSyntaxTree(state, pos, 50) ?? gfmParser.parse(state.doc.toString());
  const names: string[] = [];
  let node = tree.resolveInner(pos, side) as unknown as SyntaxChainNode | null;
  while (node) {
    names.push(node.name);
    node = node.parent;
  }
  return names;
}

/** 受控 Enter：普通段落/标题写入块分隔（空行），列表/引用/代码交给默认命令。 */
/**
 * 从 `pos` 起跳过空白（空格 / 制表符 / 换行），返回下一段内容的起点与跳过的换行数。
 *
 * 光标在行尾时后面已经有一个换行（行终止符）；所有插入都先用本函数数出缺口里已有的
 * 换行，再补到「至少一个空行」——没有空行时补到两个换行；已有一个空行时也再补一个
 * （空行可无限叠加，v0.12.5 走查修订）。v0.11.20 之前无条件插 `\n\n`，行尾会叠出
 * 两个空行——那是当时修复的缺陷。
 */
function gapAfter(state: EditorState, pos: number): { next: number; newlines: number } {
  const doc = state.doc;
  let i = pos;
  let newlines = 0;
  while (i < doc.length) {
    const ch = doc.sliceString(i, i + 1);
    if (ch === "\n") {
      newlines += 1;
      i += 1;
      continue;
    }
    if (ch === " " || ch === "\t" || ch === "\r") {
      i += 1;
      continue;
    }
    break;
  }
  return { next: i, newlines };
}

/** `pos` 之前到上一段内容之间已有的换行数（跨过空行与行首空白）。 */
function newlinesBefore(state: EditorState, pos: number): number {
  const doc = state.doc;
  let i = pos;
  let newlines = 0;
  while (i > 0) {
    const ch = doc.sliceString(i - 1, i);
    if (ch === "\n") {
      newlines += 1;
      i -= 1;
      continue;
    }
    if (ch === " " || ch === "\t" || ch === "\r") {
      i -= 1;
      continue;
    }
    break;
  }
  return newlines;
}

function insertBlockBreak(view: EditorView): boolean {
  const { state } = view;
  if (view.composing || imeGraceActive()) return false;
  // 补全弹层 active/pending 时，Enter 归补全，不拆块。
  if (completionStatus(state) !== null) return false;
  if (state.facet(EditorState.readOnly)) return false;
  const sel = state.selection.main;
  if (!sel.empty) {
    // 选区 Enter 也遵守 §3.1：普通段落/ATX 标题替换为块分隔，不退化成单换行。
    const namesForSelection = syntaxNames(state, sel.head, -1);
    if (inMergeableContext(namesForSelection)) return false;
    if (
      !namesForSelection.includes("Paragraph") &&
      !namesForSelection.some((name) => BLOCK_NODE_RE.test(name))
    ) {
      return false;
    }
    // 选区止于行尾时，把其后的空白（换行与空格）一并并入替换区间：否则插入的 `\n\n`
    // 会叠加在既有换行之后，得到两个空行（与行内 Enter 同一缺陷）。
    let to = sel.to;
    if (to === state.doc.lineAt(to).to) to = gapAfter(state, to).next;
    view.dispatch({
      changes: { from: sel.from, to, insert: "\n\n" },
      selection: { anchor: sel.from + 2 },
      userEvent: "input",
      scrollIntoView: true,
    });
    return true;
  }
  const line = state.doc.lineAt(sel.head);
  // 行首光标用行首字符 + 正向偏置做上下文（`line.from + 1` 在单字符行会落到行尾 / 文档末，
  // resolveInner 只给 Document，块分隔会被误判成「不在段落里」而退回默认 Enter）。
  const atLineStart = sel.head === line.from && line.length > 0;
  const names = syntaxNames(state, atLineStart ? line.from : sel.head, atLineStart ? 1 : -1);
  if (inMergeableContext(names)) return false;
  const inParagraph = names.includes("Paragraph");
  const inHeading = names.some((name) => BLOCK_NODE_RE.test(name));
  if (!inParagraph && !inHeading) return false;

  let from = sel.head;
  while (from > line.from && /[ \t]/.test(state.doc.sliceString(from - 1, from))) from -= 1;
  // 拆分点两侧的空白归块间分隔，避免第二块以空格开头。
  let to = sel.head;
  while (to < line.to && /[ \t]/.test(state.doc.sliceString(to, to + 1))) to += 1;

  // 块分隔 = 一个空行（两个换行）。三种光标位置，目标都是「光标所在处至少一个空行」：
  // - 光标在行首：分隔落在光标**之前**，数上面的换行；
  // - 光标在行尾：数下面的换行；
  // - 光标在行内：插两个换行 = 一个空行，光标落在右半段开头。
  // 已有空行时**再补一个换行，不再吞键**——空行可无限叠加（v0.12.5 修订：此前
  // before>=2 / gap.newlines>=2 会 return true 却什么都不插）。渲染层只把一串连续空行
  // 里的第一个折叠为规范分隔（typography.ts::isBlockGapLine），其余空行照常可见。
  if (sel.head === line.from) {
    const before = newlinesBefore(state, line.from);
    const insert = "\n".repeat(Math.max(1, 2 - before));
    view.dispatch({
      changes: { from: line.from, to: line.from, insert },
      selection: { anchor: line.from + insert.length },
      userEvent: "input",
      scrollIntoView: true,
    });
    return true;
  }

  const gap = gapAfter(state, to);
  const insert = "\n".repeat(Math.max(1, 2 - gap.newlines));
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: gap.next + insert.length },
    userEvent: "input",
    scrollIntoView: true,
  });
  return true;
}

/** 受控 Backspace：块首删除块分隔（空行），保留前块 ID；其余交给默认命令。 */
function mergeBlockBackward(view: EditorView): boolean {
  const { state } = view;
  if (view.composing || imeGraceActive()) return false;
  if (completionStatus(state) !== null) return false;
  if (state.facet(EditorState.readOnly)) return false;
  const sel = state.selection.main;
  if (!sel.empty) return false;
  const line = state.doc.lineAt(sel.head);
  if (sel.head !== line.from || line.number <= 1) return false;

  const names =
    line.length > 0
      ? syntaxNames(state, line.from + 1, 1)
      : syntaxNames(state, line.from, 1);
  if (inMergeableContext(names) || !names.includes("Paragraph")) return false;

  let prevNumber = line.number - 1;
  while (prevNumber >= 1 && state.doc.line(prevNumber).text.trim() === "") prevNumber -= 1;
  if (prevNumber < 1) return false;
  if (prevNumber === line.number - 1) return false; // 软换行，默认命令合并行
  const prev = state.doc.line(prevNumber);
  const prevNames = syntaxNames(state, prev.to);
  if (inMergeableContext(prevNames) || !prevNames.includes("Paragraph")) return false;

  const prevId = findTerminalId(prev.text);
  const caretHint = prevId ? prev.text.slice(0, prevId.start) : prev.text;
  view.dispatch({
    changes: { from: prev.to, to: line.from, insert: "" },
    selection: { anchor: prev.to },
    annotations: caretAfterText.of(caretHint),
    userEvent: "delete.backward",
    scrollIntoView: true,
  });
  return true;
}

function affectedBlocks(blocks: TextBlock[], hunks: Hunk[]): TextBlock[] {
  return blocks.filter((block) =>
    hunks.some((hunk) => {
      const start = Math.max(0, hunk.bStart - 1);
      const end = hunk.bEnd;
      return block.startLine <= end && block.endLine >= start;
    }),
  );
}

function successorLine(block: TextBlock, diff: LineDiff): number | null {
  const direct = diff.oldToNew.get(block.startLine);
  if (direct !== undefined) return direct;
  const atStart = diff.hunks.find(
    (hunk) => block.startLine >= hunk.bStart && block.startLine < hunk.bEnd,
  );
  if (atStart && atStart.aStart < atStart.aEnd) return atStart.aStart;
  for (let line = block.startLine + 1; line <= block.endLine; line += 1) {
    const mapped = diff.oldToNew.get(line);
    if (mapped !== undefined) return mapped;
  }
  const overlapping = diff.hunks.find(
    (hunk) => hunk.bStart <= block.endLine && hunk.bEnd > block.startLine,
  );
  return overlapping && overlapping.aStart < overlapping.aEnd ? overlapping.aStart : null;
}

function derivedRegionEnd(block: TextBlock, diff: LineDiff): number {
  let end = block.endLine;
  for (let line = block.startLine; line <= block.endLine; line += 1) {
    const mapped = diff.oldToNew.get(line);
    if (mapped !== undefined) end = Math.max(end, mapped);
  }
  for (const hunk of diff.hunks) {
    if (hunk.bStart <= block.endLine && hunk.bEnd > block.startLine && hunk.aEnd > hunk.aStart) {
      end = Math.max(end, hunk.aEnd - 1);
    }
  }
  return end;
}

function blockTouchesHunks(block: TextBlock, hunks: Hunk[]): boolean {
  return hunks.some(
    (hunk) =>
      hunk.aEnd > hunk.aStart && hunk.aStart <= block.endLine && hunk.aEnd > block.startLine,
  );
}

/**
 * 一次文本变化后的 ID 仲裁（纯函数）。
 *
 * 返回修正后的 `after`；只移动/删除 ID token，不重写无 ID 的行。
 */
export function reconcileAfterEdit(before: string, after: string): string {
  if (before === after) return after;
  const b = before.split("\n");
  const a = after.split("\n");
  const oldBlocks = textBlocksCached(before);
  const oldHasIds = oldBlocks.some((block) => block.id !== null);
  // 旧文档没有 ID 时仍要去重「粘贴进来的」重复 ID；但完全没有 ID 时直接返回。
  if (!oldHasIds && !a.some((line) => findTerminalId(line) !== null)) return after;
  const diff = diffLines(b, a);
  if (diff.hunks.length === 0) return after;
  const newBlocks = textBlocksCached(after);
  const affected = affectedBlocks(oldBlocks, diff.hunks);

  const out = a.slice();
  const touched = new Set<TextBlock>();
  const assignments = new Map<TextBlock, Array<{ id: string; oldStart: number }>>();

  for (const block of affected) {
    const id = block.id;
    if (!id) continue;
    const successorAt = successorLine(block, diff);
    if (successorAt === null) continue;
    const regionEnd = derivedRegionEnd(block, diff);
    if (regionEnd < successorAt) continue;
    const tokenSurvived = a
      .slice(successorAt, regionEnd + 1)
      .some((line) => hasIdToken(line, id));
    if (!tokenSurvived) continue;
    const successor = newBlocks.find(
      (candidate) => candidate.endLine >= successorAt && candidate.startLine <= regionEnd,
    );
    if (!successor) continue;

    const list = assignments.get(successor) ?? [];
    list.push({ id, oldStart: block.startLine });
    assignments.set(successor, list);

    // 同一旧块的 ID 可能因拆分出现在多个新块：全部删除，稍后只放到首块。
    for (const candidate of newBlocks) {
      if (candidate.endLine < successorAt || candidate.startLine > regionEnd) continue;
      touched.add(candidate);
      for (let line = candidate.startLine; line <= candidate.endLine; line += 1) {
        if (!out[line].includes(`^${id}`)) continue;
        const next = removeAllIdTokens(out[line], id);
        if (next !== out[line]) out[line] = next;
      }
    }
  }

  // 合并时保留最早的旧块 ID；拆分时首块拿到 ID。
  for (const [block, list] of assignments) {
    list.sort((x, y) => x.oldStart - y.oldStart);
    const winner = list[0].id;
    const next = withTerminalId(out[block.idLine], winner);
    if (next !== out[block.idLine]) out[block.idLine] = next;
    touched.add(block);
  }

  // 全库唯一：原有块（未触及 / 有血缘）先占位，粘贴内容按文档顺序保留首个。
  // 这样「粘贴一份重复 ID 到原文之前」也不会把原文的 ID 挤掉。
  const reserved = new Set<string>();
  for (const block of newBlocks) {
    if (touched.has(block) || blockTouchesHunks(block, diff.hunks)) continue;
    const found = findTerminalId(out[block.idLine] ?? "");
    if (found) reserved.add(found.id);
  }
  for (const block of assignments.keys()) {
    const found = findTerminalId(out[block.idLine] ?? "");
    if (found) reserved.add(found.id);
  }
  for (const block of newBlocks) {
    if (assignments.has(block)) continue;
    if (!touched.has(block) && !blockTouchesHunks(block, diff.hunks)) continue;
    const found = findTerminalId(out[block.idLine] ?? "");
    if (!found) continue;
    if (reserved.has(found.id)) {
      const next = removeTerminalId(out[block.idLine]);
      if (next !== out[block.idLine]) out[block.idLine] = next;
    } else {
      reserved.add(found.id);
    }
  }

  return out.join("\n");
}

/** 兜底：行数不一致时的最小前后缀替换（正常仲裁不会走到）。 */
function coarseCorrection(rawAfter: string, corrected: string): ChangeSet {
  const max = Math.min(rawAfter.length, corrected.length);
  let prefix = 0;
  while (prefix < max && rawAfter.charCodeAt(prefix) === corrected.charCodeAt(prefix)) {
    prefix += 1;
  }
  let suffix = 0;
  while (
    suffix < max - prefix &&
    rawAfter.charCodeAt(rawAfter.length - 1 - suffix) ===
      corrected.charCodeAt(corrected.length - 1 - suffix)
  ) {
    suffix += 1;
  }
  const isHigh = (code: number) => code >= 0xd800 && code <= 0xdbff;
  const isLow = (code: number) => code >= 0xdc00 && code <= 0xdfff;
  if (prefix > 0 && isHigh(rawAfter.charCodeAt(prefix - 1)) && isLow(rawAfter.charCodeAt(prefix))) {
    prefix -= 1;
  }
  const rawBoundary = rawAfter.length - suffix;
  if (rawBoundary > 0 && rawBoundary < rawAfter.length) {
    if (isHigh(rawAfter.charCodeAt(rawBoundary - 1)) && isLow(rawAfter.charCodeAt(rawBoundary))) {
      suffix -= 1;
    }
  }
  return ChangeSet.of(
    {
      from: prefix,
      to: rawAfter.length - suffix,
      insert: corrected.slice(prefix, corrected.length - suffix),
    },
    rawAfter.length,
  );
}

/**
 * rawAfter → corrected 的 ChangeSet。
 *
 * 仲裁只移动/删除行内 ID token，不增删换行；因此逐行比较，只替换内容变化的行
 * （不含行分隔符）。这样：
 * - 光标在块边界（Enter 拆分、粘贴换行）时能落到正确一侧；
 * - 不会因整段替换/误匹配空行产生多余空行；
 * - 仍是局部 change，不是全量替换。
 */
function correctionChanges(rawAfter: string, corrected: string): ChangeSet {
  const rawLines = rawAfter.split("\n");
  const corrLines = corrected.split("\n");
  if (rawLines.length !== corrLines.length) return coarseCorrection(rawAfter, corrected);
  const starts = lineStarts(rawAfter);
  const changes: Array<{ from: number; to: number; insert: string }> = [];
  for (let i = 0; i < rawLines.length; i += 1) {
    if (rawLines[i] === corrLines[i]) continue;
    const from = starts[i];
    changes.push({ from, to: from + rawLines[i].length, insert: corrLines[i] });
  }
  if (changes.length === 0) return ChangeSet.empty(rawAfter.length);
  return ChangeSet.of(changes, rawAfter.length);
}

function lineAt(text: string, pos: number): { from: number; text: string } {
  const from = pos === 0 ? 0 : text.lastIndexOf("\n", pos - 1) + 1;
  const end = text.indexOf("\n", pos);
  return { from, text: text.slice(from, end < 0 ? text.length : end) };
}

/** 修正后的位置不能停在徽记内部或之后：夹到正文末尾（ID 前空白之前）。 */
function clampPosition(text: string, pos: number): number {
  const line = lineAt(text, pos);
  const found = findTerminalId(line.text);
  if (!found) return pos;
  const idStart = line.from + found.start;
  return pos < idStart ? pos : Math.max(line.from, idStart - 1);
}

function clampCursor(text: string, selection: EditorSelection): EditorSelection {
  let changed = false;
  const ranges = selection.ranges.map((range) => {
    const anchor = clampPosition(text, range.anchor);
    const head = clampPosition(text, range.head);
    if (anchor === range.anchor && head === range.head) return range;
    changed = true;
    return EditorSelection.range(anchor, head);
  });
  return changed ? EditorSelection.create(ranges) : selection;
}

/** 组合结束后补一次仲裁：组合事务本身不重写，终态再统一整理 ID。 */
export function reconcileComposition(view: EditorView, before: string): boolean {
  const rawAfter = view.state.doc.toString();
  const corrected = reconcileAfterEdit(before, rawAfter);
  if (corrected === rawAfter) return false;
  const correction = correctionChanges(rawAfter, corrected);
  const selection = clampCursor(corrected, view.state.selection.map(correction));
  view.dispatch({ changes: correction, selection });
  return true;
}

/** 程序化换文（外部载入/文档切换）不参与仲裁。 */
export const programmaticEdit = Annotation.define<boolean>();

/**
 * 合并块时把光标锚在「前块正文之后」：修正后整行可能被重写，
 * 仅靠位置映射会把光标甩到行首/行尾。
 */
const caretAfterText = Annotation.define<string>();

/** 源码模式：只改装饰，不改文档。 */
export const sourceMode = Facet.define<boolean, boolean>({
  combine: (values) => values.some(Boolean),
});

/**
 * 章节编号（v0.8.0，spec §2.7 / §3.5）：是否渲染解析层算出的标题编号。
 *
 * 默认 false（偏好默认关）。**解析层照常计数**（`dialect.ts` 不变），本 facet 只决定
 * 呈现：`longformViews` 不插入 `HeadingNumberWidget`，且 `[@sec:id]` 走「标题文字」
 * 分支（与 `{-}` 目标同一口径）。只作用于章编号线，图/表题注编号不受影响。
 */
export const headingNumbering = Facet.define<boolean, boolean>({
  combine: (values) => values.some(Boolean),
});

/** 搬运过滤后仍需保留的核心注解（撤销分组、用户事件、来源标记）。 */
function carryAnnotations(
  tr: Transaction,
): Array<Annotation<number> | Annotation<string> | Annotation<boolean> | Annotation<null>> {
  const out: Array<Annotation<number> | Annotation<string> | Annotation<boolean> | Annotation<null>> = [];
  const time = tr.annotation(Transaction.time);
  if (time !== undefined) out.push(Transaction.time.of(time));
  const userEvent = tr.annotation(Transaction.userEvent);
  if (userEvent !== undefined) out.push(Transaction.userEvent.of(userEvent));
  const addToHistory = tr.annotation(Transaction.addToHistory);
  if (addToHistory !== undefined) out.push(Transaction.addToHistory.of(addToHistory));
  const remote = tr.annotation(Transaction.remote);
  if (remote !== undefined) out.push(Transaction.remote.of(remote));
  const isolate = tr.annotation(isolateHistory);
  if (isolate !== undefined) out.push(isolateHistory.of(isolate));
  return out;
}

/**
 * 全量仲裁：把原始事务的 changes 与修正 changes 合成一次提交，
 * 保留撤销栈、注释与 effects；不使用「全量替换 + 光标跳尾」。
 */
const idArbiter = EditorState.transactionFilter.of((tr: Transaction) => {
  if (!tr.docChanged) return tr;
  if (tr.annotation(programmaticEdit)) return tr;
  if (tr.annotation(Transaction.addToHistory) === false) return tr;
  // IME 组合态不重写：组合串中途改文档会破坏输入法会话（S6 再收口）。
  if (tr.isUserEvent("input.type.compose")) return tr;

  const before = tr.startState.doc.toString();
  const rawAfter = tr.newDoc.toString();
  const corrected = reconcileAfterEdit(before, rawAfter);
  if (corrected === rawAfter) return tr;

  const correction = correctionChanges(rawAfter, corrected);
  const composed = tr.changes.compose(correction);
  const mapped = tr.newSelection.map(correction);
  let selection = clampCursor(corrected, mapped);
  const caretHint = tr.annotation(caretAfterText);
  if (caretHint && selection.ranges.length === 1 && selection.main.empty) {
    const line = lineAt(corrected, selection.main.head);
    const at = line.text.indexOf(caretHint);
    if (at >= 0) {
      selection = EditorSelection.single(line.from + at + caretHint.length);
    }
  }
  return {
    changes: composed,
    selection,
    effects: StateEffect.mapEffects(tr.effects, correction),
    annotations: carryAnnotations(tr),
    scrollIntoView: tr.scrollIntoView,
  };
});

class BlockIdBadge extends WidgetType {
  constructor(
    readonly id: string,
    readonly onCopyLink?: (id: string) => void,
  ) {
    super();
  }

  eq(other: BlockIdBadge): boolean {
    return other.id === this.id;
  }

  /** 让 widget 接收点击，而不是被编辑器忽略。 */
  ignoreEvent(): boolean {
    return false;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-block-id";
    span.textContent = `^${this.id}`;
    span.title = `块身份 ^${this.id} · 点击复制同文档块链接`;
    span.setAttribute("role", "button");
    span.setAttribute("tabindex", "0");
    span.setAttribute("aria-label", `复制同文档块链接 ^${this.id}`);
    const copy = () => this.onCopyLink?.(this.id);
    span.addEventListener("mousedown", (event) => {
      // 只复制，不移动光标。
      event.preventDefault();
      event.stopPropagation();
      copy();
    });
    span.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      event.stopPropagation();
      copy();
    });
    return span;
  }
}

function buildDecorations(
  state: EditorState,
  onCopyLink?: (id: string) => void,
): DecorationSet {
  const source = state.facet(sourceMode);
  const scan = scanBlocksCached(state.doc.toString());
  // 文本块 ID 与非文本块 trailer ID 都要画徽记，且 RangeSetBuilder 要求按位置升序
  // 添加——先收集再排序，不能分两趟 add。
  const ranges: Array<{ from: number; to: number; id: string }> = [];
  for (const block of scan.blocks) {
    if (!block.id) continue;
    const line = state.doc.line(block.idLine + 1);
    const found = findTerminalId(line.text);
    if (!found) continue;
    ranges.push({ from: line.from + found.start, to: line.from + found.end, id: found.id });
  }
  for (const trailer of scan.trailers) {
    const line = state.doc.line(trailer.idLine + 1);
    const found = findTrailerId(line.text);
    if (!found) continue;
    ranges.push({ from: line.from + found.start, to: line.from + found.end, id: found.id });
  }
  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  const builder = new RangeSetBuilder<Decoration>();
  for (const range of ranges) {
    if (source) {
      builder.add(range.from, range.to, Decoration.mark({ class: "cm-block-id-source" }));
    } else {
      builder.add(
        range.from,
        range.to,
        Decoration.replace({ widget: new BlockIdBadge(range.id, onCopyLink) }),
      );
    }
  }
  return builder.finish();
}

/** CM6 扩展：隐藏块末徽记、阻止光标进入，并仲裁全部文本变化。 */
export function blockIdExtension(options: {
  onCopyLink?: (id: string) => void;
} = {}): Extension {
  const blockIdField = StateField.define<DecorationSet>({
    create: (state) => buildDecorations(state, options.onCopyLink),
    update: (value, tr) => {
      // P2-3：重扫触发条件——docChanged / sourceMode 切换。
      //
      // v0.11.4：删掉 `syntaxTree(tr.startState) !== syntaxTree(tr.state)` 这个条件。
      // 它照搬自 markerHide.ts:407（那里有效是因为 markerHide 的 collect 确实读增量树），
      // 而本层的 buildDecorations → scanBlocksCached 走的是 gfmParser.parse(全文)，
      // **从不读增量树**：docChanged 为 false 时文档文本不变 → 缓存命中 → 同一份 blocks →
      // 重建出的 DecorationSet 内容等价（BlockIdBadge.eq 只比 id）。于是每次后台 parse
      // 完成都白重建一遍装饰集（O(块数)），换不来任何状态变化。
      return tr.docChanged ||
        tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode)
        ? buildDecorations(tr.state, options.onCopyLink)
        : value;
    },
  });
  return [
    idArbiter,
    Prec.highest(
      keymap.of([
        { key: "Enter", run: insertBlockBreak },
        { key: "Backspace", run: mergeBlockBackward },
      ]),
    ),
    blockIdField,
    EditorView.decorations.from(blockIdField),
    EditorView.atomicRanges.of((view) => view.state.field(blockIdField)),
  ];
}
