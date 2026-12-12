import { describe, expect, it } from "vitest";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import {
  danglingLinks,
  invalidLinks,
  linkDisplayExtension,
  missingAssets,
  preserveRaw,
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
