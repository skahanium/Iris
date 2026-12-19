// S4 渲染层测试（longformViews）：callout / 题注与自动编号 / 交叉引用与跳转 /
// 脚注标记与页边注、窄屏退文末、标记显隐（spec §3.1）、语料驱动的渲染一致性。

import { describe, expect, it, afterEach } from "vitest";
import { Compartment, EditorSelection, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";

import { headingNumbering, sourceMode } from "../blockIds";
import { analyzeDialect, type DialectStructure } from "../dialect";
import {
  invalidLinks,
  linkDisplayExtension,
  missingAssets,
  preserveRaw,
} from "../linkDisplay";
import { longformViewsExtension, viewsReplacedRanges } from "../longformViews";

const FIXTURE = `---
type: report
title: S4 长文组件
---

# 第一章 {#sec:one}

## 未编号摘要 {-#sec:abs}

> [!note] 提示标题
> note 卡片正文。

> [!warning] 显存
> 警告正文：如 [@fig:flow] 所示。

> [!weird] 未知类型
> 未知类型退化为引用块并标注。

![流程示意](assets/fig-attention-flow.png){#fig:flow}

图引用 [@fig:flow]、表引用 [@tbl:cmp]、节引用 [@sec:one] 与未编号 [@sec:abs]、悬空 [@fig:gone]。

Table: 参数量对比 {#tbl:cmp}

| 模型 | 参数量 |
|---|---|
| A | 7B |

正文脚注[^a]与重复[^a]、[^b]。

[^a]: 甲——第一条脚注。
[^b]: 乙——第二条脚注。
`;

const views: EditorView[] = [];

function mount(
  doc: string,
  opts: { narrow?: boolean; source?: boolean; numbering?: boolean } = {},
): EditorView {
  const orig = window.matchMedia;
  if (opts.narrow) {
    window.matchMedia = ((query: string) => ({
      matches: query.includes("880px"),
      media: query,
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    })) as unknown as typeof window.matchMedia;
  }
  try {
    const state = EditorState.create({
      doc,
      extensions: [
        // 必须同时装 linkDisplayExtension：真实装配下两者共存，而 Lezer 把
        // `[^a]与重复[^a]` / `[@fig:x]` / `[!note]` 都解析成 Link 节点——只装
        // longformViewsExtension 时冲突在测试里根本不存在（曾因此全绿）。
        linkDisplayExtension(),
        longformViewsExtension(),
        sourceMode.of(opts.source ?? false),
        // v0.8.0：章节编号开关，缺省关（与偏好默认一致）。
        headingNumbering.of(opts.numbering ?? false),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(false),
        EditorState.allowMultipleSelections.of(true),
        EditorView.editable.of(true),
      ],
    });
    const view = new EditorView({ state, parent: document.body });
    views.push(view);
    return view;
  } finally {
    if (opts.narrow) window.matchMedia = orig;
  }
}

afterEach(() => {
  for (const v of views.splice(0)) v.destroy();
  document.body.innerHTML = "";
});

function texts(view: EditorView): string {
  return view.contentDOM.textContent ?? "";
}

function count(view: EditorView, kind: string): number {
  return view.contentDOM.querySelectorAll(
    `[data-longform="${kind}"][data-longform-state="rendered"]`,
  ).length;
}

/** 让 resolveAsset 微任务链走完（jsdom 下 asset_url 不可用 → 图注走「不可用」落定）。 */
function settleAsync(): Promise<void> {
  return new Promise((r) => setTimeout(r, 0));
}

describe("S4 渲染：编号与题注", () => {
  it("标题自动编号 / 图题注 / 表题注取解析层计数", async () => {
    const view = mount(FIXTURE, { numbering: true });
    const dom = view.contentDOM;
    const headingNumbers = [...dom.querySelectorAll(".cm-heading-number")].map(
      (el) => el.textContent,
    );
    // 未编号（`{-}`）不产生编号
    const d = analyzeDialect(FIXTURE);
    const numbered = d.headings.filter((h) => h.number).map((h) => h.number);
    expect(numbered).toEqual(["1"]);
    expect(headingNumbers).toEqual(["1"]);
    expect(count(view, "heading-number")).toBe(1);
    // 图题注在图片落定前保持 pending（回归锁：img.complete 对尚无 src 的元素
    // 返回 true，等待方按 complete 放行会被图片加载的布局位移打措手不及）
    expect(
      dom.querySelector('[data-longform="figure"]')?.getAttribute("data-longform-state"),
    ).toBe("pending");
    expect(count(view, "figure")).toBe(0);
    expect(texts(view)).toContain("图 1 · 流程示意");
    expect(count(view, "table-caption")).toBe(1);
    expect(texts(view)).toContain("表 1 · 参数量对比");
    // 标记显隐：题注语法不在渲染态文本里
    expect(texts(view)).not.toContain("{#fig:flow}");
    expect(texts(view)).not.toContain("Table:");
    await settleAsync();
    // jsdom 下 asset_url 不可用 → 插图必然落「不可用」。失败态必须是 error：
    // S4 把 load / error / 无 url 三条路径都标 rendered，使 E1 的 figure>=1 断言
    // 对「〔插图不可用〕」恒真——插图全链路故障因此在三步验收全绿的情况下存活到
    // S7 才被人工看图发现。此处曾断言 count(view,"figure") === 1，锁的正是该缺陷。
    expect(count(view, "figure")).toBe(0);
    expect(
      dom.querySelector('[data-longform="figure"]')?.getAttribute("data-longform-state"),
    ).toBe("error");
    expect(dom.querySelector(".cm-figure-missing")?.textContent).toBe("〔插图不可用〕");
  });
});

describe("章节编号开关（v0.8.0，spec §2.7 / §3.5）", () => {
  it("默认关闭：不渲染编号，[@sec:id] 渲染为目标标题文字；图/表题注编号不受影响", () => {
    const view = mount(FIXTURE);
    const dom = view.contentDOM;
    expect([...dom.querySelectorAll(".cm-heading-number")]).toEqual([]);
    expect(count(view, "heading-number")).toBe(0);
    const labels = [...dom.querySelectorAll(".cm-crossref, .cm-crossref-dangling")].map(
      (el) => el.textContent,
    );
    // 章引用不再显示「1 节」，而是目标标题文字（与 {-} 目标同一口径）；
    // 图/表引用照旧（开关只作用于章编号线）。
    expect(labels).toEqual([
      "图 1",
      "图 1",
      "表 1",
      "第一章",
      "未编号摘要",
      "gone（目标已删除）",
    ]);
    expect(texts(view)).toContain("图 1 · 流程示意");
    expect(texts(view)).toContain("表 1 · 参数量对比");
  });

  it("开启后与解析层同源（编号 widget 与「N 节」同时出现）", () => {
    const view = mount(FIXTURE, { numbering: true });
    const dom = view.contentDOM;
    expect([...dom.querySelectorAll(".cm-heading-number")].map((el) => el.textContent)).toEqual([
      "1",
    ]);
    const labels = [...dom.querySelectorAll(".cm-crossref")].map((el) => el.textContent);
    expect(labels).toContain("1 节");
  });

  it("解析层计数不受开关影响（dialect 仍算 number）", () => {
    const d = analyzeDialect(FIXTURE);
    expect(d.headings.filter((h) => h.number).map((h) => h.number)).toEqual(["1"]);
  });
});

describe("S4 渲染：交叉引用", () => {
  it("渲染「图 1」「表 1」「1 节」「摘要」与悬空标记", () => {
    const view = mount(FIXTURE, { numbering: true });
    const dom = view.contentDOM;
    const labels = [...dom.querySelectorAll(".cm-crossref, .cm-crossref-dangling")].map(
      (el) => el.textContent,
    );
    // callout 正文里的交叉引用照常渲染（卡片是行装饰，不吞内容）
    expect(labels).toEqual([
      "图 1",
      "图 1",
      "表 1",
      "1 节",
      "未编号摘要",
      "gone（目标已删除）",
    ]);
    expect(count(view, "crossref")).toBe(5);
    expect(count(view, "crossref-dangling")).toBe(1);
  });

  it("点击交叉引用跳到目标（图 / 节）", () => {
    const view = mount(FIXTURE, { numbering: true });
    const d = analyzeDialect(FIXTURE);
    const dom = view.contentDOM;
    const figRef = [...dom.querySelectorAll(".cm-crossref")].find(
      (el) => el.textContent === "图 1",
    ) as HTMLElement;
    figRef.click();
    const figPos = d.figures.find((f) => f.figId === "flow")!.from;
    expect(view.state.selection.main.head).toBe(figPos);

    const secRef = [...dom.querySelectorAll(".cm-crossref")].find(
      (el) => el.textContent === "1 节",
    ) as HTMLElement;
    secRef.click();
    const secPos = d.headings.find((h) => h.secId === "one")!.from;
    expect(view.state.selection.main.head).toBe(secPos);
  });
});

describe("S4 渲染：脚注", () => {
  it("脚注标记按编号渲染；重复引用同号", () => {
    const view = mount(FIXTURE);
    const marks = [...view.contentDOM.querySelectorAll(".cm-fn-marker")].map(
      (el) => el.textContent,
    );
    expect(marks).toEqual(["1", "1", "2"]);
    expect(count(view, "fn-marker")).toBe(3);
  });

  it("宽屏：页边注层渲染脚注内容", async () => {
    const view = mount(FIXTURE);
    // 页边注在 ViewPlugin.measure 里定位：等两帧让 requestMeasure 跑完
    await new Promise((r) => requestAnimationFrame(r));
    await new Promise((r) => requestAnimationFrame(r));
    const notes = view.dom.querySelectorAll(
      '[data-longform="fn-margin"][data-longform-state="rendered"]',
    );
    // 一注一条（屏 9）：重复引用不重复内容，锚定首次引用
    expect(notes.length).toBe(2);
    expect(notes[0].textContent).toContain("甲");
    expect(notes[1].textContent).toContain("乙");
    expect(count(view, "fn-end")).toBe(0);
  });

  it("窄屏（≤880px）：退化为文末脚注列表，页边注不渲染", () => {
    const view = mount(FIXTURE, { narrow: true });
    expect(count(view, "fn-end")).toBe(1);
    const end = view.contentDOM.querySelector(".cm-fn-end")!;
    expect(end.textContent).toContain("甲");
    expect(end.textContent).toContain("乙");
    expect(
      view.dom.querySelectorAll(
        '[data-longform="fn-margin"][data-longform-state="rendered"]',
      ).length,
    ).toBe(0);
  });

  it("悬停脚注标记 → 悬停预览（target 命中）", () => {
    const view = mount(FIXTURE);
    const marker = view.contentDOM.querySelector(".cm-fn-marker") as HTMLElement;
    expect(marker).toBeTruthy();
    const preview = view.dom.querySelector(".cm-fn-preview") as HTMLElement;
    expect(preview).toBeTruthy();
    expect(preview.style.display).toBe("none");
    marker.dispatchEvent(new MouseEvent("mousemove", { bubbles: true }));
    expect(preview.style.display).not.toBe("none");
    expect(preview.textContent).toContain("甲");
    // 移出标记 → 隐藏
    view.contentDOM.dispatchEvent(new MouseEvent("mousemove", { bubbles: true }));
    expect(preview.style.display).toBe("none");
  });

  it("脚注定义块折叠为徽记（页边注承载内容，正文不再重复同一段文本）", () => {
    const view = mount(FIXTURE);
    // 折叠态：整块替换为一行徽记，不再有 .cm-fn-def 行装饰
    expect(view.contentDOM.querySelectorAll(".cm-fn-def").length).toBe(0);
    const collapsed = view.contentDOM.querySelectorAll(".cm-fn-def-collapsed");
    expect(collapsed.length).toBe(2);
    expect(collapsed[0].getAttribute("role")).toBe("button");
    expect(collapsed[0].getAttribute("tabindex")).toBe("0");
    expect(texts(view)).not.toContain("[^a]:");
    // 脚注正文只出现在页边注，正文流里不再重复（此前两种视口下各出现两次）
    expect(texts(view)).not.toContain("甲——第一条脚注。");
    expect(view.dom.querySelectorAll(".cm-margin-note").length).toBe(2);
  });

  it("未引用脚注定义不折叠（A42：无页边注承载，保持源码可见）", () => {
    const doc = "正文[^a]。\n\n[^a]: 有引用。\n\n[^b]: 无引用定义。\n";
    const view = mount(doc);
    expect(texts(view)).toContain("无引用定义。");
    expect(view.contentDOM.querySelectorAll(".cm-fn-def-collapsed").length).toBe(1);
    expect(view.dom.querySelectorAll(".cm-margin-note").length).toBe(1);
    // 窄屏文末注只列被引用的定义，未引用定义仍在正文里出现一次
    const narrow = mount(doc, { narrow: true });
    expect(narrow.contentDOM.querySelectorAll(".cm-fn-end").length).toBe(1);
    expect(texts(narrow).split("无引用定义。").length - 1).toBe(1);
  });

  it("多光标：非主选区进入脚注定义也展开（A44）", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const f = d.footnotes[0];
    view.dispatch({
      selection: EditorSelection.create(
        [EditorSelection.cursor(0), EditorSelection.cursor(f.from + 2)],
        0,
      ),
    });
    expect(view.contentDOM.querySelectorAll(".cm-fn-def").length).toBeGreaterThan(0);
  });

  it("光标进入定义块 → 展开源码", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const f = d.footnotes[0];
    view.dispatch({ selection: { anchor: f.from + 2 } });
    expect(view.contentDOM.querySelectorAll(".cm-fn-def").length).toBeGreaterThan(0);
    expect(texts(view)).toContain("甲——第一条脚注。");
    // 光标离开 → 重新折叠
    view.dispatch({ selection: { anchor: 0 } });
    expect(view.contentDOM.querySelectorAll(".cm-fn-def-collapsed").length).toBe(2);
  });

  it("点按折叠徽记 → 光标进入定义块（revealOnPointer）", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const f = d.footnotes[0];
    const badge = view.contentDOM.querySelector(".cm-fn-def-collapsed") as HTMLElement;
    expect(badge).toBeTruthy();
    badge.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
    const sel = view.state.selection.main;
    expect(sel.from).toBeGreaterThanOrEqual(f.from);
    expect(sel.from).toBeLessThanOrEqual(f.to);
  });

  it("折叠徽记键盘可达（Enter 展开）", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const f = d.footnotes[0];
    const badge = view.contentDOM.querySelector(".cm-fn-def-collapsed") as HTMLElement;
    badge.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    );
    const sel = view.state.selection.main;
    expect(sel.from).toBeGreaterThanOrEqual(f.from);
    expect(sel.from).toBeLessThanOrEqual(f.to);
  });
});

