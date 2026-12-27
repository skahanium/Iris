// 阶段 2 渲染与选区探针（v0.15.0；spec §3.1「范围选区不展开沿途标记」、§3.5「块距 / 块分隔」）。
//
// 覆盖：M-05 / M-06（跨选冻结）、M-08（全块级块底距）、M-11（容器内探测与多行 Setext）、
// M-12（围栏去正则化）、M-14（空 ATX 标题可编辑）、M-15（链接 label 跳过 code span）、
// M-16（Setext 不重复 replace、块公式源码屏蔽）。
//
// 断言的是**行为**：哪一行拿到哪个类、哪些区间被替换、光标能不能进——jsdom 没有布局，
// 真实高度与几何由视觉回归与真机验收覆盖（scripts/visual-regression）。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { cursorCharRight } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { markerHideExtension, markerReplacedRanges } from "../markerHide";
import { htmlBlocksExtension } from "../htmlBlocks";
import { frontmatterFoldExtension } from "../frontmatterFold";
import { linkDisplayExtension } from "../linkDisplay";
import { longformExtension } from "../longformDecor";
import { longformViewsExtension } from "../longformViews";
import { tableViewsExtension } from "../tableViews";
import { inkHighlighting, typography } from "../typography";
import { blockIdExtension, sourceMode } from "../blockIds";
import { invalidLinks, missingAssets, preserveRaw } from "../linkDisplay";
import { selectionFreezeExtension, setDraggingEffect } from "../selectionFreeze";

const views: EditorView[] = [];

function mount(doc: string): EditorView {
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
        blockIdExtension(),
        selectionFreezeExtension,
        sourceMode.of(false),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(false),
        EditorView.editable.of(true),
      ],
    }),
    parent,
  });
  views.push(view);
  return view;
}

afterEach(() => {
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.parentElement?.remove();
  }
});

/** 第 n 行（1 起）的 class 列表。 */
function lineClasses(view: EditorView, n: number): string[] {
  const el = view.dom.querySelectorAll<HTMLElement>(".cm-line")[n - 1];
  expect(el, `第 ${n} 行应渲染`).toBeTruthy();
  return [...el.classList];
}

function lineStyle(view: EditorView, n: number, prop: string): string {
  const el = view.dom.querySelectorAll<HTMLElement>(".cm-line")[n - 1];
  return el.style.getPropertyValue(prop);
}

/**
 * 按文本定位行元素：围栏开闭行被 markerHide 整行折叠（block replace）后**不出现在 DOM**，
 * `.cm-line` 的下标不再等于文档行号，按文本找更稳。
 */
function classesByText(view: EditorView, text: string): string[] {
  const els = [...view.dom.querySelectorAll<HTMLElement>(".cm-line")];
  const el = els.find((e) => (e.textContent ?? "").includes(text));
  expect(el, `应渲染包含「${text}」的行`).toBeTruthy();
  return [...(el as HTMLElement).classList];
}

function select(view: EditorView, from: number, to: number): void {
  view.dispatch({ selection: { anchor: from, head: to } });
}

function contentText(view: EditorView): string {
  return view.dom.querySelector(".cm-content")?.textContent ?? "";
}

describe("跨选冻结（M-05 / M-06）", () => {
  it("跨结构的非空选区不展开沿途标记", () => {
    const view = mount("**甲** 与 **乙**");
    select(view, 0, view.state.doc.length);
    expect(contentText(view)).not.toContain("**");
  });

  it("选区完整落在单个行内结构内：拖拽结束后按需展开", () => {
    const view = mount("**甲**");
    select(view, 2, 3);
    expect(contentText(view)).toContain("**");
  });

  it("拖拽进行中即使完全落在行内结构内也不展开", () => {
    const view = mount("**甲**");
    view.dispatch({ effects: setDraggingEffect.of(true) });
    select(view, 2, 3);
    expect(contentText(view)).not.toContain("**");
    // 拖拽结束后（mouseup）恢复按需展开
    view.dispatch({ effects: setDraggingEffect.of(false) });
    expect(contentText(view)).toContain("**");
  });

  it("折叠光标进入结构照常展开（回归）", () => {
    const view = mount("**甲**");
    view.dispatch({ selection: { anchor: 3 } });
    expect(contentText(view)).toContain("**");
  });

  it("范围选区不撤回列表标记列；折叠光标才撤回（回归）", () => {
    const view = mount("- a\n- b");
    select(view, 0, view.state.doc.length);
    expect(lineClasses(view, 1)).not.toContain("cm-ink-li-shown");
    expect(lineStyle(view, 1, "--li-depth")).toBe("1");
    view.dispatch({ selection: { anchor: 2 } });
    expect(lineClasses(view, 1)).toContain("cm-ink-li-shown");
  });
});

