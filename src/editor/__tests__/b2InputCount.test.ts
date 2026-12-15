// v0.12.9 B2：3 万字输入路径的解析 / 物化计数契约（闭合 G17）。
//
// 口径（旧 v0.12.6 静态事实：9 处全文 toString()、含 `$` 文档最多 5 次全量 parse）：
//   · 每次击键：**全量** gfmParser.parse 恰好 1 次（唯一 IR 构建器 editor/ir.ts 的 parse 阶段）；
//     脚注体是子文档（每个定义体 ≤1 次子解析），不是全文 parse。
//   · 每次击键：Text.prototype.toString（全文物化）≤ 3 次（idArbiter 前后文 + 模型字段 1 次）。
//   · 仅选区变化：0 次 parse、0 次全文物化（文档未变，模型与装饰不重建）。
// 3 万字文档含标题 / 段落 / 公式 / 表格 / mermaid / callout / 脚注 / block id。

import { describe, expect, it, vi } from "vitest";
import { EditorState, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { blockIdExtension, sourceMode } from "../blockIds";
import { linkDisplayExtension, missingAssets, invalidLinks, preserveRaw } from "../linkDisplay";
import { longformExtension } from "../longformDecor";
import { longformViewsExtension } from "../longformViews";
import { tableViewsExtension } from "../tableViews";
import { markerHideExtension } from "../markerHide";
import { htmlBlocksExtension } from "../htmlBlocks";
import { frontmatterFoldExtension } from "../frontmatterFold";
import { typography, inkHighlighting } from "../typography";
import { gfmParser } from "../markdownParser";
import { editorModelField } from "../editorModel";

const FOOTNOTES = 20;

function threeMyriadDoc(): string {
  const blocks: string[] = ["---\ntype: report\ntitle: 输入性能\n---\n"];
  for (let i = 0; i < FOOTNOTES; i += 1) {
    blocks.push(`## 第 ${i} 章 {#sec:c${i}}\n`);
    blocks.push(
      `这是第 ${i} 章的正文段落，包含 **加粗**、*斜体*、\`inline code\`、[链接](../x.md) 与引用 [@sec:c0]。` +
        "用于测量 3 万字文档上的击键延迟。".repeat(65) +
        "\n",
    );
    blocks.push("> [!note] 提示\n> 这是 callout 内容。\n");
    blocks.push("![示意图](assets/fig.png){#fig:f" + i + "}\n");
    blocks.push("Table: 指标 " + i + " {#tbl:t" + i + "}\n\n| 列 A | 列 B |\n|---|---|\n| 1 | 2 |\n");
    blocks.push("公式 $x_" + i + "^2$ 与\n\n$$\n\\sum_{k=1}^{n} k = \\frac{n(n+1)}{2}\n$$\n");
    blocks.push("正文脚注[^f" + i + "] 与块引用 ^abcde。\n");
    blocks.push("```js\nconst x = " + i + ";\n```\n");
    blocks.push("```mermaid\ngraph TD; A-->B;\n```\n");
    blocks.push("[^f" + i + "]: 脚注正文 " + i + "。\n");
  }
  return blocks.join("\n");
}

function mount(doc: string): EditorView {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  return new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        // 与 DocEditor 同序：blockIdExtension 最先（其内部首先安装 editorModelField）。
        blockIdExtension(),
        linkDisplayExtension(),
        longformExtension(),
        longformViewsExtension(),
        tableViewsExtension(),
        markerHideExtension(),
        htmlBlocksExtension(),
        frontmatterFoldExtension(),
        typography,
        inkHighlighting,
        markdown({ extensions: GFM }),
        sourceMode.of(false),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(false),
      ],
    }),
    parent,
  });
}

describe("B2 输入路径计数契约（3 万字；G17）", () => {
  it("每击键全量 parse 恰好 1 次、全文 toString ≤3；选区变化 0 次", () => {
    const doc = threeMyriadDoc();
    expect(doc.length).toBeGreaterThan(30_000);

    const parseSpy = vi.spyOn(gfmParser, "parse");
    const toStringSpy = vi.spyOn(Text.prototype, "toString");
    const view = mount(doc);

    // 创建期：模型字段一次构建 → 全文 parse 恰好 1 次、全文物化 1 次。
    const createdFull = parseSpy.mock.calls.filter(([s]) => (s as string).length === doc.length).length;
    expect(createdFull).toBe(1);
    expect(toStringSpy.mock.calls.length).toBeLessThanOrEqual(1);

    const anchor = doc.indexOf("这是第 0 章的正文段落") + 3;
    const seenModels = new Set<unknown>();
    seenModels.add(view.state.field(editorModelField));
    const latencies: number[] = [];

    for (let k = 0; k < 5; k += 1) {
      const p0 = parseSpy.mock.calls.length;
      const s0 = toStringSpy.mock.calls.length;
      const t0 = performance.now();
      view.dispatch({
        changes: { from: anchor + k, insert: "a" },
        selection: { anchor: anchor + k + 1 },
        userEvent: "input.type",
      });
      latencies.push(performance.now() - t0);

      const parseDelta = parseSpy.mock.calls.length - p0;
      const fullDelta = parseSpy.mock.calls
        .slice(p0)
        .filter(([s]) => (s as string).length > doc.length / 2).length;
      const toStringDelta = toStringSpy.mock.calls.length - s0;

      // 唯一 IR 构建器一次全文 parse；其余仅脚注体子文档解析（每个定义体 ≤1 次）。
      expect(fullDelta, `第 ${k} 次击键：全量 parse`).toBe(1);
      expect(parseDelta, `第 ${k} 次击键：parse 总数`).toBeLessThanOrEqual(1 + FOOTNOTES);
      // 全文 toString：idArbiter 前/后文 + editorModelField 更新（3 次，旧口径 9 处）。
      expect(toStringDelta, `第 ${k} 次击键：全文 toString`).toBeLessThanOrEqual(3);

      // 文档变 → 模型换新（每击键只建 1 个 EditorModel）。
      const model = view.state.field(editorModelField);
      expect(seenModels.has(model), `第 ${k} 次击键：模型必须重建`).toBe(false);
      seenModels.add(model);
    }

    // 仅选区变化：不 parse、不物化全文（模型缓存直接复用）。
    const pSel = parseSpy.mock.calls.length;
    const sSel = toStringSpy.mock.calls.length;
    view.dispatch({ selection: { anchor: 10 } });
    view.dispatch({ selection: { anchor: 20 } });
    expect(parseSpy.mock.calls.length - pSel).toBe(0);
    expect(toStringSpy.mock.calls.length - sSel).toBe(0);

    // 3 万字输入延迟的进程内参考（GUI 帧基线见 v0.12.9 证据）；只设宽松上限防退化。
    latencies.sort((a, b) => a - b);
    const median = latencies[Math.floor(latencies.length / 2)];
    expect(median).toBeLessThan(250);

    parseSpy.mockRestore();
    toStringSpy.mockRestore();
    view.destroy();
  });
});
