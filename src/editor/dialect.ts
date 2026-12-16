import type { LongformRange } from "./longform";
import { tableUnderlineAt } from "./tableUnderline";

// M3 S1 方言语义镜像（AGENTS 铁律 6）：与 `crates/iris-core/src/parser.rs` 的
// DialectDoc 对拍同一份 `tests/corpus/m3-dialect-structure.json`（编号/锚点/
// callout/脚注/交叉引用语义）。本模块是纯函数，不依赖 CM6；S3/S4 的装饰层
// 消费这里的识别结果。
//
// 与内核逐条对齐的口径（分歧一律以语料为准）：
// - 标题：顶层 ATX（≤3 空格前导、`#` 独占行）与顶层 Setext（段落 + `=`/`-` 下划线）
//   参与编号与 `{#sec:id}` 锚点；引用块与列表项内的标题两侧都不计（内核跳过引用块内
//   Heading 块，列表项内的标题本就不产块）。
// - 代码：围栏（按开栏完整定界串比较）与缩进代码（相对列表内容缩进 ≥4，且不能打断
//   段落）整段跳过；行内代码按等长空格掩码后再扫引用/脚注/图题注（掩码遵循 CommonMark：
//   N 个反引号开启、恰好 N 个反引号闭合，反斜杠转义的反引号不开片段）。
// - HTML 块：CommonMark 类型 1–7 的整块行不参与任何方言识别（comrak 的 HtmlBlock 内容
//   不是 inline 节点，内核看不到其中的图题注/交叉引用/脚注引用/标题/callout/表题注）。
// - 脚注：只有存在定义的引用才计号（comrak 不为无定义引用建节点）；定义块内的引用
//   不计号；未被引用的定义块整体不产生行内方言（comrak 丢弃该块）。
// - 图题注：alt 取源码原文（不解码实体/转义）；属性块内允许其它 token。
// - 表题注：题注行 + 下一非空行必须是真 GFM 表（表头含 `|` 且分隔行单元格数一致）
//   或 `<table` 开头的 HTML 块，且不在引用块/列表项内。
// - callout：引用块（任意嵌套深度）段落首行的 `[!type]`；列表项内的引用不算。

export interface HeadingDialect {
  text: string;
  level: number;
  secId: string | null;
  unnumbered: boolean;
  number: string | null;
  /** 标题块字符区间（Setext 含下划线行） */
  from: number;
  to: number;
  /** 自动编号插入点（`#` 前缀之后 / Setext 内容行首） */
  numberAt: number;
}

export interface FigureDialect {
  figId: string;
  caption: string;
  number: number;
  /** `![alt](src){#fig:id}` 整体字符区间 */
  from: number;
  to: number;
}

export interface TableDialect {
  tblId: string;
  caption: string;
  number: number;
  /** `Table: … {#tbl:id}` 题注行字符区间 */
  from: number;
  to: number;
}

/** 表格块（GFM 表或 `<table` HTML 块）：S5 组件替换与写入边界的锚。 */
export interface TableBlockDialect {
  kind: "gfm" | "html";
  /** 块字符区间（首行起到末行内容止，不含尾随换行） */
  from: number;
  to: number;
}

export interface CalloutDialect {
  type: string;
  title: string | null;
  known: boolean;
  /** callout 区域字符区间（引用块段落首行起到连续非空引用行止） */
  from: number;
  to: number;
}

export interface FootnoteDialect {
  label: string;
  number: number | null;
  /** 定义块字符区间（含续行）；`from` 与内核 FootnoteDefinition sourcepos 同口径，从 `[` 起 */
  from: number;
  to: number;
  /** 正文区间（`[^label]: ` 之后；续行不含标记） */
  bodyFrom: number;
  bodyTo: number;
  /** 定义行所处的引用深度（IR 子解析剥离外层引用前缀用） */
  quoteDepth: number;
  /** 定义行内容缩进列数（含列表内容缩进；续行剥离 `indent + 4` 列） */
  indent: number;
}

export interface CrossrefDialect {
  kind: "fig" | "tbl" | "sec";
  targetId: string;
  numberLabel: string | null;
  dangling: boolean;
  /** `[@fig:id]` 整体字符区间 */
  from: number;
  to: number;
}

/** 图片内联（含无 `{#fig:id}` 的普通图片；有 id 的是图题注）。
 *  `src` 为原始目标文本（vault 相对路径 / URL）。 */
export interface ImageDialect {
  alt: string;
  src: string;
  figId: string | null;
  from: number;
  to: number;
}

/** 脚注引用（`[^label]` 出现处）；渲染层按此放上标标记。 */
export interface FootnoteRefDialect {
  label: string;
  number: number | null;
  from: number;
  to: number;
}

export interface DialectStructure {
  headings: HeadingDialect[];
  /** 全部图片内联（含普通图片）；`figures` 是其中带 `{#fig:id}` 的编号子集 */
  images: ImageDialect[];
  figures: FigureDialect[];
  tables: TableDialect[];
  /** 表格块（S5 组件；含无题注的表） */
  tableBlocks: TableBlockDialect[];
  callouts: CalloutDialect[];
  footnotes: FootnoteDialect[];
  footnoteRefs: FootnoteRefDialect[];
  crossrefs: CrossrefDialect[];
  /**
   * frontmatter 区间（v0.7.1 S2；spec §2.5 定界，与内核 `split_frontmatter` 同口径）：
   * `from` = 0，`to` = 闭合定界行**含换行**之后的偏移（即内核的 `body_offset`）。
   * 无 frontmatter 或未闭合时为 `null`；未闭合另有 `frontmatterUnclosed`。
   * 坐标与其它数组一致（剥 BOM 后），因此**带 BOM 的文档不认 frontmatter**——
   * 内核 `parse_doc` 不剥 BOM（parser.rs 单测锁定），两侧必须同口径（铁律 6）。
   */
  frontmatter: { from: number; to: number } | null;
  /** 首行是 `---` 但没有闭合定界符（内核：整篇按正文 + `frontmatter_error`）。 */
  frontmatterUnclosed: boolean;
}

/** spec §2.7 callout 封闭类型清单（v0.32）。 */
export const CALLOUT_TYPES = ["note", "tip", "important", "warning", "caution", "quote"] as const;

const ID_TOKEN = /^\^[a-z0-9]{5}$/;
const SEC_ID = /^#sec:([A-Za-z0-9_-]+)$/;
const TBL_ID = /^#tbl:([A-Za-z0-9_-]+)$/;
const FIG_ID = /^#fig:([A-Za-z0-9_-]+)$/;
const DEF_LINE = /^\[\^([^[\]]+)\]:/;
const CALLOUT_LINE = /^\[!([a-z0-9]+)\]([\s\S]*)$/;
const XREF = /\[@(fig|tbl|sec):([A-Za-z0-9_-]+)\]/g;
const FN_REF = /\[\^([^[\]]+)\]/g;