describe("容器内排版探测（M-11）", () => {
  it("`> # 标题` 首行拿到标题类与引用类", () => {
    const view = mount("> # 标题\n>\n> 正文");
    expect(lineClasses(view, 1)).toContain("cm-ink-h1");
    expect(lineClasses(view, 1)).toContain("cm-ink-quote");
  });

  it("`- # 标题` 首行拿到标题类与列表类", () => {
    const view = mount("- # 标题");
    expect(lineClasses(view, 1)).toContain("cm-ink-h1");
    expect(lineClasses(view, 1)).toContain("cm-ink-li");
  });

  it("`> - a` 首行拿到引用 + 列表 + 段末类", () => {
    const view = mount("> - a");
    const classes = lineClasses(view, 1);
    expect(classes).toContain("cm-ink-quote");
    expect(classes).toContain("cm-ink-li");
    expect(classes).toContain("cm-ink-para-end");
  });

  it("引用内段落末行拿到段距类", () => {
    const view = mount("> 第一段\n>\n> 第二段");
    expect(lineClasses(view, 1)).toContain("cm-ink-para-end");
    expect(lineClasses(view, 3)).toContain("cm-ink-para-end");
  });

  it("多行 Setext：正文续行保留标题类，下划线行不挂标题类", () => {
    const view = mount("标题一\n标题二\n===\n\n正文");
    expect(lineClasses(view, 1)).toContain("cm-ink-h1");
    expect(lineClasses(view, 2)).toContain("cm-ink-h1");
    expect(lineClasses(view, 3)).not.toContain("cm-ink-h1");
  });
});

describe("围栏去正则化（M-12）", () => {
  it("四反引号围栏里的 ``` 内容行不丢代码类、也不被折叠", () => {
    const view = mount("````\n```js\ninner\n```\n````");
    expect(classesByText(view, "```js")).toContain("cm-ink-code");
    const folded = markerReplacedRanges(view.state);
    expect(folded.some((r) => r.from === view.state.doc.line(2).from)).toBe(false);
    expect(folded.some((r) => r.from === view.state.doc.line(1).from)).toBe(true);
    expect(folded.some((r) => r.from === view.state.doc.line(5).from)).toBe(true);
  });

  it("引用内围栏：开闭行整行折叠（不留 `> `），内容行拿到 code-first / last", () => {
    const view = mount("> ```js\n> const a = 1;\n> ```");
    const folded = markerReplacedRanges(view.state);
    expect(folded.some((r) => r.from === view.state.doc.line(1).from)).toBe(true);
    expect(folded.some((r) => r.from === view.state.doc.line(3).from)).toBe(true);
    const classes = classesByText(view, "const a = 1;");
    expect(classes).toContain("cm-ink-code");
    expect(classes).toContain("cm-ink-code-first");
    expect(classes).toContain("cm-ink-code-last");
  });

  it("未闭合围栏的末行是内容，不被当成闭栏行", () => {
    const view = mount("```js\nconst a = 1;\n```js");
    const folded = markerReplacedRanges(view.state);
    expect(folded.some((r) => r.from === view.state.doc.line(1).from)).toBe(true);
    expect(folded.some((r) => r.from === view.state.doc.line(3).from)).toBe(false);
    expect(classesByText(view, "```js")).toContain("cm-ink-code");
  });
});

