import { describe, expect, it } from "vitest";
import { gfmParser } from "../markdownParser";
import {
  findLongformRanges as findLongformRangesWithTree,
  hasLongformCandidates,
} from "../longform";
import { loadFenceRendererRegistry } from "../fenceRenderers";

/** 测试用：R7 清零后 `findLongformRanges` 需要调用方传入同一次 parse 的树。 */
const findLongformRanges = (text: string) => findLongformRangesWithTree(text, gfmParser.parse(text));

describe("longform 区间识别（M3 S3）", () => {
  it("行内公式：定界规则与取词", () => {
    const text = "缩放 $\\sqrt{d_k}$ 与 $e=mc^2$。";
    const rs = findLongformRanges(text);
    expect(rs.map((r) => r.kind)).toEqual(["math-inline", "math-inline"]);
    expect(rs[0]).toMatchObject({ from: 3, tex: "\\sqrt{d_k}" });
    expect(rs[1]).toMatchObject({ tex: "e=mc^2" });
  });

  it("货币写法不误判（$ 后/前为空白）", () => {
    expect(findLongformRanges("价格 $5 与 $10 之间。")).toEqual([]);
    expect(findLongformRanges("a $ b $ c")).toEqual([]);
  });

  it("块级公式：多行与行中展示式", () => {
    const text = "前\n\n$$\nE = mc^2\n$$\n\n中 $$x^2$$ 后\n";
    const rs = findLongformRanges(text);
    const blocks = rs.filter((r) => r.kind === "math-block");
    const displays = rs.filter((r) => r.kind === "math-display");
    expect(blocks).toHaveLength(1);
    expect(blocks[0]).toMatchObject({ tex: "E = mc^2" });
    expect(displays).toHaveLength(1);
    expect(displays[0]).toMatchObject({ tex: "x^2" });
    // 块级区间按整行（块对齐）
    expect(text.slice(blocks[0].from, blocks[0].to)).toBe("$$\nE = mc^2\n$$");
  });

  it("mermaid 围栏识别 + 内容对数学不可见", () => {
    const text = "```mermaid\nflowchart LR\n  A --> B[$x$]\n```\n\n后 $y$。\n";
    const rs = findLongformRanges(text);
    expect(rs[0]).toMatchObject({ kind: "mermaid", source: "flowchart LR\n  A --> B[$x$]" });
    expect(rs.filter((r) => r.kind === "math-inline")).toHaveLength(1); // 只有 y
  });

  it("普通围栏与行内代码内的公式不解析", () => {
    const text = "```\n$$not math$$\n```\n\n行内 `$x$` 也不算。\n\n真 $z$。\n";
    const rs = findLongformRanges(text);
    expect(rs).toHaveLength(1);
    expect(rs[0]).toMatchObject({ kind: "math-inline", tex: "z" });
  });

  it("行内公式可跨行（段内，A39 修）；不跨段落；块级未闭合按源码", () => {
    expect(findLongformRanges("$a\nb$").map((r) => r.kind)).toEqual(["math-inline"]);
    expect(findLongformRanges("$a\n\nb$")).toEqual([]);
    const rs = findLongformRanges("$$\nnever closed\n");
    expect(rs.filter((r) => r.kind === "math-block" && r.closed !== false)).toHaveLength(0);
    expect(rs.find((r) => r.kind === "math-block")).toMatchObject({ from: 0, to: 15, closed: false });
  });

  it("整行展示式只在独占段落时才是 Math 块（A3）", () => {
    const kinds = (src: string) => findLongformRanges(src).map((r) => r.kind);
    expect(kinds("$$a$$ text $$b$$")).toEqual(["math-display", "math-display"]);
    expect(kinds("foo\n$$x$$\nbar")).toEqual(["math-display"]);
    expect(kinds("$$x$$\n^m4th5")).toEqual(["math-block"]);
    expect(kinds("$$x$$\nbar")).toEqual(["math-display"]);
    expect(kinds("$$a$$\n$$b$$")).toEqual(["math-display", "math-display"]);
    expect(kinds("$$x$$\n\nbar")).toEqual(["math-block"]);
  });

  it("段落边界：分隔线/Setext/列表/引用/表格/缩进（A3 复审）", () => {
    const kinds = (src: string) => findLongformRanges(src).map((r) => r.kind);
    expect(kinds("***\n$$x$$\n^a1b2c")).toEqual(["math-block"]);
    expect(kinds("Title\n===\n$$x$$\n^a1b2c")).toEqual(["math-block"]);
    expect(kinds("$$x$$\n***")).toEqual(["math-block"]);
    expect(kinds("foo\n    $$[@fig:a]$$")).toEqual(["math-display"]);
    expect(kinds("    $$ x $$\n")).toEqual([]);
    expect(kinds("- item\n$$x$$")).toEqual(["math-display"]);
    expect(kinds("> q\n$$x$$")).toEqual(["math-display"]);
    expect(kinds("| a |\n|---|\n| b |\n$$x$$")).toEqual(["math-display"]);
    expect(kinds("<div>\n$$x$$\n</div>")).toEqual([]);
  });

  it("空白/注释/脚注边界（第三轮复审）", () => {
    expect(findLongformRanges("  $$x$$\n")[0]).toMatchObject({ kind: "math-block", from: 2, to: 7 });
    expect(findLongformRanges("$$x$$  \n")[0]).toMatchObject({ kind: "math-block", from: 0, to: 7 });
    expect(findLongformRanges("  $$\na\n$$\n")[0]).toMatchObject({ kind: "math-block", from: 2, to: 9 });
    expect(findLongformRanges("<!-- c\n$$x$$\n-->")).toEqual([]);
    expect(findLongformRanges("<?php\n$$x$$\n?>")).toEqual([]);
    expect(findLongformRanges("$$x$$\n[^1]: note")[0]).toMatchObject({ kind: "math-block" });
    expect(findLongformRanges("[^1]: note\n$$x$$").some((r) => r.kind === "math-block")).toBe(false);
  });

  it("行内公式按 comrak 规则：闭 $ 后数字、run>2、单 $ 空白", () => {
    const kinds = (src: string) => findLongformRanges(src).map((r) => r.kind);
    expect(kinds("$x$5")).toEqual([]);
    expect(kinds("$$$x$$$")).toEqual([]);
    expect(kinds("$ x$")).toEqual([]);
    expect(kinds("$x $")).toEqual([]);
    expect(kinds("a $$ x $$ b")).toEqual(["math-display"]);
    expect(kinds("$x$")).toEqual(["math-inline"]);
    // `$x$$` 只消费前一个闭 `$`，剩余 `$` 是字面量
    expect(findLongformRanges("$x$$")[0]).toMatchObject({ kind: "math-inline", to: 3 });
    expect(findLongformRanges("$x$$$")[0]).toMatchObject({ kind: "math-inline", to: 3 });
  });

  it("块级 fence 与 comrak 同口径：空行合法、缩进≥4 / $$$ 不是公式", () => {
    const blank = findLongformRanges("$$\na\n\nb\n$$\n").filter((r) => r.kind === "math-block");
    expect(blank).toHaveLength(1);
    expect(findLongformRanges("    $$\n    x\n    $$\n").filter((r) => r.kind === "math-block")).toEqual([]);
    expect(findLongformRanges("$$$\n").filter((r) => r.kind === "math-block")).toEqual([]);
    // 闭合 fence 必须单独成行；行内 `$$…$$` 仍是 math-display
    const inline = findLongformRanges("\n$$x$$\n").filter((r) => r.kind === "math-block");
    expect(inline).toHaveLength(1);
  });

  it("转义 `\\$` 是字面量货币符号，不判为公式", () => {
    expect(findLongformRanges("价格 \\$5 与 \\$10 之间。")).toEqual([]);
    expect(findLongformRanges("\\$x\\$")).toEqual([]);
    // 反斜杠自身被转义时，后面的 `$` 仍是定界符
    const rs = findLongformRanges("a\\\\$x$");
    expect(rs).toHaveLength(1);
    expect(rs[0]).toMatchObject({ kind: "math-inline", tex: "x" });
  });

  it("围栏闭合要求同字符且不短于开栏（CommonMark / comrak 口径）", () => {
    // 开 ``` 被 ```` 闭合（闭合围栏不短于开栏）→ 围栏内不解析，围栏后照常解析
    const closed = findLongformRanges("```\n$x$\n````\n\n后 $y$。\n");
    expect(closed).toHaveLength(1);
    expect(closed[0]).toMatchObject({ kind: "math-inline", tex: "y" });
    // 开 ```` 不被 ``` 闭合 → 围栏一路开到文末
    expect(findLongformRanges("````\n$x$\n```\n\n后 $y$。\n")).toEqual([]);
    // 四反引号围栏自成一对
    const four = findLongformRanges("````mermaid\nflowchart LR\n  A --> B\n````\n");
    expect(four).toHaveLength(1);
    expect(four[0]).toMatchObject({ kind: "mermaid", source: "flowchart LR\n  A --> B" });
  });

  it("围栏起始缩进 ≥4 是缩进代码块，不是 mermaid（A47）", () => {
    expect(findLongformRanges("    ```mermaid\nflowchart LR\n    ```\n")).toEqual([]);
  });

  it("行内代码与 dialect 共用状态机：跨空行的反引号不吞公式（A48）", () => {
    const rs = findLongformRanges("`a\n\n$x$\n`");
    expect(rs.some((r) => r.kind === "math-inline" && r.tex === "x")).toBe(true);
  });

  it("A47 补：已开栏时缩进 ≥4 的空 info 围栏行不闭栏（与 comrak 同口径）", () => {
    // 4 空格缩进的 ``` 在 CommonMark 里是围栏内容、不是闭栏 → 后续 `$y$` 仍被遮罩。
    const rs = findLongformRanges("```\n$x$\n    ```\n$y$\n```\n\n后 $z$。\n");
    expect(rs.map((r) => ("tex" in r ? r.tex : ""))).toEqual(["z"]);
    // 3 空格闭合合法 → 之后恢复解析
    expect(
      findLongformRanges("```\n$x$\n   ```\n\n$q$\n").map((r) => ("tex" in r ? r.tex : "")),
    ).toEqual(["q"]);
  });

  it("A48 补：围栏外的单反引号不跨围栏与围栏后的单反引号配对", () => {
    // 旧正则扫原文，会把围栏外两处单反引号配对、吞掉围栏后的 `$x$`；现在围栏先遮罩，
    // 围栏行变为空白（空行边界切断行内代码配对）→ `$x$` 仍由公式层解析。
    const rs = findLongformRanges("`a\n```\ncode\n```\n$x$ b`\n");
    expect(rs.map((r) => ("tex" in r ? r.tex : ""))).toEqual(["x"]);
  });

  it("A40 修：跨标题 / 列表边界的行内代码不再互配（树 InlineCode 边界）", () => {
    // A40 修：行内代码掩码改取 GFM 树的 InlineCode 区间——标题 / 列表各自成块，不再互配。
    expect(
      findLongformRanges("# 标题 `a $x$\n- 项 `b $y$\n").map((r) => ("tex" in r ? r.tex : "")),
    ).toEqual(["x", "y"]);
    // 空行仍是块边界：两段各自闭合 → 两个公式都解析
    expect(
      findLongformRanges("# 标题 `a` $x$\n\n- 项 `b` $y$\n").map((r) => ("tex" in r ? r.tex : "")),
    ).toEqual(["x", "y"]);
  });

  it("A39 容器内 Math：引用块里的多行 $$ 块判 math-block，tex 剥掉 `>` 前缀", () => {
    const rs = findLongformRanges("> $$\n> x\n> $$\n");
    expect(rs).toHaveLength(1);
    expect(rs[0]).toMatchObject({ kind: "math-block", from: 2, to: 13, tex: "x" });
    // 顶层多行块不受影响（内容里的 `>` 是原文）
    expect(findLongformRanges("$$\n> x\n$$\n")[0]).toMatchObject({ tex: "> x" });
  });

  it("A39 容器内 Math：列表项里的多行 $$ 块判 math-block（ListItem 段落）", () => {
    const rs = findLongformRanges("- $$\n  x\n  $$\n");
    expect(rs).toHaveLength(1);
    expect(rs[0]).toMatchObject({ kind: "math-block", from: 2, to: 13, tex: "x" });
    expect(findLongformRanges("1. $$\n   x\n   $$\n")[0]).toMatchObject({ kind: "math-block", tex: "x" });
  });

  it("A39 引用块无前缀形态：`> $$` 行与顶层 `$$` 各发一个 closed:false 的 Math", () => {
    const rs = findLongformRanges("> $$\nx\n$$\n");
    expect(rs.map((r) => ({ kind: r.kind, from: r.from, to: r.to, closed: "closed" in r ? r.closed : undefined }))).toEqual([
      { kind: "math-block", from: 2, to: 4, closed: false },
      { kind: "math-block", from: 7, to: 9, closed: false },
    ]);
    // 带前缀的完整引用块仍是 closed:true 的一块（不受影响）
    expect(findLongformRanges("> $$\n> x\n> $$\n")[0]).toMatchObject({ kind: "math-block", from: 2, to: 13 });
  });

  it("v0.13.0 复检：容器内整行 $$ 的开/闭/未闭合与掩码区（comrak 实测口径）", () => {
    const shape = (src: string) =>
      findLongformRanges(src).map((r) => [r.kind, r.from, r.to, "closed" in r ? (r.closed ?? true) : null]);
    // 引用块围栏里的 `$$` 行不是公式（旧实现按裸文本扫，会误报一个 closed:false）
    expect(findLongformRanges("> ```\n> $$\n> ```\n")).toEqual([]);
    // 未闭合：其后各行都带前缀 → 跨到最后一个有内容的行（尾随空引用行不算）
    expect(shape("> $$\n> 未闭合\n")).toEqual([["math-block", 2, 10, false]]);
    expect(shape("> x\n> $$\n> y\n> \n")).toEqual([["math-block", 6, 12, false]]);
    // lazy 续行（无前缀）→ 只到该行末；顶层那个 `$$` 由块级扫描另行发
    expect(shape("> $$\nx\n$$\n")).toEqual([
      ["math-block", 2, 4, false],
      ["math-block", 7, 9, false],
    ]);
    // 闭合行可以在后面的兄弟块 / math 起点之后才开的围栏里
    expect(shape("> $$\n> ```\n> x\n> ```\n> $$\n")).toEqual([["math-block", 2, 25, true]]);
    // 列表项同口径
    expect(shape("- $$\n  未闭合\n")).toEqual([["math-block", 2, 10, false]]);
    // 段中整行 `$$` 也开块
    expect(shape("> x\n> $$\n> y\n")).toEqual([["math-block", 6, 12, false]]);
  });
})

