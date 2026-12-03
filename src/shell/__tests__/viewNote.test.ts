import { describe, expect, it } from "vitest";
import type { RowOut } from "../../ipc/bindings/RowOut";
import {
  compareFieldValues,
  parseQuerySort,
  parseViewNote,
  sortRows,
} from "../viewNote";

const TEXT = `---
type: view
name: 文献库
layout: table
folder: library/
---
# 文献库

\`\`\`iris
where: type = "source" and rating >= 4
sort: rating desc, title asc
columns: [title, rating]
\`\`\`

评分 ≥4 的文献。
`;

describe("parseViewNote", () => {
  it("抽取查询、一行摘要与说明文字，去掉开头 H1", () => {
    const parsed = parseViewNote(TEXT);
    expect(parsed.query).toContain('where: type = "source"');
    expect(parsed.summary).toBe(
      'where: type = "source" and rating >= 4 · sort: rating desc, title asc · columns: [title, rating]',
    );
    expect(parsed.explanation).toBe("评分 ≥4 的文献。");
    expect(parsed.fileSort).toEqual([
      { field: "rating", dir: "desc" },
      { field: "title", dir: "asc" },
    ]);
  });

  it("无 iris 块时 query 为 null，说明文字保留", () => {
    const parsed = parseViewNote("---\ntype: view\n---\n只有说明。\n");
    expect(parsed.query).toBeNull();
    expect(parsed.summary).toBe("");
    expect(parsed.explanation).toBe("只有说明。");
    expect(parsed.fileSort).toEqual([]);
  });

  it("多个 iris 块：只取第一块做摘要，所有块都不进说明", () => {
    const parsed = parseViewNote(
      "```iris\nwhere: a = 1\n```\n说明\n```iris\nwhere: b = 2\n```\n",
    );
    expect(parsed.query).toBe("where: a = 1");
    expect(parsed.explanation).toBe("说明");
  });

  it("CRLF、未闭合 frontmatter 与无 sort 子句", () => {
    const parsed = parseViewNote(
      "---\r\ntype: view\r\n---\r\n```iris\r\nwhere: a = 1\r\n```\r\n",
    );
    expect(parsed.query).toBe("where: a = 1");
    expect(parsed.fileSort).toEqual([]);
    expect(parseQuerySort(["sort: rating"])).toEqual([
      { field: "rating", dir: "asc" },
    ]);
  });
});

describe("sortRows", () => {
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
