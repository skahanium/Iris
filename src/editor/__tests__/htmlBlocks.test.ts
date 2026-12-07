// HTML 注释折叠与原生 HTML 标注（v0.7.0 S3；spec §3.1 v0.43 / §2.7.1）。
//
// 此前 HTML 注释的显示在全部文档中零覆盖，也没有任何测试或视觉基线涉及
// `<!--`（mock 文档与 E1 vault 都不含注释），全绿门禁发现不了。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { afterEach, describe, expect, it } from "vitest";
import { htmlBlocksExtension } from "../htmlBlocks";
import { sourceMode } from "../blockIds";
import { preserveRaw } from "../linkDisplay";
import { dialectField } from "../dialectField";

const views: EditorView[] = [];

function mount(doc: string, opts: { source?: boolean; raw?: boolean } = {}): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        markdown(),
        dialectField,
        htmlBlocksExtension(),
        sourceMode.of(opts.source ?? false),
        preserveRaw.of(opts.raw ?? false),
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
    const inside = doc.indexOf("注释内容");
    expect(textAt(view, inside)).toContain("注释内容");
    expect(view.dom.querySelector(".cm-ink-comment-badge")).toBeNull();
  });

  it("源码模式一律原文（无徽记）", () => {
    const view = mount("<!-- 注释内容 -->\n", { source: true });
    const text = textOutside(view);
    expect(text).toContain("注释内容");
    expect(view.dom.querySelector(".cm-ink-comment-badge")).toBeNull();
  });

  it("preserveRaw 一律原文", () => {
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
    // 不执行、不渲染为真实元素
    expect(view.dom.querySelector("div.x")).toBeNull();
  });

  it("让位：HTML table 块交由表格组件，本层不标注", () => {
    const doc = '<table>\n  <tr><th>模型</th></tr>\n</table>\n';
    const view = mount(doc);
    expect(view.dom.querySelector(".cm-ink-html-label")).toBeNull();
    expect(view.dom.querySelector(".cm-ink-html")).toBeNull();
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
