import { describe, expect, it, vi } from "vitest";
import { EditorSelection, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { longformExtension } from "../longformDecor";
import { sourceMode } from "../blockIds";

// mermaid 渲染在 jsdom 不可靠（缺 getBBox）——装饰层测试注入确定性 mock。
vi.mock("../renderMermaid", () => ({
  renderMermaidSvg: vi.fn(async (source: string) =>
    source.includes("BROKEN")
      ? { ok: false as const, message: "mock 解析失败" }
      : { ok: true as const, svg: "<svg xmlns='http://www.w3.org/2000/svg'></svg>" },
  ),
  clearMermaidCache: vi.fn(),
  currentMermaidTheme: vi.fn(() => (document.documentElement.dataset.theme === "dark" ? "dark" : "light")),
  preloadMermaidRenderer: vi.fn(async () => undefined),
}));

function makeView(doc: string, rawMode = false, anchor?: number) {
  const host = document.createElement("div");
  document.body.append(host);
  return new EditorView({
    state: EditorState.create({
      doc,
      // 光标默认落在区间外（区间内会触发标记显隐显示源码——另一个测试覆盖）
      selection: { anchor: anchor ?? doc.length },
      extensions: [
        longformExtension(),
        sourceMode.of(rawMode),
        EditorState.allowMultipleSelections.of(true),
      ],
    }),
    parent: host,
  });
}

const tick = (): Promise<void> => new Promise((r) => setTimeout(r, 0));

describe("longform 装饰层（M3 S3）", () => {
  it("公式 widget 渲染（行内 KaTeX / 块级），失败显示原文", async () => {
    const view = makeView("前 $x^2$ 后\n\n$$\\sqrt{y}$$\n\n坏 $\\frac{$ 一个。\n");
    // KaTeX 走动态 import：等渲染器到位后再断言
    await vi.waitFor(() => {
      expect(view.dom.querySelector(".cm-math-inline")?.innerHTML).toContain("katex");
      expect(view.dom.querySelector(".cm-math-block")?.innerHTML).toContain("katex");
    });
    // 解析失败：原文 + 轻提示，不吞内容
    await vi.waitFor(() => {
      const failed = view.dom.querySelector(".cm-longform-error");
      expect(failed?.textContent).toContain("$");
      expect(failed?.getAttribute("title")).toContain("公式解析失败");
    });
    view.destroy();
  });

  it("mermaid widget：成功注入 SVG；失败显示源码 + 提示", async () => {
    // jsdom 视口只渲染文档前几行——成功/失败分开短文档验证
    const ok = makeView("```mermaid\nflowchart LR\n  A --> B\n```\n");
    await tick();
    const okBox = ok.dom.querySelector(".cm-mermaid");
    expect(okBox?.querySelector("svg")).toBeTruthy();
    ok.destroy();

    const bad = makeView("```mermaid\nflowchart LR\n  BROKEN -->\n```\n");
    await tick();
    const badBox = bad.dom.querySelector(".cm-mermaid");
    expect(badBox?.classList.contains("cm-longform-error")).toBe(true);
    expect(badBox?.textContent).toContain("mermaid 渲染失败");
    expect(badBox?.querySelector("pre")?.textContent).toContain("BROKEN");
    bad.destroy();
  });

  it("标记显隐：光标进入区间显示源码，离开恢复渲染", () => {
    const doc = "前 $x^2$ 后";
    const view = makeView(doc);
    expect(view.dom.querySelector(".cm-math-inline")).toBeTruthy();
    // 光标移入公式区间（from=2..7）
    view.dispatch({ selection: { anchor: 4 } });
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    // 离开恢复
    view.dispatch({ selection: { anchor: 1 } });
    expect(view.dom.querySelector(".cm-math-inline")).toBeTruthy();
    view.destroy();
  });

  it("严格重叠：光标紧贴区间边界不塌陷（方向键经过不再重建）", () => {
    const doc = "前 $x^2$ 后";
    const view = makeView(doc);
    for (const anchor of [2, 7]) {
      view.dispatch({ selection: { anchor } });
      expect(view.dom.querySelector(".cm-math-inline")).toBeTruthy();
    }
    // 严格内部才显示源码
    view.dispatch({ selection: { anchor: 3 } });
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    view.destroy();
  });

  it("行内公式提供 atomicRanges（方向键整体跨过）", () => {
    const doc = "前 $x^2$ 后";
    const view = makeView(doc);
    const atoms = view.state
      .facet(EditorView.atomicRanges)
      .map((f) => f(view));
    const found: Array<[number, number]> = [];
    for (const set of atoms) {
      set.between(0, doc.length, (from, to) => {
        found.push([from, to]);
      });
    }
    expect(found).toContainEqual([2, 7]);
    view.destroy();
  });

  it("点按 widget → 光标进入区间，显示源码", () => {
    const doc = "前 $x^2$ 后";
    const view = makeView(doc);
    const widget = view.dom.querySelector(".cm-math-inline");
    expect(widget).toBeTruthy();
    widget?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    expect(view.state.selection.main.head).toBeGreaterThan(2);
    expect(view.state.selection.main.head).toBeLessThan(7);
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    view.destroy();
  });

  it("点按块级 widget（mermaid）同样进入源码", async () => {
    const doc = "```mermaid\nflowchart LR\n  A --> B\n```\n";
    const view = makeView(doc);
    await tick();
    const box = view.dom.querySelector(".cm-mermaid");
    expect(box).toBeTruthy();
    box?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    expect(view.dom.querySelector(".cm-mermaid")).toBeNull();
    expect(view.state.selection.main.head).toBeGreaterThan(0);
    expect(view.state.selection.main.head).toBeLessThan(doc.length);
    view.destroy();
  });

  it("主题切换：清缓存并重建 mermaid widget", async () => {
    document.documentElement.dataset.theme = "light";
    const view = makeView("```mermaid\nflowchart LR\n  A --> B\n```\n");
    await tick();
    const before = view.dom.querySelector(".cm-mermaid");
    expect(before).toBeTruthy();
    document.documentElement.dataset.theme = "dark";
    await tick();
    const after = view.dom.querySelector(".cm-mermaid");
    expect(after).toBeTruthy();
    expect(after).not.toBe(before);
    document.documentElement.dataset.theme = "light";
    await tick();
    view.destroy();
  });

  it("源码模式：全部原文（无 widget）", () => {
    const view = makeView("前 $x^2$ 后", true);
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    view.destroy();
  });

  it("多光标：非主选区进入公式也显示源码（A44）", () => {
    const doc = "前 $x^2$ 后";
    const view = makeView(doc);
    view.dispatch({
      selection: EditorSelection.create(
        [EditorSelection.cursor(doc.length), EditorSelection.cursor(4)],
        0,
      ),
    });
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    view.destroy();
  });

  it("表格 / HTML 块内的公式与 mermaid 不由公式层渲染（A43）", async () => {
    const view = makeView(
      "| a | b |\n|---|---|\n| $x$ | y |\n\n<div>\n```mermaid\nflowchart LR\n```\n</div>\n",
    );
    await tick();
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    expect(view.dom.querySelector(".cm-mermaid")).toBeNull();
    view.destroy();
  });

  it("表题注内的公式不由公式层渲染（v0.12.20 结构占位含表题注）", () => {
    const view = makeView(
      "Table: 对比 $x$ {#tbl:cmp}\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
    );
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    expect(view.dom.querySelector(".cm-math-block")).toBeNull();
    expect(view.dom.textContent).toContain("$x$");
    view.destroy();
  });
});