/** 与内核 `split_trailing_attrs` 同语义：行尾 `{…}`，且 `{` 前必须是行首/空白。 */
export function splitTrailingAttrs(s: string): { before: string; inner: string | null } {
  const trimmed = s.replace(/\s+$/, "");
  const open = trimmed.lastIndexOf("{");
  if (!trimmed.endsWith("}") || open < 0) return { before: trimmed, inner: null };
  if (open > 0 && !/[ \t\n]/.test(trimmed[open - 1])) return { before: trimmed, inner: null };
  const inner = trimmed.slice(open + 1, -1);
  if (/[{}\n]/.test(inner)) return { before: trimmed, inner: null };
  return { before: trimmed.slice(0, open).replace(/[ \t\n]+$/, ""), inner };
}

/** 与内核 `strip_trailing_block_id` 同语义：行尾 ` ^id`（5 位 base36）。 */
export function stripTrailingBlockId(s: string): string {
  const trimmed = s.replace(/[ \t\r\n]+$/, "");
  let cut = -1;
  for (let i = trimmed.length - 1; i >= 0; i--) {
    if (trimmed[i] === " " || trimmed[i] === "\t") {
      cut = i;
      break;
    }
  }
  if (cut < 0 || !ID_TOKEN.test(trimmed.slice(cut + 1))) return trimmed;
  return trimmed.slice(0, cut).replace(/[ \t]+$/, "");
}

function parseSecAttrs(inner: string): { unnumbered: boolean; secId: string | null } {
  let unnumbered = false;
  let secId: string | null = null;
  let rest = inner.trim();
  if (rest.startsWith("-")) {
    unnumbered = true;
    rest = rest.slice(1).trimStart();
  }
  for (let tok of rest.split(/\s+/)) {
    if (tok.startsWith("-")) {
      unnumbered = true;
      tok = tok.slice(1);
    }
    const m = tok.match(SEC_ID);
    if (m) secId = m[1];
  }
  return { unnumbered, secId };
}

/** 标题显示文本：只剥行尾块 ID 与属性块（双向顺序），不剥 `#`（ATX 前缀已由调用方切出）。 */
function headingPlainText(content: string): string {
  const noId = stripTrailingBlockId(content);
  const { before } = splitTrailingAttrs(noId);
  return stripTrailingBlockId(before).trim();
}

/** ASCII 标点（CommonMark 反斜杠转义的作用域）。 */

/**
 * 行内代码掩码：等长空格替换，保留偏移以便回到原文取 alt/题注。
 *
 * 遵循 CommonMark：反斜杠转义的反引号不开启片段；N 个反引号开启、恰好 N 个反引号闭合
 * （长度不同的反引号串不是闭合串）；片段内的反斜杠是字面量。未闭合的开启串按字面量保留。
 */
/** 该位置是否被未转义的反斜杠转义（前面连续反斜杠为奇数）。 */
function isEscaped(text: string, index: number): boolean {
  let n = 0;
  for (let i = index - 1; i >= 0 && text[i] === "\\"; i -= 1) n += 1;
  return n % 2 === 1;
}

/** 全篇行内代码区间（v0.11.22，D3）：N 个反引号开启、恰好 N 个闭合，可跨行；
 *  转义的反引号不开片段。与 `longform.ts` 的兜底正则同语义，这里用显式状态机
 *  以免正则跨围栏误配。 */
export function inlineCodeRanges(text: string): Array<[number, number]> {
  const out: Array<[number, number]> = [];
  let i = 0;
  while (i < text.length) {
    if (text[i] !== "`") {
      i += 1;
      continue;
    }
    if (isEscaped(text, i)) {
      // CommonMark：反斜杠只转义**一个**字符；第二个反引号仍可开 code span。
      // Lezer 在“转义反引号紧邻”处的 InlineCode 判定与 comrak 不同，不能当 oracle。
      i += 1;
      continue;
    }
    let n = 0;
    while (i + n < text.length && text[i + n] === "`") n += 1;
    let j = i + n;
    let close = -1;
    let blankLine = false;
    while (j < text.length) {
      if (text[j] === "\n") {
        // code span 可以跨单个换行，但不能跨空行（GFM 实测 `a`\n\n`` 不产 InlineCode）。
        let k = j + 1;
        while (k < text.length && (text[k] === " " || text[k] === "\t" || text[k] === "\r")) k += 1;
        if (k >= text.length || text[k] === "\n") {
          blankLine = true;
          break;
        }
      }
      if (text[j] !== "`") {
        j += 1;
        continue;
      }
      let run = 0;
      while (j + run < text.length && text[j + run] === "`") run += 1;
      if (run === n) {
        close = j + run;
        break;
      }
      j += run;
    }
    if (close < 0 || blankLine) {
      // 未闭合 / 跨空行的 run 按字面量处理：只跳过自身，后续 run 仍可开代码片段。
      // v0.11.23：此前直接 break，会把全篇扫描终止，导致后面的代码片段不再掩码。
      i += n;
      continue;
    }
    out.push([i, close]);
    i = close;
  }
  return out;
}

/** 把与当前行相交的行内代码区间掩码为空格（等长，保留换行）。 */
function maskInlineCode(
  line: string,
  base: number,
  ranges: Array<[number, number]>,
): string {
  if (!line.includes("`") || ranges.length === 0) return line;
  const out = line.split("");
  for (const [from, to] of ranges) {
    const a = Math.max(from, base);
    const b = Math.min(to, base + line.length);
    for (let i = a; i < b; i += 1) {
      const k = i - base;
      if (k >= 0 && k < out.length) out[k] = " ";
    }
  }
  return out.join("");
}

/** comrak `spacechar`（scanners.re）：含换行，行尾按 `\n` 或哨兵处理。 */
const HTML_SPACECHAR = "[ \\t\\v\\f\\r\\n]";

/** comrak `blocktagname`：类型 6 的块级标签清单（大小写不敏感）。 */
const HTML_BLOCK_TAGS = [
  "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption", "center",
  "col", "colgroup", "dd", "details", "dialog", "dir", "div", "dl", "dt", "fieldset",
  "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5",
  "h6", "head", "header", "hr", "html", "iframe", "legend", "li", "link", "main", "menu",
  "menuitem", "nav", "noframes", "ol", "optgroup", "option", "p", "param", "search", "section",
  "title", "summary", "table", "tbody", "td", "tfoot", "th", "thead", "tr", "track", "ul",
];

const HTML_TYPE1 = new RegExp(`^<(?:script|pre|textarea|style)(?:${HTML_SPACECHAR}|>)`, "i");
const HTML_TYPE6 = new RegExp(
  `^<\\/?(?:${HTML_BLOCK_TAGS.join("|")})(?:${HTML_SPACECHAR}|\\/?>)`,
  "i",
);

