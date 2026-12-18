import { describe, expect, it } from "vitest";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import {
  danglingLinks,
  invalidLinks,
  linkActivationExtension,
  linkDisplayReplacedRanges,
  linkDisplayExtension,
  missingAssets,
  preserveRaw,
  type LinkTarget,
} from "../linkDisplay";
import { sourceMode } from "../blockIds";
import { linkViews, type LinkView } from "../linkViews";

function viewOf(v: Partial<LinkView> & { raw: string }): LinkView {
  return {
    kind: "doc",
    status: "ok",
    snapshot: "",
    sourceDoc: "note.md",
    sourceBlock: "#1/¶1",
    sourceTitle: "笔记",
    targetDoc: null,
    targetBlock: null,
    title: "",
    ...v,
  };
}

function makeView(
  doc: string,
  dangling: string[] = [],
  views: LinkView[] = [],
  missing: Array<[string, string]> = [],
  rawMode = false,
  invalid: Array<[string, string]> = [],
) {
  const host = document.createElement("div");
  document.body.append(host);
  const comp = new Compartment();
  const map = new Map(views.map((v) => [v.raw, v]));
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        linkDisplayExtension(),
        danglingLinks.of(new Set(dangling)),
        linkViews.of(map),
        missingAssets.of(new Map(missing)),
        invalidLinks.of(new Map(invalid)),
        preserveRaw.of(rawMode),
        comp.of(sourceMode.of(false)),
      ],
    }),
    parent: host,
  });
  return { view, host, comp };
}