describe("S4 渲染：callout 与标记显隐", () => {
  it("callout 卡片：行装饰 + 类型标签；未知类型标注", () => {
    const view = mount(FIXTURE);
    expect(count(view, "callout")).toBe(2);
    expect(count(view, "callout-unknown")).toBe(1);
    const first = view.contentDOM.querySelector(".cm-callout-first")!;
    expect(first.className).toContain("cm-callout-note");
    const tags = [...view.contentDOM.querySelectorAll(".cm-callout-tag")].map(
      (el) => el.textContent,
    );
    // 屏 9 标签行 = 语义名（粗体）；原类型名（mono）**只在未知类型时**追加——
    // 已知类型再挂 `note` 会让首行读成「提示 note 提示」（v0.10.2 收口）。
    expect(tags).toEqual(["提示", "警告", "未知"]);
    const types = [...view.contentDOM.querySelectorAll(".cm-callout-type")].map(
      (el) => el.textContent,
    );
    expect(types).toEqual(["weird"]);
    // 渲染态：`> ` 前缀与 `[!type]` 标记不可见
    expect(texts(view)).not.toContain("[!note]");
    expect(texts(view)).not.toContain("> note 卡片正文。");
    expect(texts(view)).toContain("note 卡片正文。");
  });

  it("光标进入 callout → 显示源码（标记显隐）", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const c = d.callouts[0];
    view.dispatch({ selection: { anchor: c.from + 2 } });
    expect(texts(view)).toContain("[!note]");
    expect(texts(view)).toContain("> note 卡片正文。");
    view.dispatch({ selection: { anchor: 0 } });
    expect(texts(view)).not.toContain("[!note]");
  });

  it("光标进入图题注 → 显示源码", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const img = d.images.find((x) => x.figId === "flow")!;
    view.dispatch({ selection: { anchor: img.from + 2 } });
    expect(texts(view)).toContain("![流程示意]");
    view.dispatch({ selection: { anchor: 0 } });
    expect(texts(view)).not.toContain("![流程示意]");
  });

  it("源码模式下无渲染态组件（含页边注层）", () => {
    const view = mount(FIXTURE, { source: true });
    // 此前只查 contentDOM，而页边注挂在 view.dom（longformViews.ts 的 marginPlugin
    // appendChild 到 view.dom）——断言恒真，源码模式下页边注层是否回退从未被验证。
    // 修复前 renderContent 与 update 都不读 sourceMode / preserveRaw：切源码模式时
    // 页边注保持旧内容不变，preserveRaw（索引不可用）下还可能显示过期内容。
    expect(view.contentDOM.querySelectorAll("[data-longform]").length).toBe(0);
    expect(view.dom.querySelectorAll(".cm-margin-note").length).toBe(0);
    expect(view.dom.querySelectorAll('[data-longform="fn-margin"]').length).toBe(0);
  });

  it("运行中切到源码模式 → 页边注层回退（facet 变化触发重建）", () => {
    // sourceMode 是 Facet，动态切换要经 Compartment；mount() 是静态值。
    const comp = new Compartment();
    const state = EditorState.create({
      doc: FIXTURE,
      extensions: [
        linkDisplayExtension(),
        longformViewsExtension(),
        comp.of(sourceMode.of(false)),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(false),
        EditorView.editable.of(true),
      ],
    });
    const view = new EditorView({ state, parent: document.body });
    views.push(view);
    expect(view.dom.querySelectorAll(".cm-margin-note").length).toBe(2);
    view.dispatch({ effects: comp.reconfigure(sourceMode.of(true)) });
    // 修复前 update 的重建条件里没有 facet 变化项：页边注保持旧内容不变。
    expect(view.dom.querySelectorAll(".cm-margin-note").length).toBe(0);
  });
});