/** comrak `opentag` / `closetag`（scanners.re），类型 7 要求其后只剩余空白。 */
const HTML_TAG_NAME = "[A-Za-z][A-Za-z0-9-]*";
const HTML_ATTR_NAME = "[a-zA-Z_:][a-zA-Z0-9:._-]*";
const HTML_ATTR_VALUE =
  `(?:[^ \\t\\r\\n\\v\\f"'=<>\\u0060\\u00ff]+|'[^'\\u00ff]*'|"[^"\\u00ff]*")`;
const HTML_ATTR =
  `(?:${HTML_SPACECHAR}+${HTML_ATTR_NAME}` +
  `(?:${HTML_SPACECHAR}*=${HTML_SPACECHAR}*${HTML_ATTR_VALUE})?)*`;
const HTML_OPEN_TAG = `${HTML_TAG_NAME}${HTML_ATTR}${HTML_SPACECHAR}*/?>`;
const HTML_CLOSE_TAG = `/${HTML_TAG_NAME}${HTML_SPACECHAR}*>`;
const HTML_TYPE7 = new RegExp(`^<(?:${HTML_OPEN_TAG}|${HTML_CLOSE_TAG})[\\t\\n\\f ]*$`);

/**
 * HTML 块起始类型（comrak `scanners::html_block_start` + `html_block_start_7`）。
 *
 * `s` 是剥容器前缀与前导空白后的行内容（不含换行）；`eol` 表示该行以换行结束
 * （未以换行结束的末行按 comrak 的哨兵处理：类型 1/6 的尾随字符不匹配）。
 * 类型 7 不能打断段落（`paraOpen`）。
 */
export function htmlBlockStartType(s: string, eol: boolean, paraOpen: boolean): number | null {
  if (s.charCodeAt(0) !== 0x3c) return null;
  const tail = eol ? `${s}\n` : s;
  if (HTML_TYPE1.test(tail)) return 1;
  if (s.startsWith("<!--")) return 2;
  if (s.startsWith("<?")) return 3;
  if (/^<![A-Za-z]/.test(s)) return 4;
  if (s.startsWith("<![CDATA[")) return 5;
  if (HTML_TYPE6.test(tail)) return 6;
  if (!paraOpen && HTML_TYPE7.test(s)) return 7;
  return null;
}

/** HTML 块结束条件（类型 1–5 按行内「包含」判定；类型 6/7 由空行结束）。 */
function htmlBlockEnds(type: number, s: string): boolean {
  switch (type) {
    case 1:
      return /<\/(?:script|pre|textarea|style)>/i.test(s);
    case 2:
      return s.includes("-->");
    case 3:
      return s.includes("?>");
    case 4:
      return s.includes(">");
    case 5:
      return s.includes("]]>");
    default:
      return false;
  }
}

/** 省略前导零分量（spec v0.33）：自 H2/H3 起笔首节为 1 而非 0.1。 */
function formatNumber(counters: number[], level: number): string {
  const slice = counters.slice(0, level);
  const start = slice.findIndex((c) => c !== 0);
  return slice.slice(start < 0 ? 0 : start).join(".");
}

function indentColumns(s: string): number {
  let n = 0;
  for (const ch of s) {
    if (ch === " ") n += 1;
    else if (ch === "\t") n += 4 - (n % 4);
    else break;
  }
  return n;
}

function leadingBlankLength(s: string): number {
  let i = 0;
  while (i < s.length && (s[i] === " " || s[i] === "\t")) i += 1;
  return i;
}

const QUOTE_MARK = /^[ \t]{0,3}>[ \t]?/;

/**
 * 剥引用块前缀：`> > x` → depth 2。`indents[k]` 是剥掉前 k 层引用前缀后的行首缩进列数
 * （列表栈按「引用深度 + 缩进」维护）。
 */
function stripQuote(line: string): { depth: number; rest: string; indents: number[] } {
  const indents: number[] = [indentColumns(line)];
  let rest = line;
  let depth = 0;
  for (;;) {
    const m = QUOTE_MARK.exec(rest);
    if (!m) break;
    depth += 1;
    rest = rest.slice(m[0].length);
    indents.push(indentColumns(rest));
  }
  return { depth, rest, indents };
}

/** ATX 标题：1–6 个 `#` + 空白或行尾；`#foo` / 七个 `#` 都不是标题。 */
function matchAtx(content: string): { level: number; body: string } | null {
  const m = /^(#{1,6})/.exec(content);
  if (!m) return null;
  const rest = content.slice(m[1].length);
  if (rest.length > 0 && rest[0] !== " " && rest[0] !== "\t") return null;
  return { level: m[1].length, body: rest.replace(/^[ \t]+/, "") };
}

function fenceMarkOf(content: string): string | null {
  const m = /^(`{3,}|~{3,})/.exec(content);
  return m ? m[1] : null;
}

function isFenceClose(content: string, mark: string): boolean {
  const m = /^(`{3,}|~{3,})[ \t]*$/.exec(content);
  if (!m) return false;
  return m[1][0] === mark[0] && m[1].length >= mark.length;
}

function isThematicBreak(content: string): boolean {
  return /^([-*_])([ \t]*\1){2,}[ \t]*$/.test(content);
}

function isSetextUnderline(content: string): 1 | 2 | null {
  if (/^=+[ \t]*$/.test(content)) return 1;
  if (/^-+[ \t]*$/.test(content)) return 2;
  return null;
}

/** 列表项标记：返回标记长度与其后空白列数（无内容时按 1 列计）。 */
function matchListMarker(content: string): { len: number; spaces: number; rest: string } | null {
  const m = /^([-*+]|\d{1,9}[.)])([ \t]+|$)/.exec(content);
  if (!m) return null;
  const spaces = m[2].length === 0 ? 1 : m[2].length;
  return { len: m[1].length, spaces, rest: content.slice(m[0].length) };
}

function splitRowCells(row: string): string[] | null {
  let s = row.trim();
  if (!s.includes("|")) return null;
  if (s.startsWith("|")) s = s.slice(1);
  if (s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);
  const cells: string[] = [];
  let cur = "";
  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if (ch === "\\") {
      cur += ch + (s[i + 1] ?? "");
      i += 1;
      continue;
    }
    if (ch === "|") {
      cells.push(cur);
      cur = "";
      continue;
    }
    cur += ch;
  }
  cells.push(cur);
  return cells;
}

/** GFM 真表格：表头行含 `|` 且分隔行单元格数一致、每格都是 `-+`（可带对齐冒号）。 */
function isTableStart(header: string, delimiter: string): boolean {
  const h = splitRowCells(header);
  const d = splitRowCells(delimiter);
  if (!h || !d || h.length !== d.length) return false;
  return d.every((c) => /^:?-+:?$/.test(c.trim()));
}

