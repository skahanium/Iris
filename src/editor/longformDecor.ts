// M3 S3：长文组件 CM6 装饰层——KaTeX 公式与 mermaid 围栏的 widget 渲染。
//
// 契约（spec §3.1 / §3.5，屏 9 基线）：
// - 标记显隐：光标/选区进入区间时显示源码，离开即渲染；
// - 源码模式（sourceMode）：一律原文；
// - 渲染失败就地显示源码 + 轻提示，不改写、不隔离（文件是真相）；
// - mermaid 懒渲染 + 同源缓存（renderMermaidSvg），与导出预渲染共用渲染器。
//
// 实现约束：CM6 规定 block 级替换装饰必须来自 StateField（不能来自
// ViewPlugin）——与 linkDisplay 同构。视口懒渲染由 CM6 承担（widget 的
// toDOM 仅对可见区间调用）；IME 组合期间靠 widget.eq() 保 DOM 稳定
// （区间未变不重建节点），组合结束后 docChanged 自然重算。

import { EditorState, StateField, type Extension } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  WidgetType,
  type DecorationSet,
} from "@codemirror/view";
import { sourceMode } from "./blockIds";
import { findLongformRanges, type LongformRange } from "./longform";
import { renderMathTex } from "./renderMath";
import { renderMermaidSvg } from "./renderMermaid";

class MathWidget extends WidgetType {
  constructor(
    readonly tex: string,
    readonly display: boolean,
  ) {
    super();
  }
  eq(other: MathWidget): boolean {
    return other.tex === this.tex && other.display === this.display;
  }
  toDOM(): HTMLElement {
    const el = document.createElement(this.display ? "div" : "span");
    el.className = this.display ? "cm-math-block" : "cm-math-inline";
    const r = renderMathTex(this.tex, this.display);
    if (r.ok) {
      el.innerHTML = r.html;
    } else {
      el.className += " cm-longform-error";
      el.textContent = this.display ? `$$${this.tex}$$` : `$${this.tex}$`;
      el.title = `公式解析失败：${r.message}`;
    }
    return el;
  }
}

class MermaidWidget extends WidgetType {
  constructor(readonly source: string) {
    super();
  }
  eq(other: MermaidWidget): boolean {
    return other.source === this.source;
  }
  toDOM(): HTMLElement {
    const box = document.createElement("div");
    box.className = "cm-mermaid";
    box.textContent = "渲染中…";
    void renderMermaidSvg(this.source).then((r) => {
      if (!box.isConnected) return;
      if (r.ok) {
        box.className = "cm-mermaid";
        box.innerHTML = r.svg;
        return;
      }
      // 失败显式：源码 + 轻提示（spec §3.1）
      box.className = "cm-mermaid cm-longform-error";
      const note = document.createElement("div");
      note.className = "cm-longform-error-note";
      note.textContent = `mermaid 渲染失败：${r.message}`;
      const pre = document.createElement("pre");
      pre.textContent = this.source;
      box.replaceChildren(note, pre);
    });
    return box;
  }
}

function widgetFor(r: LongformRange): WidgetType {
  return r.kind === "mermaid"
    ? new MermaidWidget(r.source)
    : new MathWidget(r.tex, r.kind !== "math-inline");
}

function buildDeco(state: EditorState): DecorationSet {
  if (state.facet(sourceMode)) return Decoration.none;
  const ranges = findLongformRanges(state.doc.toString());
  const sel = state.selection.main;
  const decos: Array<{ from: number; to: number; deco: Decoration }> = [];
  for (const r of ranges) {
    // 标记显隐：光标/选区进入区间 → 显示源码
    if (sel.from <= r.to && sel.to >= r.from) continue;
    decos.push({
      from: r.from,
      to: r.to,
      deco: Decoration.replace({
        widget: widgetFor(r),
        block: r.kind === "math-block" || r.kind === "mermaid",
      }),
    });
  }
  decos.sort((a, b) => a.from - b.from || a.to - b.to);
  return Decoration.set(decos.map((d) => d.deco.range(d.from, d.to)), true);
}

const longformField = StateField.define<DecorationSet>({
  create: buildDeco,
  update: (value, tr) => {
    const sourceToggled =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode);
    const selectionMoved = !tr.startState.selection.eq(tr.state.selection);
    return tr.docChanged || selectionMoved || sourceToggled
      ? buildDeco(tr.state)
      : value;
  },
});

/** 长文组件装饰扩展（DocEditor 装配）。 */
export function longformExtension(): Extension {
  return [
    longformField,
    EditorView.decorations.from(longformField, (deco) => deco),
  ];
}
