import { describe, expect, it, vi } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { longformExtension } from "../longformDecor";

// 装饰层性能契约：区间识别（全文档多遍扫描）只在文档变化时重算；
// 选择变化只重排装饰。
const spies = vi.hoisted(() => ({ find: vi.fn() }));

vi.mock("../longform", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../longform")>();
  spies.find.mockImplementation(actual.findLongformRanges);
  return { ...actual, findLongformRanges: spies.find };
});

vi.mock("../renderMermaid", () => ({
  renderMermaidSvg: vi.fn(async () => ({
    ok: true as const,
    svg: "<svg xmlns='http://www.w3.org/2000/svg'></svg>",
  })),
  clearMermaidCache: vi.fn(),
  currentMermaidTheme: vi.fn(() => "default" as const),
  preloadMermaidRenderer: vi.fn(async () => undefined),
}));

function makeView(doc: string) {
  const host = document.createElement("div");
  document.body.append(host);
  return new EditorView({
    state: EditorState.create({
      doc,
      selection: { anchor: doc.length },
      extensions: [longformExtension()],
    }),
    parent: host,
  });
}

describe("longform 装饰层性能（M3 S3）", () => {
  it("选择变化不重扫全文；文档变化才重算区间", () => {
    const doc = "前 $x^2$ 后\n\n$$\\sqrt{y}$$\n";
    const view = makeView(doc);
    expect(spies.find).toHaveBeenCalledTimes(1);

    view.dispatch({ selection: { anchor: 1 } });
    view.dispatch({ selection: { anchor: 2 } });
    view.dispatch({ selection: { anchor: 3 } });
    expect(spies.find).toHaveBeenCalledTimes(1);
    // 边界/内部切换仍能正确显隐（只重排装饰）
    expect(view.dom.querySelector(".cm-math-inline")).toBeNull();

    view.dispatch({ changes: { from: 0, insert: "新" } });
    expect(spies.find).toHaveBeenCalledTimes(2);
    view.destroy();
  });
});
