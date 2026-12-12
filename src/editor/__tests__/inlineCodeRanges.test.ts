// A1 回归：行内代码区间扫描器。
// 1) 显式钉未闭合长 run 之后仍有合法短 run（v0.11.22 的 break 回归）；
// 2) 小字母表枚举与 GFM parser 的 InlineCode 区间对拍，防止状态机再写出新分叉。

import { describe, expect, it } from "vitest";
import { inlineCodeRanges } from "../dialect";
import { gfmParser } from "../markdownParser";

function refRanges(src: string): Array<[number, number]> {
  const out: Array<[number, number]> = [];
  gfmParser.parse(src).iterate({
    enter: (node) => {
      if (node.name === "InlineCode") out.push([node.from, node.to]);
    },
  });
  return out;
}

describe("inlineCodeRanges", () => {
  it("未闭合长 run 只跳过自身，后续短 run 仍是代码", () => {
    const src = "`` unclosed\n`code [@fig:a]` 后 [@fig:b]";
    expect(inlineCodeRanges(src)).toEqual([[12, 27]]);
    const ranges = refRanges(src);
    expect(ranges).toEqual([[12, 27]]);
  });

  it("反斜杠只转义一个反引号（CommonMark/comrak 口径）", () => {
    // \`\`a`：第一个反引号被转义，第二个开 code span，最后的 ` 闭合
    expect(inlineCodeRanges("\\``a`")).toEqual([[2, 5]]);
    expect(inlineCodeRanges("\\`a`")).toEqual([]);
  });

  it("未闭合 run 与后续不同长度 run 不互相配对", () => {
    const src = "`` a ```b``` c";
    expect(inlineCodeRanges(src)).toEqual(refRanges(src));
  });

  it("小字母表枚举与 GFM parser 对拍（代码区间状态机）", () => {
    const alphabet = ["a", "`", "\\", " ", "\n"];
    const cases: string[] = [];
    const build = (prefix: string, depth: number): void => {
      if (depth === 0) return;
      for (const ch of alphabet) {
        const next = prefix + ch;
        cases.push(next);
        build(next, depth - 1);
      }
    };
    build("", 5);
    for (const src of cases) {
      // Lezer 在“反斜杠紧邻反引号”处与 CommonMark/comrak 分叉（见上一条显式用例）；
      // 属性测试只覆盖非转义邻接，转义形态由显式用例与 m3-dialect-structure 锁定。
      if (src.includes("\\`")) continue;
      expect(inlineCodeRanges(src), JSON.stringify(src)).toEqual(refRanges(src));
    }
  });
});
