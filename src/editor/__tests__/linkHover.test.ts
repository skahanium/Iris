import { describe, expect, it } from "vitest";
import { autolinkCardDom, linkCardDom } from "../linkHover";

describe("linkCardDom 悬停卡", () => {
  it("显示目标文档/块、快照与来源", () => {
    const dom = linkCardDom({
      title: "文献",
      snapshot: "关键段落",
      targetDoc: "lit.md",
      targetBlock: "l1t1t",
      sourceDoc: "note.md",
      sourceBlock: "#1/¶2",
      sourceTitle: "笔记",
      status: "ok",
    });
    // 只断言含基类，不做严格相等：后续给悬停卡加状态类（如 data-attribute 驱动的
    // 悬空/加载态）不应让这条断言变红。
    expect(dom.className).toContain("cm-link-card");
    expect(dom.textContent).toContain("文献");
    expect(dom.textContent).toContain("lit.md ^l1t1t");
    expect(dom.textContent).toContain("关键段落");
    expect(dom.textContent).toContain("见《笔记》 #1/¶2");
    expect(dom.textContent).not.toContain("见《文献》");
    expect(dom.querySelector(".cm-link-card-dangling")).toBeNull();
  });

  it("文档级链接不带块地址；悬空补失效标记", () => {
    const docOnly = linkCardDom({
      title: "笔记",
      snapshot: "笔记",
      targetDoc: "note.md",
      targetBlock: null,
      sourceDoc: "lit.md",
      sourceBlock: "#1/¶1",
      sourceTitle: "文献",
      status: "ok",
    });
    expect(docOnly.textContent).toContain("note.md");
    expect(docOnly.textContent).toContain("见《文献》 #1/¶1");

    const dangling = linkCardDom({
      title: "文献",
      snapshot: "历史快照",
      targetDoc: "lit.md",
      targetBlock: "gone",
      sourceDoc: "note.md",
      sourceBlock: "#1/¶2",
      sourceTitle: "笔记",
      status: "dangling",
    });
    expect(dangling.querySelector(".cm-link-card-dangling")?.textContent).toContain(
      "目标已删除",
    );
    expect(dangling.textContent).toContain("历史快照");
  });
});

describe("autolinkCardDom 自动链接悬停卡（v0.12.14 / A50）", () => {
  it("只显示「外部链接」与规范化 URL，不承诺打开", () => {
    const dom = autolinkCardDom("https://e.com/a");
    expect(dom.className).toContain("cm-link-card");
    expect(dom.textContent).toContain("外部链接");
    expect(dom.textContent).toContain("https://e.com/a");
    expect(dom.textContent).not.toContain("目标已删除");
  });
});
