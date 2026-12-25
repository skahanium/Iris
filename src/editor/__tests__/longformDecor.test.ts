import { describe, expect, it, vi } from "vitest";
import { EditorSelection, EditorState, StateEffect } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { longformExtension } from "../longformDecor";
import { pluginFenceConfig } from "../pluginFence";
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

// —— M6-8G：插件围栏渲染器 widget（facet 注入 / 异步 / 错误态 / 迟到丢弃 / 重配） ——
type FenceDeps = import("../pluginFence").PluginFenceDeps;
type FenceRenderArgs = import("../pluginFence").PluginFenceRenderArgs;

function makePluginView(
  doc: string,
  deps: FenceDeps,
  rawMode = false,
  anchor?: number,
) {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      selection: { anchor: anchor ?? doc.length },
      extensions: [
        longformExtension(),
        pluginFenceConfig.of(deps),
        sourceMode.of(rawMode),
      ],
    }),
    parent: host,
  });
  return view;
}

const pluginDeps = (
  render: FenceDeps["render"],
  overrides: Partial<FenceDeps> = {},
): FenceDeps => ({
  renderers: [
    {
      id: "com.example.chart.chart",
      info: "chart",
      match: "prefix",
      caseSensitive: false,
      owner: { kind: "plugin", pluginId: "com.example.chart" },
      requires: ["editor:decorate"],
    },
  ],
  docPath: "notes/a.md",
  render,
  ...overrides,
});

const chartTree = (): import("../../ipc/bindings/RenderNode").RenderNode => ({
  kind: "element",
  tag: "p",
  attrs: {},
  children: [{ kind: "text", value: "图表渲染成功" }],
});

