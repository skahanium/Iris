// P7 公式块双侧语料：与 crates/iris-core/tests/m3_math_blocks.rs 同源。
// 源文本只用 ASCII；`findLongformRanges` 的块区间 + `scanBlocks` 的 trailer 对拍内核。

import { describe, expect, it } from "vitest";
import { gfmParser } from "../markdownParser";
import { findLongformRanges as findLongformRangesWithTree } from "../longform";
import { scanBlocks } from "../blockIds";
import corpusRaw from "../../../tests/corpus/m3-math-blocks.json?raw";

type CorpusCase = {
  name: string;
  source: string;
  expect: {
    math_blocks: Array<{ from: number; to: number }>;
    block_ids: string[];
  };
};

const corpus = JSON.parse(corpusRaw) as { version: number; case_count: number; cases: CorpusCase[] };

describe("公式块双侧对拍（m3-math-blocks.json）", () => {
  it("数学块语料规模", () => {
    expect(corpus.version).toBe(1);
    // 期望例数由语料自声明（case_count）给出。
    expect(corpus.cases.length).toBe(corpus.case_count);
  });

  for (const c of corpus.cases) {
    it(c.name, () => {
      const math = findLongformRangesWithTree(c.source, gfmParser.parse(c.source))
        .filter((r) => r.kind === "math-block" && r.closed !== false)
        .map((r) => ({ from: r.from, to: r.to }));
      expect(math).toEqual(c.expect.math_blocks);

      const scan = scanBlocks(c.source);
      expect(scan.trailers.map((t) => t.id)).toEqual(c.expect.block_ids);
    });
  }
});
