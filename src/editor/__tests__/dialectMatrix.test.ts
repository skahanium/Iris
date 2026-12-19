// `m3-dialect.json` 是人工覆盖矩阵，不是机器 golden（v0.11.22 起明确）。
// 机器对拍在 m3-dialect-structure / m3-inline-spans / m3-math-blocks；
// 这里只锁规模、四形态键与方言清单，防止矩阵缩水或漏项。

import { describe, expect, it } from "vitest";
import corpusRaw from "../../../tests/corpus/m3-dialect.json?raw";

type Case = {
  name: string;
  dialect: string;
  source: string;
  forms: Record<string, string>;
};

const corpus = JSON.parse(corpusRaw) as { version: number; case_count: number; cases: Case[] };

const ITEMS = [
  "图题注",
  "表题注",
  "章节编号",
  "交叉引用",
  "Callout",
  "脚注",
  "表格合并",
  "公式",
  "绘图",
  "块 ID",
  "嵌入",
];

describe("m3-dialect 覆盖矩阵", () => {
  it("规模与四形态键不缩水", () => {
    // 期望例数由语料自声明（case_count）给出。
    expect(corpus.cases.length).toBe(corpus.case_count);
    for (const c of corpus.cases) {
      expect(c.source.length, c.name).toBeGreaterThan(0);
      for (const key of ["degrade", "render", "export_typst", "export_docx"]) {
        expect(c.forms[key]?.length, `${c.name}: ${key}`).toBeGreaterThan(0);
      }
    }
  });

  it("方言项全覆盖", () => {
    const got = new Set(corpus.cases.map((c) => c.dialect));
    for (const item of ITEMS) expect(got.has(item), item).toBe(true);
  });

  it("过期数字已订正", () => {
    const sec = corpus.cases.find((c) => c.name === "sec-numbering");
    expect(sec?.forms.render).toContain("「1」「1.1」");
    expect(sec?.forms.render).not.toContain("「2」「2.1」");
    const xref = corpus.cases.find((c) => c.name === "crossref-fig-tbl-sec");
    expect(xref?.forms.render).not.toContain("2.3 节");
  });
});
