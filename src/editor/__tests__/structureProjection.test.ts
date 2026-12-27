// v0.15.0 阶段 4（ADR-0068 修正）：IR 结构投影与 Lezer 解析树的等价性差分。
//
// 消费层只读 `model.projection`（R7 禁读 `.tree`）。投影必须与「同一次 parse 的
// Lezer 树」在可见节点集合、父子关系与 `resolveInner(pos, side)` 上逐点一致，
// 否则排版 / 标记显隐 / 列表缩进 / 代码区判定会出现静默漂移。

import { describe, expect, it } from "vitest";
import casesSource from "../../../tests/corpus/syntax-constructs.json?raw";
import { parseEditorSource, projectTree, type ParseTree } from "../ir";
import type { StructureTree } from "../structure";

const mdFiles = import.meta.glob("../../../tests/corpus/*.md", {
  eager: true,
  query: "?raw",
  import: "default",
}) as Record<string, string>;

interface Case {
  name: string;
  source: string;
}

type Tuple = [string, number, number];

function tuple(n: { name: string; from: number; to: number } | null): Tuple | null {
  return n ? [n.name, n.from, n.to] : null;
}

function chainOf(
  node: { name: string; from: number; to: number; parent: unknown } | null,
): Tuple[] {
  const out: Tuple[] = [];
  let cur = node as { name: string; from: number; to: number; parent: unknown } | null;
  while (cur) {
    out.push([cur.name, cur.from, cur.to]);
    cur = cur.parent as typeof cur;
  }
  return out;
}

function walkLezer(tree: ParseTree): Array<[string, number, number, Tuple | null]> {
  const out: Array<[string, number, number, Tuple | null]> = [];
  tree.iterate({
    enter: (ref) => {
      out.push([ref.name, ref.from, ref.to, tuple(ref.node.parent)]);
    },
  });
  return out;
}

function walkProjection(proj: StructureTree): Array<[string, number, number, Tuple | null]> {
  const out: Array<[string, number, number, Tuple | null]> = [];
  proj.iterate({
    enter: (node) => {
      out.push([node.name, node.from, node.to, tuple(node.parent)]);
    },
  });
  return out;
}

function docs(): Array<[string, string]> {
  const out: Array<[string, string]> = [];
  for (const [path, source] of Object.entries(mdFiles)) {
    out.push([path.split("/").pop()!, source]);
  }
  const cases = (JSON.parse(casesSource) as { cases: Case[] }).cases;
  for (const c of cases) out.push([`case:${c.name}`, c.source]);
  out.push(["bom", "﻿# 标题\n\n- 项 a\n- 项 b\n\n正文 **粗**。\n"]);
  out.push(["empty", ""]);
  out.push(["a52-table-dash", "| a | b |\n|:-|-:|\n| 1 | 2 |\n---\n"]);
  out.push(["nested", "> - 一\n>   - 二\n>\n> 段 **粗 `码`**\n"]);
  out.push([
    "inline-mix",
    "前 ~单~ 与 ~~双~~ 与 [链](x.md) 与 `code` 与 $x$ 与 <https://e.com>\n",
  ]);
  return out;
}

function expectEquivalent(name: string, source: string): void {
  const parsed = parseEditorSource(source);
  const tree = parsed.tree;
  const proj = parsed.projection;
  expect(walkProjection(proj), `${name} 可见节点集合`).toEqual(walkLezer(tree));
  const len = tree.length;
  for (let pos = 0; pos <= len; pos += 1) {
    for (const side of [-1, 0, 1] as const) {
      const l = tree.resolveInner(pos, side);
      const p = proj.resolveInner(pos, side);
      expect([p.name, p.from, p.to], `${name} pos=${pos} side=${side}`).toEqual([
        l.name,
        l.from,
        l.to,
      ]);
      expect(chainOf(p), `${name} chain pos=${pos} side=${side}`).toEqual(chainOf(l));
    }
  }
  // 投影确定性：同一棵树二次投影一致，且重解析结果一致（无缓存污染）。
  const again = projectTree(parseEditorSource(source).tree);
  expect(walkProjection(again), `${name} 重投影`).toEqual(walkProjection(proj));
}

describe("编辑器 IR · 结构投影与解析树等价（v0.15.0 阶段 4）", () => {
  it("语料与边界文档逐节点 / 逐位置 / 逐 side 一致", () => {
    const all = docs();
    expect(all.length).toBeGreaterThan(60);
    for (const [name, source] of all) expectEquivalent(name, source);
  });
});
