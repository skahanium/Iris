import { describe, expect, it, vi } from "vitest";
import { EditorSelection, EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { history, undo } from "@codemirror/commands";
import { blockIdExtension } from "../blockIds";
import { normalizeParagraphs } from "../normalizeParagraphs";

function makeView(doc: string, extra: Extension[] = []) {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [history(), blockIdExtension(), ...extra],
    }),
    parent: host,
  });
  return { view, host };
}

function destroy(view: EditorView, host: HTMLElement): void {
  view.destroy();
  host.remove();
}

describe("normalizeParagraphs：顶层普通段落软换行 → 空行", () => {
  it("多行段落的每个软换行都转成空行", () => {
    const { view, host } = makeView("第一行\n第二行\n第三行");
    expect(normalizeParagraphs(view)).toBe(true);
    expect(view.state.doc.toString()).toBe("第一行\n\n第二行\n\n第三行");
    destroy(view, host);
  });

  it("有选区时只改选区内的软换行", () => {
    const { view, host } = makeView("甲\n乙\n\n丙\n丁");
    view.dispatch({ selection: { anchor: 0, head: 3 } });
    expect(normalizeParagraphs(view)).toBe(true);
    expect(view.state.doc.toString()).toBe("甲\n\n乙\n\n丙\n丁");
    destroy(view, host);
  });

  it("全部选区为空（折叠光标 / 多光标全空）时改全篇", () => {
    const { view, host } = makeView("甲\n乙\n\n丙\n丁");
    view.dispatch({ selection: { anchor: 0 } });
    expect(normalizeParagraphs(view)).toBe(true);
    expect(view.state.doc.toString()).toBe("甲\n\n乙\n\n丙\n\n丁");
    destroy(view, host);
  });

  it("多光标全空同样按全篇处理", () => {
    const { view, host } = makeView("甲\n乙\n\n丙\n丁", [
      EditorState.allowMultipleSelections.of(true),
    ]);
    view.dispatch({
      selection: EditorSelection.create(
        [EditorSelection.cursor(0), EditorSelection.cursor(5)],
        0,
      ),
    });
    expect(normalizeParagraphs(view)).toBe(true);
    expect(view.state.doc.toString()).toBe("甲\n\n乙\n\n丙\n\n丁");
    destroy(view, host);
  });

  it("一次事务完成并可整体撤销", () => {
    const { view, host } = makeView("甲\n乙\n丙");
    const before = view.state.doc.toString();
    const spy = vi.spyOn(view, "dispatch");
    expect(normalizeParagraphs(view)).toBe(true);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(view.state.doc.toString()).toBe("甲\n\n乙\n\n丙");
    undo(view);
    expect(view.state.doc.toString()).toBe(before);
    spy.mockRestore();
    destroy(view, host);
  });

  it("没有可改写的软换行时不产生事务、字节不变", () => {
    const { view, host } = makeView("甲\n\n乙");
    const spy = vi.spyOn(view, "dispatch");
    expect(normalizeParagraphs(view)).toBe(false);
    expect(spy).not.toHaveBeenCalled();
    expect(view.state.doc.toString()).toBe("甲\n\n乙");
    spy.mockRestore();
    destroy(view, host);
  });

  it("只读态不响应", () => {
    const { view, host } = makeView("甲\n乙", [EditorState.readOnly.of(true)]);
    const spy = vi.spyOn(view, "dispatch");
    expect(normalizeParagraphs(view)).toBe(false);
    expect(spy).not.toHaveBeenCalled();
    expect(view.state.doc.toString()).toBe("甲\n乙");
    spy.mockRestore();
    destroy(view, host);
  });
});

