// A52（v0.12.14 / B6a）：表格后紧跟 `---` / `===` 的 GFM/comrak 口径。
//
// 内核（comrak）：`---` → 分割线；`===` → 并入表格（`table` span 覆盖该行）。
// 两侧 IR 对拍由 `tests/corpus/syntax-constructs.json` 的三条 case 锁（irCorpus 严格
// toEqual）；本文件锁编辑器各消费层（IR / 方言 / 块表 / 装饰层）与「不误伤真 Setext」。

import { describe, expect, it } from "vitest";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { buildSyntaxModel } from "../ir";
import { buildEditorModel } from "../editorModel";
import { repairTableUnderlines, tableUnderlineAt } from "../tableUnderline";
import { markerHideExtension } from "../markerHide";
import { sourceMode } from "../blockIds";
import { preserveRaw } from "../linkDisplay";

const TABLE_DASH = "| a | b |\n|:-|-:|\n| 1 | 2 |\n---\n";
const TABLE_EQUALS = "| a | b |\n|---|---|\n| 1 | 2 |\n===\n";
const TABLE_BLANK_DASH = "| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n";

describe("A52 · 表后下划线（v0.12.14）", () => {
  it("IR：表 + `---` → table + thematic_break，无 heading_setext", () => {
    const model = buildSyntaxModel(TABLE_DASH);
    expect(model.constructs.map((c) => c.id)).toEqual(["table", "thematic_break"]);
    const table = model.constructs[0];
    expect(table.payload).toEqual({ type: "table", align: ["left", "right"] });
    expect([table.start_utf16, table.end_utf16]).toEqual([0, 27]);
    expect([model.constructs[1].start_utf16, model.constructs[1].end_utf16]).toEqual([28, 31]);
    expect(model.masks).toEqual([]);
  });

  it("IR：表 + `===` → table 覆盖该行（与 comrak 同），无 heading", () => {
    const model = buildSyntaxModel(TABLE_EQUALS);
    expect(model.constructs.map((c) => c.id)).toEqual(["table"]);
    expect([model.constructs[0].start_utf16, model.constructs[0].end_utf16]).toEqual([0, 33]);
  });

  it("方言与块表：表块覆盖表体、`---` 不再是标题/文本块", () => {
    const model = buildEditorModel(TABLE_DASH);
    expect(model.tableBlocks).toEqual([{ kind: "gfm", from: 0, to: 27 }]);
    expect(model.headings).toEqual([]);
    expect(model.blockScan.blocks).toEqual([]);
    const names: string[] = [];
    model.projection.iterate({
      enter: (n) => {
        names.push(n.name);
      },
    });
    expect(names).not.toContain("SetextHeading1");
    expect(names).not.toContain("SetextHeading2");
  });

  it("方言：表 + `===` 的表块并入该行", () => {
    const model = buildEditorModel(TABLE_EQUALS);
    expect(model.tableBlocks).toEqual([{ kind: "gfm", from: 0, to: 33 }]);
    expect(model.headings).toEqual([]);
  });

  it("对照：空行分隔的表 + `---` 本来就一致", () => {
    const model = buildSyntaxModel(TABLE_BLANK_DASH);
    expect(model.constructs.map((c) => c.id)).toEqual(["table", "thematic_break"]);
    expect(buildEditorModel(TABLE_BLANK_DASH).headings).toEqual([]);
  });

  it("不误伤：普通 Setext 标题仍成立（含含 `|` 的段落）", () => {
    const plain = buildSyntaxModel("标题\n---\n");
    expect(plain.constructs.map((c) => c.id)).toEqual(["heading_setext"]);
    const withPipe = buildSyntaxModel("a | b\nc | d\n---\n");
    // 多行 Setext 标题的行间换行在内核里是 soft_break（owner 指标题），双侧同形。
    expect(withPipe.constructs.map((c) => c.id)).toEqual(["heading_setext", "soft_break"]);
    expect(buildEditorModel("a | b\nc | d\n---\n").headings.length).toBe(1);
  });

  it("不误伤：围栏内的表 + `---` 不动", () => {
    const src = "```\n| a | b |\n|---|---|\n| 1 | 2 |\n---\n```\n";
    expect(buildSyntaxModel(src).constructs.map((c) => c.id)).not.toContain("table");
    expect(repairTableUnderlines(src).repaired).toEqual([]);
  });

  it("纯函数：掩码等长、无修复时原样返回", () => {
    const r = repairTableUnderlines(TABLE_DASH);
    expect(r.parseText.length).toBe(TABLE_DASH.length);
    expect(r.repaired).toEqual([{ from: 28, to: 31, kind: "thematic_break" }]);
    expect(repairTableUnderlines("标题\n---\n")).toEqual({
      parseText: "标题\n---\n",
      repaired: [],
    });
    expect(tableUnderlineAt(["| a | b |", "|---|---|", "---"], 2)?.kind).toBe("thematic_break");
    expect(tableUnderlineAt(["段落", "---"], 1)).toBeNull();
  });

  it("装饰层：表后 `---` 与普通分割线同口径（标记隐藏、源码模式原文）", () => {
    const mount = (doc: string) => {
      const host = document.createElement("div");
      document.body.append(host);
      const comp = new Compartment();
      const view = new EditorView({
        state: EditorState.create({
          doc,
          extensions: [
            markerHideExtension(),
            preserveRaw.of(false),
            comp.of(sourceMode.of(false)),
          ],
        }),
        parent: host,
      });
      return { view, host, comp };
    };
    // 表后 `---`：标记按分割线隐藏（与普通分割线一致，不再是 Setext 下划线整行折叠）。
    const table = mount(TABLE_DASH);
    const plain = mount("段落。\n\n---\n");
    expect(table.view.dom.textContent).not.toContain("---");
    expect(plain.view.dom.textContent).not.toContain("---");
    // 源码模式一律原文。
    table.view.dispatch({ effects: table.comp.reconfigure(sourceMode.of(true)) });
    expect(table.view.dom.textContent).toContain("---");
    table.view.destroy();
    table.host.remove();
    plain.view.destroy();
    plain.host.remove();
  });
});
