import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { FileTree } from "../FileTree";
import type { DocMeta } from "../../ipc/bindings/DocMeta";
import type { ScanWarning } from "../../ipc/bindings/ScanWarning";

const docs: DocMeta[] = [
  { rel_path: "a.md", title: "a", size: 1, mtime_ms: 0 },
  { rel_path: "sub/x.md", title: "x", size: 1, mtime_ms: 0 },
];

const warnings: ScanWarning[] = [
  {
    kind: "case_conflict",
    path: "A.md",
    message: "仅大小写不同的同名文件：A.md、a.md",
  },
];

afterEach(cleanup);

function setup(over?: Partial<{ docs: DocMeta[]; warnings: ScanWarning[] }>) {
  const onSelect = vi.fn();
  render(
    <FileTree
      docs={over?.docs ?? docs}
      warnings={over?.warnings ?? []}
      selected={null}
      onSelect={onSelect}
    />,
  );
  return { onSelect };
}

describe("FileTree", () => {
  it("渲染树项与标题（去扩展名）", () => {
    setup();
    expect(screen.getByText("sub")).toBeTruthy();
    expect(screen.getByText("a")).toBeTruthy();
    expect(screen.getByText("x")).toBeTruthy();
  });

  it("点击文档触发 onSelect，tooltip 显示相对路径", () => {
    const { onSelect } = setup();
    const item = screen.getByTitle("sub/x.md");
    fireEvent.click(item);
    expect(onSelect).toHaveBeenCalledWith("sub/x.md");
  });

  it("点击文件夹折叠/展开", () => {
    setup();
    const folder = screen.getByText("sub");
    expect(screen.getByText("x")).toBeTruthy();
    fireEvent.click(folder); // 折叠
    expect(screen.queryByText("x")).toBeNull();
    fireEvent.click(screen.getByText("sub")); // 再展开
    expect(screen.getByText("x")).toBeTruthy();
  });

  it("键盘上下移动，Enter 打开文档", () => {
    const { onSelect } = setup();
    const tree = screen.getByRole("tree");
    // 顺序：sub(0) → x(1) → a(2)
    fireEvent.keyDown(tree, { key: "ArrowDown" });
    fireEvent.keyDown(tree, { key: "Enter" });
    expect(onSelect).toHaveBeenCalledWith("sub/x.md");
  });

  it("空 vault 显示空态", () => {
    setup({ docs: [] });
    expect(screen.getByText("这个文件夹里没有 Markdown 文档")).toBeTruthy();
  });

  it("扫描警告可展开查看", () => {
    setup({ warnings });
    expect(screen.getByText("扫描警告（1）")).toBeTruthy();
    fireEvent.click(screen.getByText("扫描警告（1）"));
    expect(screen.getByText("case_conflict")).toBeTruthy();
    expect(screen.getByText("A.md")).toBeTruthy();
  });
});
