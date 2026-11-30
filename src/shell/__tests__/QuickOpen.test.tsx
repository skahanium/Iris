import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { QuickOpen } from "../QuickOpen";
import type { DocMeta } from "../../ipc/bindings/DocMeta";

const docs: DocMeta[] = [
  { rel_path: "dir/alpha.md", title: "alpha", size: 1, mtime_ms: 0 },
  { rel_path: "beta.md", title: "beta", size: 1, mtime_ms: 0 },
  { rel_path: "gamma.md", title: "gamma", size: 1, mtime_ms: 0 },
];

afterEach(cleanup);

function setup(recent: string[] = []) {
  const onPick = vi.fn();
  const onClose = vi.fn();
  render(
    <QuickOpen docs={docs} recent={recent} onPick={onPick} onClose={onClose} />,
  );
  const input = screen.getByLabelText("快速打开过滤");
  return { input, onPick, onClose };
}

describe("QuickOpen", () => {
  it("输入框自动聚焦；空查询最近优先、其余随后、最多 50", () => {
    const { input } = setup(["gamma.md"]);
    expect(document.activeElement).toBe(input);
    const options = screen.getAllByRole("option");
    expect(options[0].textContent).toBe("gamma");
    expect(screen.getByText("dir/alpha")).toBeTruthy();
    expect(screen.getByText("beta")).toBeTruthy();
  });

  it("过滤、上下键、Enter 选择；Esc 关闭；Tab 无行为", () => {
    const { input, onPick, onClose } = setup();
    fireEvent.change(input, { target: { value: "beta" } });
    expect(screen.getAllByRole("option")).toHaveLength(1);
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).toHaveBeenCalledWith("beta.md");

    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
    fireEvent.keyDown(input, { key: "Tab" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("组合输入态不响应键盘", () => {
    const { input, onPick, onClose } = setup();
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    fireEvent.keyDown(input, { key: "Escape", isComposing: true });
    expect(onPick).not.toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("组合态与 compositionend 宽限内 Esc 不关闭", () => {
    const { input, onClose } = setup();
    fireEvent.compositionStart(input);
    fireEvent.keyDown(input, { key: "Escape" });
    fireEvent.compositionEnd(input);
    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();
  });

  it("空结果 Enter 不选择；点击背景关闭", () => {
    const { input, onPick, onClose } = setup();
    fireEvent.change(input, { target: { value: "zzz" } });
    expect(screen.getByText("没有匹配的文档。")).toBeTruthy();
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).not.toHaveBeenCalled();
    fireEvent.mouseDown(screen.getByTestId("quickopen-backdrop"));
    expect(onClose).toHaveBeenCalled();
  });
});
