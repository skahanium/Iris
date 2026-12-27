// 编辑器语法 IR 构建器（v0.12.8 B1；ADR-0048）。
//
// 这是生产代码中**唯一**允许调用 `gfmParser.parse` 的入口：所有装饰层最终只消费这里
// 产出的 `SyntaxModel`，不再各自解析原文。IR 与 Rust `crates/iris-core/src/syntax/model.rs`
// 同构，坐标统一为 UTF-16 半开区间；这里不保留字节偏移（编辑器只需要 UTF-16）。
//
// B1 先保证「同一份语料上两侧对拍」。R7 的旧装饰白名单仍在（B2 清零），但新增解析
// 入口被冻结，白名单只减不增。

import type { ConstructId } from "../ipc/bindings/ConstructId";
import { findTerminalId, scanBlocksFromTree } from "./blockIds";
import {
  analyzeDialect,
  detectFrontmatter,
  htmlBlockStartType,
  splitTrailingAttrs,
  stripTrailingBlockId,
  type DialectStructure,
} from "./dialect";
import { decodeEntity } from "./htmlEntities";
import { findLongformRanges, hasLongformCandidates, type LongformRange } from "./longform";
import { FENCE_RENDERERS, type FenceRendererDef } from "./fenceRenderers";
import { repairTableUnderlines, type RepairedUnderline } from "./tableUnderline";
import { gfmParser } from "./markdownParser";
import { StructureProjectionBuilder, type StructureTree } from "./structure";

export type IdPlacement = "inline" | "trailer";
export type FootnoteKind = "definition" | "reference";
export type CrossrefKind = "fig" | "tbl" | "sec";
export type AutolinkKind = "angle" | "bare";
export type Align = "none" | "left" | "center" | "right";
export type MaskKind = "code" | "math" | "html" | "comment" | "frontmatter";
export type Severity = "info" | "warning" | "error";

export type ConstructPayload =
  | { type: "none" }
  | { type: "block_id"; value: string; placement: IdPlacement }
  | { type: "heading_attrs"; sec_id: string | null; unnumbered: boolean; number: string | null }
  | { type: "callout"; kind: string; title: string | null; known: boolean }
  | { type: "figure_caption"; id: string; caption: string; number: number }
  | { type: "table_caption"; id: string; caption: string; number: number }
  | {
      type: "crossref";
      kind: CrossrefKind;
      target: string;
      dangling: boolean;
      number: string | null;
    }
  | { type: "footnote"; label: string; kind: FootnoteKind; number: number | null }
  | { type: "math"; display: boolean; closed: boolean }
  | { type: "table"; align: Align[] }
  | { type: "code_fence"; info: string }
  | { type: "mermaid" }
  | { type: "link"; target: string; text: string }
  | { type: "image"; target: string; alt: string }
  | { type: "embed"; target: string }
  | { type: "block_ref"; target: string }
  | { type: "autolink"; url: string; kind: AutolinkKind }
  | { type: "reference_def"; label: string }
  | { type: "reference"; label: string; image: boolean }
  | { type: "html_block"; block_type: number }
  | { type: "html_inline" }
  | { type: "entity"; raw: string; known: boolean }
  | { type: "escape"; text: string }
  | { type: "emphasis"; strong: boolean }
  | { type: "iris_query"; query: string }
  | { type: "frontmatter"; body_offset_utf16: number }
  | { type: "view_note"; view_type: string };

export interface ConstructSpan {
  id: ConstructId;
  start_utf16: number;
  end_utf16: number;
  owner: number | null;
  payload: ConstructPayload;
}

export interface MaskRange {
  kind: MaskKind;
  start_utf16: number;
  end_utf16: number;
}

export interface Diagnostic {
  severity: Severity;
  code: string;
  message: string;
  start_utf16: number;
  end_utf16: number;
}

export interface SyntaxModel {
  dialect_version: number;
  constructs: ConstructSpan[];
  masks: MaskRange[];
  diagnostics: Diagnostic[];
}

export type ParseTree = ReturnType<typeof gfmParser.parse>;
type TreeNode = ParseTree["topNode"];

/**
 * 把唯一一次解析的 Lezer 树投影为纯数据结构树（v0.15.0 阶段 4）。
 *
 * 投影与 Lezer 默认 iterate 的可见节点同构：消费层只读投影，R7 禁止 `ir.ts` /
 * `editorModel.ts` 之外直接访问 `.tree`。
 */
export function projectTree(tree: ParseTree): StructureTree {
  const builder = new StructureProjectionBuilder();
  tree.iterate({
    enter: (ref) => {
      builder.enter(ref.name, ref.from, ref.to);
    },
    leave: () => {
      builder.leave();
    },
  });
  return builder.finish();
}

interface Pending {
  id: ConstructId;
  start: number;
  end: number;
  owner: number | null;
  payload: ConstructPayload;
}

interface BlockIdSpan {
  start: number;
  end: number;
  id: string;
}

interface RefDef {
  start: number;
  end: number;
  label: string;
}

/**
 * 脚注定义体子解析前的「容器前缀规范化」。
 *
 * comrak 的 FootnoteDefinition 容器在续行上会先剥掉外层引用前缀，再消费 4 列
 * （列表内为列表内容缩进 + 4 列）作为容器前缀；首行 `[^label]: ` 之后不剥。
 * 直接把原始 body 交给 Lezer 会把 `[^n]:\n    内容` 误判成 `code_indented`。
 * 返回规范化文本与双向坐标映射：`startMap[i]` 是规范串第 i 个码元的原文起点，
 * `endMap[i]` 是规范串半开结束边界 i 的原文结束位置（剥离前缀处可以早于
 * `startMap[i]`，所以起止用两张表）。
 */
interface NormalizedFootnoteBody {
  text: string;
  startMap: number[];
  endMap: number[];
}

function normalizeFootnoteBody(
  base: string,
  bodyFrom: number,
  bodyEnd: number,
  quoteDepth: number,
  indent: number,
): NormalizedFootnoteBody {
  const out: string[] = [];
  const startMap: number[] = [];
  const quoteMark = /^[ \t]{0,3}>[ \t]?/;
  const appendRange = (from: number, to: number): void => {
    for (let p = from; p < to; p++) {
      out.push(base[p]);
      startMap.push(p);
    }
  };
  let pos = bodyFrom;
  let first = true;
  while (pos < bodyEnd) {
    const nl = base.indexOf("\n", pos);
    const lineEnd = nl === -1 || nl >= bodyEnd ? bodyEnd : nl;
    const line = base.slice(pos, lineEnd);
    if (first) {
      appendRange(pos, lineEnd);
      first = false;
    } else {
      let i = 0;
      for (let d = 0; d < quoteDepth; d++) {
        const m = quoteMark.exec(line.slice(i));
        if (!m) break;
        i += m[0].length;
      }
      if (line.slice(i).trim() === "") {
        // 空行：FootnoteDefinition 容器接受任意缩进的空行
        appendRange(pos, lineEnd);
      } else {
        // 续行：剥掉外层引用前缀后，消费到 `indent + 4` 列（不足则全部剥掉）
        let j = i;
        let col = 0;
        const limit = indent + 4;
        while (j < line.length && col < limit) {
          const ch = line[j];
          if (ch === " ") {
            col += 1;
            j += 1;
          } else if (ch === "\t") {
            const w = 4 - (col % 4);
            if (col + w > limit) break;
            col += w;
            j += 1;
          } else break;
        }
        appendRange(pos + j, lineEnd);
      }
    }
    if (nl !== -1 && nl < bodyEnd) {
      out.push("\n");
      startMap.push(nl);
      pos = nl + 1;
    } else break;
  }
  const n = out.length;
  const endMap: number[] = new Array<number>(n + 1);
  endMap[0] = bodyFrom;
  for (let i = 1; i <= n; i++) endMap[i] = startMap[i - 1] + 1;
  const startMapOut = startMap.slice();
  startMapOut.push(bodyEnd);
  return { text: out.join(""), startMap: startMapOut, endMap };
}

const EMPTY_DIALECT: DialectStructure = {
  headings: [],
  images: [],
  figures: [],
  tables: [],
  tableBlocks: [],
  callouts: [],
  footnotes: [],
  footnoteRefs: [],
  crossrefs: [],
  frontmatter: null,
  frontmatterUnclosed: false,
};

const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const URL_SCHEME_RE = /^[a-z][a-z0-9+.-]*:/i;
const BLOCK_TAG_RE = /^(<table)/i;

function lineStartsOf(text: string): number[] {
  const starts = [0];
  for (let i = 0; i < text.length; i++) {
    if (text.charCodeAt(i) === 10) starts.push(i + 1);
  }
  return starts;
}

function normalizeLabel(label: string): string {
  return label.trim().replace(/\s+/g, " ").toLowerCase();
}

function stripBrackets(raw: string): string {
  if (raw.startsWith("[") && raw.endsWith("]")) return raw.slice(1, -1);
  return raw;
}

/** 行内链接/图片的标签原文：括号配对，跳过反斜杠转义与行内代码段（```[` / `]``` 是字面量）。 */
function extractLinkText(raw: string): string {
  const open = raw.indexOf("[");
  if (open < 0) return "";
  let depth = 1;
  for (let i = open + 1; i < raw.length; i++) {
    if (raw[i] === "\\") {
      i++;
      continue;
    }
    if (raw[i] === "`") {
      i = skipInlineCodeSpan(raw, i) - 1;
    } else if (raw[i] === "[") depth++;
    else if (raw[i] === "]") {
      depth--;
      if (depth === 0) return raw.slice(open + 1, i).trim();
    }
  }
  return "";
}

