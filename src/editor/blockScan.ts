// 块扫描（v0.12.9 B2）：文本块表 + trailer ID 落点。
//
// 从 blockIds.ts 拆出：`scanBlocksFromTree` 只接受调用方传进来的解析树，**不自行
// 解析原文**。唯一解析入口是 editor/ir.ts；`blockIds.scanBlocks(text)` 走唯一 IR
// 构建器（editorModel），因此本模块不在 R7 白名单里也无需解析调用。

import { detectFrontmatter } from "./dialect";
import { findLongformRanges } from "./longform";
import { isBlankLine } from "./blankLine";
// v0.12.18 B7a（debt G19）：本模块只用解析树的**类型**，不再从 markdownParser 导入
// `gfmParser`（R7 改按导入点断言：生产代码里只有唯一 IR 构建器 editor/ir.ts 可导入它）。
import type { ParseTree } from "./ir";

const ID_BODY = "[a-z0-9]{5}";
/** 行尾 ID：一个 ASCII 空格/制表符 + `^` + 5 位 base36，后接可选行尾空白。 */
const ID_RE = new RegExp(`[ \\t](\\^${ID_BODY})[ \\t]*$`);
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

/**
 * 文本块行尾 ID（与内核 `find_inline_id` 同口径）：token 所在行之前必须有非空白正文。
 * 仅有缩进的 `  ^abcde` 独立一行不是行内 ID；否则 `- 项\n  ^abcde` 会被误认成
 * 列表项的行尾 ID，而内核把它当列表项的续行正文（A82）。
 */
function findInlineTerminalId(line: string): TerminalId | null {
  const found = findTerminalId(line);
  if (!found) return null;
  return isBlankLine(line.slice(0, found.start)) ? null : found;
}

/** 供测试与调试：判断一个字符串是否是合法 ID 形态。 */
export function isValidBlockId(id: string): boolean {
  return new RegExp(`^${ID_BODY}$`).test(id);
}

export type TextBlock = {
  /** 块种类（v0.12.15 / C31）：与内核 `BlockKind` 的 api 名同口径（heading / paragraph / list_item）。 */
  kind: "heading" | "paragraph" | "list_item";
  /** 0 基行号，含 */
  startLine: number;
  /** 0 基行号，含；块范围最后一行（setext 标题为下划线行） */
  endLine: number;
  /** 行内 ID 所在行（setext 标题为下划线前的最后一行） */
  idLine: number;
  /** idLine 上的有效行尾 ID */
  id: string | null;
};