/** 扫 `![alt](src){#fig:id}`：alt/属性块取源码原文，属性块内允许其它 token。 */
function scanFigures(
  masked: string,
  raw: string,
): {
  figId: string | null;
  caption: string;
  src: string;
  from: number;
  to: number;
}[] {
  const out: {
    figId: string | null;
    caption: string;
    src: string;
    from: number;
    to: number;
  }[] = [];
  let i = 0;
  while (i < masked.length) {
    const start = masked.indexOf("![", i);
    if (start < 0) break;
    if (isEscaped(masked, start)) {
      i = start + 2;
      continue;
    }
    let altEnd = -1;
    let depth = 0;
    for (let j = start + 2; j < masked.length; j++) {
      const ch = masked[j];
      if (ch === "\\") {
        j += 1;
        continue;
      }
      if (ch === "[") depth += 1;
      else if (ch === "]") {
        if (depth === 0) {
          altEnd = j;
          break;
        }
        depth -= 1;
      }
    }
    if (altEnd < 0 || masked[altEnd + 1] !== "(") {
      i = start + 2;
      continue;
    }
    let srcEnd = -1;
    let pdepth = 0;
    for (let j = altEnd + 2; j < masked.length; j++) {
      const ch = masked[j];
      if (ch === "\\") {
        j += 1;
        continue;
      }
      if (ch === "(") pdepth += 1;
      else if (ch === ")") {
        if (pdepth === 0) {
          srcEnd = j;
          break;
        }
        pdepth -= 1;
      }
    }
    if (srcEnd < 0) {
      i = altEnd + 1;
      continue;
    }
    let p = srcEnd + 1;
    while (p < masked.length && (masked[p] === " " || masked[p] === "\t")) p += 1;
    // 无 `{…}` 尾随属性块的普通图片：span 到 `)` 为止
    const close = masked[p] === "{" ? masked.indexOf("}", p + 1) : -1;
    const end = close >= 0 ? close + 1 : srcEnd + 1;
    if (close < 0) {
      out.push({
        figId: null,
        caption: raw.slice(start + 2, altEnd).trim(),
        src: raw.slice(altEnd + 2, srcEnd),
        from: start,
        to: end,
      });
      i = end;
      continue;
    }
    let figId: string | null = null;
    for (const tok of masked.slice(p + 1, close).split(/\s+/)) {
      const m = tok.match(FIG_ID);
      if (m) figId = m[1];
    }
    // 普通图片（无 `{#fig:id}`）也入 images（渲染层出图 + 无编号题注）
    out.push({
      figId,
      caption: raw.slice(start + 2, altEnd).trim(),
      src: raw.slice(altEnd + 2, srcEnd),
      from: start,
      to: close + 1,
    });
    i = end;
  }
  return out;
}

/** 与 Rust `String` 的字节序一致（UTF-8 字节序 = 码点序）。 */
function compareLabels(a: string, b: string): number {
  const ca = Array.from(a);
  const cb = Array.from(b);
  for (let i = 0; i < Math.min(ca.length, cb.length); i++) {
    const x = ca[i].codePointAt(0) ?? 0;
    const y = cb[i].codePointAt(0) ?? 0;
    if (x !== y) return x - y;
  }
  return ca.length - cb.length;
}

interface LineInfo {
  skip: boolean;
  raw: string;
  quoteDepth: number;
  rest: string;
  content: string;
  /** 行首在 text 中的字符偏移 */
  offset: number;
  /** `rest` 在 text 中的字符偏移（剥引用前缀后） */
  restOffset: number;
  /** `content` 在 text 中的字符偏移（再剥行首空白后） */
  contentOffset: number;
  blank: boolean;
  /** 本行开始前是否已有开放段落（表题注必须自成段落）。 */
  paraOpenBefore: boolean;
  code: boolean;
  /** 该行属于 HTML 块（块内不识别任何方言） */
  html: boolean;
  /** 该行是 HTML 块的起始行 */
  htmlStart: boolean;
  inList: boolean;
  /** 所属脚注定义块 id（null = 不在定义块内） */
  defId: number | null;
  defLabel: string | null;
  quoteParaStart: boolean;
  atx: { level: number; body: string } | null;
  setext: { level: number; text: string } | null;
  /** 该行是 Setext 标题的内容行（不参与表题注/callout 判定） */
  inSetext: boolean;
}

const SKIP_LINE: LineInfo = {
  skip: true,
  raw: "",
  quoteDepth: 0,
  rest: "",
  content: "",
  offset: 0,
  restOffset: 0,
  contentOffset: 0,
  blank: true,
  paraOpenBefore: false,
  code: true,
  html: false,
  htmlStart: false,
  inList: false,
  defId: null,
  defLabel: null,
  quoteParaStart: false,
  atx: null,
  setext: null,
  inSetext: false,
};

