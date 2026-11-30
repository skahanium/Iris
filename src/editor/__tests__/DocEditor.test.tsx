import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, waitFor } from "@testing-library/react";
import { undo } from "@codemirror/commands";
import { EditorState } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { DocEditor } from "../DocEditor";

afterEach(cleanup);

describe("DocEditor", () => {
  it("用户 dispatch 触发 onChange", async () => {
    const onChange = vi.fn();
    let view: EditorView | null = null;
    render(
      <DocEditor
        text=""
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    act(() => {
      view!.dispatch({ changes: { from: 0, insert: "x" } });
    });
    expect(onChange).toHaveBeenCalledWith("x", false);
  });

  it("外部换文不触发 onChange（不得引发误保存）", () => {
    const onChange = vi.fn();
    const { rerender } = render(<DocEditor text="第一次" onChange={onChange} />);
    rerender(<DocEditor text="外部替换的内容" onChange={onChange} />);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("程序化换文不进入撤销栈", async () => {
    let view: EditorView | null = null;
    const onChange = vi.fn();
    const { rerender } = render(
      <DocEditor
        text="A"
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    rerender(
      <DocEditor
        text="B"
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    act(() => {
      undo(view!);
    });
    expect(view!.state.doc.toString()).toBe("B");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("文档切换重建状态，undo 不回退上一篇", async () => {
    let viewA: EditorView | null = null;
    let viewB: EditorView | null = null;
    const { rerender } = render(
      <DocEditor
        key="a"
        text="A"
        onChange={vi.fn()}
        onReady={(v) => {
          viewA = v;
        }}
      />,
    );
    await waitFor(() => expect(viewA).not.toBeNull());

    rerender(
      <DocEditor
        key="b"
        text="B"
        onChange={vi.fn()}
        onReady={(v) => {
          viewB = v;
        }}
      />,
    );
    await waitFor(() => expect(viewB).not.toBeNull());
    expect(viewB).not.toBe(viewA);

    act(() => {
      undo(viewB!);
    });
    expect(viewB!.state.doc.toString()).toBe("B");
  });

  it("启用行换行", async () => {
    render(<DocEditor text={"长".repeat(200)} onChange={vi.fn()} />);
    await waitFor(() => {
      expect(document.querySelector(".cm-lineWrapping")).toBeTruthy();
    });
  });

  it("源码模式切换只改装饰：显示原文且不触发 onChange", async () => {
    const onChange = vi.fn();
    let view: EditorView | null = null;
    const onReady = (v: EditorView) => {
      view = v;
    };
    const { rerender } = render(
      <DocEditor text="alpha ^a1b2c" onChange={onChange} onReady={onReady} />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    expect(document.querySelector(".cm-block-id")).toBeTruthy();

    rerender(
      <DocEditor text="alpha ^a1b2c" onChange={onChange} onReady={onReady} sourceMode />,
    );
    await waitFor(() => expect(document.querySelector(".cm-block-id")).toBeNull());
    expect(document.querySelector(".cm-block-id-source")?.textContent).toBe("^a1b2c");
    expect(view!.state.doc.toString()).toBe("alpha ^a1b2c");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("在行尾 ID 后输入：onChange 收到仲裁后的文本", async () => {
    const onChange = vi.fn();
    let view: EditorView | null = null;
    render(
      <DocEditor
        text="alpha ^a1b2c"
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    act(() => {
      view!.dispatch({
        changes: { from: view!.state.doc.length, insert: "X" },
        userEvent: "input.type",
      });
    });
    expect(onChange).toHaveBeenCalledWith("alpha X ^a1b2c", false);
  });

  it("只读切换真正进入 EditorState.readOnly", async () => {
    let view: EditorView | null = null;
    const { rerender } = render(
      <DocEditor
        text="内容"
        onChange={vi.fn()}
        readOnly={false}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    expect(view!.state.facet(EditorState.readOnly)).toBe(false);

    rerender(
      <DocEditor
        text="内容"
        onChange={vi.fn()}
        readOnly
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() =>
      expect(view!.state.facet(EditorState.readOnly)).toBe(true),
    );
  });
});
