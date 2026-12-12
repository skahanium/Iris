// 行首块标记后的全角空格输入辅助（v0.11.20，ADR-0039）。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { afterEach, describe, expect, it } from "vitest";
import { markerSpaceHandler, markerSpaceReplacement } from "../markerSpace";
import { dialectField } from "../dialectField";

const views: EditorView[] = [];

function mount(doc: string, opts: { dialect?: boolean } = {}): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        markdown({ extensions: GFM }),
        EditorView.inputHandler.of(markerSpaceHandler),
        ...(opts.dialect ? [dialectField] : []),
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

/**
 * 走真实的 `inputHandler` facet：与 DOM 输入变更同一条路径（逐个处理器调用，直到某个
 * 返回 true）。`markdown()` 自己注册了一个匿名处理器，所以不能按索引取。第 5 个参数
 * （默认插入）给一个空事务——测试里没有处理器该走到它。
 */
function input(view: EditorView, from: number, to: number, text: string): boolean {
  const insert = () => view.state.update({});
  return view.state.facet(EditorView.inputHandler).some((h) => h(view, from, to, text, insert));
}

describe("markerSpaceReplacement（纯函数）", () => {
  it("行首块标记后的全角空格 → 半角空格", () => {
    for (const before of [
      "-",
      "+",
      "*",
      "1.",
      "1)",
      "10.",
      "123456789.",
      "#",
      "######",
      ">",
      "  >",
      "> >",
      "> -",
      "  -",
      "\t-",
    ]) {
      expect(markerSpaceReplacement(before, "\u3000"), before).toBe(" ");
    }
  });

  it("不是块标记 / 标记后已有内容 → 不替换", () => {
    for (const before of [
      "",
      "#######",
      "**",
      "--",
      "---",
      "text",
      "- x",
      "- ",
      "1.5",
      "a-",
      "a >",
      ">x",
      ">   ",
    ]) {
      expect(markerSpaceReplacement(before, "\u3000"), before).toBeNull();
    }
  });

  it("插入的不是单个全角空格 → 不替换", () => {
    for (const text of [" ", "\u00a0", "x", "\u3000x", "x\u3000", "\u3000\u3000"]) {
      expect(markerSpaceReplacement("-", text), JSON.stringify(text)).toBeNull();
    }
  });
});

describe("markerSpaceHandler（inputHandler）", () => {
  it("行首列表标记后的全角空格被替换为半角空格", () => {
    const view = mount("+");
    expect(input(view, 1, 1, "\u3000")).toBe(true);
    expect(view.state.doc.toString()).toBe("+ ");
  });

  it("标题 / 引用同理", () => {
    const heading = mount("#");
    expect(input(heading, 1, 1, "\u3000")).toBe(true);
    expect(heading.state.doc.toString()).toBe("# ");

    const quote = mount(">");
    expect(input(quote, 1, 1, "\u3000")).toBe(true);
    expect(quote.state.doc.toString()).toBe("> ");
  });

  it("非块标记之后不处理（返回 false，交给默认插入）", () => {
    const view = mount("x");
    expect(input(view, 1, 1, "\u3000")).toBe(false);
    expect(view.state.doc.toString()).toBe("x");
  });

  it("组合输入期间不重写", () => {
    const view = mount("+");
    Object.defineProperty(view, "composing", { get: () => true, configurable: true });
    expect(input(view, 1, 1, "\u3000")).toBe(false);
    expect(view.state.doc.toString()).toBe("+");
  });

  it("非纯插入（有选区）不处理", () => {
    const view = mount("+x");
    expect(input(view, 1, 2, "\u3000")).toBe(false);
    expect(view.state.doc.toString()).toBe("+x");
  });

  it("围栏代码块内不处理", () => {
    const view = mount("```\n1.\n```\n");
    const line = view.state.doc.line(2);
    expect(input(view, line.to, line.to, "\u3000")).toBe(false);
    expect(view.state.doc.toString()).toBe("```\n1.\n```\n");
  });

  it("frontmatter 内不处理", () => {
    const view = mount("---\n-\n---\n", { dialect: true });
    const line = view.state.doc.line(2);
    expect(input(view, line.to, line.to, "\u3000")).toBe(false);
    expect(view.state.doc.toString()).toBe("---\n-\n---\n");
  });
});
