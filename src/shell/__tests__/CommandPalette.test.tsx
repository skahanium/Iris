import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { CommandPalette } from "../CommandPalette";
import type { CommandDescriptor } from "../../ipc/bindings/CommandDescriptor";

const commands: CommandDescriptor[] = [
  {
    id: "app.about",
    title: "关于 Iris",
    description: "显示版本与构建信息",
    visibility: "public",
    milestone: "M0",
    shortcut: null,
    when: null,
    params: [],
    cancelable: false,
  },
  {
    id: "app.openVault",
    title: "打开文件夹…",
    description: "选择一个文件夹作为 vault",
    visibility: "internal",
    milestone: "M0",
    shortcut: "Cmd+O",
    when: null,
    params: [],
    cancelable: false,
  },
  {
    id: "app.openSettings",
    title: "设置",
    description: "打开设置",
    visibility: "internal",
    milestone: "M0",
    shortcut: null,
    when: null,
    params: [],
    cancelable: false,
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
  it("列出全部命令并默认选中第一条", () => {
    const { input } = setup();
    expect(document.activeElement).toBe(input);
    expect(screen.getAllByRole("option")).toHaveLength(3);
    expect(selectedId()).toBe("app.about");
  });

  it("按关键字过滤（标题与 ID 均可命中）", () => {
    const { input } = setup();
    fireEvent.change(input, { target: { value: "关于" } });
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
    expect(selectedId()).toBe("app.openVault");

    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" }); // 越界保持末位
    expect(selectedId()).toBe("app.openSettings");

    fireEvent.keyDown(input, { key: "Enter" });
    expect(onExecute).toHaveBeenCalledWith("app.openSettings");
  });

  it("Enter 执行过滤后的首项", () => {
    const { input, onExecute } = setup();
    fireEvent.change(input, { target: { value: "设置" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onExecute).toHaveBeenCalledWith("app.openSettings");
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
    fireEvent.change(input, { target: { value: "版本" } }); // 命中 app.about 的描述
    const options = screen.getAllByRole("option");
    expect(options).toHaveLength(1);
    expect(options[0].getAttribute("data-command-id")).toBe("app.about");
  });

  it("组合态与 compositionend 宽限内 Esc 不关闭", () => {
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
    fireEvent.click(screen.getAllByRole("option")[1]);
    expect(first.onExecute).toHaveBeenCalledWith("app.openVault");

    fireEvent.mouseDown(screen.getByTestId("palette-backdrop"));
    expect(first.onClose).toHaveBeenCalled();
  });
});
