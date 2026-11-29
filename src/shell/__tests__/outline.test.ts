import { describe, expect, it } from "vitest";
import {
  currentOutlineIndex,
  outlineRows,
  toggleCollapsed,
} from "../outline";
import type { OutlineItem } from "../../ipc/bindings/OutlineItem";

function item(level: number, text: string, start: number, address = `#h${start}`): OutlineItem {
  return {
    level,
    text,
    block_id: null,
    address,
    start_utf16: start,
  };
}

describe("outline 纯逻辑", () => {
  const items = [
    item(1, "一", 0, "#1"),
    item(2, "1.1", 10, "#2"),
    item(3, "1.1.1", 20, "#3"),
    item(2, "1.2", 30, "#4"),
    item(1, "二", 40, "#5"),
  ];

  it("当前标题按光标偏移取最后一个起点不晚于光标的项", () => {
    expect(currentOutlineIndex(items, null)).toBe(-1);
    expect(currentOutlineIndex(items, 0)).toBe(0);
    expect(currentOutlineIndex(items, 15)).toBe(1);
    expect(currentOutlineIndex(items, 39)).toBe(3);
    expect(currentOutlineIndex(items, 100)).toBe(4);
    expect(currentOutlineIndex([], 5)).toBe(-1);
  });

  it("层级行缩进按最小层级归零，子节点 hasChildren 正确", () => {
    const rows = outlineRows(items, new Set());
    expect(rows.map((r) => r.depth)).toEqual([0, 1, 2, 1, 0]);
    expect(rows.map((r) => r.hasChildren)).toEqual([
      true,
      true,
      false,
      false,
      false,
    ]);
  });

  it("折叠隐藏全部后代，折叠标记可切换", () => {
    const collapsed = toggleCollapsed(new Set(), "#2");
    const rows = outlineRows(items, collapsed);
    expect(rows.map((r) => r.item.text)).toEqual(["一", "1.1", "1.2", "二"]);
    expect(rows[1].collapsed).toBe(true);
    expect(rows[1].hasChildren).toBe(true);
    const reopened = toggleCollapsed(collapsed, "#2");
    expect(outlineRows(items, reopened).map((r) => r.item.text)).toEqual([
      "一",
      "1.1",
      "1.1.1",
      "1.2",
      "二",
    ]);
  });

  it("折叠父级后子级的折叠状态不影响可见性", () => {
    let collapsed = toggleCollapsed(new Set(), "#2");
    collapsed = toggleCollapsed(collapsed, "#3");
    const rows = outlineRows(items, collapsed);
    expect(rows.map((r) => r.item.text)).toEqual(["一", "1.1", "1.2", "二"]);
    expect(rows[1].collapsed).toBe(true);
  });
});
