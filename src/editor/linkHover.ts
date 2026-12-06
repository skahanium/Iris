// S4：块引用悬停卡 —— 悬停链接显示目标文档/块、快照与来源。只读，不改文档。

import { EditorView, hoverTooltip, type Tooltip } from "@codemirror/view";
import type { Extension } from "@codemirror/state";
import { ensureSyntaxTree } from "@codemirror/language";
import { markdownLanguage } from "@codemirror/lang-markdown";
import { linkViews } from "./linkViews";

type SyntaxChainNode = { name: string; from: number; to: number; parent: SyntaxChainNode | null };

/**
 * v0.6.0 S8：优先用 CM6 的增量树（`ensureSyntaxTree`）——`pos` 是悬停点，
 * 增量树通常已覆盖；`ensureSyntaxTree` 保证覆盖到 pos，超时回退全文档解析。
 * 不用裸 `syntaxTree`：它可能返回部分树，pos 落在未解析区时拿不到 Link 节点。
 */
function linkRawAt(view: EditorView, pos: number): { raw: string; from: number; to: number } | null {
  const text = view.state.doc.toString();
  const tree =
    ensureSyntaxTree(view.state, pos, 50) ??
    markdownLanguage.parser.parse(text);
  let node = tree.resolveInner(pos, -1) as unknown as SyntaxChainNode | null;
  while (node) {
    if (node.name === "Link") {
      return { raw: text.slice(node.from, node.to), from: node.from, to: node.to };
    }
    node = node.parent;
  }
  return null;
}

/** 悬停卡 DOM（可单测）：目标文档/块、快照、来源；悬空补标记。 */
export function linkCardDom(info: {
  title: string;
  snapshot: string;
  targetDoc: string | null;
  targetBlock: string | null;
  sourceDoc: string;
  sourceBlock: string;
  sourceTitle: string;
  status: string;
}): HTMLElement {
  const dom = document.createElement("div");
  dom.className = "cm-link-card";
  const head = document.createElement("div");
  head.className = "cm-link-card-title";
  head.textContent = info.title || info.targetDoc || "目标";
  dom.appendChild(head);
  const rows: Array<[string, string]> = [
    ["目标", info.targetBlock ? `${info.targetDoc ?? ""} ^${info.targetBlock}` : info.targetDoc ?? "—"],
    ["快照", info.snapshot || "—"],
    ["来源", `见《${info.sourceTitle || info.sourceDoc}》${info.sourceBlock ? ` ${info.sourceBlock}` : ""}`],
  ];
  for (const [label, value] of rows) {
    const row = document.createElement("div");
    row.className = "cm-link-card-row";
    const l = document.createElement("span");
    l.className = "cm-link-card-label";
    l.textContent = label;
    const v = document.createElement("span");
    v.className = "cm-link-card-value";
    v.textContent = value;
    row.append(l, v);
    dom.appendChild(row);
  }
  if (info.status === "dangling") {
    const note = document.createElement("div");
    note.className = "cm-link-card-dangling";
    note.textContent = "目标已删除，显示历史快照";
    dom.appendChild(note);
  }
  return dom;
}

function card(view: EditorView, pos: number): Tooltip | null {
  const found = linkRawAt(view, pos);
  if (!found) return null;
  const info = view.state.facet(linkViews).get(found.raw);
  if (!info) return null;
  return {
    pos: found.from,
    end: found.to,
    above: true,
    create: () => ({ dom: linkCardDom(info) }),
  };
}

/** 悬停卡扩展：目标文档/块、快照、来源（S4 §4.2）。 */
export function linkHoverExtension(): Extension {
  return hoverTooltip((view, pos) => card(view, pos), { hoverTime: 120 });
}