describe("linkDisplay", () => {
  it("普通模式隐藏路径与方括号，只显示链接文字", () => {
    const { view, host } = makeView("前 [显示 **粗体**](b.md) 后");
    expect(view.state.doc.toString()).toBe("前 [显示 **粗体**](b.md) 后");
    expect(view.dom.querySelector(".cm-link-text")).toBeTruthy();
    expect(view.dom.textContent).not.toContain("b.md");
    expect(view.dom.textContent).toContain("显示");
    expect(view.dom.textContent).not.toContain("[显示");
    view.destroy();
    host.remove();
  });

  it("表块内的链接不产出嵌套替换（A45）", () => {
    const { view, host } = makeView("| 链接 |\n|---|\n| [显示](b.md) |\n");
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.textContent ?? "").toContain("[显示](b.md)");
    view.destroy();
    host.remove();
  });

  it("悬空链接显示目标已删除标记，保持快照文字", () => {
    const { view, host } = makeView("见 [历史快照](missing.md)。", [
      "[历史快照](missing.md)",
    ]);
    expect(view.dom.textContent).toContain("历史快照");
    expect(view.dom.textContent).toContain("目标已删除");
    expect(view.dom.querySelector(".cm-link-dangling-note")).toBeTruthy();
    expect(view.dom.textContent).not.toContain("missing.md");
    view.destroy();
    host.remove();
  });

  it("源码模式恢复完整链接语法", () => {
    const { view, host, comp } = makeView("[显示](b.md)");
    expect(view.dom.querySelector(".cm-link-text")).toBeTruthy();
    view.dispatch({ effects: comp.reconfigure(sourceMode.of(true)) });
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.textContent).toContain("[显示](b.md)");
    view.destroy();
    host.remove();
  });

  it("代码围栏/行内代码里的链接不被当成链接装饰", () => {
    const { view, host } = makeView("`[代码](b.md)`\n\n```\n[围栏](c.md)\n```\n");
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.textContent).toContain("b.md");
    view.destroy();
    host.remove();
  });

  it("嵌入段落只隐藏链接路径，保留 {.embed} 标记", () => {
    const { view, host } = makeView("[嵌入](b.md){.embed}");
    expect(view.dom.querySelector(".cm-link-text")?.textContent).toBe("嵌入");
    expect(view.dom.textContent).not.toContain("b.md");
    expect(view.dom.textContent).toContain("{.embed}");
    view.destroy();
    host.remove();
  });

  it("块引用显示 ［引：］ 出处框，文档链接保持普通形式", () => {
    const { view, host } = makeView(
      "见 [关键段落](lit.md#^l1t1t) 与 [笔记](note.md)。",
      [],
      [
        viewOf({
          raw: "[关键段落](lit.md#^l1t1t)",
          kind: "block",
          snapshot: "关键段落",
          targetDoc: "lit.md",
          targetBlock: "l1t1t",
          title: "文献",
        }),
        viewOf({
          raw: "[笔记](note.md)",
          kind: "doc",
          snapshot: "笔记",
          targetDoc: "note.md",
          title: "笔记",
        }),
      ],
    );
    const brackets = [...view.dom.querySelectorAll(".cm-link-ref-bracket")].map(
      (n) => n.textContent,
    );
    expect(brackets).toEqual(["［引：", "］"]);
    expect(view.dom.textContent).toContain("关键段落");
    // 普通文档链接不加引框
    expect(view.dom.textContent).toContain("笔记");
    expect(view.state.doc.toString()).toContain("(lit.md#^l1t1t)"); // 装饰不改文档
    view.destroy();
    host.remove();
  });

  it("独占段落嵌入渲染为只读卡片，含标题与内容", () => {
    const raw = "[关键段落](lit.md#^l1t1t)";
    const { view, host } = makeView(`${raw}\n\n正文`, [], [
      viewOf({
        raw,
        kind: "embed",
        snapshot: "关键段落",
        targetDoc: "lit.md",
        targetBlock: "l1t1t",
        title: "文献",
        content: "嵌入的目标内容",
      }),
    ]);
    const card = view.dom.querySelector(".cm-embed");
    expect(card).toBeTruthy();
    expect(card?.textContent).toContain("文献");
    expect(card?.textContent).toContain("嵌入的目标内容");
    expect(view.dom.textContent).not.toContain("lit.md");
    expect(view.state.doc.toString()).toBe(`${raw}\n\n正文`); // 嵌入只读，不改文档字节
    view.destroy();
    host.remove();
  });

  it("嵌入缺失目标退化为快照 + 目标已删除占位", () => {
    const raw = "[历史快照](lit.md#^gone)";
    const { view, host } = makeView(raw, [], [
      viewOf({
        raw,
        kind: "embed",
        status: "dangling",
        snapshot: "历史快照",
        targetDoc: "lit.md",
        targetBlock: "gone",
        title: "文献",
      }),
    ]);
    const card = view.dom.querySelector(".cm-embed");
    expect(card?.getAttribute("data-dangling")).toBe("true");
    expect(card?.textContent).toContain("历史快照");
    expect(card?.textContent).toContain("目标已删除");
    view.destroy();
    host.remove();
  });

  it("同一链接行内出现时不渲染嵌入卡片", () => {
    const raw = "[关键段落](lit.md#^l1t1t)";
    const { view, host } = makeView(`前 ${raw} 后`, [], [
      viewOf({
        raw,
        kind: "embed",
        snapshot: "关键段落",
        targetDoc: "lit.md",
        targetBlock: "l1t1t",
        title: "文献",
        content: "内容",
      }),
    ]);
    expect(view.dom.querySelector(".cm-embed")).toBeNull();
    expect(view.dom.querySelector(".cm-link-text")?.textContent).toBe("关键段落");
    view.destroy();
    host.remove();
  });

  it("带行尾 ^id 的独占链接仍按嵌入解析（spec §2.4）", () => {
    const raw = "[关键段落](lit.md#^l1t1t)";
    const { view, host } = makeView(`${raw} ^a1b2c`, [], [
      viewOf({
        raw,
        kind: "embed",
        snapshot: "关键段落",
        targetDoc: "lit.md",
        targetBlock: "l1t1t",
        title: "文献",
        content: "内容",
      }),
    ]);
    expect(view.dom.querySelector(".cm-embed")).toBeTruthy();
    view.destroy();
    host.remove();
  });

  it("嵌入后缀 { .embed } 空白变体同样渲染卡片", () => {
    const raw = "[关键段落](lit.md#^l1t1t)";
    const { view, host } = makeView(`${raw} { .embed }`, [], [
      viewOf({
        raw,
        kind: "embed",
        snapshot: "关键段落",
        targetDoc: "lit.md",
        targetBlock: "l1t1t",
        title: "文献",
        content: "内容",
      }),
    ]);
    expect(view.dom.querySelector(".cm-embed")).toBeTruthy();
    expect(view.dom.textContent).not.toContain("{ .embed }");
    view.destroy();
    host.remove();
  });

  it("缺失附件渲染占位框 + 路径；存在附件与 URL 不占位", () => {
    const img = "![缺图](assets/missing.png)";
    const link = "[附件](files/x.pdf)";
    const { view, host } = makeView(
      `${img} 与 ${link} 与 ![好图](assets/ok.png) 与 [网页](https://e.com)`,
      [],
      [],
      [
        [img, "assets/missing.png"],
        [link, "files/x.pdf"],
      ],
    );
    const boxes = [...view.dom.querySelectorAll(".cm-asset-missing")];
    expect(boxes.map((b) => b.textContent)).toEqual([
      "〔缺失附件 · assets/missing.png〕",
      "〔缺失附件 · files/x.pdf〕",
    ]);
    expect(view.dom.textContent).toContain("好图");
    expect(view.dom.textContent).toContain("网页");
    expect(view.state.doc.toString()).toContain("assets/missing.png"); // 装饰不改文档
    view.destroy();
    host.remove();
  });

  it("缺失附件嵌套在链接内时跳过子节点，不产生重叠装饰", () => {
    const img = "![缺图](a.png)";
    const outer = `[${img}](x.zip)`;
    const { view, host } = makeView(outer, [], [], [
      [img, "a.png"],
      [outer, "x.zip"],
    ]);
    // 外层链接先命中并替换，内层图片被跳过（不抛错、只一个占位）。
    expect(view.dom.querySelectorAll(".cm-asset-missing")).toHaveLength(1);
    expect(view.dom.textContent).toContain("x.zip");
    view.destroy();
    host.remove();
  });

  it("非法/逃逸链接显示不可跳转占位，源码保留原文", () => {
    const raw = "[逃逸](../out.md)";
    const { view, host } = makeView("见 " + raw + " 后", [], [], [], false, [
      [raw, "../out.md"],
    ]);
    expect(view.dom.textContent).toContain("〔非法链接 · ../out.md〕");
    expect(view.dom.textContent).not.toContain("逃逸");
    expect(view.state.doc.toString()).toContain(raw);
    view.destroy();
    host.remove();
  });

  it("索引不可用时保留原文：不隐藏路径与语法", () => {
    const { view, host } = makeView("见 [显示](b.md#^a1b2c)。", [], [], [], true);
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.textContent).toContain("[显示](b.md#^a1b2c)");
    view.destroy();
    host.remove();
  });
});

