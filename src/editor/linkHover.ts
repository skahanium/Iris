// S4：块引用悬停卡 —— 悬停链接显示目标文档/块、快照与来源。只读，不改文档。

import { EditorView, hoverTooltip, type Tooltip } from "@codemirror/view";
import type { Extension } from "@codemirror/state";
import { linkViews } from "./linkViews";
import { editorModelOf } from "./dialectField";

/** IR 中来自 Lezer `Link` 节点的构造 id（Image 不算：旧实现只认 Link）。 */
const LINK_IDS: ReadonlySet<string> = new Set([
  "link_inline",
  "link_reference",
  "block_ref",
  "embed",
  "crossref",
  "footnote",
  // v0.12.14 / A50：自动链接没有 `linkViews` 条目（内核 links 索引只收文档链接），
  // 悬停卡直接用 IR payload 的规范化 URL。
  "autolink",
]);

/**
 * B2：悬停目标从 EditorModel 的 IR constructs 读（唯一一次 parse 的产物），不再
 * ensureSyntaxTree / gfmParser.parse。取包含 pos 的最内层 Link 构造（最大 start、
 * 同 start 取更小 end）。
 */
function linkRawAt(
  view: EditorView,
  pos: number,
): { raw: string; from: number; to: number; autolinkUrl: string | null } | null {
  const model = editorModelOf(view.state);
  let best: { from: number; to: number; url: string | null } | null = null;
  for (const c of model.syntax.constructs) {
    if (!LINK_IDS.has(c.id)) continue;
    const from = c.start_utf16;
    const to = c.end_utf16;
    if (pos < from || pos >= to) continue;
    if (!best || from > best.from || (from === best.from && to < best.to)) {
      best = {
        from,
        to,
        url: c.id === "autolink" && c.payload.type === "autolink" ? c.payload.url : null,
      };
    }
  }
  if (!best) return null;
  return {
    raw: model.raw.slice(best.from, best.to),
    from: best.from,
    to: best.to,
    autolinkUrl: best.url,
  };
}

/** 自动链接悬停卡：只有「外部链接 + 规范化 URL」两行（不承诺打开）。 */
export function autolinkCardDom(url: string): HTMLElement {
  const dom = document.createElement("div");
  dom.className = "cm-link-card";
  const head = document.createElement("div");
  head.className = "cm-link-card-title";
  head.textContent = "外部链接";
  dom.appendChild(head);
  const row = document.createElement("div");
  row.className = "cm-link-card-row";
  const label = document.createElement("span");
  label.className = "cm-link-card-label";
  label.textContent = "地址";
  const value = document.createElement("span");
  value.className = "cm-link-card-value";
  value.textContent = url;
  row.append(label, value);
  dom.appendChild(row);
  return dom;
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
  if (found.autolinkUrl !== null) {
    const url = found.autolinkUrl;
    return {
      pos: found.from,
      end: found.to,
      above: true,
      create: () => ({ dom: autolinkCardDom(url) }),
    };
  }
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
