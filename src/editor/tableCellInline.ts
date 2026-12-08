// 表格单元格内联语法（v0.7.0 S5；v0.7.1 S7 收口；spec §2.7.1「表格单元格内联子集」）。
//
// 子集：strong / em / 行内代码 / 删除线 / 链接。
// **子集外构造**（标题 / 列表 / 引用 / 代码块 / 表格 / 图片 / 行内 HTML / 引用式链接 /
// 公式）一律**原文 + 显式提示**，不静默改写（沿用 §2.7「子集外构造拒绝改写」口径）；
// 单元格内公式仍不渲染，但必须显式提示而非静默显示源码。
// 单元格内**注释**按「不进入正文呈现」折叠为徽记（spec §3.1 v0.44）。
//
// 用 `@lezer/markdown` 的解析器而不是正则：转义（`\*`）、嵌套、代码片段内的标记都由
// 同一套语法判定，与编辑器正文一致——不在两处各写一套语义。公式判定同样走语法树：
// 行内代码与转义里的 `$` 不算公式（v0.7.0 用纯文本正则，`` `$x$` `` 与 `\$5 到 \$10`
// 会被误判）。

import { GFM, parser as baseParser } from "@lezer/markdown";

/** 单元格解析器：CommonMark + GFM（删除线 / 任务列表 / 表格 / 自动链接）。 */
const cellParser = baseParser.configure([GFM]);

type CellTree = ReturnType<typeof cellParser.parse>;

/** 子集外构造：出现即整格按原文显示 + 显式提示。 */
const BLOCK_NAMES: ReadonlySet<string> = new Set([
  "ATXHeading1",
  "ATXHeading2",
  "ATXHeading3",
  "ATXHeading4",
  "ATXHeading5",
  "ATXHeading6",
  "SetextHeading1",
  "SetextHeading2",
  "Blockquote",
  "BulletList",
  "OrderedList",
  "ListItem",
  "FencedCode",
  "CodeBlock",
  "Table",
  "HorizontalRule",
  "HTMLBlock",
  "HTMLTag",
  "Image",
]);

/** 注释：单元格内同样「不进入正文呈现」，折叠为徽记。 */
const COMMENT_NAMES: ReadonlySet<string> = new Set(["Comment", "CommentBlock"]);

/** 语法标记节点：渲染时跳过（标记本身不进入单元格呈现）。 */
const MARK_NAMES: ReadonlySet<string> = new Set([
  "EmphasisMark",
  "CodeMark",
  "StrikethroughMark",
  "LinkMark",
  "HeaderMark",
  "QuoteMark",
  "ListMark",
]);

/** 公式（含行内与块级）：单元格内不渲染，但必须显式提示。 */
const FORMULA = /\${1,2}[^$\n]+\${1,2}/;

function span(className: string): HTMLElement {
  const el = document.createElement("span");
  el.className = className;
  return el;
}

function linkParts(src: string): { label: string; target: string } | null {
  const wiki = /^\[\[(.+)\]\]$/.exec(src);
  if (wiki) return { label: wiki[1], target: wiki[1] };
  const md = /^\[([^\]]*)\]\(([^)]*)\)$/.exec(src);
  if (md) return { label: md[1], target: md[2] };
  const auto = /^<([^>]+)>$/.exec(src);
  if (auto) return { label: auto[1], target: auto[1] };
  // 退化：`[[双链]]` 的 Link 节点范围可能只覆盖内层 `[双链]`，至少把方括号剥掉。
  const bare = /^\[+([^\]]*)\]+$/.exec(src);
  if (bare) return { label: bare[1], target: bare[1] };
  return null;
}

function hasBlockNode(tree: CellTree): boolean {
  let found = false;
  tree.iterate({
    enter: (ref) => {
      if (BLOCK_NAMES.has(ref.name)) {
        found = true;
        return false;
      }
      return undefined;
    },
  });
  return found;
}

/** 引用式链接（`[t][r]` 等）无法在单元格内解析目标：按子集外处理。 */
function hasUnsupportedLink(tree: CellTree, text: string): boolean {
  let found = false;
  tree.iterate({
    enter: (ref) => {
      if (ref.name !== "Link" && ref.name !== "Autolink") return undefined;
      if (linkParts(text.slice(ref.from, ref.to)) === null) {
        found = true;
        return false;
      }
      return undefined;
    },
  });
  return found;
}

/** 把行内代码与转义区间掩码成空格，再判公式——`` `$x$` `` 与 `\$5 到 \$10` 不算。 */
function maskedForFormula(tree: CellTree, text: string): string {
  const chars = [...text];
  tree.iterate({
    enter: (ref) => {
      if (ref.name !== "InlineCode" && ref.name !== "Escape") return undefined;
      for (let i = ref.from; i < ref.to && i < chars.length; i += 1) chars[i] = " ";
      return false;
    },
  });
  return chars.join("");
}

