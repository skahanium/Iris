import { afterEach, describe, expect, it, vi } from "vitest";
import { EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { history, undo } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { GFM } from "@lezer/markdown";
import { markerHideExtension, toggleTaskCheckbox } from "../markerHide";
import { htmlBlocksExtension } from "../htmlBlocks";
import { frontmatterFoldExtension } from "../frontmatterFold";
import { invalidLinks, linkDisplayExtension, missingAssets, preserveRaw } from "../linkDisplay";
import { longformExtension } from "../longformDecor";
import { longformViewsExtension } from "../longformViews";
import { tableViewsExtension } from "../tableViews";
import { inkHighlighting, typography } from "../typography";
import { blockIdExtension, sourceMode } from "../blockIds";
import { SaveCoordinator } from "../autosave";

const views: EditorView[] = [];

afterEach(() => {
  vi.useRealTimers();
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.parentElement?.remove();
  }
});

function mount(
  doc: string,
  opts: { source?: boolean; raw?: boolean; readOnly?: boolean; extra?: Extension[] } = {},
) {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  const view = new EditorView({
    state: EditorState.create({
      doc,
      extensions: [
        history(),
        markdown({ extensions: GFM }),
        linkDisplayExtension(),
        longformExtension(),
        longformViewsExtension(),
        tableViewsExtension(),
        typography,
        inkHighlighting,
        markerHideExtension(),
        htmlBlocksExtension(),
        frontmatterFoldExtension(),
        blockIdExtension(),
        sourceMode.of(opts.source ?? false),
        missingAssets.of(new Map()),
        invalidLinks.of(new Map()),
        preserveRaw.of(opts.raw ?? false),
        EditorState.readOnly.of(opts.readOnly ?? false),
        ...(opts.extra ?? []),
      ],
    }),
    parent,
  });
  views.push(view);
  // 光标移到文末（离开所有结构），保持复选框处于隐身渲染态。
  view.dispatch({ selection: { anchor: view.state.doc.length } });
  return view;
}

function boxes(view: EditorView): HTMLElement[] {
  return [...view.dom.querySelectorAll<HTMLElement>(".cm-ink-task-box")];
}

