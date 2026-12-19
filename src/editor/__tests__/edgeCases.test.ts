// P1/P2/D2 双侧语料（铁律 6）：与 crates/iris-core/tests/m3_inline_spans.rs 同源。
// 源文本只用 ASCII，Rust 字节偏移与这里 UTF-16 偏移可直接对拍。

import { describe, expect, it } from "vitest";
import { analyzeDialect } from "../dialect";
import { gfmParser } from "../markdownParser";
import { findLongformRanges } from "../longform";
import corpusRaw from "../../../tests/corpus/m3-inline-spans.json?raw";

type CorpusCase = {
  name: string;
  source: string;
  expect: {
    crossrefs: Array<{ kind: string; target_id: string; from: number; to: number }>;
    footnote_refs: Array<{ label: string; from: number; to: number }>;
  };
};

const corpus = JSON.parse(corpusRaw) as { version: number; case_count: number; cases: CorpusCase[] };

describe("方言 span 双侧对拍（m3-inline-spans.json）", () => {
  it("边界用例语料规模", () => {
    expect(corpus.version).toBe(1);
    // 期望例数由语料自声明（case_count）给出，避免在测试里再抄一份数字。
    expect(corpus.cases.length).toBe(corpus.case_count);
  });

  it("缩进 4 空格的段落续行仍是 Math display，不误当代码块（A3 复审）", () => {
    const src = "foo\n    $$[@fig:a]$$";
    const d = analyzeDialect(src, findLongformRanges(src, gfmParser.parse(src)));
    expect(d.crossrefs).toEqual([]);
  });

  it("表题注在段落续行不计数（D1）", () => {
    const cont = "前言\nTable: 甲 {#tbl:t}\n| x |\n|---|\n| 1 |";
    expect(analyzeDialect(cont).tables).toEqual([]);
    const own = "\nTable: 甲 {#tbl:t}\n| x |\n|---|\n| 1 |";
    expect(analyzeDialect(own).tables).toHaveLength(1);
  });

  it("未闭合反引号 run 之后的代码仍被掩码（A1）", () => {
    const d = analyzeDialect("`` unclosed\n`code [@fig:a]` 后 [@fig:b]");
    expect(d.crossrefs.map((r) => r.targetId)).toEqual(["b"]);
  });

  it("跨行行内代码内的交叉引用不解析（D3）", () => {
    const d = analyzeDialect("`code\n[@fig:a]`\n");
    expect(d.crossrefs).toEqual([]);
    expect(analyzeDialect("``a ` b`` 内 [@fig:a]").crossrefs).toHaveLength(1);
    expect(analyzeDialect("``a [@fig:a] b`` 内").crossrefs).toEqual([]);
    expect(analyzeDialect("\\`[@fig:a]\\`").crossrefs).toHaveLength(1);
  });

  for (const c of corpus.cases) {
    it(c.name, () => {
      const d = analyzeDialect(c.source);
      expect({
        crossrefs: d.crossrefs.map((r) => ({
          kind: r.kind,
          target_id: r.targetId,
          from: r.from,
          to: r.to,
        })),
        footnote_refs: d.footnoteRefs.map((r) => ({
          label: r.label,
          from: r.from,
          to: r.to,
        })),
      }).toEqual(c.expect);
    });
  }
});