describe("linkDisplay · 结构占位让位（A43/A45 补全，v0.12.20）", () => {
  it("表题注内的链接不被链接层改写", () => {
    const doc = "Table: 见 [链接](b.md) {#tbl:cmp}\n\n| a |\n|---|\n| 1 |\n";
    const { view, host } = makeView(doc);
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(linkDisplayReplacedRanges(view.state)).toEqual([]);
    expect(view.dom.textContent ?? "").toContain("[链接](b.md)");
    view.destroy();
    host.remove();
  });

  it("表块 / 表题注内的自动链接不产出嵌套 mark（归一用 structuralClaimRanges）", () => {
    for (const doc of [
      "| 地址 |\n|---|\n| https://bare.example/x |\n",
      "Table: 见 https://bare.example/x {#tbl:cmp}\n\n| a |\n|---|\n| 1 |\n",
    ]) {
      const { view, host } = makeView(doc);
      expect(view.dom.querySelector(".cm-link-text"), doc).toBeNull();
      expect(view.dom.textContent ?? "").toContain("https://bare.example/x");
      view.destroy();
      host.remove();
    }
  });

  it("代码 / 行内代码内的自动链接仍不装饰（去掉 syntax.masks 分支未回退）", () => {
    for (const doc of [
      "`https://bare.example/x`\n",
      "```\nhttps://bare.example/x\n```\n",
      "数学 $https://bare.example/x$\n",
    ]) {
      const { view, host } = makeView(doc);
      expect(view.dom.querySelector(".cm-link-text"), doc).toBeNull();
      view.destroy();
      host.remove();
    }
  });

  it("表内的未解析 / 缺失 / 非法图片均不产出嵌套 replace", () => {
    // 未解析的引用式图片（原会产出 UnresolvedImageRefPlaceholder）
    const unresolved = "![x][missing]";
    const u = makeView(`| 图 |\n|---|\n| ${unresolved} |\n`);
    expect(u.view.dom.querySelector(".cm-asset-missing")).toBeNull();
    expect(linkDisplayReplacedRanges(u.view.state)).toEqual([]);
    expect(u.view.dom.textContent ?? "").toContain(unresolved);
    u.view.destroy();
    u.host.remove();

    // 缺失附件（原会产出 AssetPlaceholder）
    const missing = "![缺图](assets/missing.png)";
    const m = makeView(
      `| 图 |\n|---|\n| ${missing} |\n`,
      [],
      [],
      [[missing, "assets/missing.png"]],
    );
    expect(m.view.dom.querySelector(".cm-asset-missing")).toBeNull();
    expect(linkDisplayReplacedRanges(m.view.state)).toEqual([]);
    expect(m.view.dom.textContent ?? "").toContain(missing);
    m.view.destroy();
    m.host.remove();

    // 非法 / 逃逸链接（原会产出 InvalidLinkPlaceholder）
    const invalid = "![逃逸](../out.png)";
    const i = makeView(
      `| 图 |\n|---|\n| ${invalid} |\n`,
      [],
      [],
      [],
      false,
      [[invalid, "../out.png"]],
    );
    expect(i.view.dom.querySelector(".cm-invalid-link")).toBeNull();
    expect(linkDisplayReplacedRanges(i.view.state)).toEqual([]);
    expect(i.view.dom.textContent ?? "").toContain(invalid);
    i.view.destroy();
    i.host.remove();
  });
});

