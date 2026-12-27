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

  it("`...` 闭合的 frontmatter 不泄漏段落 / 软换行构造", () => {
    const src = "---\ntitle: x\n...\n正文\n";
    expect(shape(src)).toEqual(["frontmatter:0-17:null", "paragraph:17-19:null"]);
  });

  it("独占段落的自动链接不是嵌入，单波浪线不是删除线", () => {
    const m = buildSyntaxModel("https://example.com\n");
    expect(m.constructs.some((c) => c.id === "autolink")).toBe(true);
    expect(m.constructs.some((c) => c.id === "embed")).toBe(false);
    expect(m.constructs.some((c) => c.id === "link_inline")).toBe(false);

    const src = "~x~ 与 ~~y~~\n";
    const strikes = buildSyntaxModel(src).constructs.filter((c) => c.id === "strikethrough");
    expect(strikes).toHaveLength(1);
    expect(src.slice(strikes[0].start_utf16, strikes[0].end_utf16)).toBe("~~y~~");
  });

  it("裸 URL 的 CJK 边界与带路径的 CJK 字符同 GFM / Lezer 口径", () => {
    const src = "见 https://example.com，后面\n";
    const m = buildSyntaxModel(src);
    const auto = m.constructs.find((c) => c.id === "autolink")!;
    expect(src.slice(auto.start_utf16, auto.end_utf16)).toBe("https://example.com");
    expect(auto.payload).toEqual({
      type: "autolink",
      url: "https://example.com",
      kind: "bare",
    });
    const path = buildSyntaxModel("https://example.com/path中文\n");
    const autoPath = path.constructs.find((c) => c.id === "autolink")!;
    expect("https://example.com/path中文".length).toBe(autoPath.end_utf16);
  });

  it("引用内表格的对齐按列数解析，不把 `> ` 前缀算成第三列", () => {
    const m = buildSyntaxModel("> | a | b |\n> |---|---|\n> | 1 | 2 |\n");
    const table = m.constructs.find((c) => c.id === "table")!;
    expect(table.payload).toEqual({ type: "table", align: ["none", "none"] });
  });

  it("未引用脚注定义不产出 footnote / 正文内构造；被引用的保留", () => {
    const unused = buildSyntaxModel("[^1]: 脚注\n\n正文\n");
    expect(unused.constructs.some((c) => c.id === "footnote")).toBe(false);
    expect(unused.constructs.some((c) => c.id === "paragraph")).toBe(true);
    const used = buildSyntaxModel("正文[^1]\n\n[^1]: 脚注\n");
    expect(used.constructs.filter((c) => c.id === "footnote")).toHaveLength(2);
  });

  it("IdPlacement：行内 ID 为 inline，独立 trailer 为 trailer", () => {
    const m = buildSyntaxModel("段落 ^abcde\n\n```\nx\n```\n^fghij\n");
    const placements = m.constructs
      .filter((c) => c.id === "block_id")
      .map((c) => (c.payload as { placement: string }).placement);
    expect(placements).toEqual(["inline", "trailer"]);
  });

  it("列表项末行的缩进独立 `^id` 行不是行内 ID（与内核 find_inline_id 同口径）", () => {
    const m = buildSyntaxModel("- 项\n  ^abcde\n");
    expect(m.constructs.some((c) => c.id === "block_id")).toBe(false);
    const inline = buildSyntaxModel("- 项 ^abcde\n");
    expect(inline.constructs.some((c) => c.id === "block_id")).toBe(true);
  });

  it("尖括号 destination 的尖括号不属于链接目标", () => {
    const m = buildSyntaxModel("[t](<https://e.com/a b>)\n");
    const c = m.constructs.find((x) => x.id === "embed" || x.id === "link_inline")!;
    expect((c.payload as { target?: string }).target).toBe("https://e.com/a b");
  });

  it("展示公式单行 / 多行 / trailer 的 IR 形状与内核一致", () => {
    const single = buildSyntaxModel("$$x+y$$\n");
    const p = single.constructs.find((c) => c.id === "paragraph")!;
    const math = single.constructs.find((c) => c.id === "math")!;
    expect(math.owner).toBe(single.constructs.indexOf(p));

    expect(shape("$$\nx+y\n$$\n")).toEqual(["math:0-9:null"]);
    expect(shape("$$\nx\n$$\n^abcde\n")).toEqual([
      "math:0-7:null",
      "block_id:8-14:null",
      "paragraph:8-14:null",
    ]);
  });

  it("链接 destination 内的换行不是 soft_break；表格单元格不产 escape 构造", () => {
    const link = buildSyntaxModel("[t](u\n\"title\")\n");
    expect(link.constructs.some((c) => c.id === "soft_break")).toBe(false);
    const table = buildSyntaxModel("| a | b |\n|---|---|\n| a\\|b | 2 |\n");
    expect(table.constructs.some((c) => c.id === "escape")).toBe(false);
  });

  it("空目的地与嵌套方括号标签的内联链接产出构造且目标与内核一致", () => {
    for (const src of ["[t]()\n", "[t]( )\n"]) {
      const embed = buildSyntaxModel(src).constructs.find((c) => c.id === "embed")!;
      expect(embed.payload).toEqual({ type: "embed", target: "" });
    }
    const nested = buildSyntaxModel("[[x]](u)\n").constructs.find((c) => c.id === "embed")!;
    expect(nested.payload).toEqual({ type: "embed", target: "u" });
    expect([nested.start_utf16, nested.end_utf16]).toEqual([0, 8]);

    const label = buildSyntaxModel("[a [b] c](u)\n").constructs.find((c) => c.id === "embed")!;
    expect(label.payload).toEqual({ type: "embed", target: "u" });

    const code = buildSyntaxModel("[a `]` b](target.md)\n").constructs.find(
      (c) => c.id === "embed",
    )!;
    expect(code.payload).toEqual({ type: "embed", target: "target.md" });
  });

  it("未闭合围栏到 EOF 的构造与掩码不包含尾部换行", () => {
    const m = buildSyntaxModel("~~~\nx\n\n");
    const code = m.constructs.find((c) => c.id === "code_fenced")!;
    expect(code.end_utf16).toBe(5);
    expect(m.masks.find((x) => x.kind === "code")!.end_utf16).toBe(5);
  });

  it("嵌套方括号修复不改写围栏代码、frontmatter 与链接目的地内的方括号", () => {
    const fenced = buildSyntaxModel("```md\n[[x]](u)\n```\n");
    expect(fenced.constructs.some((c) => c.id === "link_inline" || c.id === "embed")).toBe(false);
    expect(fenced.constructs.filter((c) => c.id === "code_fenced")).toHaveLength(1);

    const fm = buildSyntaxModel("---\ntitle: \"[[x]](u)\"\n---\n\n正文\n");
    expect(fm.constructs.some((c) => c.id === "link_inline" || c.id === "embed")).toBe(false);

    const dest = buildSyntaxModel("[t](https://e.com/[[a]]())\n");
    const embed = dest.constructs.find((c) => c.id === "embed" || c.id === "link_inline")!;
    expect((embed.payload as { target?: string }).target).toBe("https://e.com/[[a]]()");

    const both = buildSyntaxModel("```\n[[x]](u)\n```\n\n[[y]](v)\n");
    const out = both.constructs.find((c) => c.id === "embed")!;
    expect((out.payload as { target?: string }).target).toBe("v");
  });

  it("嵌套方括号：内层已定义的引用链接优先，图片与完整引用外层照常解析", () => {
    const innerRef = buildSyntaxModel("[a [b] c](u)\n\n[b]: /x\n");
    expect(innerRef.constructs.some((c) => c.id === "embed")).toBe(false);
    expect(innerRef.constructs.find((c) => c.id === "link_reference")!.payload).toEqual({
      type: "reference",
      label: "b",
      image: false,
    });

    const outerRef = buildSyntaxModel("[a [b] c][r]\n\n[r]: /x\n");
    expect(outerRef.constructs.find((c) => c.id === "embed")!.payload).toEqual({
      type: "embed",
      target: "/x",
    });

    const image = buildSyntaxModel("[a ![img](i) c](u)\n");
    expect(image.constructs.find((c) => c.id === "embed")!.payload).toEqual({
      type: "embed",
      target: "u",
    });
    expect(image.constructs.some((c) => c.id === "image")).toBe(true);
  });

  it("Setext 标题跨行产 soft_break、任务项 span 与 owner 与内核同形", () => {
    expect(shape("一\n二\n===\n")).toEqual(["heading_setext:0-7:null", "soft_break:1-2:0"]);
    expect(shape("- 一\n  标题\n  ---\n")).toEqual([
      "list_bullet:0-14:null",
      "heading_setext:2-14:0",
      "soft_break:3-4:1",
    ]);
    expect(shape("- [ ] 父\n  - [x] 子\n")).toEqual([
      "list_bullet:0-17:null",
      "task_list:0-17:0",
      "paragraph:6-7:1",
      "list_bullet:10-17:1",
      "task_list:10-17:3",
      "paragraph:16-17:4",
    ]);
  });

  it("折叠引用 `[t][]` 解析为引用链接，未闭合块公式吞掉后续段落不产 paragraph", () => {
    const collapsed = buildSyntaxModel("[t][]\n\n[t]: /u\n");
    expect(collapsed.constructs.some((c) => c.id === "embed")).toBe(true);
    expect(collapsed.constructs.find((c) => c.id === "embed")!.payload).toEqual({
      type: "embed",
      target: "/u",
    });
    expect(shape("$$\nx\n\n段落\n")).toEqual(["math:0-8:null"]);
  });
});
