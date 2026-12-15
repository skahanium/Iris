// B1 语义回归：诊断、任务内联、CRLF 软换行、行内公式、快捷引用、标题内链接、
// 脚注定义体（多行 / 内联样式）。

import { describe, expect, it } from "vitest";
import { buildSyntaxModel } from "../ir";

function shape(src: string): string[] {
  return buildSyntaxModel(src).constructs.map(
    (c) => `${c.id}:${c.start_utf16}-${c.end_utf16}:${c.owner ?? "null"}`,
  );
}

describe("编辑器 IR · 语义", () => {
  it("未闭合 frontmatter 产出 warning 诊断且不吞正文", () => {
    const m = buildSyntaxModel("---\ntitle: x\n正文\n");
    expect(m.diagnostics).toEqual([
      {
        severity: "warning",
        code: "frontmatter",
        message: "frontmatter 未闭合（缺结束定界符）",
        start_utf16: 0,
        end_utf16: 16,
      },
    ]);
    expect(shape("---\ntitle: x\n正文\n")).toEqual([
      "thematic_break:0-3:null",
      "paragraph:4-15:null",
      "soft_break:12-13:1",
    ]);
  });

  it("段落内的 [label]: 形态按段落处理并记 refdef_ambiguous", () => {
    const m = buildSyntaxModel("正文\n[foo]: /url\n");
    expect(m.diagnostics).toEqual([
      {
        severity: "info",
        code: "refdef_ambiguous",
        message: "`[foo]:` 形态落在段落内，按段落内容处理（不登记为链接引用定义）",
        start_utf16: 0,
        end_utf16: 15,
      },
    ]);
    expect(m.constructs.every((c) => c.id !== "link_reference_definition")).toBe(true);
    expect(shape("正文\n[foo]: /url\n")).toEqual(["paragraph:0-14:null", "soft_break:2-3:0"]);
  });

  it("任务列表段落包含内联构造，owner 指向任务段落", () => {
    expect(shape("- [ ] **粗体** 任务\n")).toEqual([
      "list_bullet:0-15:null",
      "task_list:0-15:0",
      "emphasis:6-12:3",
      "paragraph:6-15:1",
    ]);
  });

  it("CRLF 的软换行覆盖 \\r\\n 且不把 CR 留在块尾", () => {
    expect(shape("a\r\nb\r\n")).toEqual(["paragraph:0-4:null", "soft_break:1-3:0"]);
  });

  it("行内公式的 owner 指向段落且带 math 掩码", () => {
    const m = buildSyntaxModel("行内 $x+1$ 公式\n");
    expect(shape("行内 $x+1$ 公式\n")).toEqual(["paragraph:0-11:null", "math:3-8:0"]);
    expect(m.masks).toEqual([{ kind: "math", start_utf16: 3, end_utf16: 8 }]);
  });

  it("快捷引用可作为独占段落 embed 并解析目标", () => {
    expect(shape("[ref]\n\n[ref]: /u\n")).toEqual([
      "embed:0-5:1",
      "paragraph:0-5:null",
      "link_reference_definition:7-16:null",
    ]);
  });

  it("标题内的行内链接 owner 指向标题", () => {
    expect(shape("# [x](u)\n")).toEqual(["heading_atx:0-8:null", "link_inline:2-8:0"]);
  });

  it("多行脚注定义体保留段落与软换行", () => {
    expect(shape("正文[^n]\n\n[^n]: 第一行\n    续行\n")).toEqual([
      "paragraph:0-6:null",
      "footnote:2-6:null",
      "footnote:8-24:null",
      "paragraph:14-24:null",
      "soft_break:17-18:3",
    ]);
  });

  it("脚注定义体的内联样式进入 IR", () => {
    expect(shape("正文[^n]\n\n[^n]: **粗体**\n")).toEqual([
      "paragraph:0-6:null",
      "footnote:2-6:null",
      "footnote:8-20:null",
      "emphasis:14-20:4",
      "paragraph:14-20:null",
    ]);
  });
});