describe("S2-2c 点按进源码与相邻 callout", () => {
  it("点按图题注 → 光标进入区间（CM6 posAtCoords 只落边界，严格重叠不算进入）", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const img = d.images.find((x) => x.figId === "flow")!;
    const fig = view.contentDOM.querySelector(".cm-figure") as HTMLElement;
    expect(fig).toBeTruthy();
    fig.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
    const sel = view.state.selection.main;
    expect(sel.from).toBeGreaterThanOrEqual(img.from);
    expect(sel.from).toBeLessThanOrEqual(img.to);
  });

  it("点按表题注 → 光标进入区间", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const t = d.tables[0];
    const cap = view.contentDOM.querySelector(".cm-caption-table") as HTMLElement;
    expect(cap).toBeTruthy();
    cap.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
    const sel = view.state.selection.main;
    expect(sel.from).toBeGreaterThanOrEqual(t.from);
    expect(sel.from).toBeLessThanOrEqual(t.to);
  });

  it("相邻 callout 标记（无空行）归同一段落，只产生一个 callout（与内核 QuoteParagraph 合并同口径）", () => {
    // quoteParaStart 要求 `!paraOpenBefore`（dialect.ts:751-752）：同段落内的后续行
    // 不是段落起点，第二行只是第一个 callout 的正文。不同段落由空行分隔，空行已经
    // 会终止区域延伸——因此不存在「两个 callout 区域重叠、同一 .cm-line 同时拿到
    // first 与 last」的情形。
    const src = "> [!note] A\n> [!tip] B\n";
    const d = analyzeDialect(src);
    expect(d.callouts.length).toBe(1);
    expect(d.callouts[0].type).toBe("note");
    // 区域覆盖两行（连续非空引用行）
    expect(d.callouts[0].to).toBe(src.trimEnd().length);

    const view = mount(src);
    for (const line of view.contentDOM.querySelectorAll(".cm-line")) {
      const cls = line.className;
      expect(cls.includes("cm-callout-first") && cls.includes("cm-callout-last")).toBe(false);
    }
  });

  it("空行分隔的两个 callout 是两个独立区域", () => {
    const src = "> [!note] A\n>\n> [!tip] B\n";
    const d = analyzeDialect(src);
    expect(d.callouts.length).toBe(2);
    expect(d.callouts[0].to).toBeLessThanOrEqual(d.callouts[1].from);
  });
});