/**
 * 实体解码（spec §2.7.1：实体按 §2.7 解码口径显示为字符）；未知 / 非法实体保持原文。
 *
 * 命名实体用 `textarea` 解码（不解析元素、不执行脚本，覆盖完整 HTML5 实体表）；
 * 数值实体显式校验并**拒绝 0（NUL）、孤立代理项与越界码点**——这些字符写进 DOM 会
 * 破坏文本层（v0.7.0 只解 6 个命名实体，且 `&#0;` 会产出 NUL）。
 */
export function decodeEntity(src: string): string {
  const num = /^&#(x[0-9a-f]+|[0-9]+);$/i.exec(src);
  if (num) {
    const raw = num[1];
    const code = raw.toLowerCase().startsWith("x")
      ? Number.parseInt(raw.slice(1), 16)
      : Number.parseInt(raw, 10);
    if (!Number.isFinite(code) || code <= 0 || code > 0x10ffff) return src;
    if (code >= 0xd800 && code <= 0xdfff) return src; // 孤立代理项
    try {
      return String.fromCodePoint(code);
    } catch {
      return src;
    }
  }
  if (/^&[a-z][a-z0-9]*;$/i.test(src)) {
    const el = document.createElement("textarea");
    el.innerHTML = src;
    const decoded = el.value;
    return decoded.length > 0 ? decoded : src;
  }
  return src;
}

function walk(node: CellTree["topNode"], out: Node, text: string): void {
  // Lezer 的文本不是节点：相邻子节点之间的间隙与尾部文本要按位置补出来。
  let pos = node.from;
  const emitGap = (to: number): void => {
    if (to > pos) out.appendChild(document.createTextNode(text.slice(pos, to)));
    pos = to;
  };
  for (let child = node.firstChild; child; child = child.nextSibling) {
    emitGap(child.from);
    const name = child.name;
    if (MARK_NAMES.has(name)) {
      pos = child.to;
      continue;
    }
    if (COMMENT_NAMES.has(name)) {
      const badge = span("cm-ink-comment-badge");
      badge.textContent = "注释";
      badge.title = "HTML 注释：不进入正文呈现，导出不含";
      out.appendChild(badge);
      pos = child.to;
      continue;
    }
    if (name === "StrongEmphasis" || name === "Emphasis" || name === "Strikethrough") {
      const cls =
        name === "StrongEmphasis"
          ? "cm-ink-strong"
          : name === "Emphasis"
            ? "cm-ink-em"
            : "cm-ink-strike";
      const el = span(cls);
      walk(child, el, text);
      out.appendChild(el);
      pos = child.to;
      continue;
    }
    if (name === "InlineCode") {
      const el = span("cm-ink-inline-code");
      el.textContent = text.slice(child.from, child.to).replace(/^`+|`+$/g, "");
      out.appendChild(el);
      pos = child.to;
      continue;
    }
    if (name === "Link" || name === "Autolink") {
      const src = text.slice(child.from, child.to);
      const parts = linkParts(src);
      const el = span("cm-ink-cell-link");
      el.textContent = parts ? parts.label : src;
      if (parts) el.title = parts.target;
      out.appendChild(el);
      pos = child.to;
      continue;
    }
    if (name === "Entity") {
      out.appendChild(document.createTextNode(decodeEntity(text.slice(child.from, child.to))));
      pos = child.to;
      continue;
    }
    if (child.firstChild) {
      walk(child, out, text);
      pos = child.to;
      continue;
    }
    // 叶子（含 Escape：转义符按契约保持可见）
    out.appendChild(document.createTextNode(text.slice(child.from, child.to)));
    pos = child.to;
  }
  emitGap(node.to);
}

/**
 * 渲染单元格文本为 DOM 片段。
 * 子集内：标记不进入呈现，文字带对应样式；子集外：原文 + 显式提示徽记。
 */
export function renderCellInline(text: string): DocumentFragment {
  const out = document.createDocumentFragment();
  const tree = cellParser.parse(text);
  const formula = FORMULA.test(maskedForFormula(tree, text));
  const outOfSubset = formula || hasBlockNode(tree) || hasUnsupportedLink(tree, text);
  if (outOfSubset) {
    out.appendChild(document.createTextNode(text));
    const hint = span("cm-ink-cell-hint");
    hint.textContent = formula ? "含公式（不渲染）" : "含子集外构造（按原文显示）";
    hint.title = formula
      ? "单元格内公式不渲染：公式属块级构造，不在单元格内联子集内（spec §2.7.1）"
      : "单元格内联子集只含 strong / em / 行内代码 / 删除线 / 链接；图片 / 行内 HTML / 引用式链接 / 块级构造按原文显示（spec §2.7.1）";
    out.appendChild(hint);
    return out;
  }
  walk(tree.topNode, out, text);
  return out;
}
