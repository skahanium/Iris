// v0.15.0 阶段 3：HTML 富文本 → Markdown 清洗（spec §3.1「粘贴」）。
//
// 只输出 CommonMark / GFM 可表达的结构：标题、段落、强调、删除线、行内代码、围栏代码、
// 引用、有序 / 无序 / 任务列表、链接、图片、表格、分隔线、硬换行。
// 样式属性、class / id、脚本、样式表、注释、未知标签一律丢弃（不产生裸 HTML）。
// 链接目标只允许安全协议（http / https / mailto）与相对路径；javascript:、data: 等
// 一律降级为纯文本，图片同理。

const IGNORED_TAGS: ReadonlySet<string> = new Set([
  "SCRIPT",
  "STYLE",
  "NOSCRIPT",
  "TEMPLATE",
  "HEAD",
  "META",
  "LINK",
  "TITLE",
  "IFRAME",
  "OBJECT",
  "EMBED",
  "CANVAS",
  "SVG",
]);

const BLOCK_TAGS: ReadonlySet<string> = new Set([
  "ADDRESS",
  "ARTICLE",
  "ASIDE",
  "BLOCKQUOTE",
  "CENTER",
  "DD",
  "DETAILS",
  "DIALOG",
  "DIV",
  "DL",
  "DT",
  "FIELDSET",
  "FIGCAPTION",
  "FIGURE",
  "FOOTER",
  "FORM",
  "H1",
  "H2",
  "H3",
  "H4",
  "H5",
  "H6",
  "HEADER",
  "HGROUP",
  "HR",
  "LI",
  "MAIN",
  "NAV",
  "OL",
  "P",
  "PRE",
  "SECTION",
  "SUMMARY",
  "TABLE",
  "UL",
]);

interface RenderContext {
  /** 表格单元格内：`<br>` 折成空格，内容不能跨行。 */
  inTable: boolean;
}

const DEFAULT_CTX: RenderContext = { inTable: false };

function collapseWhitespace(text: string): string {
  return text.replace(/\s+/g, " ");
}

/** 文本节点转义：反斜杠、行内标记字符与潜在 HTML 标签开头。 */
function escapeText(text: string): string {
  let out = "";
  for (const ch of text) {
    if (ch === "\\") out += "\\\\";
    else if ("`*_~[]".includes(ch)) out += "\\" + ch;
    else out += ch;
  }
  // `<tag>` 会被 CommonMark 当成原生 HTML 内联：只在 `<` 可能是标签开头时转义
  out = out.replace(/<(?=[A-Za-z/!?])/g, "\\<");
  return out;
}