describe("S4 渲染：语料一致性（渲染侧）", () => {
  // 渲染侧与解析层共享同一计数（编号同源）：逐例断言渲染出的编号/标签
  // 与 analyzeDialect 的期望一致（解析层已与内核 100 例对拍）。
  const cases: Array<{ name: string; source: string }> = [
    {
      name: "figure-numbering",
      source:
        "![甲](a.png){#fig:a}\n\n![乙](b.png){#fig:b}\n\n见 [@fig:a] [@fig:b]。\n",
    },
    {
      name: "table-numbering",
      source:
        "Table: 甲 {#tbl:a}\n\n| x |\n|---|\n| 1 |\n\nTable: 乙 {#tbl:b}\n\n| y |\n|---|\n| 2 |\n\n见 [@tbl:a] [@tbl:b]。\n",
    },
    {
      name: "section-numbering",
      source: "# 一\n\n## 二 {#sec:b}\n\n见 [@sec:b]。\n",
    },
    {
      name: "footnote-order",
      source: "正文[^b] 与 [^a]，再引[^b]。\n\n[^a]: 甲。\n[^b]: 乙。\n",
    },
    {
      name: "dangling-and-unnumbered",
      source: "## 摘要 {-#sec:abs}\n\n见 [@sec:abs] [@fig:gone]。\n",
    },
  ];

  // 全量结构语料（101 例，与内核双侧对拍过）逐例过渲染层：不得抛错，
  // 且渲染出的编号/标签必须与解析层一致（编号同源）。
  it("全量结构语料过渲染层（101 例）", async () => {
    const raw = await import("../../../tests/corpus/m3-dialect-structure.json?raw");
    const corpus = JSON.parse(raw.default as string) as {
      case_count: number;
      cases: Array<{ name: string; source: string }>;
    };
    for (const c of corpus.cases) {
      const d = analyzeDialect(c.source);
      const view = mount(c.source, { numbering: true });
      const text = texts(view);
      for (const f of d.figures) {
        expect(text, `${c.name}: 图 ${f.number}`).toContain(`图 ${f.number}`);
      }
      for (const t of d.tables) {
        expect(text, `${c.name}: 表 ${t.number}`).toContain(`表 ${t.number}`);
      }
      const marks = [...view.contentDOM.querySelectorAll(".cm-fn-marker")].map(
        (el) => el.textContent,
      );
      expect(marks, `${c.name}: 脚注标记`).toEqual(
        d.footnoteRefs.map((r) => String(r.number ?? "?")),
      );
      view.destroy();
    }
    expect(corpus.cases.length).toBe(corpus.case_count);
  });

  for (const c of cases) {
    it(`渲染与解析层同源：${c.name}`, () => {
      const d: DialectStructure = analyzeDialect(c.source);
      const view = mount(c.source, { numbering: true });
      const text = texts(view);
      for (const f of d.figures) {
        expect(text).toContain(`图 ${f.number}`);
      }
      for (const t of d.tables) {
        expect(text).toContain(`表 ${t.number}`);
      }
      for (const r of d.crossrefs) {
        if (r.dangling) {
          expect(text).toContain("（目标已删除）");
          continue;
        }
        if (r.numberLabel) {
          expect(text).toContain(r.kind === "sec" ? `${r.numberLabel} 节` : r.numberLabel);
        }
      }
      const marks = [...view.contentDOM.querySelectorAll(".cm-fn-marker")].map(
        (el) => el.textContent,
      );
      const expected = d.footnoteRefs.map((r) => String(r.number ?? "?"));
      expect(marks).toEqual(expected);
    });
  }
});

