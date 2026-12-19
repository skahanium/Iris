// frontmatter 折叠与「不参与标记显隐 / 正文排版」（v0.7.1 S2；spec §2.7.1 v0.44）。
//
// 复现的缺陷：v0.7.0 把 frontmatter 的 `---` 当 `HorizontalRule` / `SetextHeading`
// 隐藏，YAML 首行被套 H2（v0.6.2 起 YAML 就被当正文排版）。本文件锁住修后的行为。

import { EditorSelection, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { frontmatterFoldExtension } from "../frontmatterFold";
import { markerHideExtension } from "../markerHide";
import { htmlBlocksExtension } from "../htmlBlocks";
import { inkHighlighting, typography } from "../typography";
import { sourceMode } from "../blockIds";
import { preserveRaw } from "../linkDisplay";
import { dialectField } from "../dialectField";
import { detectFrontmatter } from "../dialect";

const views: EditorView[] = [];

const DOC = ["---", "type: source", "title: 标题", "---", "", "# 正文标题", "", "正文段落。", ""].join(
  "\n",
);

function mount(doc: string, opts: { source?: boolean; raw?: boolean } = {}): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        markdown({ extensions: GFM }),
        typography,
        inkHighlighting,
        dialectField,
        markerHideExtension(),
        htmlBlocksExtension(),
        frontmatterFoldExtension(),
        sourceMode.of(opts.source ?? false),
        preserveRaw.of(opts.raw ?? false),
        EditorState.allowMultipleSelections.of(true),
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

describe("frontmatter 折叠", () => {
  it("定界口径与内核一致：首行 --- 到下一个 --- / ...，含换行", () => {
    const fm = detectFrontmatter(DOC);
    expect(fm.range).not.toBeNull();
    expect(fm.range?.from).toBe(0);
    expect(DOC.slice(0, fm.range!.to)).toBe("---\ntype: source\ntitle: 标题\n---\n");
    expect(fm.begin).toBe(4);
    expect(fm.unclosed).toBe(false);
  });

  it("带 BOM 时不认 frontmatter（内核 parse_doc 不剥 BOM）", () => {
    const fm = detectFrontmatter(`\u{FEFF}${DOC}`);
    expect(fm.range).toBeNull();
    expect(fm.unclosed).toBe(false);
  });

  it("未闭合时整篇按正文（内核：frontmatter_error）", () => {
    const fm = detectFrontmatter("---\ntitle: x\n正文\n");
    expect(fm.range).toBeNull();
    expect(fm.unclosed).toBe(true);
  });

  it("光标在外：折叠为徽记，正文可见，--- 不出现", () => {
    const view = mount(DOC);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-fm-badge")).toBeTruthy();
    const text = view.dom.textContent ?? "";
    expect(text).not.toContain("---");
    expect(text).not.toContain("type: source");
    expect(text).toContain("正文标题");
    expect(text).toContain("正文段落");
  });

  it("光标进入 frontmatter：展开原文，无徽记", () => {
    const view = mount(DOC);
    view.dispatch({ selection: { anchor: DOC.indexOf("type: source") + 2 } });
    expect(view.dom.querySelector(".cm-fm-badge")).toBeNull();
    const text = view.dom.textContent ?? "";
    expect(text).toContain("type: source");
    expect(text).toContain("---");
  });

  it("多光标：非主选区进入 frontmatter 也展开（A44）", () => {
    const view = mount(DOC);
    view.dispatch({
      selection: EditorSelection.create(
        [EditorSelection.cursor(DOC.length), EditorSelection.cursor(DOC.indexOf("type: source") + 2)],
        0,
      ),
    });
    expect(view.dom.querySelector(".cm-fm-badge")).toBeNull();
    expect(view.dom.textContent ?? "").toContain("type: source");
  });

  it("frontmatter 行不套正文排版类（无 hr / 标题类）", () => {
    const view = mount(DOC);
    view.dispatch({ selection: { anchor: DOC.indexOf("type: source") + 2 } });
    const lines = [...view.dom.querySelectorAll(".cm-line")];
    const fmLines = lines.filter((el) => {
      const t = el.textContent ?? "";
      return t.includes("type: source") || t.includes("title: 标题") || t.trim() === "---";
    });
    expect(fmLines.length).toBeGreaterThan(0);
    for (const el of fmLines) {
      expect(el.className).toContain("cm-fm-def");
      expect(el.className).not.toContain("cm-ink-hr");
      expect(el.className).not.toContain("cm-ink-h1");
      expect(el.className).not.toContain("cm-ink-h2");
    }
  });

  it("frontmatter 折叠：源码模式一律原文（无徽记）", () => {
    const view = mount(DOC, { source: true });
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-fm-badge")).toBeNull();
    expect(view.dom.textContent ?? "").toContain("type: source");
  });

  it("frontmatter 折叠：preserveRaw 一律原文", () => {
    const view = mount(DOC, { raw: true });
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-fm-badge")).toBeNull();
  });

  it("折叠不含换行：frontmatter 之后的首行正文保住排版类", () => {
    // CM6 会丢弃紧跟 block replace 之后那一行的行装饰——折叠必须不含行尾换行。
    const view = mount("---\ntitle: x\n---\n# 正文标题\n\n段落。\n");
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    const h1 = [...view.dom.querySelectorAll(".cm-line")].find((l) =>
      (l.textContent ?? "").includes("正文标题"),
    );
    expect(h1?.className).toContain("cm-ink-h1");
  });

  it("无 frontmatter 的文档不受影响", () => {
    const view = mount("# 标题\n\n正文\n");
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    expect(view.dom.querySelector(".cm-fm-badge")).toBeNull();
    expect(view.dom.textContent ?? "").toContain("标题");
  });
});
