// 方言识别的文本级工具：属性块 / 行尾块 ID / 行内代码区间 / HTML 块定界 / frontmatter。
// 纯函数，不依赖 CM6；由 dialect.ts 门面 re-export，对外导出路径不变。

const ID_TOKEN = /^\^[a-z0-9]{5}$/;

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

/** ASCII 标点（CommonMark 反斜杠转义的作用域）。 */

/**
 * 行内代码掩码：等长空格替换，保留偏移以便回到原文取 alt/题注。
 *
 * 遵循 CommonMark：反斜杠转义的反引号不开启片段；N 个反引号开启、恰好 N 个反引号闭合
 * （长度不同的反引号串不是闭合串）；片段内的反斜杠是字面量。未闭合的开启串按字面量保留。
 */
/** 该位置是否被未转义的反斜杠转义（前面连续反斜杠为奇数）。 */
export function isEscaped(text: string, index: number): boolean {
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
export function maskInlineCode(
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
export function htmlBlockEnds(type: number, s: string): boolean {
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
