// 受控键位：Enter / Shift+Enter / Backspace 的块分隔对称性（v0.15.0；spec §3.1「拆分 / 合并」）。
//
// 覆盖审计 M-03（行首 Backspace 删光全角空格正文行）、M-09（Backspace 块合并失灵与反直觉）
// 与 Shift+Enter 段内单换行。断言的是**文档文本**——渲染呈现由 typography / markerHide
// 的探针覆盖。

import { describe, expect, it } from "vitest";
import { EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { blockIdExtension } from "../blockIds";

const views: EditorView[] = [];

function mount(doc: string, extra: Extension[] = []): EditorView {
  const host = document.createElement("div");
  document.body.append(host);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        history(),
        blockIdExtension(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        ...extra,
      ],
    }),
    parent: host,
  });
  views.push(view);
  return view;
}

function destroyAll(): void {
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.parentElement?.remove();
  }
}

/** 光标放到第 n 行（1 起）行首。 */
function atLineStart(view: EditorView, n: number): void {
  view.dispatch({ selection: { anchor: view.state.doc.line(n).from } });
}

function key(view: EditorView, name: string, shiftKey = false): void {
  view.contentDOM.dispatchEvent(
    new KeyboardEvent("keydown", { key: name, shiftKey, bubbles: true, cancelable: true }),
  );
}

describe("Shift+Enter：段内单换行（soft_break）", () => {
  it("段落内插入恰好一个换行，不产生空行、不拆块", () => {
    const view = mount("甲乙");
    view.dispatch({ selection: { anchor: 1 } });
    key(view, "Enter", true);
    expect(view.state.doc.toString()).toBe("甲\n乙");
    expect(view.state.selection.main.head).toBe(2);
    destroyAll();
  });

  it("有选区时以单个换行替换选区", () => {
    const view = mount("甲乙丙");
    view.dispatch({ selection: { anchor: 1, head: 2 } });
    key(view, "Enter", true);
    expect(view.state.doc.toString()).toBe("甲\n丙");
    destroyAll();
  });

  it("列表 / 引用 / 代码内容交给默认键位（不写块分隔）", () => {
    const list = mount("- 项");
    list.dispatch({ selection: { anchor: list.state.doc.length } });
    key(list, "Enter", true);
    expect(list.state.doc.toString()).toBe("- 项\n");

    const quote = mount("> 引用");
    quote.dispatch({ selection: { anchor: quote.state.doc.length } });
    key(quote, "Enter", true);
    expect(quote.state.doc.toString()).toBe("> 引用\n");
    destroyAll();
  });
});

describe("Enter：块分隔（回归）", () => {
  it("单字符段落内 Enter 仍写一个空行", () => {
    const view = mount("甲乙");
    view.dispatch({ selection: { anchor: 1 } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("甲\n\n乙");
    destroyAll();
  });
});

describe("Backspace：块首删除块前紧邻的一个空行", () => {
  it("单字符段也合并（M-09①：行首正向探针）", () => {
    const view = mount("甲\n\n乙");
    atLineStart(view, 3);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲乙");
    destroyAll();
  });

  it("连续多空行按一次只减少一个空行（M-09②）", () => {
    const view = mount("甲\n\n\n\n乙");
    atLineStart(view, 5);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲\n\n\n乙");
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲\n\n乙");
    // 只剩规范单空行时再按一次才合并两块
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲乙");
    destroyAll();
  });

  it("含空格的空行整行删除（空格不并到下一块行首）", () => {
    const view = mount("甲\n\n  \n乙");
    atLineStart(view, 4);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲\n\n乙");
    destroyAll();
  });

  it("前块是容器时，含空格的空行同样整行删除", () => {
    const view = mount("> 引用\n  \n正文");
    atLineStart(view, 3);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("> 引用\n正文");
    destroyAll();
  });

  it("全角空格 / NBSP 行是正文：只由默认命令合并相邻两行（M-03）", () => {
    const view = mount("甲\n\u3000\u3000\n乙丙");
    atLineStart(view, 3);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲\n\u3000\u3000乙丙");
    destroyAll();
  });

  it("段内软换行处由默认命令合并为一行，不是块合并", () => {
    const view = mount("甲\n乙");
    atLineStart(view, 2);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲乙");
    destroyAll();
  });

  it("前块是标题：文本块并入前块", () => {
    const view = mount("# 标题\n\n正文");
    atLineStart(view, 3);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("# 标题正文");
    destroyAll();
  });

  it("前块是 Setext 标题：并入下划线之前的内容行，下划线留在块末", () => {
    const view = mount("标题\n===\n\n正文");
    atLineStart(view, 4);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("标题正文\n===");
    destroyAll();
  });

  it("前块是引用 / 代码：只删掉这一个空行，结构交给 Markdown 语义", () => {
    const quote = mount("> 引用\n\n正文");
    atLineStart(quote, 3);
    key(quote, "Backspace");
    expect(quote.state.doc.toString()).toBe("> 引用\n正文");

    const code = mount("```\ncode\n```\n\n正文");
    atLineStart(code, 5);
    key(code, "Backspace");
    expect(code.state.doc.toString()).toBe("```\ncode\n```\n正文");
    destroyAll();
  });

  it("前块是标题而当前块多行：只删空行（余下各行不做成标题的一部分）", () => {
    const view = mount("# 标题\n\n正文一\n正文二");
    atLineStart(view, 3);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("# 标题\n正文一\n正文二");
    destroyAll();
  });

  it("当前块是 Setext 标题：只删空行（并入前段会把整块变成标题）", () => {
    const view = mount("甲\n\n乙\n===");
    atLineStart(view, 3);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("甲\n乙\n===");
    destroyAll();
  });

  it("合并保留前块 ID", () => {
    const view = mount("alpha ^a1b2c\n\nbeta ^d4e5f");
    atLineStart(view, 3);
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("alpha beta ^a1b2c");
    destroyAll();
  });
});