describe("M6-8G 插件围栏渲染器区间", () => {
  const admission = (renderers: string[]) => ({
    enabledPluginIds: ["com.example.chart"],
    admittedPluginIds: ["com.example.chart"],
    grants: [{ pluginId: "com.example.chart", capabilities: ["editor:decorate" as const] }],
    renderers: renderers.map((info) => ({
      pluginId: "com.example.chart",
      id: "com.example.chart.chart",
      info,
      match: "prefix",
      caseSensitive: false,
      requires: ["editor:decorate" as const],
    })),
    slots: [],
  });
  const load = (renderers: string[]) => {
    const snap = admission(renderers);
    return loadFenceRendererRegistry(
      snap.renderers.map((r) => ({
        id: r.id,
        info: r.info,
        match: "prefix" as const,
        caseSensitive: false,
        owner: { kind: "plugin" as const, pluginId: r.pluginId },
        requires: r.requires,
      })),
      snap,
    );
  };
  const rangesOf = (text: string, renderers: ReturnType<typeof load>["renderers"]) =>
    findLongformRangesWithTree(text, gfmParser.parse(text), renderers);

  it("已准入的插件围栏产出 plugin-fence 区间（rendererId / pluginId / info / source）", () => {
    const reg = load(["chart"]);
    expect(reg.refusals).toEqual([]);
    const text = "前\n\n```chart alt\nA --> B\n```\n\n后 $x$\n";
    const rs = rangesOf(text, reg.renderers);
    expect(rs.map((r) => r.kind)).toEqual(["plugin-fence", "math-inline"]);
    expect(rs[0]).toMatchObject({
      kind: "plugin-fence",
      rendererId: "com.example.chart.chart",
      pluginId: "com.example.chart",
      info: "chart alt",
      source: "A --> B",
    });
    expect(text.slice(rs[0].from, rs[0].to)).toBe("```chart alt\nA --> B\n```");
    // 围栏内对数学扫描不可见
    expect(rs.filter((r) => r.kind === "math-inline").every((r) => r.from > rs[0].to)).toBe(true);
  });

  it("未准入 / 未授权的插件围栏不进入注册表（按普通代码块）", () => {
    const snap = admission(["chart"]);
    const reg = loadFenceRendererRegistry(
      snap.renderers.map((r) => ({
        id: r.id,
        info: r.info,
        match: "prefix" as const,
        caseSensitive: false,
        owner: { kind: "plugin" as const, pluginId: r.pluginId },
        requires: r.requires,
      })),
      { ...snap, grants: [] },
    );
    expect(reg.renderers.map((d) => d.id)).toEqual(["mermaid", "iris"]);
    expect(rangesOf("```chart\nA --> B\n```\n", reg.renderers)).toEqual([]);
  });

  it("内建项不受影响：mermaid 仍是 mermaid 区间，iris 不产出 plugin-fence", () => {
    const reg = load(["chart"]);
    const rs = rangesOf("```mermaid\nflowchart LR\n```\n\n```iris\nx\n```\n", reg.renderers);
    expect(rs.map((r) => r.kind)).toEqual(["mermaid"]);
  });

  it("未闭合的插件围栏按源码处理（不产出区间）", () => {
    const reg = load(["chart"]);
    expect(rangesOf("```chart\nA --> B\n", reg.renderers)).toEqual([]);
  });

  it("普通围栏（未知 info）不被误判为插件围栏", () => {
    const reg = load(["chart"]);
    expect(rangesOf("```js\nconst x = 1;\n```\n", reg.renderers)).toEqual([]);
    expect(rangesOf("~~~\nx\n~~~\n", reg.renderers)).toEqual([]);
  });

  it("hasLongformCandidates：没有 $ 也认得围栏候选；无注册表时只看 $", () => {
    expect(hasLongformCandidates("纯文本")).toBe(false);
    expect(hasLongformCandidates("```chart\nx\n```")).toBe(true);
    expect(hasLongformCandidates("~~~\nx\n~~~")).toBe(true);
    expect(hasLongformCandidates("$x$")).toBe(true);
    // 只有内建 iris 时围栏候选仍要扫（iris 块要剥，但区间只由 longform 之外接管）——
    // 内建注册表含 mermaid（prefix），所以围栏行要扫。
    expect(hasLongformCandidates("```mermaid\nx\n```")).toBe(true);
    // 只有 iris 一个渲染器（不含 mermaid / 插件）：不需要长文扫描
    expect(
      hasLongformCandidates("```iris\nx\n```", [
        {
          id: "iris",
          info: "iris",
          match: "exact",
          caseSensitive: true,
          owner: { kind: "host" },
          requires: ["editor:decorate"],
        },
      ]),
    ).toBe(false);
  });
});

