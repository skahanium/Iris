// 方言识别的块级扫描：行分类（围栏 / 缩进代码 / HTML 块 / 引用 / 列表 / 脚注定义 / Setext）、
// 图题注扫描、行形判据。纯函数，不依赖 CM6；由 dialect.ts 门面 re-export。

import { htmlBlockEnds, htmlBlockStartType, isEscaped } from "./dialectText";
import { tableUnderlineAt } from "./tableUnderline";

const FIG_ID = /^#fig:([A-Za-z0-9_-]+)$/;
const DEF_LINE = /^\[\^([^[\]]+)\]:/;

export function indentColumns(s: string): number {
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

export function isThematicBreak(content: string): boolean {
  return /^([-*_])([ \t]*\1){2,}[ \t]*$/.test(content);
}

function isSetextUnderline(content: string): 1 | 2 | null {
  if (/^=+[ \t]*$/.test(content)) return 1;
  if (/^-+[ \t]*$/.test(content)) return 2;
  return null;
}

/** 列表项标记：返回标记长度与其后空白列数（无内容时按 1 列计）。 */
export function matchListMarker(content: string): { len: number; spaces: number; rest: string } | null {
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
export function isTableStart(header: string, delimiter: string): boolean {
  const h = splitRowCells(header);
  const d = splitRowCells(delimiter);
  if (!h || !d || h.length !== d.length) return false;
  return d.every((c) => /^:?-+:?$/.test(c.trim()));
}

/** 扫 `![alt](src){#fig:id}`：alt/属性块取源码原文，属性块内允许其它 token。 */
export function scanFigures(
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
export function compareLabels(a: string, b: string): number {
  const ca = Array.from(a);
  const cb = Array.from(b);
  for (let i = 0; i < Math.min(ca.length, cb.length); i++) {
    const x = ca[i].codePointAt(0) ?? 0;
    const y = cb[i].codePointAt(0) ?? 0;
    if (x !== y) return x - y;
  }
  return ca.length - cb.length;
}

export interface LineInfo {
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
export function classifyLines(lines: string[], begin: number): LineInfo[] {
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
