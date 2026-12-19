import { describe, expect, it } from "vitest";
import { analyzeDialect, type DialectStructure } from "../dialect";
import { gfmParser } from "../markdownParser";
import { findLongformRanges } from "../longform";

/** B2：analyzeDialect 不再自行 parse；测试传入同一次 parse 的 math 区间。 */
const analyzeWithMath = (source: string) =>
  analyzeDialect(
    source,
    findLongformRanges(source, gfmParser.parse(source)),
  );

import corpusRaw from "../../../tests/corpus/m3-dialect-structure.json?raw";

type CorpusCase = {
  name: string;
  source: string;
  expect: unknown;
};

const corpus = JSON.parse(corpusRaw) as { version: number; case_count: number; cases: CorpusCase[] };

/** TS 语义形状 → 与 Rust `dialect_shape` 相同的 snake_case JSON（对拍用）。 */
function toShape(d: DialectStructure): unknown {
  return {
    headings: d.headings.map((h) => ({
      text: h.text,
      level: h.level,
      sec_id: h.secId,
      unnumbered: h.unnumbered,
      number: h.number,
    })),
    figures: d.figures.map((f) => ({
      fig_id: f.figId,
      caption: f.caption,
      number: f.number,
    })),
    tables: d.tables.map((t) => ({
      tbl_id: t.tblId,
      caption: t.caption,
      number: t.number,
    })),
    callouts: d.callouts.map((c) => ({
      type: c.type,
      title: c.title,
      known: c.known,
    })),
    footnotes: d.footnotes.map((f) => ({ label: f.label, number: f.number })),
    crossrefs: d.crossrefs.map((r) => ({
      kind: r.kind,
      target_id: r.targetId,
      number_label: r.numberLabel,
      dangling: r.dangling,
    })),
  };
}

describe("dialect 语义镜像（铁律 6，与内核对拍 m3-dialect-structure.json）", () => {
  it("语料版本与规模", () => {
    expect(corpus.version).toBe(1);
    // 例数精确锁定：语料缩水必须被拦（期望值来自语料自声明的 case_count，Rust 侧同源）。
    expect(corpus.cases.length).toBe(corpus.case_count);
  });

  for (const c of corpus.cases) {
    it(c.name, () => {
      expect(toShape(analyzeWithMath(c.source))).toEqual(c.expect);
    });
  }
});