describe("全块级块底距（M-08）", () => {
  it("H4–H6 末行补块底距", () => {
    const view = mount("#### 四级\n\n正文");
    expect(lineClasses(view, 1)).toContain("cm-ink-block-end");
  });

  it("代码块末行、引用块末行、列表末项补块底距", () => {
    const code = mount("```\ncode\n```\n\n正文");
    expect(classesByText(code, "code")).toContain("cm-ink-block-end");

    // 引用块末行是段落时已有 para-end（0.75em），不重复发；末块是列表 / 代码时才需要补。
    const quotePara = mount("> 引用\n\n正文");
    expect(lineClasses(quotePara, 1)).toContain("cm-ink-para-end");
    expect(lineClasses(quotePara, 1)).not.toContain("cm-ink-block-end");

    const quote = mount("> - a\n\n正文");
    expect(lineClasses(quote, 1)).toContain("cm-ink-block-end");

    const quoteCode = mount("> ```\n> code\n> ```\n\n正文");
    expect(classesByText(quoteCode, "code")).toContain("cm-ink-block-end");

    const list = mount("- a\n- b\n\n正文");
    expect(lineClasses(list, 2)).toContain("cm-ink-block-end");
  });

  it("段落末行不重复发块底距；分割线不发", () => {
    const para = mount("甲\n\n乙");
    expect(lineClasses(para, 1)).toContain("cm-ink-para-end");
    expect(lineClasses(para, 1)).not.toContain("cm-ink-block-end");

    const hr = mount("甲\n\n---\n\n乙");
    expect(lineClasses(hr, 3)).toContain("cm-ink-hr");
    expect(lineClasses(hr, 3)).not.toContain("cm-ink-block-end");
  });

  it("容器内块在分隔行折叠时补块底距（容器内段距 = 0.75em）", () => {
    const view = mount("> 甲\n>\n> 乙");
    expect(lineClasses(view, 2)).toContain("cm-ink-block-gap");
    expect(lineClasses(view, 1)).toContain("cm-ink-para-end");
  });
});

describe("边界缺陷（M-14 / M-15 / M-16）", () => {
  it("空 ATX 标题可编辑：光标能进入隐身标记区间", () => {
    const view = mount("###");
    view.dispatch({ selection: { anchor: 0 } });
    cursorCharRight(view);
    expect(view.state.selection.main.head).toBe(1);
  });

  it("链接 label 含行内代码 `]` 时不吞掉后半文字", () => {
    const view = mount("[a `]` b](target.md)");
    // 行内代码的反引号由 markerHide 隐身；关键是 label 完整（不再只剩 `a `）。
    expect(contentText(view)).toContain("a ] b");
    expect(contentText(view)).not.toContain("target.md");
  });

  it("Setext 标题正文里的行内标记照常显隐（回归：只跳过下划线节点）", () => {
    const view = mount("**甲**\n===");
    // 光标在结构外：加粗标记隐身
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(contentText(view)).not.toContain("**");
    // 光标进入加粗结构：展开
    view.dispatch({ selection: { anchor: 3 } });
    expect(contentText(view)).toContain("**");
  });

  it("Setext 下划线行只落一个 replace（不重复）", () => {
    const view = mount("标题\n===\n\n正文");
    const line = view.state.doc.line(2);
    const hits = markerReplacedRanges(view.state).filter(
      (r) => r.from === line.from && r.to === line.to,
    );
    expect(hits).toHaveLength(1);
  });

  it("块公式源码态：区间内的行内标记不再隐身", () => {
    const view = mount("$$\n`x`\n$$");
    const inside = view.state.doc.line(2).from + 1;
    view.dispatch({ selection: { anchor: inside } });
    const replaced = markerReplacedRanges(view.state).some(
      (r) => r.from <= view.state.doc.line(2).from && r.to >= view.state.doc.line(2).from + 1,
    );
    expect(replaced).toBe(false);
    expect(contentText(view)).toContain("`x`");
  });
});