function isEmbedSuffix(rest: string): boolean {
  const t = rest.trim();
  if (t === "{.embed}") return true;
  if (!t.startsWith("{") || !t.endsWith("}")) return false;
  return t.slice(1, -1).trim() === ".embed";
}

function trimNewlineEnd(text: string, start: number, end: number): number {
  while (end > start && (text[end - 1] === "\n" || text[end - 1] === "\r")) end--;
  return end;
}

function setextContentEnd(text: string): number | null {
  const last = text.lastIndexOf("\n");
  if (last < 0) return null;
  const underline = text.slice(last + 1).trim();
  if (!underline || ![...underline].every((c) => c === "=" || c === "-")) return null;
  const content = text.slice(0, last).replace(/[ \t]+$/, "");
  if (!content.trim()) return null;
  return content.length;
}

/** 分隔行对齐（`:--` / `:-:` / `--:`）；导出供表格组件复用，避免第二份实现（I10）。 */
/** 跳过行内代码 span（从反引号起），返回闭合反引号之后的下标；未闭合只跳过起始 run。 */
function skipInlineCodeSpan(text: string, from: number): number {
  let run = 0;
  while (text[from + run] === "`") run += 1;
  let i = from + run;
  while (i < text.length) {
    if (text[i] === "`") {
      let close = 0;
      while (text[i + close] === "`") close += 1;
      if (close === run) return i + close;
      i += close;
    } else {
      i += 1;
    }
  }
  return from + run;
}