describe("S1-2 linkDisplay 与长文方言的让位", () => {
  // Lezer 把 S4 的三种括号记法**全部**解析成 Link 节点（实测）：
  //   `[^a]与重复[^a]` → 一个 Link，横跨两个脚注引用与中间正文
  //                       （`[^a]:` 是合法链接引用定义，所有 `[^a]` 都成真链接）
  //   `[@fig:flow]`    → Link
  //   `> [!note] 标题`  → Link
  // linkDisplay 对 Link 节点无条件隐藏 `[` / `]` 并给中间内容打 cm-link-text。
  // 不让位时「与重复」被渲染成朱砂下划线假链接（实机取证 rgb(176,58,46) +
  // underline，已在入库基线与 m3-s4-wide.png 里），且光标进入时括号消失。

  it("相邻脚注引用之间的正文不被 linkDisplay 染成链接", () => {
    const view = mount(FIXTURE);
    const marks = [...view.contentDOM.querySelectorAll(".cm-link-text")].map(
      (el) => el.textContent ?? "",
    );
    expect(marks.some((t) => t.includes("与重复"))).toBe(false);
    // 渲染态下脚注标记由 widget 取代，正文里只剩「与重复」本身
    expect(texts(view)).toContain("与重复");
  });

  it("交叉引用由 longformViews 渲染，linkDisplay 不重复接管", () => {
    const view = mount(FIXTURE);
    expect(texts(view)).not.toContain("[@fig:flow]");
    expect(count(view, "crossref")).toBe(5);
  });

  it("光标进入交叉引用 → 源码里的 `[@fig:flow]` 括号完整可见", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const x = d.crossrefs[0];
    view.dispatch({ selection: { anchor: x.from + 2 } });
    // 标记显隐（spec §3.1）：光标所在结构内必须看到完整语法标记。
    // 让位前 linkDisplay 无条件隐藏方括号，用户看到的是 `@fig:flow`。
    expect(texts(view)).toContain("[@fig:flow]");
  });

  it("光标进入脚注引用 → 源码里的 `[^a]` 括号完整可见", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const r = d.footnoteRefs[0];
    view.dispatch({ selection: { anchor: r.from + 2 } });
    expect(texts(view)).toContain("[^a]");
  });

  it("callout 标记 `[!note]` 光标进入时括号完整可见", () => {
    const view = mount(FIXTURE);
    const d = analyzeDialect(FIXTURE);
    const c = d.callouts[0];
    view.dispatch({ selection: { anchor: c.from + 2 } });
    expect(texts(view)).toContain("[!note]");
  });
});