describe("normalizeParagraphs：容器内部换行不变", () => {
  it("围栏代码块与缩进代码块不变", () => {
    const fenced = "```\na\nb\n```";
    const { view, host } = makeView(fenced);
    expect(normalizeParagraphs(view)).toBe(false);
    expect(view.state.doc.toString()).toBe(fenced);
    destroy(view, host);

    const indented = "    a\n    b";
    const second = makeView(indented);
    expect(normalizeParagraphs(second.view)).toBe(false);
    expect(second.view.state.doc.toString()).toBe(indented);
    destroy(second.view, second.host);
  });

  it("公式块、表格、HTML 块、frontmatter 不变", () => {
    const math = "$$\na\nb\n$$";
    const m = makeView(math);
    expect(normalizeParagraphs(m.view)).toBe(false);
    expect(m.view.state.doc.toString()).toBe(math);
    destroy(m.view, m.host);

    const table = "| a | b |\n| --- | --- |\n| 1 | 2 |";
    const t = makeView(table);
    expect(normalizeParagraphs(t.view)).toBe(false);
    expect(t.view.state.doc.toString()).toBe(table);
    destroy(t.view, t.host);

    const html = "<div>\na\nb\n</div>";
    const h = makeView(html);
    expect(normalizeParagraphs(h.view)).toBe(false);
    expect(h.view.state.doc.toString()).toBe(html);
    destroy(h.view, h.host);

    const fm = "---\na: b\nc: d\n---\n正文";
    const f = makeView(fm);
    expect(normalizeParagraphs(f.view)).toBe(false);
    expect(f.view.state.doc.toString()).toBe(fm);
    destroy(f.view, f.host);
  });

  it("列表项与引用块内部换行不变", () => {
    const list = "- 甲\n  乙\n- 丙\n  丁";
    const l = makeView(list);
    expect(normalizeParagraphs(l.view)).toBe(false);
    expect(l.view.state.doc.toString()).toBe(list);
    destroy(l.view, l.host);

    const quote = "> 甲\n> 乙";
    const q = makeView(quote);
    expect(normalizeParagraphs(q.view)).toBe(false);
    expect(q.view.state.doc.toString()).toBe(quote);
    destroy(q.view, q.host);
  });

  it("混合文档只改顶层段落，代码块与列表保持原样", () => {
    const doc = "甲\n乙\n\n```\na\nb\n```\n\n- 列表\n  续行\n\n> 引用\n> 续行";
    const { view, host } = makeView(doc);
    expect(normalizeParagraphs(view)).toBe(true);
    expect(view.state.doc.toString()).toBe(
      "甲\n\n乙\n\n```\na\nb\n```\n\n- 列表\n  续行\n\n> 引用\n> 续行",
    );
    destroy(view, host);
  });
});

describe("normalizeParagraphs：硬换行不变", () => {
  it("行尾两空格与反斜杠的硬换行保持原样，其余软换行照常转空行", () => {
    const twoSpaces = "甲  \n乙\n丙";
    const a = makeView(twoSpaces);
    expect(normalizeParagraphs(a.view)).toBe(true);
    expect(a.view.state.doc.toString()).toBe("甲  \n乙\n\n丙");
    destroy(a.view, a.host);

    const backslash = "甲\\\n乙\n丙";
    const b = makeView(backslash);
    expect(normalizeParagraphs(b.view)).toBe(true);
    expect(b.view.state.doc.toString()).toBe("甲\\\n乙\n\n丙");
    destroy(b.view, b.host);
  });

  it("只有硬换行时无可改写软换行，不产生事务", () => {
    const doc = "甲  \n乙\\\n丙";
    const { view, host } = makeView(doc);
    const spy = vi.spyOn(view, "dispatch");
    expect(normalizeParagraphs(view)).toBe(false);
    expect(spy).not.toHaveBeenCalled();
    expect(view.state.doc.toString()).toBe(doc);
    spy.mockRestore();
    destroy(view, host);
  });
});

describe("normalizeParagraphs：行尾风格与 ID 仲裁", () => {
  it("CRLF 软换行插入 CRLF 空行", () => {
    const host = document.createElement("div");
    document.body.append(host);
    const view = new EditorView({
      state: EditorState.create({
        doc: "甲\r\n乙",
        extensions: [history(), blockIdExtension(), EditorState.lineSeparator.of("\r\n")],
      }),
      parent: host,
    });
    expect(normalizeParagraphs(view)).toBe(true);
    expect(view.state.sliceDoc()).toBe("甲\r\n\r\n乙");
    destroy(view, host);
  });

  it("段落带 ^id 时拆分后 ID 留在第一段（经 blockIdExtension 仲裁）", () => {
    const { view, host } = makeView("alpha\nbeta ^a1b2c");
    expect(normalizeParagraphs(view)).toBe(true);
    expect(view.state.doc.toString()).toBe("alpha ^a1b2c\n\nbeta");
    undo(view);
    expect(view.state.doc.toString()).toBe("alpha\nbeta ^a1b2c");
    destroy(view, host);
  });
});