describe("linkDisplay · A51 引用式链接按 IR 构造门控（v0.12.14）", () => {
  it("无定义的引用式链接原文呈现：不隐藏括号、不染色、无 role=link", () => {
    const { view, host } = makeView("见 [foo] 与 [bar][baz]。");
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.querySelector('[role="link"]')).toBeNull();
    expect(view.dom.textContent).toContain("[foo]");
    expect(view.dom.textContent).toContain("[bar][baz]");
    view.destroy();
    host.remove();
  });

  it("有定义的引用式链接与内联链接同一呈现", () => {
    const { view, host } = makeView("见 [显示][ref]。\n\n[ref]: b.md\n");
    const el = view.dom.querySelector(".cm-link-text");
    expect(el?.textContent).toBe("显示");
    expect(el?.getAttribute("role")).toBe("link");
    expect(el?.getAttribute("tabindex")).toBe("0");
    // 链接语法（`[显示][ref]`）被隐藏；定义行按 spec 保持源码可见，所以 b.md 仍出现在那一行。
    expect(view.dom.textContent).not.toContain("[显示][ref]");
    view.destroy();
    host.remove();
  });

  it("[[wikilink]] 原文呈现（C34 推 1.x，不得画成假链接）", () => {
    const { view, host } = makeView("见 [[知识图谱]]。");
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    expect(view.dom.textContent).toContain("[[知识图谱]]");
    view.destroy();
    host.remove();
  });

  it("未解析的引用式图片：alt 文本 + 显式提示", () => {
    const { view, host } = makeView("![示意图][missing]\n");
    const el = view.dom.querySelector(".cm-asset-missing");
    expect(el?.textContent).toContain("示意图");
    expect(el?.textContent).toContain("引用定义缺失");
    expect(view.state.doc.toString()).toBe("![示意图][missing]\n");
    view.destroy();
    host.remove();
  });

  it("引用定义行保持源码可见、不被装饰", () => {
    const { view, host } = makeView("见 [显示][ref]。\n\n[ref]: b.md\n");
    expect(view.dom.textContent).toContain("[ref]: b.md");
    view.destroy();
    host.remove();
  });
});

describe("linkDisplay · A50 自动链接呈现（v0.12.14）", () => {
  it("尖括号自动链接：内层文字按链接呈现（role=link + tabindex）", () => {
    const { view, host } = makeView("见 <https://e.com/a> 后");
    const el = view.dom.querySelector(".cm-link-text");
    expect(el?.textContent).toBe("https://e.com/a");
    expect(el?.getAttribute("role")).toBe("link");
    expect(el?.getAttribute("tabindex")).toBe("0");
    view.destroy();
    host.remove();
  });

  it("裸 URL / www. / 邮箱：整段按链接呈现", () => {
    for (const doc of [
      "见 https://bare.example.com/x 后",
      "见 www.example.com 后",
      "见 a@b.com 后",
    ]) {
      const { view, host } = makeView(doc);
      const el = view.dom.querySelector(".cm-link-text");
      expect(el, doc).toBeTruthy();
      expect(el?.getAttribute("role"), doc).toBe("link");
      view.destroy();
      host.remove();
    }
  });

  it("行内代码掩码内的 URL 不装饰", () => {
    const { view, host } = makeView("见 `https://e.com/a` 后");
    expect(view.dom.querySelector(".cm-link-text")).toBeNull();
    view.destroy();
    host.remove();
  });

  it("源码模式与 preserveRaw 下不装饰", () => {
    const raw = makeView("见 <https://e.com/a> 后", [], [], [], true);
    expect(raw.view.dom.querySelector(".cm-link-text")).toBeNull();
    raw.view.destroy();
    raw.host.remove();
    const src = makeView("见 <https://e.com/a> 后");
    src.view.dispatch({ effects: src.comp.reconfigure(sourceMode.of(true)) });
    expect(src.view.dom.querySelector(".cm-link-text")).toBeNull();
    src.view.destroy();
    src.host.remove();
  });
});

