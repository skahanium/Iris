import { describe, expect, it } from "vitest";
import { addTab, closeTab, remapTab, tabTitle, type DocTab } from "../tabs";

const tabs: DocTab[] = [
  { relPath: "a.md", title: "a" },
  { relPath: "b.md", title: "b" },
  { relPath: "c.md", title: "c" },
];

describe("tabs", () => {
  it("按路径去重并追加到末尾", () => {
    expect(addTab(tabs, { relPath: "b.md", title: "b" })).toBe(tabs);
    expect(addTab(tabs, { relPath: "d.md", title: "d" }).map((t) => t.relPath)).toEqual([
      "a.md",
      "b.md",
      "c.md",
      "d.md",
    ]);
  });

  it("关闭活动标签优先右邻，右侧没有则左邻", () => {
    expect(closeTab(tabs, "b.md", "b.md")).toEqual({
      tabs: [
        { relPath: "a.md", title: "a" },
        { relPath: "c.md", title: "c" },
      ],
      next: "c.md",
    });
    expect(closeTab(tabs, "c.md", "c.md").next).toBe("b.md");
  });

  it("关闭非活动标签不改变活动项；关闭最后一个返回 null", () => {
    expect(closeTab(tabs, "a.md", "b.md").next).toBe("b.md");
    expect(closeTab(tabs, "b.md", "b.md").tabs.map((t) => t.relPath)).toEqual([
      "a.md",
      "c.md",
    ]);
    expect(closeTab([{ relPath: "a.md", title: "a" }], "a.md", "a.md")).toEqual({
      tabs: [],
      next: null,
    });
  });

  it("路径不存在时保持原状态", () => {
    expect(closeTab(tabs, "x.md", "b.md")).toEqual({ tabs, next: "b.md" });
  });

  it("标题回退到路径末段，且不同目录同名可区分", () => {
    expect(tabTitle("dir/a.md", {})).toBe("a");
    expect(tabTitle("x/a.md", { "x/a.md": "X" })).toBe("X");
  });

  it("改名/移动后保持标签顺序并更新路径标题", () => {
    expect(remapTab(tabs, "b.md", "dir/b2.md", "B2")).toEqual([
      { relPath: "a.md", title: "a" },
      { relPath: "dir/b2.md", title: "B2" },
      { relPath: "c.md", title: "c" },
    ]);
    expect(remapTab(tabs, "x.md", "y.md", "Y")).toBe(tabs);
  });
});
