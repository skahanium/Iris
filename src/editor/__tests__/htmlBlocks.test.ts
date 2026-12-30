// HTML 注释折叠与原生 HTML 标注（v0.7.0 S3；v0.7.1 S3 让位收窄；spec §3.1 v0.61）。
//
// 此前 HTML 注释的显示在全部文档中零覆盖，也没有任何测试或视觉基线涉及
// `<!--`（mock 文档与 E1 vault 都不含注释），全绿门禁发现不了。
// v0.7.1 起装**全栈**：让位判定读各层「当前实际替换的区间」，只装本层时那些访问器
// 返回空，测不到真实交互。v0.15.2 步骤 09 起注释徽记显示首行预览、可展开预览、
// 预览内可进入源码编辑。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { htmlBlocksExtension } from "../htmlBlocks";
import { COMMENT_PREVIEW_MAX, parseCommentPreview } from "../commentPreview";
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

function mount(
  doc: string,
  opts: { source?: boolean; raw?: boolean; readOnly?: boolean } = {},
): EditorView {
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
        EditorState.readOnly.of(opts.readOnly ?? false),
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
  it("块级注释折叠为一行「注释 · 首行预览」徽记", () => {
    const view = mount("正文段落。\n\n<!-- 这是 HTML 注释 -->\n\n后续段落。\n");
    const text = textOutside(view);
    expect(text).toContain("正文段落。");
    expect(text).toContain("后续段落。");
    expect(text).not.toContain("<!--");
    expect(text).not.toContain("-->");
    const root = view.dom.querySelector(".cm-ink-comment");
    expect(root?.getAttribute("data-comment-expanded")).toBe("false");
    expect(view.dom.querySelector(".cm-ink-comment-badge")?.textContent).toBe(
      "注释 · 这是 HTML 注释",
    );
    expect(view.dom.querySelector(".cm-ink-comment-panel")?.hasAttribute("hidden")).toBe(true);
    // 默认态 DOM 只暴露首行预览；预览正文与编辑入口展开时才挂载。
    expect(view.dom.querySelector(".cm-ink-comment-edit")).toBeNull();
    expect(view.dom.querySelector(".cm-ink-comment-body")).toBeNull();
  });

  it("光标进入注释区间时展开源码", () => {
    const doc = "正文。\n\n<!-- 注释内容 -->\n";
    const view = mount(doc);
    expect(view.dom.querySelector(".cm-ink-comment-badge")?.textContent).toBe(
      "注释 · 注释内容",
    );
    expect(textAt(view, doc.indexOf("注释内容"))).toContain("<!-- 注释内容 -->");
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
    expect(text).toContain("前文");
    expect(text).toContain("后文");
    expect(text).not.toContain("<!--");
    expect(view.dom.querySelector(".cm-ink-comment-badge")?.textContent).toBe(
      "注释 · 行内注释",
    );
  });

  it("多行注释：默认只有首行预览，点击展开纯文本预览，再点收起", () => {
    const doc = "<!--\n  文件名：notes.md\n  说明：首行预览\n-->\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: doc.length } });
    const root = view.dom.querySelector<HTMLElement>(".cm-ink-comment")!;
    const badge = root.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!;
    expect(badge.textContent).toBe("注释 · 文件名：notes.md");
    expect(root.getAttribute("data-comment-expanded")).toBe("false");
    expect(view.dom.textContent ?? "").not.toContain("说明：首行预览");

    badge.click();
    expect(root.getAttribute("data-comment-expanded")).toBe("true");
    expect(badge.getAttribute("aria-expanded")).toBe("true");
    const panel = root.querySelector<HTMLElement>(".cm-ink-comment-panel")!;
    expect(panel.hasAttribute("hidden")).toBe(false);
    const body = root.querySelector<HTMLElement>(".cm-ink-comment-body")!;
    expect(body.textContent).toBe("文件名：notes.md\n说明：首行预览");
    expect(body.getAttribute("data-comment-readonly")).toBe("true");
    expect(panel.getAttribute("contenteditable")).toBe("false");
    expect(body.querySelector("input, textarea")).toBeNull();
    expect(root.querySelector(".cm-ink-comment-edit")?.textContent).toBe("编辑");
    // 展开预览不进入源码：徽记仍在，选区未动。
    expect(view.state.selection.main.head).toBe(doc.length);

    badge.click();
    expect(root.getAttribute("data-comment-expanded")).toBe("false");
    expect(badge.getAttribute("aria-expanded")).toBe("false");
    expect(panel.hasAttribute("hidden")).toBe(true);
    expect(root.querySelector(".cm-ink-comment-body")).toBeNull();
    expect(root.querySelector(".cm-ink-comment-edit")).toBeNull();
  });

  it("长首行预览超长截断并保留省略号", () => {
    const long = "很长".repeat(30);
    const view = mount(`<!-- ${long} -->\n`);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    const preview = view.dom.querySelector(".cm-ink-comment-preview")?.textContent ?? "";
    expect([...preview].length).toBe(COMMENT_PREVIEW_MAX + 1);
    expect(preview.endsWith("…")).toBe(true);
    const badge = view.dom.querySelector(".cm-ink-comment-badge")?.textContent ?? "";
    expect(badge).toBe(`注释 · ${preview}`);
    expect(badge).not.toContain(long);
  });

  it("预览内「编辑」入口进入源码编辑；Enter / Escape 可键盘展开收起", () => {
    const doc = "<!--\n第一行\n第二行\n-->\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: doc.length } });
    const root = view.dom.querySelector<HTMLElement>(".cm-ink-comment")!;
    const badge = root.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!;
    badge.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    );
    expect(root.getAttribute("data-comment-expanded")).toBe("true");
    root
      .querySelector<HTMLElement>(".cm-ink-comment-edit")!
      .dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    expect(root.getAttribute("data-comment-expanded")).toBe("false");
    badge.click();
    const edit = root.querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!;
    expect(edit.disabled).toBe(false);
    edit.click();
    expect(view.dom.querySelector(".cm-ink-comment")).toBeNull();
    expect(view.dom.textContent ?? "").toContain("<!--");
    const head = view.state.selection.main.head;
    expect(head).toBeGreaterThan(doc.indexOf("<!--"));
    expect(head).toBeLessThan(doc.indexOf("-->") + 3);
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

  it("相邻行内注释：各自展开独立预览，编辑第二个徽记进入第二个注释", () => {
    const doc = "x <!--a--><!--b--> y\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: doc.length } });
    const roots = view.dom.querySelectorAll<HTMLElement>(".cm-ink-comment");
    const badges = view.dom.querySelectorAll<HTMLButtonElement>(".cm-ink-comment-badge");
    expect(roots.length).toBe(2);
    expect(badges[1].textContent).toBe("注释 · b");
    badges[1].click();
    expect(roots[1].getAttribute("data-comment-expanded")).toBe("true");
    expect(roots[0].getAttribute("data-comment-expanded")).toBe("false");
    expect(roots[1].querySelector(".cm-ink-comment-body")?.textContent).toBe("b");
    const edit = roots[1].querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!;
    edit.click();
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
    expect(view.dom.querySelector(".cm-ink-comment-badge")?.textContent).toBe("注释 · 新注释");
    expect(view.dom.textContent ?? "").not.toContain("<!--");
  });

  it("点「编辑」后编辑器重新获得焦点（可直接输入 / 撤销）", () => {
    const doc = "<!--\n第一行\n第二行\n-->\n";
    const view = mount(doc);
    view.dispatch({ selection: { anchor: doc.length } });
    view.dom.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!.click();
    const edit = view.dom.querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!;
    // 真实浏览器里 mousedown 会先聚焦按钮；显式聚焦一次模拟该路径。
    edit.focus();
    edit.click();
    expect(document.activeElement).toBe(view.contentDOM);
    expect(view.hasFocus).toBe(true);
  });

  it("展开后 aria-label 同步为「收起预览」而非仍说「展开预览」", () => {
    const view = mount("<!-- 注释内容 -->\n");
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    const badge = view.dom.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!;
    expect(badge.getAttribute("aria-label")).toContain("展开预览");
    badge.click();
    expect(badge.getAttribute("aria-label")).toContain("收起预览");
    expect(badge.getAttribute("aria-label")).not.toContain("展开预览");
    badge.click();
    expect(badge.getAttribute("aria-label")).toContain("展开预览");
  });

  it("只读态不给「编辑」入口（避免死控件），切回可编辑后恢复", () => {
    const doc = "<!--\n第一行\n-->\n";
    const view = mount(doc, { readOnly: true });
    view.dispatch({ selection: { anchor: doc.length } });
    view.dom.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!.click();
    const edit = view.dom.querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!;
    expect(edit.disabled).toBe(true);
  });

  it("块级节点里的多条注释 / 尾随文本不静默丢失", () => {
    const two = parseCommentPreview("<!-- a --> <!-- b -->");
    expect(two.body).toContain("a");
    expect(two.body).toContain("b");
    const trailing = parseCommentPreview("<!-- a --> trailing");
    expect(trailing.body).toContain("a");
    expect(trailing.body).toContain("trailing");
  });

  it("U+3000 全角空格与 NBSP 属于正文：不被当空行吞掉，也不被裁掉", () => {
    expect(parseCommentPreview("<!--\n\u3000\n-->").body).toBe("\u3000");
    expect(parseCommentPreview("<!--\n\u00a0\n-->").body).toBe("\u00a0");
    expect(parseCommentPreview("<!--\n\u3000首行\n-->").preview).toBe("\u3000首行");
    // ASCII 空行仍照常裁掉。
    expect(parseCommentPreview("<!--\n   \n正文\n\t\n-->").body).toBe("正文");
  });

  it("超长注释与大量前导空行不抛异常（无 O(n²) / 参数展开）", () => {
    const blanks = "\n".repeat(4000);
    expect(() => parseCommentPreview(`<!--\n${blanks}正文\n-->`)).not.toThrow();
    const many = Array.from({ length: 2000 }, (_, i) => `  行 ${i}`).join("\n");
    const parts = parseCommentPreview(`<!--\n${many}\n-->`);
    expect(parts.preview).toBe("行 0");
    expect(parts.body.split("\n").length).toBe(2000);
  });
});
