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

  // v0.11.4：⌘F 文档内查找是 M4 新能力面，此前**零用例**（`search({top:true})` 与
  // `searchKeymap` 的挂载点没有任何断言）。⌘F 与 ⌘⇧F 的语义分界登记在 commands.md:65
  // （前者限当前文档、后者跨全库），分界靠这条挂载保证。
  it("⌘F 打开文档内查找面板（searchKeymap + search({top:true}) 已挂载）", async () => {
    let view: EditorView | null = null;
    render(
      <DocEditor
        text="alpha beta alpha"
        onChange={vi.fn()}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    // jsdom 的 `navigator.platform` 是空串，CM6 的 `browser.mac` 判 false，于是 `Mod`
    // 映射到 **Ctrl** 而非 ⌘（实测：metaKey 不触发、ctrlKey 触发）。真实 macOS 上
    // `Mod` = ⌘，两者走同一条 `searchKeymap` 绑定。
    act(() => {
      view!.contentDOM.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "f",
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
    });
    await waitFor(() =>
      expect(view!.dom.querySelector(".cm-search"), "查找面板应挂载在编辑器顶部").toBeTruthy(),
    );
  });

  it("外部换文不触发 onChange（不得引发误保存）", () => {
    const onChange = vi.fn();
    const { rerender } = render(<DocEditor text="第一次" onChange={onChange} />);
    rerender(<DocEditor text="外部替换的内容" onChange={onChange} />);
    expect(onChange).not.toHaveBeenCalled();
  });

  // v0.12.12 / A69：editorText 曾是第二真相——外部重载文本与旧 prop 等值时，
  // 只比 text 的换文 effect 会跳过，缓冲保留用户输入；docRevision 令牌补上这一维。
  it("等值文本 + docRevision 递增仍整块替换；同 text 同 revision 不清用户输入", async () => {
    let view: EditorView | null = null;
    const onChange = vi.fn();
    const { rerender } = render(
      <DocEditor
        text="同文"
        docRevision={0}
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    act(() => {
      view!.dispatch({ changes: { from: 0, insert: "用户改的" } });
    });
    expect(view!.state.doc.toString()).toBe("用户改的同文");
    onChange.mockClear();
    rerender(
      <DocEditor
        text="同文"
        docRevision={0}
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    expect(view!.state.doc.toString()).toBe("用户改的同文");
    rerender(
      <DocEditor
        text="同文"
        docRevision={1}
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    expect(view!.state.doc.toString()).toBe("同文");
    expect(onChange).not.toHaveBeenCalled();
  });

  // v0.12.13 复核修补：revision 令牌是为「prop 等值但缓冲被改脏」（A69）准备的，
  // 不是为了让干净缓冲也重放一次整块事务——那会白丢撤销栈、把光标甩到文末。
  it("缓冲已等于权威文本 + docRevision 递增：不重放事务（撤销栈与光标保持）", async () => {
    let view: EditorView | null = null;
    const onChange = vi.fn();
    const { rerender } = render(
      <DocEditor
        text="同文"
        docRevision={0}
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    act(() => {
      view!.dispatch({ changes: { from: 0, insert: "用户改的" } });
    });
    act(() => {
      view!.dispatch({ selection: { anchor: 2 } });
    });
    expect(view!.state.doc.toString()).toBe("用户改的同文");
    // 权威文本与缓冲一致（returnToView 同步最新缓冲 / 等值重载且缓冲干净）。
    rerender(
      <DocEditor
        text="用户改的同文"
        docRevision={1}
        onChange={onChange}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    expect(view!.state.doc.toString()).toBe("用户改的同文");
    expect(view!.state.selection.main.head).toBe(2);
    act(() => {
      undo(view!);
    });
    expect(view!.state.doc.toString()).toBe("同文");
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

  it("v0.11.20：DocEditor 装配下列表嵌套层级（`--li-depth`）与标记列", async () => {
    let view: EditorView | null = null;
    render(
      <DocEditor
        text={"- 无序列表项\n+ 加号标记项\n\n3. 有序第一项\n4. 有序第二项\n   1) 嵌套子项\n\n- 续行对齐\n  续行文本\n"}
        onChange={vi.fn()}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    const lines = [...view!.dom.querySelectorAll<HTMLElement>(".cm-line")];
    const depth = (n: number) => lines[n - 1].style.getPropertyValue("--li-depth");
    const report = lines.map((el, i) => `${i + 1}:${el.style.getPropertyValue("--li-depth") || "-"}`);
    expect(report.join(" "), "各行 --li-depth").toBe(
      ["1:1", "2:1", "3:-", "4:1", "5:1", "6:2", "7:-", "8:1", "9:1", "10:-"].join(" "),
    );
    expect(depth(6)).toBe("2");
    const labels = [...view!.dom.querySelectorAll<HTMLElement>(".cm-ink-li-mark, .cm-ink-li-num")].map(
      (el) => el.textContent,
    );
    expect(labels).toEqual(["•", "•", "3.", "4.", "1)", "•"]);
  });

  it("v0.11.20：Tab 作用于整个段落（两个全角空格），列表项仍按层级嵌套", async () => {
    let view: EditorView | null = null;
    const text = "甲\n乙\n\n- a\n- b\n";
    render(
      <DocEditor
        text={text}
        onChange={vi.fn()}
        onReady={(v) => {
          view = v;
        }}
      />,
    );
    await waitFor(() => expect(view).not.toBeNull());
    const key = (init: KeyboardEventInit) =>
      act(() => {
        view!.contentDOM.dispatchEvent(
          new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }),
        );
      });
    // 段落：光标在第 2 行，整个段落两行一起缩进（两个全角空格）
    act(() => {
      view!.dispatch({ selection: { anchor: view!.state.doc.line(2).from + 1 } });
    });
    key({ key: "Tab" });
    expect(view!.state.doc.toString()).toBe("\u3000\u3000甲\n\u3000\u3000乙\n\n- a\n- b\n");
    // 列表项：仍按 Markdown 嵌套（半角空格，内容列 2）
    act(() => {
      view!.dispatch({ selection: { anchor: view!.state.doc.line(5).from + 1 } });
    });
    key({ key: "Tab" });
    expect(view!.state.doc.toString()).toBe(
      "\u3000\u3000甲\n\u3000\u3000乙\n\n- a\n  - b\n",
    );
    key({ key: "Tab", shiftKey: true });
    expect(view!.state.doc.toString()).toBe(
      "\u3000\u3000甲\n\u3000\u3000乙\n\n- a\n- b\n",
    );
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
