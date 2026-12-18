// 模型层结构占位 accessor（v0.12.20 B7c 归一）：唯一来源 = `structuralClaimRanges`。
//
// 覆盖：表块 / 表题注 / HTML 块 / frontmatter 全在列；dialect 数组（tableBlocks /
// tables / frontmatter）按 `model.bom` 平移到 source 坐标；返回按 from 升序且合并
// 重叠；同一 model 走 WeakMap 缓存；`overlapsStructural` 的二分判据。

import { describe, expect, it } from "vitest";
import { buildEditorModel } from "../editorModel";
import { overlapsStructural, structuralClaimRanges } from "../structuralClaims";

describe("structuralClaimRanges：唯一模型层结构占位 accessor（v0.12.20）", () => {
  it("表块、表题注、HTML 块与 frontmatter 全在列，按 from 升序", () => {
    const src = [
      "---",
      "title: x",
      "---",
      "",
      "Table: 说明 {#tbl:cmp}",
      "",
      "| a | b |",
      "|---|---|",
      "| 1 | 2 |",
      "",
      "<div>",
      "hi",
      "</div>",
      "",
    ].join("\n");
    const model = buildEditorModel(src);
    expect(model.frontmatter).not.toBeNull();
    expect(model.tables).toHaveLength(1);
    expect(model.tableBlocks).toHaveLength(1);
    const html = model.syntax.constructs.find((c) => c.id === "html_block");
    expect(html).toBeTruthy();

    const expected = [
      { from: model.frontmatter!.from + model.bom, to: model.frontmatter!.to + model.bom },
      { from: model.tables[0].from + model.bom, to: model.tables[0].to + model.bom },
      {
        from: model.tableBlocks[0].from + model.bom,
        to: model.tableBlocks[0].to + model.bom,
      },
      { from: html!.start_utf16, to: html!.end_utf16 },
    ].sort((a, b) => a.from - b.from || a.to - b.to);

    const claims = structuralClaimRanges(model);
    expect(claims).toEqual(expected);
    // 升序且互不重叠（合并后的不变量）
    for (let i = 1; i < claims.length; i += 1) {
      expect(claims[i].from).toBeGreaterThanOrEqual(claims[i - 1].to);
    }
    // 表题注是 v0.12.20 补进来的：缺了它题注内公式 / 链接 / 图片会被改写
    expect(claims).toContainEqual({
      from: model.tables[0].from + model.bom,
      to: model.tables[0].to + model.bom,
    });
  });

  it("dialect 数组按 model.bom 平移到 source 坐标（带 BOM 的表题注 + 表块）", () => {
    const base = "Table: 说明 {#tbl:cmp}\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";
    const plain = buildEditorModel(base);
    const withBom = buildEditorModel(`\uFEFF${base}`);
    expect(withBom.bom).toBe(1);
    expect(withBom.tables).toHaveLength(1);
    expect(withBom.tableBlocks).toHaveLength(1);
    // dialect 坐标剥 BOM（两张模型同值），accessor 输出须按 bom 平移
    expect(withBom.tables[0].from).toBe(plain.tables[0].from);
    const shifted = structuralClaimRanges(withBom).map((r) => ({
      from: r.from - 1,
      to: r.to - 1,
    }));
    expect(shifted).toEqual(structuralClaimRanges(plain));
  });

  it("重叠区间合并（HTML table 的 tableBlock 与 html_table 构造只出一段）", () => {
    const src = "<table>\n<tr><td>x</td></tr>\n</table>\n";
    const model = buildEditorModel(src);
    const htmlTable = model.syntax.constructs.find((c) => c.id === "html_table");
    expect(htmlTable).toBeTruthy();
    const claims = structuralClaimRanges(model);
    expect(claims).toEqual([{ from: htmlTable!.start_utf16, to: htmlTable!.end_utf16 }]);
  });

  it("按 model 做 WeakMap 缓存：同一模型只计算一次", () => {
    const model = buildEditorModel("| a |\n|---|\n| 1 |\n");
    const first = structuralClaimRanges(model);
    expect(structuralClaimRanges(model)).toBe(first);
    // 不同模型（不同文本）不共享缓存数组
    const other = buildEditorModel("| a |\n|---|\n| 2 |\n");
    expect(other).not.toBe(model);
    expect(structuralClaimRanges(other)).not.toBe(first);
  });

  it("overlapsStructural：严格重叠、边界相接不算（二分对有序合并数组成立）", () => {
    const claims = [
      { from: 10, to: 20 },
      { from: 30, to: 40 },
    ];
    expect(overlapsStructural(claims, 0, 10)).toBe(false); // 相接
    expect(overlapsStructural(claims, 20, 30)).toBe(false); // 间隙
    expect(overlapsStructural(claims, 9, 11)).toBe(true);
    expect(overlapsStructural(claims, 19, 21)).toBe(true);
    expect(overlapsStructural(claims, 25, 31)).toBe(true);
    expect(overlapsStructural(claims, 35, 36)).toBe(true);
    expect(overlapsStructural(claims, 40, 50)).toBe(false); // 相接
    expect(overlapsStructural(claims, 0, 100)).toBe(true);
    expect(overlapsStructural([], 0, 100)).toBe(false);
    expect(overlapsStructural(claims, 15, 15)).toBe(false); // 空区间不算重叠
  });
});
