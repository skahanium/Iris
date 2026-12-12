// 有序列表语料：内核块表 ↔ 编辑器语法树对拍（铁律 6，v0.11.20）。
//
// `tests/corpus/ordered-list.md` 的 `.expected.json` 由内核 `corpus_matches_expected_json`
// 生成与校验（`IRIS_UPDATE_CORPUS=1 cargo test -p iris-core --test corpus`）；本文件用
// **编辑器实际装的解析器**（`markdown({ extensions: GFM })`，与 DocEditor 同口径）读同一份
// 语料，断言两侧对「哪些行是列表项」判读一致——v0.11.20 之前语料里没有有序列表、`+` / `*`、
// 起始号 ≠ 1、三层嵌套、Tab 缩进项与多行项。

import { describe, expect, it } from "vitest";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import md from "../../../tests/corpus/ordered-list.md?raw";
import expectedRaw from "../../../tests/corpus/ordered-list.expected.json?raw";

interface ExpectedBlock {
  kind: string;
  start_utf16: number;
  text: string;
}
const expected = JSON.parse(expectedRaw) as { blocks: ExpectedBlock[] };

/** 偏移 → 行号（1 起）。 */
function lineOf(offset: number): number {
  return md.slice(0, offset).split("\n").length;
}

const tree = markdown({ extensions: GFM }).language.parser.parse(md);

/** 编辑器语法树里每个 ListItem 的起始行。 */
const editorItemLines = new Set<number>();
tree.iterate({
  enter(ref) {
    if (ref.name === "ListItem") editorItemLines.add(lineOf(ref.from));
  },
});

/** 内核块表里每个 list_item 块的起始行。 */
const kernelItemLines = new Set(
  expected.blocks.filter((b) => b.kind === "list_item").map((b) => lineOf(b.start_utf16)),
);

const sorted = (set: Set<number>): number[] => [...set].sort((a, b) => a - b);

describe("有序列表语料：内核块表 ↔ 编辑器语法树（铁律 6）", () => {
  it("内核每个 list_item 块的起始行，编辑器语法树里也是列表项", () => {
    expect(kernelItemLines.size).toBe(10);
    for (const n of kernelItemLines) expect(editorItemLines.has(n), `第 ${n} 行`).toBe(true);
  });

  it("文档里每个以列表标记开头的行，内核都产出了 list_item 块", () => {
    const markerLines = md
      .split("\n")
      .map((text, i) => ({ text, n: i + 1 }))
      .filter(({ text }) => /^[ \t]*(?:[-*+]|\d{1,9}[.)])[ \t]/.test(text))
      .map(({ n }) => n);
    expect(markerLines).toEqual(sorted(kernelItemLines));
  });

  it("两侧判读一致：编辑器没有多认 / 少认列表项", () => {
    expect(sorted(editorItemLines)).toEqual(sorted(kernelItemLines));
  });

  it("Tab 缩进的子项是嵌套列表项（不是缩进代码块）", () => {
    const line = md.split("\n").findIndex((t) => t.startsWith("\t-")) + 1;
    expect(line).toBeGreaterThan(0);
    expect(kernelItemLines.has(line)).toBe(true);
    expect(editorItemLines.has(line)).toBe(true);
  });
});
