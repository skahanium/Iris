// `iris` 查询块的编辑器呈现（v0.12.14 / B6a；spec §2.6 三形态 + §2.7.2 围栏渲染器注册表）。
//
// 视图打开时由 ViewPane 用查询结果替代正文（§2.6）；**编辑器里**（编辑视图源码 / 普通笔记
// 里恰好有一个顶层 `iris` 围栏）本层把围栏折叠为一行摘要，与长文组件同构：
// - 光标/选区与区间**严格重叠**时显示源码，离开即折叠（边界不算进入）；
// - 源码模式（sourceMode）与索引不可用逃生舱（preserveRaw）一律原文；
// - 不执行查询、不改文档字节；多个 / 缺 `iris` 块时 IR 不产 construct → 保持普通代码块
//   （结构化错误由视图模式显示，编辑器不猜）。
//
// 实现约束与 longformDecor 同构：block 级替换装饰必须来自 StateField。

import { replacedRangesOf, type Span } from "./replacedRanges";
import { EditorState, StateField, type Extension, type Range } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { sourceMode } from "./blockIds";
import { preserveRaw } from "./linkDisplay";
import { editorModelField, editorModelOf } from "./editorModel";

/** 一行摘要：`where: … · sort: …`（与 ViewPane 的摘要同口径），过长截断。 */
export function irisSummary(query: string): string {
  const text = query
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .join(" · ");
  if (!text) return "（空查询）";
  return text.length > 120 ? `${text.slice(0, 117)}…` : text;
}

class IrisQueryWidget extends WidgetType {
  constructor(readonly query: string) {
    super();
  }
  eq(other: IrisQueryWidget): boolean {
    return other instanceof IrisQueryWidget && other.query === this.query;
  }
  ignoreEvent(event: Event): boolean {
    return event.type !== "mousedown";
  }
  toDOM(): HTMLElement {
    const box = document.createElement("div");
    box.className = "cm-iris-query";
    box.dataset.fenceRenderer = "iris";
    const title = document.createElement("span");
    title.className = "cm-iris-query-title";
    title.textContent = "视图查询块";
    const summary = document.createElement("span");
    summary.className = "cm-iris-query-summary";
    summary.textContent = irisSummary(this.query);
    box.append(title, summary);
    return box;
  }
}

type IrisBlockState = { decos: DecorationSet };

function build(state: EditorState): IrisBlockState {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { decos: Decoration.none };
  }
  const model = editorModelOf(state);
  const sel = state.selection.main;
  const decos: Array<Range<Decoration>> = [];
  for (const c of model.syntax.constructs) {
    if (c.id !== "iris_query_block" || c.payload.type !== "iris_query") continue;
    const from = c.start_utf16;
    const to = c.end_utf16;
    // 标记显隐：严格重叠才算「进入」——光标紧贴区间边界不塌陷（与长文组件同口径）。
    if (sel.from < to && sel.to > from) continue;
    // block widget 吸附到整行，避免前导/尾随空白多渲染一条空行。
    const blockFrom = state.doc.lineAt(from).from;
    const blockTo = state.doc.lineAt(to).to;
    decos.push(
      Decoration.replace({ widget: new IrisQueryWidget(c.payload.query), block: true }).range(
        blockFrom,
        blockTo,
      ),
    );
  }
  return { decos: Decoration.set(decos, true) };
}

const irisBlockField = StateField.define<IrisBlockState>({
  create: (state) => build(state),
  update: (value, tr) => {
    const facetChanged =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw);
    if (
      tr.docChanged ||
      facetChanged ||
      !tr.startState.selection.eq(tr.state.selection)
    ) {
      return build(tr.state);
    }
    return value;
  },
});

/** `iris` 围栏渲染扩展（DocEditor 装配）。 */
export function irisBlockExtension(): Extension {
  return [
    editorModelField,
    irisBlockField,
    EditorView.decorations.from(irisBlockField, (value) => value.decos),
  ];
}

/** 本层当前**实际替换**的区间（供 markerHide / htmlBlocks 让位）。 */
export function irisBlockReplacedRanges(state: EditorState): Span[] {
  const v = state.field(irisBlockField, false);
  return v ? replacedRangesOf(v.decos, state.doc.length) : [];
}
