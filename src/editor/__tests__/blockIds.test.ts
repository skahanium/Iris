import { describe, expect, it } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { blockIdExtension, findTerminalId, reconcileAfterEdit } from "../blockIds";

describe("blockIds", () => {
  it("识别行尾 ID，并拒绝无空格/非法字符", () => {
    expect(findTerminalId("alpha ^a1b2c")).toEqual({ id: "a1b2c", start: 6, end: 12 });
    expect(findTerminalId("alpha^a1b2c")).toBeNull();
    expect(findTerminalId("alpha ^ABCDE")).toBeNull();
    expect(findTerminalId("alpha ^a1b2")).toBeNull();
  });

  it("拆分时把 ID 留在前半段", () => {
    const before = "alpha beta ^a1b2c";
    const after = "alpha\n beta ^a1b2c";
    expect(reconcileAfterEdit(before, after)).toBe("alpha ^a1b2c\nbeta");
  });

  it("合并时保留前块 ID、删除后块 ID", () => {
    const before = "alpha ^a1b2c\nbeta ^d4e5f";
    const after = "alpha ^a1b2cbeta ^d4e5f";
    expect(reconcileAfterEdit(before, after)).toBe("alpha beta ^a1b2c");
  });

  it("普通编辑不动文本", () => {
    expect(reconcileAfterEdit("alpha", "alpha beta")).toBe("alpha beta");
    expect(reconcileAfterEdit("alpha ^a1b2c", "alpha ^a1b2c")).toBe("alpha ^a1b2c");
  });
});

function key(view: EditorView, name: string): void {
  view.contentDOM.dispatchEvent(
    new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }),
  );
}

describe("blockIds in CM6", () => {
  it("Enter 在 ID 前拆分时把 ID 留在前半段", () => {
    const host = document.createElement("div");
    document.body.append(host);
    const view = new EditorView({
      state: EditorState.create({
        doc: "alpha beta ^a1b2c",
        extensions: [blockIdExtension()],
      }),
      parent: host,
    });
    expect(view.dom.querySelector(".cm-block-id")?.textContent).toBe("^a1b2c");
    view.dispatch({ selection: { anchor: 10 } });
    key(view, "Enter");
    expect(view.state.doc.toString()).toBe("alpha beta ^a1b2c\n");
    view.destroy();
    host.remove();
  });

  it("Backspace 合并时保留前块 ID", () => {
    const host = document.createElement("div");
    document.body.append(host);
    const view = new EditorView({
      state: EditorState.create({
        doc: "alpha ^a1b2c\nbeta ^d4e5f",
        extensions: [blockIdExtension()],
      }),
      parent: host,
    });
    view.dispatch({ selection: { anchor: 13 } });
    key(view, "Backspace");
    expect(view.state.doc.toString()).toBe("alpha beta ^a1b2c");
    view.destroy();
    host.remove();
  });
});
