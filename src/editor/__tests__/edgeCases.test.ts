// P1/P2/D2 双侧语料（铁律 6）：与 crates/iris-core/tests/m3_inline_spans.rs 同源。
// 源文本只用 ASCII，Rust 字节偏移与这里 UTF-16 偏移可直接对拍。

import { describe, expect, it } from "vitest";
import { analyzeDialect } from "../dialect";
import corpusRaw from "../../../tests/corpus/m3-inline-spans.json?raw";

type CorpusCase = {
  name: string;
  source: string;
  expect: {
    crossrefs: Array<{ kind: string; target_id: string; from: number; to: number }>;
    footnote_refs: Array<{ label: string; from: number; to: number }>;
  };
};

const corpus = JSON.parse(corpusRaw) as { version: number; cases: CorpusCase[] };

describe("方言 span 双侧对拍（m3-inline-spans.json）", () => {
  it("语料规模", () => {
    expect(corpus.version).toBe(1);
    expect(corpus.cases.length).toBe(6);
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
