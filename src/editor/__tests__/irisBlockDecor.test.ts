import { describe, expect, it } from "vitest";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { sourceMode } from "../blockIds";
import { preserveRaw } from "../linkDisplay";
import { irisBlockExtension, irisBlockReplacedRanges, irisSummary } from "../irisBlockDecor";

function makeView(doc: string) {
  const host = document.createElement("div");
  document.body.append(host);
  const comp = new Compartment();
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        irisBlockExtension(),
        preserveRaw.of(false),
        comp.of(sourceMode.of(false)),
      ],
    }),
    parent: host,
  });
  return { view, host, comp };
}

const DOC = "说明\n\n```iris\nwhere: type = \"source\"\nsort: year desc\n```\n\n结尾\n";

describe("iris 查询块的编辑器呈现（v0.12.14 / B6a）", () => {
  it("恰好一个顶层 iris 围栏 → 折叠为一行摘要", () => {
    const { view, host } = makeView(DOC);
    const box = view.dom.querySelector(".cm-iris-query");
    expect(box).toBeTruthy();
    expect(box?.querySelector(".cm-iris-query-title")?.textContent).toBe("视图查询块");
    expect(box?.querySelector(".cm-iris-query-summary")?.textContent).toBe(
      'where: type = "source" · sort: year desc',
    );
    expect(view.dom.textContent).not.toContain("```iris");
    // 替换区间覆盖整个围栏（供 markerHide 让位）。
    expect(irisBlockReplacedRanges(view.state)).toHaveLength(1);
    expect(view.state.doc.toString()).toBe(DOC);
    view.destroy();
    host.remove();
  });

  it("光标进入围栏 → 显示源码；源码模式一律原文", () => {
    const { view, host, comp } = makeView(DOC);
    const fenceStart = DOC.indexOf("```iris");
    view.dispatch({ selection: { anchor: fenceStart + 3 } });
    expect(view.dom.querySelector(".cm-iris-query")).toBeNull();
    expect(view.dom.textContent).toContain("```iris");
    view.dispatch({ selection: { anchor: 0 } });
    expect(view.dom.querySelector(".cm-iris-query")).toBeTruthy();
    view.dispatch({ effects: comp.reconfigure(sourceMode.of(true)) });
    expect(view.dom.querySelector(".cm-iris-query")).toBeNull();
    view.destroy();
    host.remove();
  });

  it("多个 iris 块 / 引用块内 / 缩进代码 / 非 iris 围栏 → 保持普通代码块", () => {
    const cases = [
      "```iris\nwhere: a = 1\n```\n\n```iris\nwhere: b = 2\n```\n",
      "> ```iris\n> where: a = 1\n> ```\n",
      "    ```iris\n    where: a = 1\n    ```\n",
      "```ts\nconst a = 1\n```\n",
    ];
    for (const doc of cases) {
      const { view, host } = makeView(doc);
      expect(view.dom.querySelector(".cm-iris-query"), doc).toBeNull();
      view.destroy();
      host.remove();
    }
  });

  it("≤3 空格缩进的 iris 围栏按顶层处理（与内核 syntax::iris::scan 同口径，A60 已知残余）", () => {
    const { view, host } = makeView("- 列表项\n\n  ```iris\n  where: a = 1\n  ```\n");
    expect(view.dom.querySelector(".cm-iris-query")).toBeTruthy();
    view.destroy();
    host.remove();
  });

  it("~~~iris 也是合法围栏形态（GFM）", () => {
    const { view, host } = makeView("~~~iris\nwhere: a = 1\n~~~\n");
    expect(view.dom.querySelector(".cm-iris-query")).toBeTruthy();
    view.destroy();
    host.remove();
  });

  it("irisSummary：空查询与超长截断", () => {
    expect(irisSummary("")).toBe("（空查询）");
    expect(irisSummary("\n  \n")).toBe("（空查询）");
    const long = irisSummary(`where: ${"x".repeat(200)}`);
    expect(long.endsWith("…")).toBe(true);
    expect(long.length).toBe(118);
  });
});