describe("任务列表复选框：点击原地切换（M-17）", () => {
  it("点击未完成任务切换为 [x]，再点已完成任务切回 [ ]", () => {
    const view = mount("- [ ] 未完成\n- [x] 已完成\n");
    expect(boxes(view).map((b) => b.textContent)).toEqual(["☐", "☑"]);
    expect(boxes(view)[0].getAttribute("role")).toBe("checkbox");
    expect(boxes(view)[0].getAttribute("aria-checked")).toBe("false");

    boxes(view)[0].click();
    expect(view.state.doc.toString()).toBe("- [x] 未完成\n- [x] 已完成\n");
    expect(boxes(view).map((b) => b.textContent)).toEqual(["☑", "☑"]);
    expect(boxes(view)[0].getAttribute("aria-checked")).toBe("true");

    boxes(view)[1].click();
    expect(view.state.doc.toString()).toBe("- [x] 未完成\n- [ ] 已完成\n");
    expect(boxes(view).map((b) => b.textContent)).toEqual(["☑", "☐"]);
  });

  it("只替换方括号内的单字符：保留缩进、引用前缀与列表标记", () => {
    const view = mount("> - [ ] 引用里的任务\n  - [x] 缩进任务\n");
    boxes(view)[0].click();
    expect(view.state.doc.toString()).toBe("> - [x] 引用里的任务\n  - [x] 缩进任务\n");
    boxes(view)[1].click();
    expect(view.state.doc.toString()).toBe("> - [x] 引用里的任务\n  - [ ] 缩进任务\n");
  });

  it("点击是一次 CM6 事务并进入撤销栈（⌘Z 可还原）", () => {
    const before = "- [ ] 未完成\n";
    const view = mount(before);
    const spy = vi.spyOn(view, "dispatch");
    boxes(view)[0].click();
    expect(spy).toHaveBeenCalledTimes(1);
    expect(view.state.doc.toString()).toBe("- [x] 未完成\n");
    undo(view);
    expect(view.state.doc.toString()).toBe(before);
    spy.mockRestore();
  });

  it("大写的 [X] 点击后规范化为未完成的 [ ]", () => {
    const view = mount("- [X] 完成\n");
    boxes(view)[0].click();
    expect(view.state.doc.toString()).toBe("- [ ] 完成\n");
  });

  it("只读态不切换、不产生事务", () => {
    const view = mount("- [ ] 未完成\n", { readOnly: true });
    const before = view.state.doc.toString();
    const spy = vi.spyOn(view, "dispatch");
    boxes(view)[0].click();
    expect(view.state.doc.toString()).toBe(before);
    expect(spy).not.toHaveBeenCalled();
    expect(toggleTaskCheckbox(view, 2)).toBe(false);
    spy.mockRestore();
  });

  it("源码模式不渲染复选框，点击切换函数也拒绝执行", () => {
    const view = mount("- [ ] 未完成\n", { source: true });
    expect(boxes(view).length).toBe(0);
    expect(toggleTaskCheckbox(view, 2)).toBe(false);
    expect(view.state.doc.toString()).toBe("- [ ] 未完成\n");
  });

  it("preserveRaw（索引不可用逃生舱）不切换", () => {
    const view = mount("- [ ] 未完成\n", { raw: true });
    expect(toggleTaskCheckbox(view, 2)).toBe(false);
    expect(view.state.doc.toString()).toBe("- [ ] 未完成\n");
  });

  it("IME 组合期间不切换", () => {
    const view = mount("- [ ] 未完成\n");
    expect(toggleTaskCheckbox(view, 2)).toBe(true);
    expect(view.state.doc.toString()).toBe("- [x] 未完成\n");
    undo(view);
    expect(view.state.doc.toString()).toBe("- [ ] 未完成\n");
    // composing 由 CM6 观察器在组合输入期间置 true：实例上覆写 getter 模拟
    Object.defineProperty(view, "composing", { configurable: true, get: () => true });
    expect(toggleTaskCheckbox(view, 2)).toBe(false);
    expect(view.state.doc.toString()).toBe("- [ ] 未完成\n");
  });

  it("非任务标记位置调用返回 false，不误改正文", () => {
    const view = mount("- 普通列表项\n");
    expect(toggleTaskCheckbox(view, 2)).toBe(false);
    expect(view.state.doc.toString()).toBe("- 普通列表项\n");
  });
});

describe("任务列表复选框：触发自动保存", () => {
  it("点击后编辑器 onChange 收到新文本，SaveCoordinator 防抖后调用保存", async () => {
    vi.useFakeTimers();
    const initial = "- [ ] 未完成\n";
    const saved: string[] = [];
    const save = vi.fn(async (text: string) => {
      saved.push(text);
      return { hash: "h-save" };
    });
    const coordinator = new SaveCoordinator(initial, "h0", { save, debounceMs: 500 });
    const onChange = vi.fn();
    const view = mount(initial, {
      extra: [
        EditorView.updateListener.of((u) => {
          if (!u.docChanged) return;
          const text = u.state.doc.toString();
          onChange(text, u.view.composing);
          coordinator.noteChange(text, u.view.composing);
        }),
      ],
    });

    boxes(view)[0].click();
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(onChange).toHaveBeenLastCalledWith("- [x] 未完成\n", false);
    expect(coordinator.isDirty()).toBe(true);
    expect(save).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(500);
    expect(save).toHaveBeenCalledTimes(1);
    expect(saved).toEqual(["- [x] 未完成\n"]);
    expect(coordinator.getStatus().kind).toBe("saved");
    expect(coordinator.isDirty()).toBe(false);
  });
});