/** 第一遍：块级分类（围栏/缩进代码/HTML 块/引用/列表/脚注定义块/段落续行/Setext）。 */
function classifyLines(lines: string[], begin: number): LineInfo[] {
  const infos: LineInfo[] = new Array(lines.length);
  // 行首字符偏移（渲染层要拿 span；1:1 对应 CM6 的文档偏移）
  const lineOffsets: number[] = new Array(lines.length);
  {
    let pos = 0;
    for (let i = 0; i < lines.length; i++) {
      lineOffsets[i] = pos;
      pos += lines[i].length + 1;
    }
  }
  const listStack: { quoteDepth: number; rel: number }[] = [];
  let fence: { mark: string; quoteDepth: number } | null = null;
  let htmlBlock: { type: number; quoteDepth: number; listDepth: number; defId: number | null } | null =
    null;
  let paraOpen = false;
  let paraLines: number[] = [];
  let prevQuoteDepth = 0;
  let defBlock: {
    id: number;
    indent: number;
    quoteDepth: number;
    inList: boolean;
    listDepth: number;
    blankPending: boolean;
    /** 定义体内是否已有打开的段落（懒续行只对已开段落生效） */
    paraOpenInDef: boolean;
  } | null = null;
  let defSeq = 0;

  for (let i = 0; i < lines.length; i++) {
    if (i < begin) {
      infos[i] = SKIP_LINE;
      continue;
    }
    const raw = lines[i];
    const { depth: quoteDepth, rest, indents } = stripQuote(raw);
    const contentIndent = indentColumns(rest);
    const leadBlank = leadingBlankLength(rest);
    const content = rest.slice(leadBlank);
    const blank = content === "";
    const offset = lineOffsets[i];
    const restOffset = offset + (raw.length - rest.length);
    const contentOffset = restOffset + leadBlank;

    if (quoteDepth !== prevQuoteDepth) {
      paraOpen = false;
      paraLines = [];
      if (defBlock && quoteDepth !== defBlock.quoteDepth) defBlock = null;
      prevQuoteDepth = quoteDepth;
    }
    const paraOpenBefore = paraOpen;

    // 列表栈按「引用深度 + 剥引用前缀后的缩进」弹出：引用块内的列表续行不能被提前弹出。
    while (listStack.length > 0 && !blank) {
      const top = listStack[listStack.length - 1];
      if (quoteDepth < top.quoteDepth || indents[top.quoteDepth] < top.rel) {
        listStack.pop();
        continue;
      }
      break;
    }
    const listTop = listStack.length > 0 ? listStack[listStack.length - 1] : null;
    const relIndent = contentIndent - (listTop ? listTop.rel : 0);
    const inList = listTop !== null;

    // —— HTML 块续行（容器一变即结束，本行按新块重新判定）——
    let html = false;
    let htmlStart = false;
    if (htmlBlock) {
      const defStillOpen = htmlBlock.defId === null || (defBlock !== null && defBlock.id === htmlBlock.defId);
      if (quoteDepth < htmlBlock.quoteDepth || listStack.length < htmlBlock.listDepth || !defStillOpen) {
        htmlBlock = null;
      } else {
        html = true;
        if (htmlBlock.type <= 5) {
          if (htmlBlockEnds(htmlBlock.type, content)) htmlBlock = null;
        } else if (blank) {
          htmlBlock = null;
        }
      }
    }

    // —— 围栏代码（按开栏完整定界串比较）——
    let code = false;
    if (fence) {
      if (quoteDepth < fence.quoteDepth) {
        fence = null;
      } else if (isFenceClose(content, fence.mark)) {
        fence = null;
        code = true;
      } else {
        code = true;
      }
    }

    const atxCand = !code && !blank ? matchAtx(content) : null;
    const fenceCand = !code && !blank ? fenceMarkOf(content) : null;
    const thematic = !code && !blank && isThematicBreak(content);
    const listMarker = !code && !blank ? matchListMarker(content) : null;
    const defMatch = !code && !blank ? DEF_LINE.exec(content) : null;

    // —— 脚注定义块：定义行 + 续行（空行后需 ≥4 缩进）——
    // 容器（引用深度 / 列表上下文）一变，定义块即结束。HTML 块内的空行仍要推进定义块状态
    // （否则块结束后的首行会被误判成定义块的惰性续行）。
    let defId: number | null = null;
    // 定义体内部可以再开列表（ listStack 变深），只有外层列表容器退出才算定义块结束。
    if (
      !code &&
      (!html || blank) &&
      defBlock &&
      (listStack.length < defBlock.listDepth || quoteDepth !== defBlock.quoteDepth)
    ) {
      defBlock = null;
    }
    let defContLine = false;
    // HTML 块若属于当前定义块（htmlBlock.defId），其续行仍归属定义块 span。
    const defHtmlCont =
      html && htmlBlock !== null && defBlock !== null && htmlBlock.defId === defBlock.id;
    if (!code && (!html || blank || defHtmlCont) && defBlock) {
      if (blank) {
        defBlock.blankPending = true;
        defBlock.paraOpenInDef = false;
        defId = defBlock.id;
      } else if (defBlock.blankPending) {
        if (contentIndent - defBlock.indent >= 4) {
          defBlock.blankPending = false;
          defId = defBlock.id;
          defContLine = true;
          defBlock.paraOpenInDef = false;
        } else {
          defBlock = null;
        }
      } else if (contentIndent - defBlock.indent >= 4) {
        defId = defBlock.id;
        defContLine = true;
        defBlock.paraOpenInDef = false;
      } else if (
        defBlock.paraOpenInDef &&
        !(atxCand || fenceCand || thematic || listMarker || defMatch)
      ) {
        // 懒续行：仅当定义体内有打开的段落（comrak：FootnoteDefinition 不匹配时
        // 只有段落可懒继续；空首行之后的 <4 缩进行不属于定义块）。
        defId = defBlock.id;
      } else {
        defBlock = null;
      }
    }

    // —— 缩进代码块（相对列表内容缩进 ≥4，且不能打断段落）——
    if (!code && !html && !blank && defId === null && relIndent >= 4 && !paraOpenBefore) code = true;
    if (!code && !html && !blank && fenceCand && relIndent < 4) {
      fence = { mark: fenceCand, quoteDepth };
      code = true;
    }

    // —— HTML 块起始（comrak：缩进 ≥4 不开块；类型 1–6 可打断段落，类型 7 不可）——
    if (!code && !html && !blank) {
      const containerRef = defId !== null && defBlock ? defBlock.indent + 4 : listTop ? listTop.rel : 0;
      if (contentIndent - containerRef < 4) {
        const eol = i < lines.length - 1;
        const startText =
          htmlBlockStartType(content, eol, paraOpenBefore) !== null
            ? content
            : listMarker
              ? listMarker.rest.replace(/^[ \t]+/, "")
              : null;
        const type =
          startText === null ? null : htmlBlockStartType(startText, eol, paraOpenBefore);
        if (type !== null && startText !== null) {
          htmlBlock = {
            type,
            quoteDepth,
            listDepth: listStack.length + (listMarker ? 1 : 0),
            defId,
          };
          html = true;
          htmlStart = true;
          // 起始行本身也可能满足结束条件（类型 1–5 同行闭合）。
          if (type <= 5 && htmlBlockEnds(type, startText)) htmlBlock = null;
        }
      }
    }

    // —— Setext：上一段落 + `=`/`-` 下划线 ——
    let setext: { level: number; text: string } | null = null;
    const underline =
      !code && !html && !blank && !inList && defId === null ? isSetextUnderline(content) : null;
    if (underline !== null && quoteDepth === 0 && paraOpenBefore && paraLines.length > 0) {
      // A52（v0.12.14）：紧跟 GFM 表块的 `=` / `-` 行**不是** Setext 标题——GFM/comrak 口径下
      // `-` 是分割线、`=` 并入表行。表块每行都含 `|`、第 2 行是分隔行，且不在引用/列表/
      // 代码/HTML/定义块内时才成立；否则保持既有 Setext 语义。
      const tableHit = tableUnderlineAt(lines, i);
      let repaired = tableHit !== null;
      if (repaired && tableHit !== null) {
        for (let k = tableHit.start; k < i; k++) {
          const inf = infos[k];
          if (
            inf.skip ||
            inf.code ||
            inf.html ||
            inf.blank ||
            inf.quoteDepth !== 0 ||
            inf.inList ||
            inf.defId !== null
          ) {
            repaired = false;
            break;
          }
        }
      }
      if (!repaired) {
        setext = { level: underline, text: paraLines.map((k) => infos[k].rest).join("\n") };
        for (const k of paraLines) infos[k].inSetext = true;
      }
    }

    const atx =
      !code && !html && !blank && quoteDepth === 0 && !inList && defId === null && !setext
        ? atxCand
        : null;
    const quoteParaStart =
      !code && !html && !blank && quoteDepth >= 1 && !inList && defId === null && !paraOpenBefore;

    // —— 定义行：开新定义块（定义块内的缩进定义行仍归属父块）——
    let defLabel: string | null = null;
    if (defMatch && !code && !html && (quoteDepth === 0 || quoteParaStart)) {
      defLabel = defMatch[1];
      if (defId === null) {
        defSeq += 1;
        defBlock = {
          id: defSeq,
          indent: contentIndent,
          quoteDepth,
          inList,
          listDepth: listStack.length,
          blankPending: false,
          paraOpenInDef: defMatch[0].length < content.length,
        };
        defId = defSeq;
      }
    }

    // 定义体内续行的段落状态：普通文本开段落；块起始（标题/列表/围栏/HTML/定义）关段落。
    if (
      defContLine &&
      defBlock !== null &&
      defId === defBlock.id &&
      !blank &&
      !atx &&
      !setext &&
      !code &&
      !htmlStart
    ) {
      defBlock.paraOpenInDef = !(atxCand || fenceCand || thematic || listMarker || defMatch);
    }

    // —— 段落续行状态 ——
    // ATX 候选行即使不产标题（引用块/列表项/定义块内）也会打断段落，与 CommonMark 一致。
    if (html) {
      paraOpen = false;
      paraLines = [];
      // HTML 块从列表标记行起头时仍要入栈，续行才不会脱离列表项。
      if (htmlStart && listMarker) {
        listStack.push({
          quoteDepth,
          rel: contentIndent + listMarker.len + listMarker.spaces,
        });
      }
    } else if (code || blank || setext || atx || atxCand || thematic) {
      paraOpen = false;
      paraLines = [];
    } else if (listMarker) {
      if (listMarker.rest.trim() === "") {
        paraOpen = false;
        paraLines = [];
      } else {
        paraOpen = true;
        paraLines = [i];
      }
      listStack.push({
        quoteDepth,
        rel: contentIndent + listMarker.len + listMarker.spaces,
      });
    } else {
      paraOpen = true;
      paraLines.push(i);
    }

    infos[i] = {
      skip: false,
      raw,
      quoteDepth,
      rest,
      content,
      offset,
      restOffset,
      contentOffset,
      blank,
      paraOpenBefore,
      code,
      html,
      htmlStart,
      inList,
      defId,
      defLabel,
      quoteParaStart,
      atx,
      setext,
      inSetext: false,
    };
  }
  return infos;
}

