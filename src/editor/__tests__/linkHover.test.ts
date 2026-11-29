import { describe, expect, it } from "vitest";
import { linkCardDom } from "../linkHover";

describe("linkCardDom 悬停卡", () => {
  it("显示目标文档/块、快照与来源", () => {
    const dom = linkCardDom({
      title: "文献",
      snapshot: "关键段落",
      targetDoc: "lit.md",
      targetBlock: "l1t1t",
      status: "ok",
    });
    expect(dom.className).toBe("cm-link-card");
    expect(dom.textContent).toContain("文献");
    expect(dom.textContent).toContain("lit.md ^l1t1t");
    expect(dom.textContent).toContain("关键段落");
    expect(dom.textContent).toContain("见《文献》 ^l1t1t");
    expect(dom.querySelector(".cm-link-card-dangling")).toBeNull();
  });

  it("文档级链接不带块地址；悬空补失效标记", () => {
    const docOnly = linkCardDom({
      title: "笔记",
      snapshot: "笔记",
      targetDoc: "note.md",
      targetBlock: null,
      status: "ok",
    });
    expect(docOnly.textContent).toContain("note.md");
    expect(docOnly.textContent).toContain("见《笔记》");

    const dangling = linkCardDom({
      title: "文献",
      snapshot: "历史快照",
      targetDoc: "lit.md",
      targetBlock: "gone",
      status: "dangling",
    });
    expect(dangling.querySelector(".cm-link-card-dangling")?.textContent).toContain(
      "目标已删除",
    );
    expect(dangling.textContent).toContain("历史快照");
  });
});
