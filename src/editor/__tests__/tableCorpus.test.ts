// M3 S5 表格网格语义语料（铁律 6）：与内核 m3_table_corpus 共享同一期望。
// 变换（ops）是组件职责——TS 执行升格/降格并对拍产物文本；网格形态两侧共检。

import { describe, expect, it } from "vitest";

import {
  mergeCells,
  parseGfm,
  parseHtml,
  splitCell,
  toGfm,
  toGridShape,
  toHtml,
  type Grid,
} from "../tableGrid";

interface CorpusCase {
  name: string;
  kind: "grid" | "upgrade" | "downgrade" | "error";
  html?: string;
  source?: string;
  ops?: Array<
    | { op: "merge"; r0: number; c0: number; r1: number; c1: number }
    | { op: "split"; r: number; c: number }
  >;
  expect_html?: string;
  expect_gfm?: string;
  expect_grid?: unknown;
  expect_error?: string;
}

function applyOps(grid: Grid, ops: NonNullable<CorpusCase["ops"]>): Grid {
  let g = grid;
  for (const op of ops) {
    g = op.op === "merge" ? mergeCells(g, op.r0, op.c0, op.r1, op.c1) : splitCell(g, op.r, op.c);
  }
  return g;
}

describe("表格语料：m3-table-roundtrip 双侧共享期望", () => {
  it("逐例对拍（含升格/降格变换与坏表容错）", async () => {
    const raw = await import("../../../tests/corpus/m3-table-roundtrip.json?raw");
    const corpus = JSON.parse(raw.default as string) as { case_count: number; cases: CorpusCase[] };
    expect(corpus.cases.length).toBe(corpus.case_count);
    for (const c of corpus.cases) {
      if (c.kind === "grid") {
        const shape = toGridShape(parseHtml(c.html!));
        expect(shape, c.name).toEqual(c.expect_grid);
      } else if (c.kind === "upgrade") {
        const g = applyOps(parseGfm(c.source!), c.ops!);
        expect(toHtml(g), `${c.name}: 升格产物`).toBe(c.expect_html);
        expect(toGridShape(parseHtml(c.expect_html!)), `${c.name}: 产物网格`).toEqual(
          c.expect_grid,
        );
      } else if (c.kind === "downgrade") {
        const g = applyOps(parseHtml(c.source!), c.ops!);
        expect(toGfm(g), `${c.name}: 降格产物`).toBe(c.expect_gfm);
      } else {
        let msg = "";
        try {
          parseHtml(c.html!);
        } catch (e) {
          msg = (e as Error).message;
        }
        expect(msg, `${c.name}: 应显式失败`).toContain(c.expect_error!);
      }
    }
  });
});
