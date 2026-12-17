// v0.12.15 / B6b：视图笔记的结构解析已归内核只读 IPC `view_note_model`，
// `viewNote.ts` 只剩展示层本地排序。排序语义用例原样保留。
import { describe, expect, it } from "vitest";
import type { RowOut } from "../../ipc/bindings/RowOut";
import { compareFieldValues, sortRows } from "../viewNote";

describe("viewNote 展示层本地排序", () => {
  const rows: RowOut[] = [
    { path: "a.md", fields: { rating: 4, title: "乙" } },
    { path: "b.md", fields: { rating: 5, title: "甲" } },
    { path: "c.md", fields: { rating: 4 } },
    { path: "d.md", fields: { rating: null } },
  ];

  it("数字升/降序；null 最小；同值保持原顺序", () => {
    expect(
      sortRows(rows, { field: "rating", dir: "asc" }).map((r) => r.path),
    ).toEqual(["d.md", "a.md", "c.md", "b.md"]);
    expect(
      sortRows(rows, { field: "rating", dir: "desc" }).map((r) => r.path),
    ).toEqual(["b.md", "a.md", "c.md", "d.md"]);
  });

  it("缺失字段按 null；无本地排序保持内核顺序", () => {
    const missing: RowOut[] = [
      { path: "x.md", fields: {} },
      { path: "y.md", fields: { title: "a" } },
    ];
    expect(
      sortRows(missing, { field: "title", dir: "asc" }).map((r) => r.path),
    ).toEqual(["x.md", "y.md"]);
    expect(sortRows(rows, null)).toBe(rows);
  });

  it("跨类型 rank 与数组字典序", () => {
    expect(compareFieldValues(true, 1)).toBeLessThan(0);
    expect(compareFieldValues(1, "1")).toBeLessThan(0);
    expect(compareFieldValues(["a", "b"], ["a", "c"])).toBeLessThan(0);
    expect(compareFieldValues(["a"], ["a", "b"])).toBeLessThan(0);
  });
});