describe("围栏去正则化（v0.15.0 M-12）", () => {
  it("引用内围栏识别为 mermaid，内容剥掉引用前缀", () => {
    const text = "> ```mermaid\n> flowchart LR\n>   A --> B\n> ```\n";
    const rs = findLongformRanges(text);
    expect(rs.map((r) => r.kind)).toEqual(["mermaid"]);
    expect(rs[0]).toMatchObject({ source: "flowchart LR\n  A --> B" });
    // 区间按整行（块对齐），含引用前缀
    expect(text.slice(rs[0].from, rs[0].to)).toBe("> ```mermaid\n> flowchart LR\n>   A --> B\n> ```");
  });

  it("四反引号围栏内的 ``` 行不是新围栏（内容整体掩码）", () => {
    const text = "````\n```mermaid\nflowchart LR\n```\n````\n\n后 $y$。\n";
    const rs = findLongformRanges(text);
    // 只有一个（外层）围栏，内部 ```mermaid 是代码内容，不产出 mermaid 区间
    expect(rs.filter((r) => r.kind === "mermaid")).toEqual([]);
    // 围栏内对数学扫描不可见：只有围栏之后的 $y$ 被识别
    expect(rs.filter((r) => r.kind === "math-inline")).toHaveLength(1);
  });

  it("未闭合围栏的末行形似围栏也不产出区间（按源码处理）", () => {
    const text = "```mermaid\nflowchart LR\n```js\n";
    const rs = findLongformRanges(text);
    expect(rs.filter((r) => r.kind === "mermaid")).toEqual([]);
  });

  it("闭合围栏仍按 info string 分派（回归）", () => {
    const rs = findLongformRanges("```mermaid\nflowchart LR\n```\n");
    expect(rs[0]).toMatchObject({ kind: "mermaid", source: "flowchart LR" });
  });
});