export function lineStarts(text: string): number[] {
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
export function findTrailerId(line: string): { id: string; start: number; end: number } | null {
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

/** 同一扫描的预解析入口（IR 构建器传入唯一一次 parse 的树，避免二次解析）。 */
export function scanBlocksFromTree(
  text: string,
  tree: ParseTree,
  options: { frontmatterEnd?: number; mathRanges?: ReturnType<typeof findLongformRanges> } = {},
): BlockScan {
  const lines = text.split("\n");
  const starts = lineStarts(text);
  // frontmatter 区间不产生文本块（v0.7.1 S2）：内核以 `body_offset` 之后为正文，
  // 编辑器此前把 frontmatter 的 `---` / YAML 当 hr / 段落 / Setext 参与块 ID 判定。
  // 定界口径与内核一致（含「内核不剥 BOM」）。
  const fmEnd = options.frontmatterEnd ?? detectFrontmatter(text).range?.to ?? 0;
  // 调用方可传同一次 parse 的 math 区间（IR 构建器 / editorModel），避免重复扫描。
  const mathRanges =
    options.mathRanges ?? (text.includes("$$") ? findLongformRanges(text, tree) : []);
  const mathBlocks = mathRanges
    .filter((r) => r.kind === "math-block" && r.closed !== false)
    .map((r) => ({ from: r.from, to: r.to }));
  const blocks: TextBlock[] = [];
  const trailers: TrailerId[] = [];
  const stack: string[] = [];
  /** 列表项内部（非嵌套子列表里）的块节点起点：其后的 enter 跳过（已由项分段覆盖）。 */
  const inListItem = new Set<number>();
  // 预扫（v0.12.15 / C31 复核修补）：内核把**整个列表项**当一个文本块——项内的段落、任务
  // 标记、引用、围栏代码、表格、标题全部并入项段，只在**嵌套子列表**处切段。因此凡是
  // 「位于列表项内、且不在嵌套子列表里」的块节点都要登记跳过，否则会重复成块或（任务项
  // 里 Task 之外的段落）整段丢失。
  const isNestedList = (name: string): boolean =>
    name === "BulletList" || name === "OrderedList";
  type WalkNode = {
    name: string;
    from: number;
    firstChild: WalkNode | null;
    nextSibling: WalkNode | null;
  };
  tree.iterate({
    enter: (n) => {
      if (n.name !== "ListItem") return;
      const walk = (node: WalkNode): void => {
        for (let c = node.firstChild; c; c = c.nextSibling) {
          if (isNestedList(c.name)) continue; // 子列表的项各自成块，不并入父项
          if (c.name === "Paragraph" || TEXT_BLOCK_RE.test(c.name)) inListItem.add(c.from);
          walk(c);
        }
      };
      walk(n.node as unknown as WalkNode);
    },
  });
  /** 内核 `push_item_segment`：trim 后非空才成块；ID 落在段末行。 */
  const pushItemSegment = (from: number, to: number): void => {
    let start = from;
    let end = Math.min(to, text.length);
    while (start < end && /\s/.test(text[start] ?? "")) start += 1;
    while (end > start && /\s/.test(text[end - 1] ?? "")) end -= 1;
    if (start >= end) return;
    const startLine = lineIndexAt(starts, start);
    const endLine = lineIndexAt(starts, Math.max(start, end - 1));
    const found = findInlineTerminalId(lines[endLine] ?? "");
    blocks.push({ kind: "list_item", startLine, endLine, idLine: endLine, id: found?.id ?? null });
  };
  tree.iterate({
    enter: (node) => {
      const insideNonText = stack.some((name) => NON_TEXT_ANCESTORS.has(name));
      stack.push(node.name);
      if (insideNonText) return;
      if (node.from < fmEnd) return;
      // 表格 / HTML 块会把紧跟其后的 `^id` trailer 吸进块节点（Lezer 的 Table / HTMLBlock
      // 一直延伸到无空行的下一行）；内核把该行剥离成 block_id。此处按尾行补识别。
      if (node.name === "Table" || node.name === "HTMLBlock") {
        const endPos = node.to > node.from ? Math.min(node.to - 1, text.length) : node.from;
        const endLine = lineIndexAt(starts, endPos);
        const found = findTrailerId(lines[endLine] ?? "");
        if (found) trailers.push({ idLine: endLine, id: found.id });
      }
      // C31（v0.12.15）：列表项按内核 `visit_item` 分段——只在**嵌套子列表**处切段
      // （父项被子列表切开、尾段不丢）；loose 项内的空行**不**切段；项内的段落 / 任务
      // 标记 / 引用 / 围栏代码 / 表格 / 标题全部并入项段（内核 `is_text_block` 口径）。
      // 分段单元恒为 `ListItem`：Lezer 把任务项的 `Task` 套在 `ListItem` 内，`Task` 只是
      // 项内内容（不是分段单元），否则 loose 任务项里 `Task` 之外的段落会整段丢失。
      if (node.name === "ListItem") {
        let cursor = node.from;
        for (let child = node.node.firstChild; child; child = child.nextSibling) {
          if (!isNestedList(child.name)) continue;
          pushItemSegment(cursor, Math.min(child.from, node.to));
          cursor = Math.max(child.to, cursor);
        }
        pushItemSegment(cursor, node.to);
        // 不 return：继续下钻——项内块节点由 inListItem 跳过，嵌套子列表的项各自成块。
      }
      if (node.name !== "Paragraph" && !TEXT_BLOCK_RE.test(node.name)) return;
      if (inListItem.has(node.from)) return;
      const startLine = lineIndexAt(starts, node.from);
      // 公式块内的 Paragraph 不是文本块（内核是 BlockKind::Math）。
      // 无空行时 Lezer 会把闭合 `$$` 与 `^id` 留在同一段落里：段落起点在
      // math 区间内、终点越界，尾部 trailer 仍要交给徽记。
      if (node.name === "Paragraph") {
        const math = mathBlocks.find(
          (r) => (node.from >= r.from && node.from < r.to) || (r.from >= node.from && r.from < node.to),
        );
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
      const found = findInlineTerminalId(lines[idLine] ?? "");
      blocks.push({
        kind: TEXT_BLOCK_RE.test(node.name) ? "heading" : "paragraph",
        startLine,
        endLine,
        idLine,
        id: found?.id ?? null,
      });
    },
    leave: () => {
      stack.pop();
    },
  });
  blocks.sort((a, b) => a.startLine - b.startLine || a.endLine - b.endLine);
  trailers.sort((a, b) => a.idLine - b.idLine);
  return { blocks, trailers };
}