/**
 * frontmatter 定界（v0.7.1 S2；spec §2.5，与内核 `parser.rs::split_frontmatter` 同口径）。
 *
 * 内核 `parse_doc` **不剥 BOM**——带 BOM 时首行是 `"\uFEFF---"`，`trim_end() != "---"`，
 * 因此**不认** frontmatter（`parser.rs` 单测锁定）。v0.7.0 之前 `analyzeDialect`
 * 先剥 BOM 再判，两侧对带 BOM 文档的判定相反（铁律 6 漂移），此处对齐内核。
 *
 * `range.to` = 闭合定界行**含换行**之后的偏移（即内核的 `body_offset`）；
 * 未闭合时 `range` 为 `null` 且 `unclosed` 为真（内核：整篇按正文 + `frontmatter_error`）。
 * 坐标是**剥 BOM 后**的文本坐标（与 dialect 其它数组一致）。
 */
export function detectFrontmatter(source: string): {
  text: string;
  hasBom: boolean;
  range: { from: number; to: number } | null;
  unclosed: boolean;
  /** frontmatter 之后的首行行号（无 frontmatter / 未闭合时为 0）。 */
  begin: number;
} {
  const hasBom = source.charCodeAt(0) === 0xfeff;
  const text = hasBom ? source.slice(1) : source;
  const lines = text.split("\n");
  let begin = 0;
  let range: { from: number; to: number } | null = null;
  let unclosed = false;
  if (!hasBom && lines[0]?.trimEnd() === "---") {
    const lineLen = (i: number): number =>
      lines[i].length + (i < lines.length - 1 ? 1 : 0);
    let offset = lineLen(0);
    let closed = false;
    for (let i = 1; i < lines.length; i++) {
      const t = lines[i].trimEnd();
      if (t === "---" || t === "...") {
        begin = i + 1;
        range = { from: 0, to: offset + lineLen(i) };
        closed = true;
        break;
      }
      offset += lineLen(i);
    }
    if (!closed) unclosed = true;
  }
  return { text, hasBom, range, unclosed, begin };
}

