// 表格单元格内联语法（v0.7.0 S5；spec §2.7.1「表格单元格内联子集」）。
//
// 子集：strong / em / 行内代码 / 删除线 / 链接。
// 块级构造（标题 / 列表 / 引用 / 代码块 / 公式）**不在**子集内：按原文显示并给显式提示，
// 不静默重写（沿用 §2.7「子集外构造拒绝改写」口径）。单元格内公式仍不渲染，但必须
// 显式提示而非静默显示源码。
//
// 用 `@lezer/markdown` 的解析器而不是正则：转义（`\*`）、嵌套、代码片段内的标记都由
// 同一套语法判定，与编辑器正文一致——不在两处各写一套语义。

import { GFM, parser as baseParser } from "@lezer/markdown";

/** 单元格解析器：CommonMark + GFM（删除线 / 任务列表 / 表格 / 自动链接）。 */
const cellParser = baseParser.configure([GFM]);

/** 块级构造：出现在单元格里即超出子集。 */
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
]);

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

function hasBlockNode(tree: ReturnType<typeof cellParser.parse>): boolean {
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

/** 实体解码（spec §2.7.1：实体按 §2.7 解码口径显示为字符）；未知实体保持原文。 */
export function decodeEntity(src: string): string {
  const named: Record<string, string> = {
    "&amp;": "&",
    "&lt;": "<",
    "&gt;": ">",
    "&quot;": '"',
    "&apos;": "'",
    "&nbsp;": "\u00a0",
  };
  if (named[src]) return named[src];
  const num = /^&#(x[0-9a-f]+|[0-9]+);$/i.exec(src);
  if (num) {
    const code = num[1].toLowerCase().startsWith("x")
      ? Number.parseInt(num[1].slice(1), 16)
      : Number.parseInt(num[1], 10);
    if (Number.isFinite(code) && code >= 0 && code <= 0x10ffff) {
      try {
        return String.fromCodePoint(code);
      } catch {
        return src;
      }
    }
  }
  return src;
}

function walk(
  node: ReturnType<typeof cellParser.parse>["topNode"],
  out: Node,
  text: string,
): void {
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
  const outOfSubset = hasBlockNode(tree) || FORMULA.test(text);
  if (outOfSubset) {
    out.appendChild(document.createTextNode(text));
    const hint = span("cm-ink-cell-hint");
    const formula = FORMULA.test(text);
    hint.textContent = formula ? "含公式（不渲染）" : "含块级构造（按原文显示）";
    hint.title = formula
      ? "单元格内公式不渲染：公式属块级构造，不在单元格内联子集内（spec §2.7.1）"
      : "单元格内联子集只含 strong / em / 行内代码 / 删除线 / 链接；块级构造按原文显示（spec §2.7.1）";
    out.appendChild(hint);
    return out;
  }
  walk(tree.topNode, out, text);
  return out;
}
