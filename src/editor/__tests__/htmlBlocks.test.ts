// HTML 注释折叠与原生 HTML 标注（v0.7.0 S3；v0.7.1 S3 让位收窄；spec §3.1 v0.44）。
//
// 此前 HTML 注释的显示在全部文档中零覆盖，也没有任何测试或视觉基线涉及
// `<!--`（mock 文档与 E1 vault 都不含注释），全绿门禁发现不了。
// v0.7.1 起装**全栈**：让位判定读各层「当前实际替换的区间」，只装本层时那些访问器
// 返回空，测不到真实交互。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { htmlBlocksExtension } from "../htmlBlocks";
import { markerHideExtension } from "../markerHide";
import { frontmatterFoldExtension } from "../frontmatterFold";
import { linkDisplayExtension } from "../linkDisplay";
import { longformExtension } from "../longformDecor";
import { longformViewsExtension } from "../longformViews";
import { tableViewsExtension } from "../tableViews";
import { inkHighlighting, typography } from "../typography";
import { sourceMode } from "../blockIds";
import { invalidLinks, missingAssets, preserveRaw } from "../linkDisplay";

const views: EditorView[] = [];

function mount(doc: string, opts: { source?: boolean; raw?: boolean } = {}): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        markdown({ extensions: GFM }),
        linkDisplayExtension(),
        longformExtension(),
        longformViewsExtension(),
        tableViewsExtension(),
        typography,
        inkHighlighting,
        markerHideExtension(),
        htmlBlocksExtension(),
        frontmatterFoldExtension(),
        sourceMode.of(opts.source ?? false),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(opts.raw ?? false),
        EditorView.editable.of(true),
      ],
    }),
    parent,
  });
  views.push(view);
  return view;
}

function textOutside(view: EditorView): string {
  view.dispatch({ selection: { anchor: view.state.doc.length } });
  return view.dom.textContent ?? "";
}

function textAt(view: EditorView, anchor: number): string {
  view.dispatch({ selection: { anchor } });
  return view.dom.textContent ?? "";
}

afterEach(() => {
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.parentElement?.remove();
  }
});

describe("HTML 注释与原生 HTML", () => {
  it("块级注释折叠为徽记，正文不出现注释内容", () => {
    const view = mount("正文段落。\n\n<!-- 这是 HTML 注释 -->\n\n后续段落。\n");
    const text = textOutside(view);
    expect(text).not.toContain("这是 HTML 注释");
    expect(text).toContain("注释");
    expect(view.dom.querySelector(".cm-ink-comment-badge")).toBeTruthy();
  });

  it("光标进入注释区间时展开源码", () => {
    const doc = "正文。\n\n<!-- 注释内容 -->\n";
    const view = mount(doc);
    expect(textOutside(view)).not.toContain("注释内容");
    expect(textAt(view, doc.indexOf("注释内容"))).toContain("注释内容");
    expect(view.dom.querySelector(".cm-ink-comment-badge")).toBeNull();
  });

  it("HTML 块：源码模式一律原文（无徽记）", () => {
    const view = mount("<!-- 注释内容 -->\n", { source: true });
    expect(textOutside(view)).toContain("注释内容");
    expect(view.dom.querySelector(".cm-ink-comment-badge")).toBeNull();
  });

  it("HTML 块：preserveRaw 一律原文", () => {
    const view = mount("<!-- 注释内容 -->\n", { raw: true });
    expect(textOutside(view)).toContain("注释内容");
    expect(view.dom.querySelector(".cm-ink-comment-badge")).toBeNull();
  });

  it("行内注释折叠为行内徽记，不打断段落", () => {
    const view = mount("前文 <!-- 行内注释 --> 后文\n");
    const text = textOutside(view);
    expect(text).not.toContain("行内注释");
    expect(text).toContain("前文");
    expect(text).toContain("后文");
  });

  it("原生 HTML 块按原文显示并标注，不渲染为 DOM", () => {
    const view = mount('<div class="x">原文</div>\n');
    const text = textOutside(view);
    expect(text).toContain("<div");
    expect(text).toContain("原文");
    expect(view.dom.querySelector(".cm-ink-html-label")).toBeTruthy();
    expect(view.dom.querySelector(".cm-ink-html")).toBeTruthy();
    expect(view.dom.querySelector("div.x")).toBeNull();
  });

  it("让位：HTML table 块由表格组件整块替换，本层不标注", () => {
    const doc = "<table>\n  <tr><th>模型</th></tr>\n</table>\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-table")).toBeTruthy();
    expect(view.dom.querySelector(".cm-ink-html-label")).toBeNull();
    expect(view.dom.querySelector(".cm-ink-html")).toBeNull();
  });

  it("让位随选区变化：光标进入被替换区间后，区间内的注释恢复标注", () => {
    // 与 markerHide 同一根因：让位区间随选区变化，收集期过滤会让注释永远缺席。
    const doc = "<table>\n  <tr><td><!-- 表内注释 --></td></tr>\n</table>\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-table")).toBeTruthy();
    view.dispatch({ selection: { anchor: doc.indexOf("表内注释") } });
    expect(view.dom.textContent ?? "").toContain("表内注释");
  });

  it("相邻行内注释：点第二个徽记展开的是第二个（半开区间 + 优先精确 from）", () => {
    const doc = "x <!--a--><!--b--> y\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    const badges = view.dom.querySelectorAll(".cm-ink-comment-badge");
    expect(badges.length).toBe(2);
    badges[1].dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
    const head = view.state.selection.main.head;
    expect(head).toBeGreaterThanOrEqual(doc.indexOf("<!--b-->"));
    expect(head).toBeLessThan(doc.indexOf("<!--b-->") + 8);
  });

  it("注释块折叠不含换行：后一行保住段距类", () => {
    const view = mount("<!-- 注释 -->\n段落。\n");
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    const para = [...view.dom.querySelectorAll(".cm-line")].find((l) =>
      (l.textContent ?? "").includes("段落"),
    );
    expect(para?.className).toContain("cm-ink-para-end");
  });

  it("文档变更后重新识别注释", () => {
    const view = mount("正文。\n");
    view.dispatch({
      changes: { from: view.state.doc.length, insert: "\n<!-- 新注释 -->\n" },
    });
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.textContent ?? "").not.toContain("新注释");
    expect(view.dom.querySelector(".cm-ink-comment-badge")).toBeTruthy();
  });
});