export function analyzeDialect(
  source: string,
  precomputedMathRanges?: LongformRange[],
): DialectStructure {
  // `parse_doc` 的契约是「调用方已去 BOM / 归一 LF」（坐标按原文对拍，见 parser.rs::parse_doc）。
  // 编辑器缓冲可能带 BOM，这里做防御性剥离；语料不锁 BOM——那会与原文坐标契约冲突。
  const fm = detectFrontmatter(source);
  const text = fm.text;
  const lines = text.split("\n");
  const begin = fm.begin;
  const frontmatter = fm.range;
  const frontmatterUnclosed = fm.unclosed;

  const infos = classifyLines(lines, begin);

  // 公式区间（块级/行内/展示式）内的 `[@…]` / `[^…]` / `![…]` 不是方言：
  // 内核启用 comrak math 后 Math/MathBlock 节点不含 Text 子节点，这里必须同口径。
  // 只在文本含 `$` 时做整篇扫描，避免无公式文档的额外开销。
  // B2：`analyzeDialect` 不再自行 parse（R7 清零）；生产调用方 ir.ts / editorModel 总是
  // 传入同一次 parse 计算出的 math 区间。未传时视为无公式（仅测试的纯文本调用）。
  const mathRanges = precomputedMathRanges
    ? precomputedMathRanges.filter(
        (r) => r.kind === "math-inline" || r.kind === "math-display" || r.kind === "math-block",
      )
    : [];
  const inMath = (pos: number) =>
    mathRanges.some((r) => pos >= r.from && pos < r.to);

  const codeRanges = text.includes("`") ? inlineCodeRanges(text) : [];

  const headings: HeadingDialect[] = [];
  const tables: TableDialect[] = [];
  const callouts: CalloutDialect[] = [];
  const figItems: {
    figId: string | null;
    caption: string;
    src: string;
    defId: number | null;
    from: number;
    to: number;
  }[] = [];
  const xrefItems: {
    kind: "fig" | "tbl" | "sec";
    targetId: string;
    defId: number | null;
    from: number;
    to: number;
  }[] = [];
  const refItems: { label: string; defId: number | null; from: number; to: number }[] = [];
  const defItems: { label: string; defId: number; topLevel: boolean }[] = [];
  // 脚注定义块 span（渲染层放页边注 / 文末列表 / 跳转目标用）
  const defBlocks = new Map<
    number,
    {
      label: string;
      from: number;
      to: number;
      bodyFrom: number;
      bodyTo: number;
      quoteDepth: number;
      indent: number;
    }
  >();

  const counters = [0, 0, 0];

  const nextIsTable = (i: number): boolean => {
    let j = i + 1;
    while (j < lines.length && infos[j].blank) j += 1;
    if (j >= lines.length) return false;
    const head = infos[j];
    if (head.skip || head.code || head.quoteDepth !== 0 || head.inList || head.defId !== null) {
      return false;
    }
    // 只有「起始行」以 `<table` 开头的 HTML 块才算（内核要求下一块是 Table 或 `<table` HTML 块）。
    if (head.htmlStart) return /^<table/i.test(head.content);
    if (head.html) return false;
    const delim = infos[j + 1];
    if (!delim || delim.skip || delim.code || delim.html || delim.quoteDepth !== 0 || delim.inList) {
      return false;
    }
    if (delim.defId !== null) return false;
    return isTableStart(head.content, delim.content);
  };

  for (let i = begin; i < lines.length; i++) {
    const info = infos[i];
    // HTML 块内的行不参与任何方言识别（内核的 HtmlBlock 内容不是 inline 节点），
    // 但仍要推进定义块 span（定义体内可包含 HTML 块）。
    if (info.skip || info.code || info.html) {
      if (info.defId !== null) {
        const prev = defBlocks.get(info.defId);
        if (prev) {
          prev.to = info.offset + info.raw.length;
          prev.bodyTo = prev.to;
        }
      }
      continue;
    }

    // —— 标题（ATX / Setext）——
    if (info.atx || info.setext) {
      const level = info.atx ? info.atx.level : (info.setext?.level ?? 1);
      const body = info.atx ? info.atx.body : (info.setext?.text ?? "");
      const noId = stripTrailingBlockId(body);
      const { inner } = splitTrailingAttrs(noId);
      const { unnumbered, secId } = inner ? parseSecAttrs(inner) : { unnumbered: false, secId: null };
      let number: string | null = null;
      if (!unnumbered && level <= 3) {
        counters[level - 1] += 1;
        for (let k = level; k < 3; k++) counters[k] = 0;
        number = formatNumber(counters, level);
      }
      // Setext 的块 span 含下划线行；编号插入点在内容行首（ATX 在 `#` 前缀后）
      const isSetext = !info.atx;
      const to = isSetext
        ? Math.min(text.length, info.offset + info.raw.length + 1 + (lines[i + 1]?.length ?? 0))
        : info.offset + info.raw.length;
      const hashPrefix = info.atx ? info.content.match(/^(#{1,6})[ \t]*/)?.[0].length ?? 0 : 0;
      headings.push({
        text: headingPlainText(body),
        level,
        secId,
        unnumbered,
        number,
        from: info.offset,
        to,
        numberAt: info.contentOffset + hashPrefix,
      });
    }

    // —— 表题注：`Table: … {#tbl:id}` 且下一非空行是真表格 ——
    if (
      !info.atx &&
      !info.setext &&
      !info.inSetext &&
      info.quoteDepth === 0 &&
      !info.inList &&
      info.defId === null &&
      !info.blank &&
      !info.paraOpenBefore &&
      info.content.startsWith("Table:")
    ) {
      const { before, inner } = splitTrailingAttrs(info.content.slice("Table:".length));
      let tblId: string | null = null;
      if (inner) {
        for (const tok of inner.split(/\s+/)) {
          const m = tok.match(TBL_ID);
          if (m) tblId = m[1];
        }
      }
      const caption = before.trim();
      if (tblId && caption && nextIsTable(i)) {
        tables.push({
          tblId,
          caption,
          number: tables.length + 1,
          from: info.offset,
          to: info.offset + info.raw.length,
        });
      }
    }

    // —— callout：引用块段落首行 ——
    if (info.quoteParaStart) {
      const m = CALLOUT_LINE.exec(info.content);
      if (m) {
        const title = m[2].trim();
        // 区域 = 本行起到连续非空引用行止（与内核「QuoteParagraph 连续块合并」同口径）
        let regionTo = info.offset + info.raw.length;
        let k = i + 1;
        // 注：相邻 callout 标记（无空行）**不会**产生两个 callout——quoteParaStart
        // 要求 `!paraOpenBefore`（dialect.ts:751-752），同段落内的后续行不是段落起点，
        // 第二行只是第一个 callout 的正文。不同段落由空行分隔，而空行已经会终止
        // 这里的延伸。所以不存在「两个 callout 区域重叠」的情形。
        while (k < lines.length && infos[k].quoteDepth > 0 && !infos[k].blank) {
          regionTo = infos[k].offset + infos[k].raw.length;
          k += 1;
        }
        callouts.push({
          type: m[1],
          title: title === "" ? null : title,
          known: (CALLOUT_TYPES as readonly string[]).includes(m[1]),
          from: info.offset,
          to: regionTo,
        });
      }
    }

    // —— 行内：图题注 / 交叉引用 / 脚注引用（行内代码已掩码）——
    const masked = maskInlineCode(info.rest, info.restOffset, codeRanges);
    for (const f of scanFigures(masked, info.rest)) {
      if (inMath(info.restOffset + f.from)) continue;
      figItems.push({
        figId: f.figId,
        caption: f.caption,
        src: f.src,
        defId: info.defId,
        from: info.restOffset + f.from,
        to: info.restOffset + f.to,
      });
    }
    for (const m of masked.matchAll(XREF)) {
      const index = m.index ?? 0;
      if (isEscaped(masked, index)) continue;
      const at = info.restOffset + index;
      if (inMath(at)) continue;
      xrefItems.push({
        kind: m[1] as "fig" | "tbl" | "sec",
        targetId: m[2],
        defId: info.defId,
        from: at,
        to: at + m[0].length,
      });
    }
    for (const m of masked.matchAll(FN_REF)) {
      const index = m.index ?? 0;
      if (isEscaped(masked, index)) continue;
      const at = info.restOffset + index;
      if (inMath(at)) continue;
      refItems.push({ label: m[1], defId: info.defId, from: at, to: at + m[0].length });
    }
    if (info.defLabel !== null && info.defId !== null) {
      defItems.push({
        label: info.defLabel,
        defId: info.defId,
        topLevel: info.quoteDepth === 0 && !info.inList,
      });
      // 定义块 span：首行记 bodyFrom（`[^label]: ` 之后），后续行持续延展 to
      const marker = info.content.match(/^\[\^[^\]]+\]:[ \t]*/);
      const bodyFrom = info.contentOffset + (marker ? marker[0].length : 0);
      const prev = defBlocks.get(info.defId);
      if (!prev) {
        defBlocks.set(info.defId, {
          label: info.defLabel,
          from: info.contentOffset,
          to: info.offset + info.raw.length,
          bodyFrom,
          bodyTo: info.offset + info.raw.length,
          quoteDepth: info.quoteDepth,
          indent: indentColumns(info.rest),
        });
      } else {
        prev.to = info.offset + info.raw.length;
        prev.bodyTo = prev.to;
      }
    } else if (info.defId !== null) {
      // 定义块续行：延展 span
      const prev = defBlocks.get(info.defId);
      if (prev) {
        prev.to = info.offset + info.raw.length;
        prev.bodyTo = prev.to;
      }
    }
  }

  // —— 脚注定义块活性：comrak 只为「被引用」的定义的块建 AST ——
  const defLabels = new Set<string>(defItems.map((d) => d.label));
  const liveIds = new Set<number>();
  for (let changed = true; changed; ) {
    changed = false;
    for (const r of refItems) {
      if (r.defId !== null && !liveIds.has(r.defId)) continue;
      for (const d of defItems) {
        if (d.label === r.label && !liveIds.has(d.defId)) {
          liveIds.add(d.defId);
          changed = true;
        }
      }
    }
  }

  const live = (defId: number | null): boolean => defId === null || liveIds.has(defId);

  // —— 表格块（S5）：GFM 表 = 表头+分隔行起的连续行样行；HTML 块 = `<table` 起的
  // 连续 html 行。只取顶层（引用块/列表项内的表不进组件，与题注紧邻口径一致）。——
  const tableBlocks: TableBlockDialect[] = [];
  for (let i = begin; i < lines.length; i++) {
    const info = infos[i];
    if (info.skip || info.code) continue;
    if (info.htmlStart && /^<table/i.test(info.content)) {
      // 终止空行虽被分类器标 html（供脚注定义块推进状态用），但不属于表块区间——
      // 否则块 to 吞掉一个换行，改写表块会吃掉其后的空行
      let endLine = i;
      while (
        endLine + 1 < lines.length &&
        infos[endLine + 1].html &&
        !infos[endLine + 1].blank
      ) {
        endLine += 1;
      }
      tableBlocks.push({
        kind: "html",
        from: info.offset,
        to: infos[endLine].offset + infos[endLine].raw.length,
      });
      i = endLine;
      continue;
    }
    if (info.html || info.blank || info.quoteDepth > 0 || info.inList || info.defId !== null) {
      continue;
    }
    const delim = infos[i + 1];
    if (!delim || delim.skip || delim.code || delim.html || delim.quoteDepth !== 0 || delim.inList) {
      continue;
    }
    if (delim.defId !== null || !isTableStart(info.content, delim.content)) continue;
    // GFM 行样行：非空、非其它块起点（表在空行或块级结构开始处终止）
    const rowish = (inf: LineInfo): boolean =>
      !inf.blank &&
      !inf.skip &&
      !inf.code &&
      !inf.html &&
      inf.quoteDepth === 0 &&
      !inf.inList &&
      inf.defId === null &&
      !inf.atx &&
      !inf.setext &&
      !inf.inSetext &&
      !inf.htmlStart &&
      !inf.inList &&
      !isThematicBreak(inf.content) &&
      matchListMarker(inf.content) === null;
    let endLine = i + 1;
    while (endLine + 1 < lines.length && rowish(infos[endLine + 1])) endLine += 1;
    tableBlocks.push({
      kind: "gfm",
      from: info.offset,
      to: infos[endLine].offset + infos[endLine].raw.length,
    });
    i = endLine;
  }

  const images: ImageDialect[] = figItems
    .filter((f) => live(f.defId))
    .map((f) => ({
      alt: f.caption,
      src: f.src,
      figId: f.figId,
      from: f.from,
      to: f.to,
    }));

  const figures: FigureDialect[] = figItems
    .filter((f) => live(f.defId) && f.figId !== null)
    .map((f, idx) => ({
      figId: f.figId as string,
      caption: f.caption,
      number: idx + 1,
      from: f.from,
      to: f.to,
    }));

  // —— 脚注编号：首次引用顺序（定义块内的引用不计号）——
  const labelNumbers = new Map<string, number>();
  let nextFn = 1;
  for (const r of refItems) {
    if (r.defId !== null) continue;
    if (!defLabels.has(r.label)) continue;
    if (!labelNumbers.has(r.label)) labelNumbers.set(r.label, nextFn++);
  }
  // 清单只收「内核能看见的定义」：顶层定义行（未被引用也在），或引用块/列表项内已被
  // 引用（comrak 才建 FootnoteDefinition 块）的定义。
  const countedLabels = new Set<string>();
  for (const d of defItems) {
    if (d.topLevel || liveIds.has(d.defId)) countedLabels.add(d.label);
  }
  const footnotes: FootnoteDialect[] = [...countedLabels]
    .sort(compareLabels)
    .map((label) => {
      const blk = [...defBlocks.values()].find((d) => d.label === label);
      return {
        label,
        number: labelNumbers.get(label) ?? null,
        from: blk?.from ?? 0,
        to: blk?.to ?? 0,
        bodyFrom: blk?.bodyFrom ?? 0,
        bodyTo: blk?.bodyTo ?? 0,
        quoteDepth: blk?.quoteDepth ?? 0,
        indent: blk?.indent ?? 0,
      };
    });

  // 脚注引用（渲染层放上标标记）：定义块内引用不计号、无定义的引用不识别（与内核同口径）
  const footnoteRefs: FootnoteRefDialect[] = refItems
    .filter((r) => r.defId === null && defLabels.has(r.label))
    .map((r) => ({
      label: r.label,
      number: labelNumbers.get(r.label) ?? null,
      from: r.from,
      to: r.to,
    }));

  // —— 交叉引用解析（重复 ID 取首个——与内核 or_insert 同口径）——
  const figMap = new Map<string, FigureDialect>();
  for (const f of figures) if (!figMap.has(f.figId)) figMap.set(f.figId, f);
  const tblMap = new Map<string, TableDialect>();
  for (const t of tables) if (!tblMap.has(t.tblId)) tblMap.set(t.tblId, t);
  const secMap = new Map<string, HeadingDialect>();
  for (const h of headings) if (h.secId && !secMap.has(h.secId)) secMap.set(h.secId, h);

  const crossrefs: CrossrefDialect[] = xrefItems
    .filter((x) => live(x.defId))
    .map((r) => {
      const hit =
        r.kind === "fig"
          ? figMap.get(r.targetId)
          : r.kind === "tbl"
            ? tblMap.get(r.targetId)
            : secMap.get(r.targetId);
      if (!hit)
        return {
          kind: r.kind,
          targetId: r.targetId,
          numberLabel: null,
          dangling: true,
          from: r.from,
          to: r.to,
        };
      const numberLabel =
        r.kind === "fig"
          ? `图 ${(hit as FigureDialect).number}`
          : r.kind === "tbl"
            ? `表 ${(hit as TableDialect).number}`
            : (hit as HeadingDialect).number; // `{-}` 目标为 null、非悬空
      return {
        kind: r.kind,
        targetId: r.targetId,
        numberLabel,
        dangling: false,
        from: r.from,
        to: r.to,
      };
    });

  return {
    headings,
    images,
    figures,
    tables,
    tableBlocks,
    callouts,
    footnotes,
    footnoteRefs,
    crossrefs,
    frontmatter,
    frontmatterUnclosed,
  };
}
