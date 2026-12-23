import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { CommandPalette } from "../CommandPalette";
import type { CommandDescriptor } from "../../ipc/bindings/CommandDescriptor";

/*
 * v0.11.19（ADR-0038）：夹具原用 app.about / app.openSettings 当普通样本，这两条已随入口
 * 收敛砍出面板（组件按 paletteCommands 滤除），改用仍在面板里的真实命令。app.openVault
 * 保留——它是「internal 但属宿主 UI 意图、留在主区」的那条，守住不被折叠进内部组。
 * 渲染顺序 = 命名空间分组顺序：应用 → 编辑器 → 索引。
 */
const commands: CommandDescriptor[] = [
  {
    id: "app.openVault",
    title: "打开文件夹…",
    description: "选择一个文件夹作为 vault",
    visibility: "internal",
    origin: "host",
    milestone: "M0",
    shortcut: "Cmd+O",
    when: null,
    params: [],
    cancelable: false, long_running: false,
  },
  {
    id: "editor.focusMode",
    title: "专注模式",
    description: "隐藏侧栏与右栏，只留正文",
    visibility: "public",
    origin: "host",
    milestone: "M4",
    shortcut: null,
    when: null,
    params: [],
    cancelable: false, long_running: false,
  },
  {
    id: "index.rebuild",
    title: "重建索引",
    description: "全量重建索引",
    visibility: "public",
    origin: "host",
    milestone: "M0",
    shortcut: null,
    when: null,
    params: [],
    cancelable: false, long_running: false,
  },
];

afterEach(cleanup);

function setup() {
  const onExecute = vi.fn();
  const onClose = vi.fn();
  render(
    <CommandPalette
      commands={commands}
      onExecute={onExecute}
      onClose={onClose}
    />,
  );
  const input = screen.getByLabelText("命令过滤");
  return { input, onExecute, onClose };
}

function selectedId(): string | null {
  const option = document.querySelector('[data-selected="true"]');
  return option ? option.getAttribute("data-command-id") : null;
}

describe("CommandPalette", () => {
  it("列出全部命令并默认选中第一条（internal 的宿主 UI 意图命令留在主区）", () => {
    const { input } = setup();
    expect(document.activeElement).toBe(input);
    expect(screen.getAllByRole("option")).toHaveLength(3);
    expect(selectedId()).toBe("app.openVault");
  });

  it("按关键字过滤（标题与 ID 均可命中）", () => {
    const { input } = setup();
    fireEvent.change(input, { target: { value: "专注" } });
    expect(screen.getAllByRole("option")).toHaveLength(1);

    fireEvent.change(input, { target: { value: "openVault" } });
    expect(screen.getAllByRole("option")).toHaveLength(1);

    fireEvent.change(input, { target: { value: "zzz" } });
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.queryByText("没有匹配的命令。")).toBeTruthy();
  });

  it("上下键移动选择，Enter 执行选中项", () => {
    const { input, onExecute } = setup();
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(selectedId()).toBe("editor.focusMode");

    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" }); // 越界保持末位
    expect(selectedId()).toBe("index.rebuild");

    fireEvent.keyDown(input, { key: "Enter" });
    expect(onExecute).toHaveBeenCalledWith("index.rebuild");
  });

  it("Enter 执行过滤后的首项", () => {
    const { input, onExecute } = setup();
    fireEvent.change(input, { target: { value: "重建" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onExecute).toHaveBeenCalledWith("index.rebuild");
  });

  it("过滤无结果时键盘不越界、Enter 不执行", () => {
    const { input, onExecute } = setup();
    fireEvent.change(input, { target: { value: "zzz" } });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowUp" });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onExecute).not.toHaveBeenCalled();
  });

  it("Esc 关闭", () => {
    const { input, onClose } = setup();
    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });

  it("组合输入态（isComposing）不响应键盘", () => {
    const { input, onExecute, onClose } = setup();
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    fireEvent.keyDown(input, { key: "Escape", isComposing: true });
    expect(onExecute).not.toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("子序列过滤关键词（描述也可命中）", () => {
    const { input } = setup();
    fireEvent.change(input, { target: { value: "正文" } }); // 命中 editor.focusMode 的描述
    const options = screen.getAllByRole("option");
    expect(options).toHaveLength(1);
    expect(options[0].getAttribute("data-command-id")).toBe("editor.focusMode");
  });

  it("命令面板：组合态与 compositionend 宽限内 Esc 不关闭", () => {
    const { input, onClose } = setup();
    fireEvent.compositionStart(input);
    fireEvent.keyDown(input, { key: "Escape" });
    fireEvent.compositionEnd(input);
    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();
  });

  it("Tab 无行为（不关闭、不执行）", () => {
    const { input, onExecute, onClose } = setup();
    fireEvent.keyDown(input, { key: "Tab" });
    expect(onExecute).not.toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("点击条目直接执行，点击背景关闭", () => {
    const first = setup();
    fireEvent.click(screen.getAllByRole("option")[0]);
    expect(first.onExecute).toHaveBeenCalledWith("app.openVault");

    fireEvent.mouseDown(screen.getByTestId("palette-backdrop"));
    expect(first.onClose).toHaveBeenCalled();
  });
});
