// 共享 GFM parser 的 parity（v0.7.1 S1；ADR-0028 / spec §2.7.1 v0.44）。
//
// 锁两件事：
// 1. `gfmParser` 是 CommonMark + GFM，**不含**上标 / 下标 / emoji 短码；
// 2. 编辑器状态树（`markdown({ extensions: GFM })`）与四个模块共用的 `gfmParser`
//    对同一文档给出**同一组节点名**——任何一方改语法而另一方没改，这里会红。

import { EditorState } from "@codemirror/state";
import { markdown } from "@codemirror/lang-markdown";
import { syntaxTree } from "@codemirror/language";
import { GFM } from "@lezer/markdown";
import { describe, expect, it } from "vitest";
import { gfmParser } from "../markdownParser";

const PROBE = [
  "# 标题",
  "",
  "**加粗** 与 *斜体* 与 `代码` 与 ~~删除线~~。",
  "",
  "- [ ] 未完成",
  "- [x] 已完成",
  "",
  "| 甲 | 乙 |",
  "| --- | --- |",
  "| 1 | 2 |",
  "",
  "裸 URL https://example.com 与 <https://example.com>",
  "",
  "上标 ^x^ 与下标 ~x~ 与 emoji :smile: 必须保持字面。",
  "",
].join("\n");

function nodeNames(tree: ReturnType<typeof gfmParser.parse>): string[] {
  const names = new Set<string>();
  tree.iterate({ enter: (ref) => void names.add(ref.name) });
  return [...names].sort();
}

describe("共享 GFM parser", () => {
  it("含 GFM 构造：删除线 / 任务列表 / 表格 / 自动链接", () => {
    const names = nodeNames(gfmParser.parse(PROBE));
    expect(names).toContain("Strikethrough");
    expect(names).toContain("StrikethroughMark");
    // 任务列表在树里的节点名是 `Task`（承载 `[ ]` / `[x]` 的 `TaskMarker`），不是 `TaskList`
    expect(names).toContain("Task");
    expect(names).toContain("TaskMarker");
    expect(names).toContain("Table");
    expect(names).toContain("Autolink");
  });

  it("不含上标 / 下标 / emoji 短码（spec §2.7.1 v0.44）", () => {
    const names = nodeNames(gfmParser.parse(PROBE));
    expect(names).not.toContain("Superscript");
    expect(names).not.toContain("Subscript");
    expect(names).not.toContain("Emoji");
  });

  it("编辑器状态树与 gfmParser 节点名一致（两处必须同源）", () => {
    const state = EditorState.create({
      doc: PROBE,
      extensions: [markdown({ extensions: GFM })],
    });
    expect(nodeNames(syntaxTree(state))).toEqual(nodeNames(gfmParser.parse(PROBE)));
  });
});