/** 跳过 `(` 起的链接目的地（尖括号 / 引号标题 / 嵌套括号 / 转义）；未闭合返回 -1。 */
function skipLinkDestination(text: string, open: number): number {
  let depth = 0;
  let inAngle = false;
  let quote: string | null = null;
  for (let i = open; i < text.length; i += 1) {
    const ch = text[i];
    if (ch === "\\") {
      i += 1;
    } else if (quote !== null) {
      if (ch === quote) quote = null;
    } else if (inAngle) {
      if (ch === ">") inAngle = false;
    } else if (ch === "<") {
      inAngle = true;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
    } else if (ch === "(") {
      depth += 1;
    } else if (ch === ")") {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** 行首为围栏（``` / ~~~）时返回该围栏块之后的下标（含闭合行）；未闭合到 EOF；非围栏返回 -1。 */
function fencedRegionEnd(text: string, lineStart: number): number {
  const nl = text.indexOf("\n", lineStart);
  const lineEnd = nl < 0 ? text.length : nl;
  const line = text.slice(lineStart, lineEnd).replace(/\r$/, "");
  const open = parseFenceLine(line);
  if (!open) return -1;
  let pos = nl < 0 ? text.length : nl + 1;
  while (pos < text.length) {
    const next = text.indexOf("\n", pos);
    const end = next < 0 ? text.length : next;
    const raw = text.slice(pos, end).replace(/\r$/, "");
    const f = parseFenceLine(raw);
    if (f && closesFence(f, open.ch, open.run)) return next < 0 ? text.length : next + 1;
    pos = next < 0 ? text.length : next + 1;
  }
  return text.length;
}

/**
 * 嵌套方括号标签的内联链接修复（Lezer 的链接解析在标签内遇到 `[` 会先闭合）。
 * 如 `[a [b] c](u)` / `[[x]](u)`，把外层标签内层 `[` / `]` 等长掩码为空格，让 Lezer
 * 产出外层 Link；原文与偏移不变，IR 用原文切片仍拿得到标签原文。
 * CommonMark 内层链接优先：内层 `[b]` 若能解析为链接 / 引用（按已定义的引用标签判断），
 * 外层就不该成链接，此时不掩码。图片 `![…](…)` 可嵌在链接标签内且 Lezer 自己能处理，
 * 整段跳过不参与掩码。frontmatter、围栏代码块、链接目的地与行内代码 span 内的方括号
 * 不是标签语法，不改写。
 */
function repairNestedBracketLinks(text: string): string {
  type Frame = { start: number; nestedPositions: number[]; hasInnerLink: boolean };
  const stack: Frame[] = [];
  const mask: number[] = [];
  const defined = collectDefinedRefLabels(text);
  const skipBracketLabel = (open: number): number => {
    let depth = 0;
    for (let j = open; j < text.length; j += 1) {
      const ch = text[j];
      if (ch === "\\") j += 1;
      else if (ch === "`") j = skipInlineCodeSpan(text, j) - 1;
      else if (ch === "[") depth += 1;
      else if (ch === "]") {
        depth -= 1;
        if (depth === 0) return j;
      } else if (ch === "\n" && depth === 0) return -1;
    }
    return -1;
  };
  /** `]` 之后的链接目标形态：解析为链接则 resolved，并给出跳过的终点。 */
  const resolveAt = (close: number, label: string): { resolved: boolean; next: number } => {
    const nxt = text[close + 1];
    if (nxt === "(") {
      const destEnd = skipLinkDestination(text, close + 1);
      return { resolved: true, next: destEnd >= 0 ? destEnd : close + 1 };
    }
    if (nxt === "[") {
      const end = text.indexOf("]", close + 2);
      if (end < 0) return { resolved: false, next: close + 1 };
      const explicit = text.slice(close + 2, end);
      return {
        resolved: defined.has(normalizeLabel(explicit === "" ? label : explicit)),
        next: end,
      };
    }
    return { resolved: defined.has(normalizeLabel(label)), next: close };
  };
  let i = detectFrontmatter(text).range?.to ?? 0;
  while (i < text.length) {
    if (i === 0 || text[i - 1] === "\n") {
      const end = fencedRegionEnd(text, i);
      if (end >= 0) {
        i = end;
        continue;
      }
    }
    const ch = text[i];
    if (ch === "\\") {
      i += 2;
    } else if (ch === "`") {
      i = skipInlineCodeSpan(text, i);
    } else if (ch === "!" && text[i + 1] === "[") {
      // 图片标签内允许嵌套方括号，Lezer 自己解析；整段跳过，不参与掩码也不阻断外层链接。
      const close = skipBracketLabel(i + 1);
      if (close < 0) {
        i += 2;
        continue;
      }
      const after = text[close + 1];
      if (after === "(") {
        const destEnd = skipLinkDestination(text, close + 1);
        i = destEnd >= 0 ? destEnd + 1 : close + 2;
      } else if (after === "[") {
        const end = text.indexOf("]", close + 2);
        i = end < 0 ? close + 2 : end + 1;
      } else {
        i = close + 1;
      }
    } else if (ch === "[") {
      if (stack.length > 0) stack[stack.length - 1].nestedPositions.push(i);
      stack.push({ start: i, nestedPositions: [], hasInnerLink: false });
      i += 1;
    } else if (ch === "]") {
      const frame = stack.pop();
      if (!frame) {
        i += 1;
        continue;
      }
      const label = text.slice(frame.start + 1, i);
      const { resolved, next } = resolveAt(i, label);
      if (resolved) {
        if (!frame.hasInnerLink && frame.nestedPositions.length > 0) {
          mask.push(...frame.nestedPositions);
        }
        if (stack.length > 0) stack[stack.length - 1].hasInnerLink = true;
        i = next + 1;
      } else {
        if (stack.length > 0) {
          const parent = stack[stack.length - 1];
          parent.nestedPositions.push(frame.start, i, ...frame.nestedPositions);
        }
        i += 1;
      }
    } else {
      i += 1;
    }
  }
  if (mask.length === 0) return text;
  const chars = text.split("");
  for (const pos of mask) chars[pos] = " ";
  return chars.join("");
}

/** 文本中已定义的链接引用标签（`[label]:` 行，跳过围栏与引用前缀；归一化后的小写键）。 */
function collectDefinedRefLabels(text: string): Set<string> {
  const labels = new Set<string>();
  let i = 0;
  while (i < text.length) {
    if (i === 0 || text[i - 1] === "\n") {
      const end = fencedRegionEnd(text, i);
      if (end >= 0) {
        i = end;
        continue;
      }
    }
    const nl = text.indexOf("\n", i);
    const lineEnd = nl < 0 ? text.length : nl;
    let rest = text.slice(i, lineEnd).replace(/\r$/, "");
    for (;;) {
      const m = /^[ \t]{0,3}>[ \t]?/.exec(rest);
      if (!m || m[0].length === 0) break;
      rest = rest.slice(m[0].length);
    }
    const m = /^[ \t]{0,3}\[([^[\]]+)\]:/.exec(rest);
    if (m) labels.add(normalizeLabel(m[1]));
    i = nl < 0 ? text.length : nl + 1;
  }
  return labels;
}

export function tableAlignments(text: string): Align[] {
  // 引用块内的表格每行带 `> ` 前缀；按容器前缀剥离后再解析分隔行，
  // 否则 `> |---|---|` 会被拆成 3 列（Rust 侧 comrak 给出 2 列）。
  const stripContainer = (line: string): string => {
    let rest = line;
    for (;;) {
      const m = /^[ \t]{0,3}>[ \t]?/.exec(rest);
      if (!m || m[0].length === 0) break;
      rest = rest.slice(m[0].length);
    }
    return rest;
  };
  const lines = text.split("\n").map(stripContainer);
  const delim = (lines[1] ?? "").replace(/\r$/, "").trim();
  const inner = delim.replace(/^\|/, "").replace(/\|$/, "");
  if (!inner.trim()) return [];
  return inner.split("|").map((cell) => {
    const t = cell.trim();
    const left = t.startsWith(":");
    const right = t.endsWith(":");
    if (left && right) return "center";
    if (left) return "left";
    if (right) return "right";
    return "none";
  });
}

interface IrisBlock {
  start: number;
  end: number;
  query: string;
}

interface IrisFence {
  ch: string;
  run: number;
  info: string;
  topLevel: boolean;
}

function parseFenceLine(line: string): IrisFence | null {
  let i = 0;
  let indent = 0;
  let inQuote = false;
  while (i < line.length) {
    if (line[i] === ">") {
      inQuote = true;
      i++;
      while (line[i] === " ") i++;
      indent = 0;
    } else if (line[i] === " " && indent < 3) {
      i++;
      indent++;
    } else {
      break;
    }
  }
  const ch = line[i];
  if (ch !== "`" && ch !== "~") return null;
  let run = 0;
  while (line[i + run] === ch) run++;
  if (run < 3) return null;
  return { ch, run, info: line.slice(i + run), topLevel: !inQuote };
}

function closesFence(f: IrisFence, ch: string, run: number): boolean {
  return f.ch === ch && f.run >= run && f.info.trim() === "";
}

/** 与 Rust `syntax::iris::scan` 同口径的顶层 iris 块扫描。 */
function scanIris(text: string): IrisBlock | null {
  const blocks: IrisBlock[] = [];
  let current: { lines: string[]; start: number; ch: string; run: number } | null = null;
  let codeFence: { ch: string; run: number } | null = null;
  let pos = 0;
  while (pos < text.length) {
    const nl = text.indexOf("\n", pos);
    const rawEnd = nl < 0 ? text.length : nl;
    const raw = text.slice(pos, rawEnd);
    const line = raw.endsWith("\r") ? raw.slice(0, -1) : raw;
    const lineStart = pos;
    pos = rawEnd + (nl < 0 ? 0 : 1);

    if (current) {
      const f = parseFenceLine(line);
      if (f && closesFence(f, current.ch, current.run)) {
        blocks.push({
          start: current.start,
          end: lineStart + line.length,
          query: current.lines.join("\n"),
        });
        current = null;
      } else {
        current.lines.push(line);
      }
      continue;
    }
    if (codeFence) {
      const f = parseFenceLine(line);
      if (f && closesFence(f, codeFence.ch, codeFence.run)) codeFence = null;
      continue;
    }
    const f = parseFenceLine(line);
    if (!f) continue;
    if (f.topLevel && f.info.trim() === "iris") {
      if (blocks.length > 0) return null;
      current = { lines: [], start: lineStart, ch: f.ch, run: f.run };
    } else {
      codeFence = { ch: f.ch, run: f.run };
    }
  }
  if (current) return null;
  return blocks.length === 1 ? blocks[0] : null;
}

class Builder {
  private readonly constructs: Pending[] = [];
  private readonly masks: { kind: MaskKind; start: number; end: number }[] = [];
  private readonly seenMath = new Set<string>();
  private readonly textBlocks: Array<{ start: number; end: number }> = [];
  private readonly paragraphSpans: Array<{ start: number; end: number }> = [];
  private readonly headingKinds = new Map<number, string>();
  private readonly hardBreaks: Array<{ from: number; to: number }> = [];
  private readonly footnoteRegions: Array<{ from: number; to: number }>;
  private readonly skipIris: boolean;
  private readonly skipReferenceDefinitions: boolean;
  private readonly repaired: RepairedUnderline[];
  private refMap = new Map<string, string>();
  private readonly claimed = new Set<string>();
  private readonly taskNodes: TreeNode[] = [];
  private readonly taskListIndex = new Map<number, number>();
  /** 行内链接/图片的 destination 段区间：其中的换行是语法空白，不是 soft_break。 */
  private readonly linkSyntaxRanges: Array<[number, number]> = [];
  private readonly refs: RefDef[] = [];
  private readonly pendingDiagnostics: Array<{ severity: Severity; code: string; message: string }> =
    [];
  private readonly mathRanges: LongformRange[];
  private readonly allMathRanges: LongformRange[];
  /** 脚注体规范化文本 + 子解析树：prepareRefMap 与 pushFootnoteBodies 共用一次 parse。 */
  private readonly footnoteBodyTrees = new Map<
    number,
    { norm: NormalizedFootnoteBody; tree: ParseTree }
  >();
  private blockIds: BlockIdSpan[] = [];
  private readonly embedStarts = new Set<number>();
  private projection: StructureTree | null = null;

  constructor(
    private readonly source: string,
    private readonly base: string,
    private readonly offset: number,
    private readonly tree: ParseTree,
    private readonly dialect: DialectStructure,
    mathAll: LongformRange[],
    private readonly frontmatter: ReturnType<typeof detectFrontmatter>,
    private readonly bodyOffset: number,
    options: {
      skipIris?: boolean;
      skipReferenceDefinitions?: boolean;
      seedRefMap?: Map<string, string>;
      /** 脚注定义体子解析：内核块扫描不进入 FootnoteDefinition 子节点，故不产出块 ID */
      skipBlockIds?: boolean;
      /** A52：表后下划线行的修复区间（base 坐标）；仅整篇解析传。 */
      repaired?: RepairedUnderline[];
      /** 同一棵树的结构投影（整篇解析复用，避免重复投影）；缺省时按需构建。 */
      projection?: StructureTree;
    } = {},
  ) {
    this.skipIris = options.skipIris ?? false;
    this.skipReferenceDefinitions = options.skipReferenceDefinitions ?? false;
    this.repaired = options.repaired ?? [];
    this.projection = options.projection ?? null;
    if (options.seedRefMap) this.refMap = new Map(options.seedRefMap);
    this.footnoteRegions = dialect.footnotes.map((f) => ({
      from: f.from,
      to: trimNewlineEnd(base, f.from, f.to),
    }));
    // 脚注定义体内的公式由子解析产出（带正确的 owner），顶层不再重复出构造与掩码。
    this.mathRanges = mathAll.filter(
      (r) =>
        (r.kind === "math-inline" || r.kind === "math-display" || r.kind === "math-block") &&
        r.from >= this.bodyOffset &&
        !this.footnoteRegions.some((fr) => r.from >= fr.from && r.to <= fr.to),
    );
    this.allMathRanges = mathAll;
    this.prepare();
    this.collectClaimed();
    if (!options.skipBlockIds) this.collectBlockIds();
    this.addFrontmatter();
    if (!this.skipReferenceDefinitions) this.scanReferenceDefinitions();
    this.prepareRefMap();
    this.computeEmbedStarts();
    if (!this.skipIris) this.scanIrisBlock();
    this.visitChildren(this.tree.topNode, null, null, new Set());
    this.pushFootnoteTails();
    this.pushMathRangesInsideNodes();
    this.pushFootnoteBodies();
    this.pushDialectConstructs();
    this.pushBlockIds();
    this.pushViewConstructs();
  }

  private prepare(): void {
    const fm = this.frontmatter;
    const inFrontmatter = (node: TreeNode) =>
      fm.range !== null && node.from >= 0 && node.to <= fm.range.to;
    const visit = (node: TreeNode): void => {
      if (inFrontmatter(node)) return;
      if (this.skipFootnoteBoundary(node)) return;
      const name = node.type.name;
      if (name === "Link" || name === "Image") {
        const raw = this.base.slice(node.from, node.to);
        const start = this.inlineDestinationStart(raw);
        if (start !== null) this.linkSyntaxRanges.push([node.from + start, node.to]);
      }
      if (name === "FencedCode" || name === "CodeBlock" || name === "InlineCode") {
        this.masks.push({
          kind: "code",
          start: node.from,
          end: name === "FencedCode" ? this.fencedBlockEnd(node) : node.to,
        });
      } else if (name === "HTMLBlock" || name === "CommentBlock" || name === "ProcessingInstructionBlock") {
        this.masks.push({ kind: "html", start: node.from, end: node.to });
        if (name === "CommentBlock") {
          this.masks.push({ kind: "comment", start: node.from, end: node.to });
        }
      } else if (name === "HTMLTag" || name === "Comment" || name === "ProcessingInstruction") {
        this.masks.push({ kind: "html", start: node.from, end: node.to });
        if (name === "Comment") {
          this.masks.push({ kind: "comment", start: node.from, end: node.to });
        }
      }
      if (name === "Paragraph") {
        const end = this.blockEnd(node);
        const inBlockMath = this.mathRanges.some(
          (r) => r.kind === "math-block" && node.from >= r.from && end <= r.to,
        );
        if (!inBlockMath) {
          this.textBlocks.push({ start: node.from, end });
          this.paragraphSpans.push({ start: node.from, end });
        }
      }
      if (/^(ATXHeading[1-6]|SetextHeading[12])$/.test(name)) {
        this.headingKinds.set(node.from, name);
      }
      if (name === "Task") this.taskNodes.push(node);
      if (name === "HardBreak") this.hardBreaks.push({ from: node.from, to: node.to });
      for (let child = node.firstChild; child; child = child.nextSibling) visit(child);
    };
    visit(this.tree.topNode);
    for (const r of this.mathRanges) {
      this.masks.push({ kind: "math", start: r.from, end: r.to });
    }
    if (fm.range) this.masks.push({ kind: "frontmatter", start: fm.range.from, end: fm.range.to });
  }

  private collectClaimed(): void {
    for (const r of this.dialect.crossrefs) this.claimed.add(`${r.from}:${r.to}`);
    for (const r of this.dialect.footnoteRefs) this.claimed.add(`${r.from}:${r.to}`);
  }

  private prepareRefMap(): void {
    // 链接引用定义按 CommonMark / comrak 口径：先出现者生效（后定义不覆盖）。
    // 顶层树 + 脚注定义体（规范化后）一起按原文位置排序收集；脚注体在内核里同属
    // 文档级引用定义作用域。
    const defs: { label: string; url: string; pos: number }[] = [];
    const push = (label: string, url: string, pos: number): void => {
      if (label && !label.startsWith("^") && url) defs.push({ label, url, pos });
    };
    const collect = (node: TreeNode): void => {
      if (
        this.frontmatter.range &&
        node.from >= 0 &&
        node.to <= this.frontmatter.range.to
      ) {
        return;
      }
      if (this.skipFootnoteBoundary(node)) return;
      if (node.type.name === "LinkReference") {
        let label = "";
        let url = "";
        for (let c = node.firstChild; c; c = c.nextSibling) {
          if (c.type.name === "LinkLabel") label = stripBrackets(this.base.slice(c.from, c.to));
          if (c.type.name === "URL") url = this.base.slice(c.from, c.to);
        }
        push(label, url, node.from);
      }
      for (let c = node.firstChild; c; c = c.nextSibling) collect(c);
    };
    collect(this.tree.topNode);
    for (const f of this.dialect.footnotes) {
      if (f.number === null) continue;
      const bodyEnd = trimNewlineEnd(this.base, f.bodyFrom, f.bodyTo);
      if (bodyEnd <= f.bodyFrom) continue;
      const norm = normalizeFootnoteBody(this.base, f.bodyFrom, bodyEnd, f.quoteDepth, f.indent);
      const tree = gfmParser.parse(norm.text);
      this.footnoteBodyTrees.set(f.from, { norm, tree });
      const walk = (node: TreeNode): void => {
        if (node.type.name === "LinkReference") {
          let label = "";
          let url = "";
          for (let c = node.firstChild; c; c = c.nextSibling) {
            if (c.type.name === "LinkLabel") label = stripBrackets(norm.text.slice(c.from, c.to));
            if (c.type.name === "URL") url = norm.text.slice(c.from, c.to);
          }
          push(label, url, norm.startMap[node.from] ?? f.bodyFrom);
        }
        for (let c = node.firstChild; c; c = c.nextSibling) walk(c);
      };
      walk(tree.topNode);
    }
    defs.sort((a, b) => a.pos - b.pos);
    for (const d of defs) {
      const key = normalizeLabel(d.label);
      if (!this.refMap.has(key)) this.refMap.set(key, d.url);
    }
  }

  private collectBlockIds(): void {
    const lines = this.base.split("\n");
    const starts = lineStartsOf(this.base);
    const out = new Map<string, BlockIdSpan>();
    if (!this.projection) this.projection = projectTree(this.tree);
    const scan = scanBlocksFromTree(this.base, this.projection, {
      frontmatterEnd: this.bodyOffset,
      mathRanges: this.allMathRanges,
    });
    for (const b of scan.blocks) {
      if (!b.id) continue;
      const line = lines[b.idLine] ?? "";
      const found = findTerminalId(line);
      if (!found) continue;
      const start = starts[b.idLine] + found.start;
      const end = starts[b.idLine] + found.end;
      out.set(`${start}:${end}`, { start, end, id: b.id });
    }
    for (const t of scan.trailers) {
      const line = lines[t.idLine] ?? "";
      const m = /^\^([a-z0-9]{5})/.exec(line);
      if (!m) continue;
      const start = starts[t.idLine];
      out.set(`${start}:${start + 6}`, { start, end: start + 6, id: t.id });
    }
    for (const task of this.taskNodes) {
      let marker: TreeNode | null = null;
      for (let c = task.firstChild; c; c = c.nextSibling) {
        if (c.type.name === "TaskMarker") marker = c;
      }
      if (!marker) continue;
      let contentStart = marker.to;
      if (this.base[contentStart] === " " || this.base[contentStart] === "\t") contentStart++;
      const taskEnd = this.blockEnd(task);
      if (contentStart >= taskEnd) continue;
      const lastLineStart = this.base.lastIndexOf("\n", taskEnd - 1) + 1;
      const found = findTerminalId(this.base.slice(lastLineStart, taskEnd));
      if (!found) continue;
      const start = lastLineStart + found.start;
      if (start < contentStart) continue;
      const end = lastLineStart + found.end;
      out.set(`${start}:${end}`, { start, end, id: found.id });
    }
    // Task IDs are not seen by the paragraph-based scanner; trailers above are canonical.
    this.blockIds = [...out.values()]
      .filter((b) => !this.footnoteRegions.some((r) => b.start >= r.from && b.start < r.to))
      .sort((a, b) => a.start - b.start || a.end - b.end);
  }

  private idsInsideParagraphStart(from: number, to: number): BlockIdSpan | null {
    return this.blockIds.find((b) => b.start >= from && b.start < to) ?? null;
  }

  private computeEmbedStarts(): void {
    const visit = (node: TreeNode): void => {
      if (
        this.frontmatter.range &&
        node.from >= 0 &&
        node.to <= this.frontmatter.range.to
      ) {
        return;
      }
      if (this.skipFootnoteBoundary(node)) return;
      if (node.type.name === "Paragraph") {
        if (this.mathRanges.some((r) => r.kind === "math-block" && node.from >= r.from && node.to <= r.to)) {
          return;
        }
        const links: TreeNode[] = [];
        for (let c = node.firstChild; c; c = c.nextSibling) {
          if (c.type.name === "Link") links.push(c);
        }
        if (links.length === 1) {
          const link = links[0];
          if (!this.claimed.has(`${link.from}:${link.to}`)) {
            const info = this.linkInfo(link);
            if (info && info.target !== null) {
              const id = this.idsInsideParagraphStart(node.from, node.to);
              const end = id ? id.start : node.to;
              const text = this.base.slice(node.from, end).trim();
              const raw = this.base.slice(link.from, link.to);
              const rest = text.startsWith(raw) ? text.slice(raw.length) : null;
              if (text === raw || (rest !== null && isEmbedSuffix(rest))) {
                this.embedStarts.add(link.from);
              }
            }
          }
        }
      }
      for (let c = node.firstChild; c; c = c.nextSibling) visit(c);
    };
    visit(this.tree.topNode);
  }

  private addFrontmatter(): void {
    const fm = this.frontmatter;
    if (fm.range) {
      this.constructs.push({
        id: "frontmatter",
        start: 0,
        end: fm.range.to,
        owner: null,
        payload: { type: "frontmatter", body_offset_utf16: fm.range.to + this.offset },
      });
    }
    if (fm.unclosed) {
      this.pendingDiagnostics.push({
        severity: "warning",
        code: "frontmatter",
        message: "frontmatter 未闭合（缺结束定界符）",
      });
    }
  }

  private scanIrisBlock(): void {
    // Rust 在完整原文上扫描；带 BOM 时首行不是围栏，这里保持同一口径。
    const block = scanIris(this.source);
    if (!block) return;
    const start = block.start - this.offset;
    const end = block.end - this.offset;
    if (start < 0 || end < start) return;
    this.constructs.push({
      id: "iris_query_block",
      start,
      end,
      owner: null,
      payload: { type: "iris_query", query: block.query },
    });
  }

  private pushViewConstructs(): void {
    const fm = this.frontmatter;
    if (fm.range && this.isViewNote()) {
      this.constructs.push({
        id: "view_note",
        start: 0,
        end: fm.range.to,
        owner: null,
        payload: { type: "view_note", view_type: "view" },
      });
    }
  }

  private isViewNote(): boolean {
    const fm = this.frontmatter;
    if (!fm.range) return false;
    const text = this.base.slice(fm.range.from, fm.range.to);
    const lines = text.split("\n");
    for (let i = 1; i < lines.length - 1; i++) {
      const m = /^type\s*:\s*(.*)$/.exec(lines[i]);
      if (!m) continue;
      let value = m[1].trim();
      if (value.includes(" #") && !value.startsWith("\"") && !value.startsWith("'")) {
        value = value.slice(0, value.indexOf(" #")).trim();
      }
      if (
        (value.startsWith("\"") && value.endsWith("\"")) ||
        (value.startsWith("'") && value.endsWith("'"))
      ) {
        value = value.slice(1, -1);
      }
      return value === "view";
    }
    return false;
  }

  /**
   * 脚注定义块之后的 tail 重切（v0.12.11；闭合 ir-allowlist IR-ALLOW-1/2/3）。
   *
   * 顶层 Lezer 树在脚注定义边界处可能把定义行与后续 <4 列缩进/有序列表 tail 误并成
   * 一个 LinkReference / Paragraph；这类顶层节点已在 visit/prepare 等处整体跳过。这里
   * 从定义行之后（首个换行后的行首）到误解析节点末尾做一次子文档解析，用与
   * `pushFootnoteBodies` 相同的 fragment Builder 映射回原文坐标。
   *
   * 坐标注意：Lezer 对带缩进的列表把行首空格算进 OrderedList/BulletList span，而
   * comrak 的块 span 从列表标记起 → 列表构造起点裁到首个非空白字符（段落坐标本就不含
   * 前导缩进，无需裁）。
   */
  private pushFootnoteTails(): void {
    for (let child = this.tree.topNode.firstChild; child; child = child.nextSibling) {
      if (!this.isFootnoteBoundaryNode(child)) continue;
      const childEnd = this.blockEnd(child);
      for (const r of this.footnoteRegions) {
        if (!(child.from < r.to && child.to > r.from)) continue;
        const nl = this.base.indexOf("\n", r.to);
        if (nl < 0 || nl + 1 >= childEnd) continue;
        const tailStart = nl + 1;
        const tailText = this.base.slice(tailStart, childEnd);
        if (!tailText.trim()) continue;
        const tailTree = gfmParser.parse(tailText);
        const tailMath = tailText.includes("$") ? findLongformRanges(tailText, tailTree) : [];
        const fakeFrontmatter = {
          text: tailText,
          hasBom: false,
          range: null,
          unclosed: false,
          begin: 0,
        };
        const fragment = new Builder(
          tailText,
          tailText,
          0,
          tailTree,
          EMPTY_DIALECT,
          tailMath,
          fakeFrontmatter,
          0,
          {
            skipIris: true,
            skipReferenceDefinitions: true,
            skipBlockIds: true,
            seedRefMap: this.refMap,
          },
        );
        const model = fragment.build();
        const baseIndex = this.constructs.length;
        for (const c of model.constructs) {
          let start = tailStart + c.start_utf16;
          const end = tailStart + c.end_utf16;
          if (c.id === "list_bullet" || c.id === "list_ordered") {
            while (start < end && (this.base[start] === " " || this.base[start] === "\t")) {
              start += 1;
            }
          }
          this.constructs.push({
            id: c.id,
            start,
            end,
            owner: c.owner === null ? null : c.owner + baseIndex,
            payload: c.payload,
          });
        }
        for (const m of model.masks) {
          this.masks.push({
            kind: m.kind,
            start: tailStart + m.start_utf16,
            end: tailStart + m.end_utf16,
          });
        }
        // tail 内公式已由 fragment 产出；避免父层 `pushMathRangesInsideNodes` 再补一份。
        for (const mr of this.mathRanges) {
          if (mr.from >= tailStart && mr.to <= childEnd) {
            this.seenMath.add(`${mr.kind}:${mr.from}:${mr.to}`);
          }
        }
      }
    }
  }

  private pushFootnoteBodies(): void {
    // 脚注定义体是 comrak FootnoteDefinition 的子树；Lezer 不按这个语义解析
    // （多行续行会被当成缩进代码、正文内联也留在 URL 文本里）。这里先按 comrak 的
    // 容器前缀规则规范化定义体（续行剥离引用前缀 + 4 列缩进），再做一次子文档解析，
    // 并用坐标映射还原回原文偏移；顶层仍然只有一次完整 parse。
    for (const f of this.dialect.footnotes) {
      // 未被引用的脚注定义：内核不建 FootnoteDefinition 块（也无构造）；
      // 不解析其正文，否则会凭空多出段落 / 软换行构造（spec §2.7：整体丢弃该块）。
      if (f.number === null) continue;
      const bodyEnd = trimNewlineEnd(this.base, f.bodyFrom, f.bodyTo);
      if (bodyEnd <= f.bodyFrom) continue;
      const cachedBody = this.footnoteBodyTrees.get(f.from);
      const norm =
        cachedBody?.norm ??
        normalizeFootnoteBody(this.base, f.bodyFrom, bodyEnd, f.quoteDepth, f.indent);
      const body = norm.text;
      const bodyTree = cachedBody?.tree ?? gfmParser.parse(body);
      const bodyMath = body.includes("$") ? findLongformRanges(body, bodyTree) : [];
      const fakeFrontmatter = {
        text: body,
        hasBom: false,
        range: null,
        unclosed: false,
        begin: 0,
      };
      const fragment = new Builder(body, body, 0, bodyTree, EMPTY_DIALECT, bodyMath, fakeFrontmatter, 0, {
        skipIris: true,
        skipReferenceDefinitions: true,
        skipBlockIds: true,
        seedRefMap: this.refMap,
      });
      const model = fragment.build();
      const baseIndex = this.constructs.length;
      for (const c of model.constructs) {
        this.constructs.push({
          id: c.id,
          start: norm.startMap[c.start_utf16],
          end: norm.endMap[c.end_utf16],
          owner: c.owner === null ? null : c.owner + baseIndex,
          payload: c.payload,
        });
      }
      for (const m of model.masks) {
        this.masks.push({
          kind: m.kind,
          start: norm.startMap[m.start_utf16],
          end: norm.endMap[m.end_utf16],
        });
      }
    }
  }

  private pushDialectConstructs(): void {
    for (const c of this.dialect.callouts) {
      let start = c.from;
      let end = c.to;
      const p = this.paragraphSpans.find((x) => x.start >= c.from && x.end <= c.to);
      if (p) {
        start = p.start;
        end = p.end;
      }
      this.constructs.push({
        id: "callout",
        start,
        end,
        owner: null,
        payload: { type: "callout", kind: c.type, title: c.title, known: c.known },
      });
    }
    for (const h of this.dialect.headings) {
      const kind = this.headingKinds.get(h.from) ?? "";
      const contentEnd = kind.startsWith("Setext") ? (setextContentEnd(this.base.slice(h.from, h.to)) ?? h.to - h.from) : h.to - h.from;
      const content = this.base.slice(h.from, h.from + contentEnd);
      const noId = stripTrailingBlockId(content);
      const { inner } = splitTrailingAttrs(noId);
      if (inner === null) continue;
      const openRel = noId.lastIndexOf("{");
      const closeRel = noId.replace(/\s+$/, "").length;
      this.constructs.push({
        id: "heading_attr",
        start: h.from + openRel,
        end: h.from + closeRel,
        owner: null,
        payload: {
          type: "heading_attrs",
          sec_id: h.secId,
          unnumbered: h.unnumbered,
          number: h.number,
        },
      });
    }
    for (const f of this.dialect.figures) {
      this.constructs.push({
        id: "figure_caption",
        start: f.from,
        end: f.to,
        owner: null,
        payload: { type: "figure_caption", id: f.figId, caption: f.caption, number: f.number },
      });
    }
    for (const t of this.dialect.tables) {
      this.constructs.push({
        id: "table_caption",
        start: t.from,
        end: t.to,
        owner: null,
        payload: { type: "table_caption", id: t.tblId, caption: t.caption, number: t.number },
      });
    }
    for (const x of this.dialect.crossrefs) {
      this.constructs.push({
        id: "crossref",
        start: x.from,
        end: x.to,
        owner: null,
        payload: {
          type: "crossref",
          kind: x.kind,
          target: x.targetId,
          dangling: x.dangling,
          number: x.numberLabel,
        },
      });
    }
    for (const f of this.dialect.footnotes) {
      if (f.number === null) continue;
      const end = trimNewlineEnd(this.base, f.from, f.to);
      this.constructs.push({
        id: "footnote",
        start: f.from,
        end,
        owner: null,
        payload: { type: "footnote", label: f.label, kind: "definition", number: f.number },
      });
    }
    for (const r of this.dialect.footnoteRefs) {
      this.constructs.push({
        id: "footnote",
        start: r.from,
        end: r.to,
        owner: null,
        payload: { type: "footnote", label: r.label, kind: "reference", number: r.number },
      });
    }
  }

  private pushBlockIds(): void {
    for (const b of this.blockIds) {
      const lineStart = this.base.lastIndexOf("\n", b.start - 1) + 1;
      const before = this.base.slice(lineStart, b.start);
      const placement: IdPlacement = before.trim() === "" ? "trailer" : "inline";
      this.constructs.push({
        id: "block_id",
        start: b.start,
        end: b.end,
        owner: null,
        payload: { type: "block_id", value: b.id, placement },
      });
    }
  }

  private pushMathRangesInsideNodes(): void {
    // 没有落进 Paragraph/Heading 的公式范围（例如异常解析形状）仍补一条顶层构造，
    // 避免 IR 丢信息；正常块级/行内公式都在 visit 中带正确 owner 落库。
    for (const r of this.mathRanges) {
      const key = `${r.kind}:${r.from}:${r.to}`;
      if (this.seenMath.has(key)) continue;
      this.seenMath.add(key);
      this.constructs.push({
        id: "math",
        start: r.from,
        end: r.to,
        owner: null,
        payload: { type: "math", display: r.kind !== "math-inline", closed: "closed" in r ? (r.closed ?? true) : true },
      });
    }
  }

  private visitChildren(
    node: TreeNode,
    owner: number | null,
    paragraph: { from: number; to: number } | null,
    skip: Set<string>,
  ): void {
    for (let child = node.firstChild; child; child = child.nextSibling) {
      if (skip.has(child.type.name)) continue;
      this.visit(child, owner, paragraph);
    }
  }

  private visit(
    node: TreeNode,
    owner: number | null,
    paragraph: { from: number; to: number } | null,
  ): void {
    const fm = this.frontmatter;
    if (fm.range && node.from >= 0 && node.to <= fm.range.to) return;
    if (this.skipFootnoteBoundary(node)) return;
    const name = node.type.name;
    const isParagraph = name === "Paragraph";
    const isHeading = /^(ATXHeading[1-6]|SetextHeading[12])$/.test(name);
    if (!isParagraph && !isHeading && this.mathRanges.some((r) => node.from >= r.from && node.to <= r.to)) {
      return;
    }
    switch (name) {
      case "Document":
        this.visitChildren(node, owner, paragraph, new Set());
        return;
      case "Blockquote": {
        const idx = this.pushRaw("blockquote", node.from, this.blockEnd(node), owner, { type: "none" });
        this.visitChildren(node, idx, null, new Set());
        return;
      }
      case "BulletList":
      case "OrderedList": {
        const idx = this.pushRaw(
          name === "BulletList" ? "list_bullet" : "list_ordered",
          node.from,
          this.blockEnd(node),
          owner,
          { type: "none" },
        );
        this.visitChildren(node, idx, null, new Set());
        return;
      }
      case "ListItem":
        // 内核 TaskItem 覆盖整个列表项（含其后的嵌套子列表）：任务项之后的后继
        // 子节点归属 task_list 而非外层列表。这里按子节点顺序在 Task 之后切换 owner。
        {
          let taskIdx: number | null = null;
          for (let c = node.firstChild; c; c = c.nextSibling) {
            this.visit(c, taskIdx ?? owner, paragraph);
            if (c.type.name === "Task") taskIdx = this.taskListIndex.get(c.from) ?? taskIdx;
          }
        }
        return;
      case "Task": {
        const taskEnd = this.blockEnd(node);
        const listItem = node.parent && node.parent.type.name === "ListItem" ? node.parent : null;
        const taskStart = listItem ? listItem.from : node.from;
        // 内核的 TaskItem 节点覆盖整个列表项（含嵌套子列表），`task_list` 的 span 同宽；
        // 编辑器里 Lezer 的 Task 只包住本项正文，所以终点取父 ListItem 的末尾。
        const taskSpanEnd = listItem ? this.blockEnd(listItem) : taskEnd;
        const taskIdx = this.pushRaw("task_list", taskStart, taskSpanEnd, owner, { type: "none" });
        this.taskListIndex.set(node.from, taskIdx);
        let marker: TreeNode | null = null;
        for (let c = node.firstChild; c; c = c.nextSibling) {
          if (c.type.name === "TaskMarker") marker = c;
        }
        const contentStart = marker
          ? marker.to + (this.base[marker.to] === " " || this.base[marker.to] === "\t" ? 1 : 0)
          : node.from;
        let paraIdx: number | null = null;
        if (contentStart < taskEnd) {
          paraIdx = this.pushRaw("paragraph", contentStart, taskEnd, taskIdx, { type: "none" });
          this.emitSoftBreaks(contentStart, taskEnd, paraIdx);
          this.pushMathWithin(node.from, node.to, paraIdx);
        }
        const skip = new Set(["TaskMarker"]);
        for (let c = node.firstChild; c; c = c.nextSibling) {
          if (skip.has(c.type.name)) continue;
          this.visit(c, paraIdx ?? taskIdx, paraIdx ? { from: contentStart, to: node.to } : null);
        }
        return;
      }
      case "Paragraph": {
        const end = this.blockEnd(node);
        const coveringMath = this.mathRanges.find(
          (r) => r.kind === "math-block" && node.from >= r.from && end <= r.to,
        );
        if (coveringMath) {
          // 未闭合块公式会延续到容器末尾并吞掉后续段落（按源码处理）；这些被吞掉的
          // 段落不产 paragraph 构造（内核只出 math closed=false）。
          if (coveringMath.from !== node.from) return;
          // 单行的 `$$…$$`（独占一段的展示式）在内核里仍是一个 Paragraph + Math；
          // 多行 `$$\n…\n$$` 是 MathBlock（没有 Paragraph）。按行形态对齐两侧。
          if (!this.base.slice(node.from, end).includes("\n")) {
            const idx = this.pushRaw("paragraph", node.from, end, owner, { type: "none" });
            this.pushMathWithin(node.from, node.to, idx);
          } else {
            this.pushMathWithin(node.from, node.to, owner);
          }
          return;
        }
        // 展示公式后紧跟 `^id` trailer（无空行）时，Lezer 把 trailer 留在同一 Paragraph 中；
        // 内核拆成 math + block_id + trailer 段落。按同形切分，不把整段当普通段落。
        const mathPrefix = this.mathRanges.find(
          (r) => r.kind === "math-block" && r.from === node.from && r.to < end,
        );
        if (mathPrefix && /^\n\^[a-z0-9]{5}[ \t]*$/.test(this.base.slice(mathPrefix.to, end))) {
          this.pushMathWithin(node.from, mathPrefix.to, owner);
          const start = mathPrefix.to + 1;
          const idx = this.pushRaw("paragraph", start, end, owner, { type: "none" });
          this.emitSoftBreaks(start, end, idx);
          return;
        }
        const idx = this.pushRaw("paragraph", node.from, end, owner, { type: "none" });
        this.emitSoftBreaks(node.from, end, idx);
        this.pushMathWithin(node.from, node.to, idx);
        this.visitChildren(node, idx, { from: node.from, to: end }, new Set());
        return;
      }
      case "ATXHeading1":
      case "ATXHeading2":
      case "ATXHeading3":
      case "ATXHeading4":
      case "ATXHeading5":
      case "ATXHeading6":
      case "SetextHeading1":
      case "SetextHeading2": {
        const idx = this.pushRaw(
          name.startsWith("Setext") ? "heading_setext" : "heading_atx",
          node.from,
          this.blockEnd(node),
          owner,
          { type: "none" },
        );
        // Setext 标题正文可跨多行；行间换行在内核里是 soft_break（owner 指标题）。
        // `setextContentEnd` 排除下划线行，硬换行仍由 hardBreaks 去重。
        const contentEnd =
          setextContentEnd(this.base.slice(node.from, this.blockEnd(node))) ?? this.blockEnd(node) - node.from;
        this.emitSoftBreaks(node.from, node.from + contentEnd, idx);
        this.pushMathWithin(node.from, node.to, idx);
        this.visitChildren(node, idx, null, new Set());
        return;
      }
      case "HorizontalRule":
        this.pushRaw("thematic_break", node.from, this.blockEnd(node), owner, { type: "none" });
        return;
      case "FencedCode":
      case "CodeBlock": {
        let info = "";
        let infoNode: TreeNode | null = null;
        for (let c = node.firstChild; c; c = c.nextSibling) {
          if (c.type.name === "CodeInfo") infoNode = c;
        }
        if (infoNode) info = this.base.slice(infoNode.from, infoNode.to).trim();
        // Lezer 的未闭合 FencedCode 节点把文件末尾的全部换行包进节点；内核（comrak）
        // 的块 span 裁掉尾部换行——这里按同一口径裁掉，闭合围栏节点本身不含尾换行。
        const codeEnd =
          name === "FencedCode" ? this.fencedBlockEnd(node) : this.blockEnd(node);
        if (info.toLowerCase().startsWith("mermaid")) this.pushRaw("mermaid", node.from, codeEnd, owner, { type: "mermaid" });
        else {
          this.pushRaw(
            name === "FencedCode" ? "code_fenced" : "code_indented",
            node.from,
            codeEnd,
            owner,
            { type: "code_fence", info },
          );
        }
        return;
      }
      case "HTMLBlock":
      case "CommentBlock":
      case "ProcessingInstructionBlock": {
        const literal = this.base.slice(node.from, node.to).trimStart();
        const isComment = name === "CommentBlock" || literal.startsWith("<!--");
        const isTable = BLOCK_TAG_RE.test(literal);
        const id = isTable ? "html_table" : isComment ? "html_comment" : "html_block";
        this.pushRaw(id, node.from, this.blockEnd(node), owner, {
          type: "html_block",
          block_type: this.htmlBlockType(node, name, isComment),
        });
        return;
      }
      case "Table": {
        const text = this.base.slice(node.from, node.to);
        const idx = this.pushRaw("table", node.from, this.blockEnd(node), owner, {
          type: "table",
          align: tableAlignments(text),
        });
        this.visitChildren(node, idx, null, new Set());
        return;
      }
      case "InlineCode":
        this.push("code_inline", node, owner, { type: "none" });
        return;
      case "Emphasis":
      case "StrongEmphasis": {
        const idx = this.push("emphasis", node, owner, {
          type: "emphasis",
          strong: name === "StrongEmphasis",
        });
        this.visitChildren(node, idx, paragraph, new Set(["EmphasisMark"]));
        return;
      }
      case "Strikethrough": {
        const idx = this.push("strikethrough", node, owner, { type: "none" });
        this.visitChildren(node, idx, paragraph, new Set(["StrikethroughMark"]));
        return;
      }
      case "Link":
      case "Image":
        this.visitLink(node, owner, paragraph, name === "Image");
        return;
      case "Autolink": {
        let url = "";
        for (let c = node.firstChild; c; c = c.nextSibling) {
          if (c.type.name === "URL") url = this.base.slice(c.from, c.to);
        }
        this.push("autolink", node, owner, {
          type: "autolink",
          url: this.normalizeAutolink(url, "angle"),
          kind: "angle",
        });
        return;
      }
      case "URL": {
        const raw = this.base.slice(node.from, node.to);
        this.push("autolink", node, owner, {
          type: "autolink",
          url: this.normalizeAutolink(raw, "bare"),
          kind: "bare",
        });
        return;
      }
      case "Entity": {
        const raw = this.base.slice(node.from, node.to);
        const known = raw.startsWith("&#") ? raw.endsWith(";") : decodeEntity(raw) !== raw;
        this.push("entity", node, null, { type: "entity", raw, known });
        return;
      }
      case "Escape":
        // 表格单元格内联子集不含 escape（spec §2.7.1；comrak 的表格内联也不产出
        // Escaped 节点）——不在表格里多出这一条，双侧 IR 才同形。
        if (this.insideTable(owner)) return;
        this.push("escape", node, owner, { type: "escape", text: this.base.slice(node.from, node.to) });
        return;
      case "HardBreak":
        this.push("hard_break", node, owner, { type: "none" });
        return;
      case "HTMLTag":
        this.push("html_inline", node, owner, { type: "html_inline" });
        return;
      case "Comment":
        this.push("html_comment", node, owner, { type: "html_inline" });
        return;
      case "LinkReference":
        return;
      default:
        this.visitChildren(node, owner, paragraph, new Set());
    }
  }

  private visitLink(
    node: TreeNode,
    owner: number | null,
    paragraph: { from: number; to: number } | null,
    image: boolean,
  ): void {
    const info = this.linkInfo(node);
    const from = node.from;
    const to = node.to;
    if (this.claimed.has(`${from}:${to}`)) {
      return;
    }
    if (!info) {
      this.visitChildren(node, owner, paragraph, new Set(["URL", "LinkMark", "LinkLabel"]));
      return;
    }
    const raw = this.base.slice(from, to);
    const isEmbed = !image && this.embedStarts.has(from);
    let idx: number;
    if (image) {
      if (info.label !== undefined) {
        idx = this.push("image_reference", node, owner, {
          type: "reference",
          label: info.label,
          image: true,
        });
      } else {
        idx = this.push("image", node, owner, {
          type: "image",
          target: info.target ?? "",
          alt: extractLinkText(raw),
        });
      }
    } else if (isEmbed && info.target !== null) {
      idx = this.push("embed", node, owner, { type: "embed", target: info.target });
    } else if (info.label !== undefined) {
      idx = this.push("link_reference", node, owner, {
        type: "reference",
        label: info.label,
        image: false,
      });
    } else if (info.target !== null && info.target.includes("#^")) {
      idx = this.push("block_ref", node, owner, { type: "block_ref", target: info.target });
    } else if (info.target !== null) {
      idx = this.push("link_inline", node, owner, {
        type: "link",
        target: info.target,
        text: extractLinkText(raw),
      });
    } else {
      this.visitChildren(node, owner, paragraph, new Set(["URL", "LinkMark", "LinkLabel"]));
      return;
    }
    this.visitChildren(node, idx, paragraph, new Set(["URL", "LinkMark", "LinkLabel"]));
  }

  private linkInfo(node: TreeNode): { target: string | null; label?: string; url?: string } | null {
    let url: string | null = null;
    let labelNode: TreeNode | null = null;
    for (let c = node.firstChild; c; c = c.nextSibling) {
      if (c.type.name === "URL") url = this.base.slice(c.from, c.to);
      else if (c.type.name === "LinkLabel") labelNode = c;
    }
    const raw = this.base.slice(node.from, node.to);
    if (this.hasInlineDestination(raw)) {
      // 空目的地 `[t]()` / `[t]( )` 没有 URL 子节点，目标为空串而不是普通文本；
      // `[t](<https://…/a b>)` 的 destination 尖括号只是语法定界符，不属于目标串
      // （comrak 去括号，Lezer 的 URL 子节点保留原文，此处统一为去括号形态）。
      const rawUrl = url ?? "";
      const target =
        rawUrl.length >= 2 && rawUrl.startsWith("<") && rawUrl.endsWith(">")
          ? rawUrl.slice(1, -1)
          : rawUrl;
      return { target, url: target };
    }
    // `[https://example.com]` 是 shortcut reference，Lezer 的 GFM autolink 扩展会在
    // 方括号内造 URL 子节点；但 URL 子节点只有 inline `[...](...)` 才是 destination。
    // 其余（shortcut / 引用式）必须走文内引用定义表，未定义则返回 null（按原文）。
    const explicit = labelNode ? stripBrackets(this.base.slice(labelNode.from, labelNode.to)) : null;
    // 折叠引用 `[t][]` 的 LinkLabel 是空串，标签取链接文本；完整引用 `[t][x]` 用 x。
    const label = explicit ? explicit : extractLinkText(raw);
    if (!label) return null;
    const resolved = this.refMap.get(normalizeLabel(label));
    if (resolved === undefined) return null;
    return { target: resolved, label, url: resolved };
  }

  /** `raw` 是否是 inline 链接/图片（`[...](...)` / `![...](...)`，括号配对）。 */
  private inlineDestinationStart(raw: string): number | null {
    const open = raw.startsWith("![") ? 1 : 0;
    if (raw[open] !== "[") return null;
    let depth = 0;
    for (let i = open; i < raw.length; i += 1) {
      const ch = raw[i];
      if (ch === "\\") {
        i += 1;
      } else if (ch === "`") {
        i = skipInlineCodeSpan(raw, i) - 1;
      } else if (ch === "[") {
        depth += 1;
      } else if (ch === "]") {
        depth -= 1;
        if (depth === 0) return raw[i + 1] === "(" ? i + 1 : null;
      }
    }
    return null;
  }

  private hasInlineDestination(raw: string): boolean {
    return this.inlineDestinationStart(raw) !== null;
  }

  private insideTable(owner: number | null): boolean {
    let idx = owner;
    for (let guard = 0; guard < 64 && idx !== null; guard += 1) {
      const c: Pending | undefined = this.constructs[idx];
      if (!c) return false;
      if (c.id === "table" || c.id === "html_table") return true;
      idx = c.owner;
    }
    return false;
  }

  private normalizeAutolink(raw: string, kind: AutolinkKind): string {
    if (kind === "bare") {
      if (/^www\./i.test(raw)) return `http://${raw}`;
      if (EMAIL_RE.test(raw) && !URL_SCHEME_RE.test(raw)) return `mailto:${raw}`;
      return raw;
    }
    if (EMAIL_RE.test(raw) && !URL_SCHEME_RE.test(raw) && !raw.startsWith("/") && !raw.startsWith("#")) {
      return `mailto:${raw}`;
    }
    return raw;
  }

  private htmlBlockType(node: TreeNode, name: string, isComment: boolean): number {
    if (isComment || name === "CommentBlock") return 2;
    if (name === "ProcessingInstructionBlock") return 3;
    const text = this.base.slice(node.from, node.to);
    const nl = text.indexOf("\n");
    const first = (nl < 0 ? text : text.slice(0, nl)).trimStart();
    return htmlBlockStartType(first, nl >= 0, false) ?? 6;
  }

  private emitSoftBreaks(from: number, to: number, owner: number): void {
    const inMask = (pos: number) =>
      this.masks.some((m) => m.kind !== "frontmatter" && pos >= m.start && pos < m.end);
    for (let p = from; p < to; p++) {
      if (this.base[p] !== "\n") continue;
      if (this.linkSyntaxRanges.some(([a, b]) => p >= a && p < b)) continue;
      if (this.hardBreaks.some((h) => p >= h.from && p < h.to)) continue;
      if (inMask(p)) continue;
      const start = p > from && this.base[p - 1] === "\r" ? p - 1 : p;
      this.constructs.push({
        id: "soft_break",
        start,
        end: p + 1,
        owner,
        payload: { type: "none" },
      });
    }
  }

  /** Rust 的块 span 不含行末 `\r`；Lezer 在 CRLF 下把该 `\r` 算进块节点。 */
  private blockEnd(node: TreeNode): number {
    return this.base[node.to - 1] === "\r" ? node.to - 1 : node.to;
  }

  /** 未闭合围栏到 EOF 时裁掉尾部换行（与内核块 span 同口径）。 */
  private fencedBlockEnd(node: TreeNode): number {
    let end = node.to;
    while (end > node.from && (this.base[end - 1] === "\n" || this.base[end - 1] === "\r")) {
      end -= 1;
    }
    return end;
  }

  private inFootnoteDefinition(node: TreeNode): boolean {
    return this.footnoteRegions.some((r) => node.from >= r.from && node.to <= r.to);
  }

  /**
   * 顶层节点与某脚注定义区间**部分重叠**（既不完全在区间内，也不是完全在区间外）：
   * Lezer 在 `[^n]:` 空首行/有序列表起头等边缘不会按 comrak 的 FootnoteDefinition
   * 边界重切顶层树（IR-ALLOW-1/2/3）。这类顶层节点整体跳过，由 `pushFootnoteTails`
   * 按定义块之后的 tail 重新解析；完全在定义区间内的节点仍按旧口径跳过。
   */
  private isFootnoteBoundaryNode(node: TreeNode): boolean {
    if (node.parent?.type.name !== "Document") return false;
    // 只有「起点落在定义区间内、终点越过区间末尾」的顶层节点才是 Lezer 未按
    // FootnoteDefinition 边界重切的误并节点（如 `[^n]:` 空首行后跟缩进 tail 被并成
    // 一个 LinkReference/Paragraph）。**包含**脚注定义的正常容器（如 Blockquote
    // 0..30 包住 footnote 13..30、`> 正文` 在区间之前）不算，不能整块跳过。
    return this.footnoteRegions.some(
      (r) => node.from >= r.from && node.from < r.to && node.to > r.to,
    );
  }

  private skipFootnoteBoundary(node: TreeNode): boolean {
    return this.inFootnoteDefinition(node) || this.isFootnoteBoundaryNode(node);
  }

  private pushMathWithin(from: number, to: number, owner: number | null): void {
    for (const r of this.mathRanges) {
      // M6-8G：`mathRanges` 已只含 math-*（构造器过滤），这里再兜一道——插件围栏
      // 区间不得被当成 math 构造（它不进 IR，导出按普通代码块）。
      if (!r.kind.startsWith("math-")) continue;
      if (r.from < from || r.to > to) continue;
      const key = `${r.kind}:${r.from}:${r.to}`;
      if (this.seenMath.has(key)) continue;
      this.seenMath.add(key);
      this.constructs.push({
        id: "math",
        start: r.from,
        end: r.to,
        owner,
        payload: { type: "math", display: r.kind !== "math-inline", closed: "closed" in r ? (r.closed ?? true) : true },
      });
    }
  }

  private push(id: ConstructId, node: TreeNode, owner: number | null, payload: ConstructPayload): number {
    return this.pushRaw(id, node.from, node.to, owner, payload);
  }

  private pushRaw(
    id: ConstructId,
    start: number,
    end: number,
    owner: number | null,
    payload: ConstructPayload,
  ): number {
    this.constructs.push({ id, start, end, owner, payload });
    return this.constructs.length - 1;
  }

  private scanReferenceDefinitions(): void {
    const lines: Array<{ start: number; text: string; rawLen: number }> = [];
    for (let pos = 0; pos < this.source.length; ) {
      const nl = this.source.indexOf("\n", pos);
      const rawEnd = nl < 0 ? this.source.length : nl;
      const raw = this.source.slice(pos, rawEnd);
      const text = raw.endsWith("\r") ? raw.slice(0, -1) : raw;
      lines.push({ start: pos, text, rawLen: rawEnd - pos });
      pos = rawEnd + (nl < 0 ? 0 : 1);
    }
    const masks = this.masks
      .filter((m) => m.kind !== "frontmatter")
      .map((m) => [m.start + this.offset, m.end + this.offset] as const);
    const blocks = this.textBlocks.map((b) => [b.start + this.offset, b.end + this.offset] as const);
    const inMask = (pos: number) => masks.some(([s, e]) => pos >= s && pos < e);
    const inTextBlock = (pos: number) => blocks.some(([s, e]) => pos >= s && pos < e);
    const bodyOffset = this.bodyOffset + this.offset;
    const contentStartOf = (line: string): number | null => {
      let i = 0;
      let indent = 0;
      while (i < line.length) {
        if (line[i] === ">") {
          i++;
          while (line[i] === " ") i++;
          indent = 0;
        } else if (line[i] === " " && indent < 3) {
          i++;
          indent++;
        } else break;
      }
      return line[i] === "[" ? i : null;
    };
    const isTitle = (t: string) => t.startsWith("\"") || t.startsWith("'") || t.startsWith("(");
    let i = 0;
    while (i < lines.length) {
      const line = lines[i];
      i++;
      const absStart = line.start;
      if (absStart < bodyOffset || inMask(absStart)) continue;
      const contentStart = contentStartOf(line.text);
      if (contentStart === null) continue;
      const content = line.text.slice(contentStart);
      const close = content.indexOf("]:");
      if (close < 0) continue;
      const label = content.slice(1, close);
      if (!label || label.includes("[") || label.includes("]") || label.startsWith("^")) continue;
      const byteStart = absStart + contentStart;
      if (inTextBlock(byteStart)) {
        this.pendingDiagnostics.push({
          severity: "info",
          code: "refdef_ambiguous",
          message: `\`[${label}]:\` 形态落在段落内，按段落内容处理（不登记为链接引用定义）`,
        });
        continue;
      }
      let end = line.start + line.text.length;
      const rest = content.slice(close + 2).trim();
      let hasDest = rest.length > 0;
      const hasTitle = hasDest && isTitle(rest);
      if (!hasDest && i < lines.length) {
        const next = lines[i];
        const t = next.text.trim();
        if (t && !inMask(next.start) && !inTextBlock(next.start)) {
          end = next.start + next.text.length;
          i++;
          hasDest = true;
        }
      }
      if (hasDest && !hasTitle && i < lines.length) {
        const next = lines[i];
        const t = next.text.trim();
        if (isTitle(t) && !inMask(next.start) && !inTextBlock(next.start)) {
          end = next.start + next.text.length;
          i++;
        }
      }
      this.refs.push({ start: byteStart - this.offset, end: end - this.offset, label });
    }
    for (const r of this.refs) {
      this.constructs.push({
        id: "link_reference_definition",
        start: r.start,
        end: r.end,
        owner: null,
        payload: { type: "reference_def", label: r.label },
      });
    }
  }

  build(): SyntaxModel {
    // —— A52（v0.12.14）：表后下划线行的 GFM 口径修复 ——
    // `-` 行：解析时已掩码为空行（Lezer 正确解析出表），这里合成 `thematic_break`；
    // `=` 行：comrak 把紧跟表的非空行并入表（实测 `table` span 覆盖该行），把 table 构造
    // 延到该行行尾。两者都以 GFM/comrak 为准（spec §2.7.1 表格行补条款）。
    for (const r of this.repaired) {
      if (r.kind === "thematic_break") {
        this.pushRaw("thematic_break", r.from, r.to, null, { type: "none" });
        continue;
      }
      let target: { end: number } | null = null;
      for (const c of this.constructs) {
        if (c.id !== "table" || c.end > r.from) continue;
        if (target === null || c.end > target.end) target = c;
      }
      if (target) target.end = r.to;
    }
    const indexed = this.constructs.map((c, index) => ({ ...c, index }));
    indexed.sort(
      (a, b) =>
        a.start - b.start ||
        a.end - b.end ||
        (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
    );
    const remap = new Map<number, number>();
    indexed.forEach((c, i) => remap.set(c.index, i));
    const constructs: ConstructSpan[] = indexed.map((c) => ({
      id: c.id,
      start_utf16: c.start + this.offset,
      end_utf16: c.end + this.offset,
      owner: c.owner === null ? null : (remap.get(c.owner) ?? null),
      payload: c.payload,
    }));
    const masks = this.masks
      .slice()
      .sort((a, b) => a.start - b.start || a.end - b.end)
      .map((m) => ({
        kind: m.kind,
        start_utf16: m.start + this.offset,
        end_utf16: m.end + this.offset,
      }));
    const diagnosticEnd =
      (this.bodyOffset > 0 ? this.bodyOffset : this.base.length) + this.offset;
    const diagnostics: Diagnostic[] = this.pendingDiagnostics.map((d) => ({
      severity: d.severity,
      code: d.code,
      message: d.message,
      start_utf16: 0,
      end_utf16: diagnosticEnd,
    }));
    return { dialect_version: 1, constructs, masks, diagnostics };
  }
}

/**
 * 构建整篇文档的编辑器语法 IR。
 *
 * 唯一一次原文解析在这里发生；方言识别、块 ID 扫描与公式扫描都复用这棵树或纯扫描，
 * 不再调用 `gfmParser.parse`。B1 阶段此函数由语料对拍消费；B2 起装饰层改为消费它。
 */
export interface ParsedEditorSource {
  source: string;
  /** 剥 BOM 后的原文；`tree` 的坐标以它为基准。 */
  base: string;
  /** 剥掉的 BOM 长度（0 / 1）；IR 的 UTF-16 坐标 = base 坐标 + offset。 */
  offset: number;
  tree: ParseTree;
  /** 同一次 parse 的结构投影（base 坐标）；装饰层与块扫描只读它。 */
  projection: StructureTree;
  mathAll: LongformRange[];
  dialect: DialectStructure;
  frontier: ReturnType<typeof detectFrontmatter>;
  bodyOffset: number;
  /** A52（v0.12.14）：表后下划线行的修复区间（base 坐标），供 Builder 合成/延长构造。 */
  repaired: RepairedUnderline[];
}

/** 唯一解析入口的 parse 阶段（B2：editorModel 复用同一次 parse 的树与方言）。 */
export function parseEditorSource(
  source: string,
  renderers: readonly FenceRendererDef[] = FENCE_RENDERERS,
): ParsedEditorSource {
  const hasBom = source.charCodeAt(0) === 0xfeff;
  const offset = hasBom ? 1 : 0;
  const base = hasBom ? source.slice(1) : source;
  // 先做 frontmatter 定界（与内核 split_frontmatter 同口径），再把定界区间等长掩码为
  // 空白后交给 Lezer：Lezer 不认 `...` 闭合、也不认 YAML，会让 frontmatter 的行产生
  // 段落 / 软换行 / Setext 标题等构造并跨过 body_offset。掩码保留换行与全部偏移。
  const frontier = detectFrontmatter(source);
  const bodyOffset = frontier.range?.to ?? 0;
  const parseBase =
    bodyOffset > 0
      ? base.slice(0, bodyOffset).replace(/[^\r\n]/g, " ") + base.slice(bodyOffset)
      : base;
  // A52：表后紧跟的 `=` / `-` 行按 GFM/comrak 口径修复后再交给 Lezer（等长掩码，保偏移）。
  const { parseText, repaired } = repairTableUnderlines(parseBase);
  const tree = gfmParser.parse(repairNestedBracketLinks(parseText));
  // M6-8G：围栏候选（` 或 ~）也要进长文扫描——纯插件围栏文档没有 `$`。
  const mathAll = hasLongformCandidates(parseBase, renderers)
    ? findLongformRanges(parseBase, tree, renderers)
    : [];
  const projection = projectTree(tree);
  const dialect = analyzeDialect(source, mathAll);
  return { source, base, offset, tree, projection, mathAll, dialect, frontier, bodyOffset, repaired };
}

/** 只取一份原文的 Lezer 树（BOM 文档的装饰投影需要 source 坐标；仍在本模块内 parse）。 */
export function parseSourceTree(source: string): ParseTree {
  return gfmParser.parse(repairNestedBracketLinks(repairTableUnderlines(source).parseText));
}

/**
 * 内联片段（表格单元格 / 脚注正文 / 页边注正文）的 Lezer 树。
 *
 * 这些输入是**独立片段**，不是某篇文档的子树：GFM 的表格单元格只解析内联，文档树里
 * `# 标题` 只是普通文本；而 spec §2.7.1 要求单元格内出现块级构造时「按原文显示并给
 * 显式提示」，片段解析才认得出 `heading_atx` / `list_bullet` / `blockquote`。反过来，
 * 单独一个 `[文字](target.md)` 在整篇 IR 里会被判成 `embed`（整段只有一个链接），
 * 片段里必须是 `link_inline`；`[[双链]]` 在整篇 IR 里没有构造，片段渲染仍按链接呈现。
 * 两边语义不等价，所以这里给片段一条独立的解析入口，而不是复用文档树子树。
 *
 * R7：解析仍只发生在本模块（唯一 IR 构建器）内；调用方不得自行 import `@lezer/*`。
 */
export function parseInlineFragment(text: string): ParseTree {
  return gfmParser.parse(text);
}

/** 用已解析的源构造 IR（唯一解析入口的第二阶段）。 */
export function syntaxModelFromSource(parsed: ParsedEditorSource): SyntaxModel {
  return new Builder(
    parsed.source,
    parsed.base,
    parsed.offset,
    parsed.tree,
    parsed.dialect,
    parsed.mathAll,
    parsed.frontier,
    parsed.bodyOffset,
    { repaired: parsed.repaired, projection: parsed.projection },
  ).build();
}

export function buildSyntaxModel(source: string): SyntaxModel {
  return syntaxModelFromSource(parseEditorSource(source));
}