describe("S4 结构占位让位补全（A43/A45，v0.12.20）", () => {
  it("表块内的图片不由 FigureWidget 整段替换", () => {
    const doc = "| 图 | 说明 |\n|---|---|\n| ![图](a.png) | x |\n";
    const view = mount(doc);
    expect(view.contentDOM.querySelector(".cm-figure")).toBeNull();
    expect(viewsReplacedRanges(view.state)).toEqual([]);
    expect(texts(view)).toContain("![图](a.png)");
  });

  it("HTML 注释内的图片不由 FigureWidget 接管（避免与注释整块 replace 嵌套）", () => {
    const doc = "前 <!-- ![图](a.png) --> 后\n";
    const view = mount(doc);
    expect(view.contentDOM.querySelector(".cm-figure")).toBeNull();
    expect(viewsReplacedRanges(view.state)).toEqual([]);
    expect(texts(view)).toContain("<!-- ![图](a.png) -->");
  });

  it("表题注内的图片不由 FigureWidget 接管；表题注 widget 本身仍由本层渲染", () => {
    const doc =
      "Table: 图 ![图](a.png) {#tbl:cmp}\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";
    const view = mount(doc);
    // 表题注循环不被结构占位抑制（它是本层自有 widget）
    expect(count(view, "table-caption")).toBe(1);
    expect(view.contentDOM.querySelector(".cm-figure")).toBeNull();
    const d = analyzeDialect(doc);
    expect(d.images).toHaveLength(1);
    // 唯一被 replace 的区间就是表题注整行（图片未额外产出一段 replace）
    expect(viewsReplacedRanges(view.state)).toEqual([
      { from: d.tables[0].from, to: d.tables[0].to },
    ]);
  });
});