/** 段落 / 行首防误判：转义行首的标题、引用、列表、分割线标记。 */
function escapeBlockStarts(markdown: string): string {
  return markdown
    .split("\n")
    .map((line) => {
      if (/^ {0,3}(#{1,6})([ \t]|$)/.test(line)) {
        return line.replace(/^( {0,3})(#+)/, "$1\\$2");
      }
      if (/^ {0,3}>/.test(line)) {
        return line.replace(/^( {0,3})>/, "$1\\>");
      }
      if (/^ {0,3}[-+*]([ \t]|$)/.test(line)) {
        return line.replace(/^( {0,3})([-+*])/, "$1\\$2");
      }
      if (/^ {0,3}\d{1,9}([.)])([ \t]|$)/.test(line)) {
        return line.replace(/^( {0,3}\d{1,9})([.)])/, "$1\\$2");
      }
      return line;
    })
    .join("\n");
}

/** 段落收尾：去首尾空白、收敛空白、转义行首块标记（硬换行用反斜杠表示，避免尾随空格被清理）。 */
function finalizeParagraph(text: string): string {
  const trimmed = text.trim();
  if (!trimmed) return "";
  const normalized = trimmed
    .replace(/[ \t]+/g, " ")
    .replace(/ ?\\\n ?/g, "\\\n");
  return escapeBlockStarts(normalized);
}

/** 去掉空白与控制字符并转小写，用于协议白名单判断（防 java\tscript: 之类混淆）。 */
function compactUrl(url: string): string {
  let out = "";
  for (const ch of url) {
    if (ch.charCodeAt(0) > 0x20) out += ch;
  }
  return out.toLowerCase();
}

/** 链接目标安全过滤：仅允许 http / https / mailto 与相对路径。 */
function sanitizeLinkHref(raw: string | null): string | null {
  if (raw === null) return null;
  const url = raw.trim();
  if (!url) return null;
  // 控制字符 / 空白混淆协议（如 java\tscript:）先归一后判断
  const compact = compactUrl(url);
  if (compact.startsWith("javascript:") || compact.startsWith("vbscript:") || compact.startsWith("data:") || compact.startsWith("file:")) {
    return null;
  }
  const scheme = /^([a-zA-Z][a-zA-Z0-9+.-]*):/.exec(compact);
  if (scheme && !["http", "https", "mailto"].includes(scheme[1])) return null;
  return url;
}

/** 图片目标安全过滤：http / https 与相对路径（不接受 data: / mailto:）。 */
function sanitizeImageSrc(raw: string | null): string | null {
  if (raw === null) return null;
  const url = raw.trim();
  if (!url) return null;
  const compact = compactUrl(url);
  if (compact.startsWith("data:") || compact.startsWith("javascript:") || compact.startsWith("vbscript:") || compact.startsWith("file:")) {
    return null;
  }
  const scheme = /^([a-zA-Z][a-zA-Z0-9+.-]*):/.exec(compact);
  if (scheme && !["http", "https"].includes(scheme[1])) return null;
  return url;
}

function formatDestination(url: string): string {
  if (/[\s()<>]/.test(url)) {
    return `<${url.replace(/</g, "%3C").replace(/>/g, "%3E")}>`;
  }
  return url;
}

function htmlLang(el: Element): string | null {
  const raw = el.getAttribute("data-lang") ?? el.getAttribute("lang") ?? "";
  const cls = el.getAttribute("class") ?? "";
  const fromClass =
    /(?:^|\s)(?:language|lang)-([A-Za-z0-9_+-]+)/.exec(cls)?.[1] ?? null;
  const lang = (fromClass ?? raw).trim();
  return /^[A-Za-z0-9_+-]+$/.test(lang) ? lang : null;
}

function longestBacktickRun(text: string): number {
  let longest = 0;
  for (const m of text.matchAll(/`+/g)) longest = Math.max(longest, m[0].length);
  return longest;
}

function renderInlineCode(code: string): string {
  if (!code) return "";
  const fence = "`".repeat(Math.max(1, longestBacktickRun(code) + 1));
  const needsPad = code.startsWith("`") || code.endsWith("`") || code.startsWith(" ") || code.endsWith(" ");
  return needsPad ? `${fence} ${code} ${fence}` : `${fence}${code}${fence}`;
}

function renderInlineChildren(el: Node, ctx: RenderContext): string {
  let out = "";
  for (const child of Array.from(el.childNodes)) out += renderInline(child, ctx);
  return out;
}

function renderInline(node: Node, ctx: RenderContext): string {
  if (node.nodeType === 3) {
    return escapeText(collapseWhitespace(node.textContent ?? ""));
  }
  if (node.nodeType !== 1) return "";
  const el = node as Element;
  const tag = el.tagName.toUpperCase();
  if (IGNORED_TAGS.has(tag)) return "";
  switch (tag) {
    case "BR":
      return ctx.inTable ? " " : "\\\n";
    case "STRONG":
    case "B": {
      const inner = renderInlineChildren(el, ctx).trim();
      return inner ? `**${inner}**` : "";
    }
    case "EM":
    case "I": {
      const inner = renderInlineChildren(el, ctx).trim();
      return inner ? `*${inner}*` : "";
    }
    case "DEL":
    case "S":
    case "STRIKE": {
      const inner = renderInlineChildren(el, ctx).trim();
      return inner ? `~~${inner}~~` : "";
    }
    case "CODE": {
      const code = (el.textContent ?? "").replace(/\r\n?/g, "\n").replace(/\n/g, " ");
      return renderInlineCode(code);
    }
    case "A": {
      const href = sanitizeLinkHref(el.getAttribute("href"));
      const inner = renderInlineChildren(el, ctx).trim();
      if (!href) return inner;
      const label = inner || escapeText(href);
      return `[${label}](${formatDestination(href)})`;
    }
    case "IMG": {
      const src = sanitizeImageSrc(el.getAttribute("src"));
      if (!src) return "";
      const alt = escapeText((el.getAttribute("alt") ?? "").replace(/\s+/g, " ").trim());
      return `![${alt}](${formatDestination(src)})`;
    }
    case "INPUT": {
      const type = (el.getAttribute("type") ?? "").toLowerCase();
      if (type !== "checkbox") return "";
      const checked = el.hasAttribute("checked");
      return checked ? "[x] " : "[ ] ";
    }
    case "HR":
      return "";
    default: {
      const inner = renderInlineChildren(el, ctx);
      return inner;
    }
  }
}

function renderInlines(nodes: Iterable<Node>, ctx: RenderContext): string {
  let out = "";
  for (const n of nodes) out += renderInline(n, ctx);
  return out;
}

function renderPre(el: Element): string {
  const codeEl = el.querySelector("code");
  const target = codeEl ?? el;
  const lang = htmlLang(el) ?? (codeEl ? htmlLang(codeEl) : null) ?? "";
  let text = target.textContent ?? "";
  text = text.replace(/\r\n?/g, "\n").replace(/\n$/, "");
  const fence = "`".repeat(Math.max(3, longestBacktickRun(text) + 1));
  return text.length
    ? `${fence}${lang}\n${text}\n${fence}`
    : `${fence}${lang}\n${fence}`;
}

function renderList(list: Element, ctx: RenderContext): string {
  const ordered = list.tagName.toUpperCase() === "OL";
  const startRaw = parseInt(list.getAttribute("start") ?? "", 10);
  let n = Number.isFinite(startRaw) ? startRaw : 1;
  const items: string[] = [];
  for (const child of Array.from(list.children)) {
    const tag = child.tagName.toUpperCase();
    if (tag === "UL" || tag === "OL") {
      const nested = renderList(child, ctx);
      if (items.length && nested) {
        items[items.length - 1] +=
          "\n" +
          nested
            .split("\n")
            .map((l) => (l ? "  " + l : l))
            .join("\n");
      }
      continue;
    }
    if (tag !== "LI") continue;
    if (ordered) {
      const valueAttr = parseInt(child.getAttribute("value") ?? "", 10);
      if (Number.isFinite(valueAttr)) n = valueAttr;
    }
    const marker = ordered ? `${n}. ` : "- ";
    if (ordered) n += 1;
    const item = renderListItem(child, marker, ctx);
    if (item) items.push(item);
  }
  return items.join("\n");
}

function renderListItem(li: Element, marker: string, ctx: RenderContext): string {
  const indent = " ".repeat(marker.length);
  const runs: string[] = [];
  const nested: string[] = [];
  let buf = "";

  const flush = () => {
    const s = finalizeParagraph(buf);
    if (s) runs.push(s);
    buf = "";
  };

  for (const child of Array.from(li.childNodes)) {
    if (child.nodeType === 3) {
      const text = collapseWhitespace(child.textContent ?? "");
      if (text.trim() !== "" || buf !== "") buf += escapeText(text);
      continue;
    }
    if (child.nodeType !== 1) continue;
    const el = child as Element;
    const tag = el.tagName.toUpperCase();
    if (IGNORED_TAGS.has(tag)) continue;
    if (tag === "UL" || tag === "OL") {
      flush();
      const t = renderList(el, ctx);
      if (t) nested.push(t);
      continue;
    }
    if (BLOCK_TAGS.has(tag) && tag !== "LI") {
      flush();
      const b = renderBlock(el, ctx);
      if (b) runs.push(b);
      continue;
    }
    buf += renderInline(el, ctx);
  }
  flush();

  if (runs.length === 0 && nested.length === 0) return marker.trimEnd();
  const first = runs.shift() ?? "";
  const out: string[] = [];
  if (first) {
    out.push(marker + first.replace(/\n(?=.)/g, "\n" + indent));
  } else {
    out.push(marker.trimEnd());
  }
  for (const r of runs) {
    out.push("\n\n" + indent + r.replace(/\n(?=.)/g, "\n" + indent));
  }
  for (const n of nested) {
    out.push(
      "\n" +
        n
          .split("\n")
          .map((l) => (l ? indent + l : l))
          .join("\n"),
    );
  }
  return out.join("");
}

function cellAlign(cell: Element): "left" | "right" | "center" | null {
  const raw = (cell.getAttribute("align") ?? cell.getAttribute("style") ?? "").toLowerCase();
  if (/text-align\s*:\s*center/.test(raw) || raw === "center") return "center";
  if (/text-align\s*:\s*right/.test(raw) || raw === "right") return "right";
  if (/text-align\s*:\s*left/.test(raw) || raw === "left") return "left";
  return null;
}

function renderTable(table: Element, ctx: RenderContext): string {
  const rows: Array<{ cells: string[]; aligns: Array<"left" | "right" | "center" | null> }> = [];
  const trs = Array.from(table.querySelectorAll("tr")).filter(
    (tr) => tr.closest("table") === table,
  );
  for (const tr of trs) {
    const cells = Array.from(tr.children).filter((c) =>
      ["TH", "TD"].includes(c.tagName.toUpperCase()),
    );
    if (cells.length === 0) continue;
    rows.push({
      cells: cells.map((c) =>
        renderInlines(Array.from(c.childNodes), { ...ctx, inTable: true })
          .replace(/\n+/g, " ")
          .trim(),
      ),
      aligns: cells.map((c) => cellAlign(c)),
    });
  }
  if (rows.length === 0) return "";
  const colCount = Math.max(...rows.map((r) => r.cells.length));
  if (colCount === 0) return "";
  const padRow = (cells: string[]) => {
    const out = cells.slice(0, colCount);
    while (out.length < colCount) out.push("");
    return out;
  };
  const cellText = (c: string) => c.replace(/\|/g, "\\|");
  const line = (cells: string[]) =>
    `| ${padRow(cells).map(cellText).join(" | ")} |`;
  const header = rows[0];
  const separators = Array.from({ length: colCount }, (_, i) => {
    const a = header.aligns[i] ?? null;
    if (a === "center") return ":---:";
    if (a === "right") return "---:";
    if (a === "left") return ":---";
    return "---";
  });
  const lines = [line(header.cells), `| ${separators.join(" | ")} |`];
  for (const row of rows.slice(1)) lines.push(line(row.cells));
  return lines.join("\n");
}

function renderFlow(nodes: Iterable<Node>, ctx: RenderContext): string {
  const blocks: string[] = [];
  let inlineBuf = "";
  const flush = () => {
    const t = finalizeParagraph(inlineBuf);
    if (t) blocks.push(t);
    inlineBuf = "";
  };
  for (const node of Array.from(nodes)) {
    if (node.nodeType === 3) {
      const text = collapseWhitespace(node.textContent ?? "");
      if (text.trim() === "" && inlineBuf === "") continue;
      inlineBuf += escapeText(text);
      continue;
    }
    if (node.nodeType !== 1) continue;
    const el = node as Element;
    const tag = el.tagName.toUpperCase();
    if (IGNORED_TAGS.has(tag)) continue;
    if (BLOCK_TAGS.has(tag)) {
      flush();
      const block = renderBlock(el, ctx);
      if (block.trim()) blocks.push(block);
    } else {
      inlineBuf += renderInline(el, ctx);
    }
  }
  flush();
  return blocks.join("\n\n");
}

function renderBlock(el: Element, ctx: RenderContext): string {
  const tag = el.tagName.toUpperCase();
  if (IGNORED_TAGS.has(tag)) return "";
  if (/^H[1-6]$/.test(tag)) {
    const level = Number(tag.slice(1));
    const content = renderInlines(Array.from(el.childNodes), ctx).trim();
    if (!content) return "";
    return `${"#".repeat(level)} ${content}`;
  }
  switch (tag) {
    case "P": {
      return finalizeParagraph(renderInlines(Array.from(el.childNodes), ctx));
    }
    case "HR":
      return "---";
    case "PRE":
      return renderPre(el);
    case "BLOCKQUOTE": {
      const inner = renderFlow(el.childNodes, ctx);
      if (!inner) return "";
      return inner
        .split("\n")
        .map((l) => (l ? `> ${l}` : ">"))
        .join("\n");
    }
    case "UL":
    case "OL":
      return renderList(el, ctx);
    case "LI":
      return renderListItem(el, "- ", ctx);
    case "TABLE":
      return renderTable(el, ctx);
    default: {
      const inner = renderFlow(el.childNodes, ctx);
      return inner;
    }
  }
}

/**
 * 把剪贴板 HTML 清洗为 CommonMark / GFM 文本。
 *
 * 空串返回 `""`（调用方据此回退到纯文本粘贴）；输出不含裸 HTML、样式属性与脚本。
 */
export function htmlToMarkdown(html: string): string {
  if (!html || !html.trim()) return "";
  const parser = new DOMParser();
  const doc = parser.parseFromString(html, "text/html");
  const body = doc.body;
  if (!body) return "";
  const out = renderFlow(body.childNodes, DEFAULT_CTX);
  // 收敛多余空行（块之间固定一个空行）
  return out.replace(/\n{3,}/g, "\n\n").trim();
}
