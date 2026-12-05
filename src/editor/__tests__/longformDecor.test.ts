import { describe, expect, it, vi } from "vitest";
import { EditorState } from "@codemirror/state";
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
  validateMermaid: vi.fn(async () => ({ ok: true as const, svg: "" })),
}));

function makeView(doc: string, rawMode = false, anchor?: number) {
  const host = document.createElement("div");
  document.body.append(host);
  return new EditorView({
    state: EditorState.create({
      doc,
      // 光标默认落在区间外（区间内会触发标记显隐显示源码——另一个测试覆盖）
      selection: { anchor: anchor ?? doc.length },
      extensions: [longformExtension(), sourceMode.of(rawMode)],
    }),
    parent: host,
  });
}

describe("longform 装饰层（M3 S3）", () => {
  it("公式 widget 渲染（行内 KaTeX / 块级），失败显示原文", () => {
    const view = makeView("前 $x^2$ 后\n\n$$\\sqrt{y}$$\n\n坏 $\\frac{$ 一个。\n");
    const inline = view.dom.querySelector(".cm-math-inline");
    const block = view.dom.querySelector(".cm-math-block");
    expect(inline?.innerHTML).toContain("katex");
    expect(block?.innerHTML).toContain("katex");
    // 解析失败：原文 + 轻提示，不吞内容
    const failed = view.dom.querySelector(".cm-longform-error");
    expect(failed?.textContent).toContain("$");
    expect(failed?.getAttribute("title")).toContain("公式解析失败");
    view.destroy();
  });

  it("mermaid widget：成功注入 SVG；失败显示源码 + 提示", async () => {
    // jsdom 视口只渲染文档前几行——成功/失败分开短文档验证
    const ok = makeView("```mermaid\nflowchart LR\n  A --> B\n```\n");
    await new Promise((r) => setTimeout(r, 0));
    const okBox = ok.dom.querySelector(".cm-mermaid");
    expect(okBox?.querySelector("svg")).toBeTruthy();
    ok.destroy();

    const bad = makeView("```mermaid\nflowchart LR\n  BROKEN -->\n```\n");
    await new Promise((r) => setTimeout(r, 0));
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

  it("源码模式：全部原文（无 widget）", () => {
    const view = makeView("前 $x^2$ 后", true);
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();
    view.destroy();
  });
});