describe("M6-8G 插件围栏装饰（pluginFenceConfig facet）", () => {
  it("已注册的插件围栏：pending → 注入声明式树；参数带上 docPath / info / source", async () => {
    const calls: FenceRenderArgs[] = [];
    let release!: (v: unknown) => void;
    const pending = new Promise((r) => {
      release = r;
    });
    const view = makePluginView(
      "```chart alt\nA --> B\n```\n",
      pluginDeps(async (args) => {
        calls.push(args);
        return pending as never;
      }),
    );
    const box = view.dom.querySelector(".cm-plugin-fence") as HTMLElement;
    expect(box).toBeTruthy();
    expect(box.dataset.longformState).toBe("pending");
    expect(calls).toEqual([
      {
        pluginId: "com.example.chart",
        rendererId: "com.example.chart.chart",
        doc: "notes/a.md",
        info: "chart alt",
        source: "A --> B",
      },
    ]);
    release(chartTree());
    await vi.waitFor(() => expect(box.dataset.longformState).toBe("rendered"));
    expect(box.querySelector("p")?.textContent).toBe("图表渲染成功");
    view.destroy();
  });

  it("未注册 info 的围栏仍是普通代码块（不发起 plugin_render）", async () => {
    const render = vi.fn(async () => chartTree());
    const view = makePluginView("```ts\nconst x = 1;\n```\n", pluginDeps(render));
    expect(view.dom.querySelector(".cm-plugin-fence")).toBeNull();
    expect(render).not.toHaveBeenCalled();
    view.destroy();
  });

  it("校验失败的树：错误态 + 提示 + 原文 pre；不注入任何危险 DOM", async () => {
    const view = makePluginView(
      "```chart\nA --> B\n```\n",
      pluginDeps(async () => ({ kind: "element", tag: "script" }) as never),
    );
    const box = view.dom.querySelector(".cm-plugin-fence") as HTMLElement;
    await vi.waitFor(() => expect(box.dataset.longformState).toBe("error"));
    expect(box.classList.contains("cm-longform-error")).toBe(true);
    expect(box.querySelector("script")).toBeNull();
    expect(box.querySelector("pre")?.textContent).toBe("A --> B");
    expect(box.querySelector(".cm-longform-error-note")?.textContent).toContain(
      "插件渲染器失败",
    );
    expect(box.textContent).toContain("tag_not_allowed");
    view.destroy();
  });

  it("plugin_render 拒绝：错误态 + 提示 + 原文 pre", async () => {
    const view = makePluginView(
      "```chart\nA --> B\n```\n",
      pluginDeps(async () => {
        throw new Error("调用被拒绝");
      }),
    );
    const box = view.dom.querySelector(".cm-plugin-fence") as HTMLElement;
    await vi.waitFor(() => expect(box.dataset.longformState).toBe("error"));
    expect(box.classList.contains("cm-longform-error")).toBe(true);
    expect(box.textContent).toContain("调用被拒绝");
    expect(box.querySelector("pre")?.textContent).toBe("A --> B");
    view.destroy();
  });

  it("撤权 / 停用打断在途渲染（CANCELLED）：丢弃占位、不呈现错误态", async () => {
    const view = makePluginView(
      "```chart\nA --> B\n```\n",
      pluginDeps(async () => {
        // 宿主撤下这次调用（撤权 / 禁用 / 停用 / 「立即卸载全部」），不是渲染器出错。
        throw { code: "CANCELLED", message: "操作已取消" };
      }),
    );
    const box = view.dom.querySelector(".cm-plugin-fence") as HTMLElement;
    await vi.waitFor(() => expect(box.dataset.longformState).toBe("cancelled"));
    expect(box.classList.contains("cm-longform-error")).toBe(false);
    expect(box.querySelector(".cm-longform-error-note")).toBeNull();
    expect(box.getAttribute("title")).toBeNull();
    // 原文以代码块形态留在原地（不吞内容），等快照刷新后围栏退化为代码块。
    expect(box.querySelector("pre")?.textContent).toBe("A --> B");
    view.destroy();
  });

  it("迟到结果丢弃：widget 移出文档后不再注入（不抛错）", async () => {
    let release!: (v: unknown) => void;
    const pending = new Promise((r) => {
      release = r;
    });
    const view = makePluginView(
      "```chart\nA --> B\n```\n",
      pluginDeps(async () => pending as never),
    );
    const box = view.dom.querySelector(".cm-plugin-fence") as HTMLElement;
    expect(box.dataset.longformState).toBe("pending");
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: "x" } });
    release(chartTree());
    await tick();
    expect(view.dom.querySelector(".cm-plugin-fence")).toBeNull();
    // 旧节点未被注入（即使仍被外部引用）
    expect(box.dataset.longformState).toBe("pending");
    view.destroy();
  });

  it("点按 widget → 光标进入区间，显示源码（widget 消失）", async () => {
    const doc = "```chart\nA --> B\n```\n";
    const view = makePluginView(doc, pluginDeps(async () => chartTree()));
    const box = view.dom.querySelector(".cm-plugin-fence");
    expect(box).toBeTruthy();
    box?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    expect(view.dom.querySelector(".cm-plugin-fence")).toBeNull();
    expect(view.state.selection.main.head).toBeGreaterThan(0);
    expect(view.state.selection.main.head).toBeLessThan(doc.length);
    view.destroy();
  });

  it("源码模式：不渲染插件围栏（不发起调用）", () => {
    const render = vi.fn(async () => chartTree());
    const view = makePluginView("```chart\nA --> B\n```\n", pluginDeps(render), true);
    expect(view.dom.querySelector(".cm-plugin-fence")).toBeNull();
    expect(render).not.toHaveBeenCalled();
    view.destroy();
  });

  it("facet 重配：注册表撤权后旧 widget 消失；重新准入后用新 render 重渲染", async () => {
    const doc = "```chart\nA --> B\n```\n";
    const first = vi.fn(async () => chartTree());
    const view = makePluginView(doc, pluginDeps(first));
    await vi.waitFor(() =>
      expect(view.dom.querySelector(".cm-plugin-fence")?.textContent).toContain(
        "图表渲染成功",
      ),
    );
    expect(first).toHaveBeenCalledTimes(1);
    // 撤权：只剩内建项 → 该围栏按普通代码块呈现（无 widget，不再调用）。
    view.dispatch({
      effects: StateEffect.reconfigure.of([
        longformExtension(),
        pluginFenceConfig.of(pluginDeps(first, { renderers: [] })),
        sourceMode.of(false),
      ]),
    });
    expect(view.dom.querySelector(".cm-plugin-fence")).toBeNull();
    // 重新准入 + 新的 render 注入 → 重新渲染
    const second = vi.fn(async () => ({
      kind: "element",
      tag: "p",
      attrs: {},
      children: [{ kind: "text", value: "第二次" }],
    }) as never);
    view.dispatch({
      effects: StateEffect.reconfigure.of([
        longformExtension(),
        pluginFenceConfig.of(pluginDeps(second)),
        sourceMode.of(false),
      ]),
    });
    await vi.waitFor(() =>
      expect(view.dom.querySelector(".cm-plugin-fence")?.textContent).toContain("第二次"),
    );
    expect(second).toHaveBeenCalledTimes(1);
    view.destroy();
  });

  it("docPath 变化（facet 重配）→ widget 用新路径重渲染", async () => {
    const doc = "```chart\nA --> B\n```\n";
    const seen: string[] = [];
    const render = vi.fn(async (args: FenceRenderArgs) => {
      seen.push(args.doc);
      return chartTree();
    });
    const view = makePluginView(doc, pluginDeps(render, { docPath: "notes/a.md" }));
    await vi.waitFor(() => expect(seen).toEqual(["notes/a.md"]));
    view.dispatch({
      effects: StateEffect.reconfigure.of([
        longformExtension(),
        pluginFenceConfig.of(pluginDeps(render, { docPath: "notes/b.md" })),
        sourceMode.of(false),
      ]),
    });
    await vi.waitFor(() => expect(seen).toEqual(["notes/a.md", "notes/b.md"]));
    view.destroy();
  });
});