describe("linkDisplay · A50 链接激活（v0.12.14）", () => {
  function activationView(doc: string, views: LinkView[], invalid: Array<[string, string]> = []) {
    const opened: LinkTarget[] = [];
    const host = document.createElement("div");
    document.body.append(host);
    const view = new EditorView({
      state: EditorState.create({
        doc,
        extensions: [
          linkDisplayExtension(),
          linkActivationExtension((t) => opened.push(t)),
          danglingLinks.of(new Set()),
          linkViews.of(new Map(views.map((v) => [v.raw, v]))),
          missingAssets.of(new Map()),
          invalidLinks.of(new Map(invalid)),
          preserveRaw.of(false),
          sourceMode.of(false),
        ],
      }),
      parent: host,
    });
    return { view, host, opened };
  }

  it("⌘+点击内部链接 → 回调目标；普通点击不回调", () => {
    const { view, host, opened } = activationView("见 [目标](b.md) 后", [
      viewOf({ raw: "[目标](b.md)", targetDoc: "b.md" }),
    ]);
    const el = view.dom.querySelector<HTMLElement>(".cm-link-text")!;
    el.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    expect(opened).toHaveLength(0);
    el.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, metaKey: true }));
    expect(opened).toEqual([{ doc: "b.md", block: null }]);
    view.destroy();
    host.remove();
  });

  it("块引用带 targetBlock 时透传块 ID", () => {
    const { view, host, opened } = activationView("见 [快照](b.md#^k7f2a) 后", [
      viewOf({ raw: "[快照](b.md#^k7f2a)", targetDoc: "b.md", targetBlock: "k7f2a" }),
    ]);
    const el = view.dom.querySelector<HTMLElement>(".cm-link-text")!;
    el.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, ctrlKey: true }));
    expect(opened).toEqual([{ doc: "b.md", block: "k7f2a" }]);
    view.destroy();
    host.remove();
  });

  it("聚焦链接后回车 → 回调", () => {
    const { view, host, opened } = activationView("见 [目标](b.md) 后", [
      viewOf({ raw: "[目标](b.md)", targetDoc: "b.md" }),
    ]);
    const el = view.dom.querySelector<HTMLElement>(".cm-link-text")!;
    el.focus();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(opened).toEqual([{ doc: "b.md", block: null }]);
    view.destroy();
    host.remove();
  });

  it("自动链接（外部 URL）与非法链接不回调", () => {
    const auto = activationView("见 <https://e.com/a> 后", []);
    const autoEl = auto.view.dom.querySelector<HTMLElement>(".cm-link-text")!;
    autoEl.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, metaKey: true }));
    expect(auto.opened).toHaveLength(0);
    auto.view.destroy();
    auto.host.remove();

    // 非法/逃逸链接按既有口径整节点替换为占位（没有 .cm-link-text），激活扩展无从触发；
    // 这里额外断言占位本身也不回调。
    const bad = activationView(
      "见 [逃逸](../out.md) 后",
      [viewOf({ raw: "[逃逸](../out.md)", targetDoc: "../out.md" })],
      [["[逃逸](../out.md)", "../out.md"]],
    );
    expect(bad.view.dom.querySelector(".cm-link-text")).toBeNull();
    const placeholder = bad.view.dom.querySelector<HTMLElement>(".cm-invalid-link")!;
    placeholder.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, metaKey: true }));
    expect(bad.opened).toHaveLength(0);
    bad.view.destroy();
    bad.host.remove();
  });
});
