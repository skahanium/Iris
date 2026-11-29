import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { FileTree } from "../FileTree";
import type { FileEntry } from "../../ipc/bindings/FileEntry";
import type { ScanWarning } from "../../ipc/bindings/ScanWarning";

const entries: FileEntry[] = [
  { rel_path: "a.md", kind: "md", size: 1 },
  { rel_path: "sub/x.md", kind: "md", size: 1 },
  { rel_path: "sub/fig.png", kind: "attachment", size: 3 },
];

const warnings: ScanWarning[] = [
  {
    kind: "case_conflict",
    path: "A.md",
    message: "仅大小写不同的同名文件：A.md、a.md",
  },
];

afterEach(cleanup);

function setup(over?: Partial<{ entries: FileEntry[]; warnings: ScanWarning[]; selected: string | null }>) {
  const onOpen = vi.fn();
  const props = {
    entries: over?.entries ?? entries,
    warnings: over?.warnings ?? [],
    rootName: "vault",
    selected: over?.selected ?? null,
    onOpen,
  };
  const view = render(<FileTree {...props} />);
  const rerender = (
    next: Partial<{
      entries: FileEntry[];
      warnings: ScanWarning[];
      selected: string | null;
    }> = {},
  ) => {
    view.rerender(
      <FileTree
        {...props}
        entries={next.entries ?? props.entries}
        warnings={next.warnings ?? props.warnings}
        selected={next.selected ?? props.selected}
      />,
    );
  };
  return { onOpen, rerender };
}

describe("FileTree 双栏浏览器（S5）", () => {
  it("上格文件夹树（名称/计数），下格当前文件夹清单（md 去扩展名、附件徽标）", () => {
    setup();
    // 根行 + sub
    expect(screen.getByRole("treeitem", { name: /vault/ })).toBeTruthy();
    expect(screen.getByText("sub")).toBeTruthy();
    expect(screen.getByText("a")).toBeTruthy(); // 根层 md（去扩展名）
    // 切到 sub：文件清单显示 x 与 png 徽标
    fireEvent.click(screen.getByText("sub"));
    expect(screen.getByText("x")).toBeTruthy();
    expect(screen.getByText("png")).toBeTruthy();
  });

  it("entries 刷新保留用户折叠状态，首次异步清单仍默认展开一级", () => {
    const { rerender } = setup();
    const sub = screen.getByText("sub").closest('[role="treeitem"]')!;
    expect(sub.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "折叠" }));
    expect(sub.getAttribute("aria-expanded")).toBe("false");

    rerender({ entries: [...entries, { rel_path: "sub/new.md", kind: "md", size: 1 }] });
    expect(screen.getByText("sub").closest('[role="treeitem"]')?.getAttribute("aria-expanded")).toBe(
      "false",
    );

    cleanup();
    const first = setup({ entries: [] });
    first.rerender({ entries });
    expect(screen.getByText("sub").closest('[role="treeitem"]')?.getAttribute("aria-expanded")).toBe(
      "true",
    );
  });

  it("切换文档清除附件只读条", () => {
    const { rerender } = setup();
    fireEvent.click(screen.getByText("sub"));
    fireEvent.click(screen.getByText("png"));
    expect(screen.getByRole("status").textContent).toContain("sub/fig.png");
    rerender({ selected: "sub/x.md" });
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("当前文件夹被删除后回退到根", () => {
    const { rerender } = setup();
    fireEvent.click(screen.getByText("sub"));
    expect(screen.getByText("x")).toBeTruthy();
    rerender({ entries: entries.filter((e) => !e.rel_path.startsWith("sub/")) });
    expect(screen.queryByText("x")).toBeNull();
    expect(screen.getByText("a")).toBeTruthy();
  });

  it("点击 md 触发 onOpen；点击附件只显示路径，不打开", () => {
    const { onOpen } = setup();
    fireEvent.click(screen.getByText("sub"));
    fireEvent.click(screen.getByText("png"));
    expect(onOpen).not.toHaveBeenCalled();
    expect(screen.getByRole("status").textContent).toContain("sub/fig.png");
    fireEvent.click(screen.getByText("x"));
    expect(onOpen).toHaveBeenCalledWith(
      expect.objectContaining({ rel_path: "sub/x.md", kind: "md" }),
    );
  });

  it("键盘 ↑↓ 移动、Enter 折叠文件夹或打开文档", () => {
    const { onOpen } = setup();
    const tree = screen.getByRole("tree");
    // 行序：根(vault) → sub → a.md（根层文件）
    fireEvent.keyDown(tree, { key: "ArrowDown" }); // → sub（并成为当前文件夹）
    expect(screen.getByText("x")).toBeTruthy();
    fireEvent.keyDown(tree, { key: "ArrowDown" }); // → sub/x.md
    fireEvent.keyDown(tree, { key: "Enter" });
    expect(onOpen).toHaveBeenCalledWith(
      expect.objectContaining({ rel_path: "sub/x.md" }),
    );
    // Enter 在文件夹上折叠/展开（树分支状态；文件格不受影响）
    fireEvent.keyDown(tree, { key: "ArrowUp" });
    const subItem = within(tree).getByText("sub").closest('[role="treeitem"]')!;
    fireEvent.keyDown(tree, { key: "Enter" });
    expect(subItem.getAttribute("aria-expanded")).toBe("false");
    expect(screen.getByText("x")).toBeTruthy();
  });

  it("双击文件夹进入聚焦（只看该夹），再双击返回", () => {
    setup();
    const sub = screen.getByText("sub");
    fireEvent.doubleClick(sub);
    expect(screen.getByText("‹ 返回全部")).toBeTruthy();
    fireEvent.click(screen.getByText("‹ 返回全部"));
    expect(screen.queryByText("‹ 返回全部")).toBeNull();
  });

  it("选中态：selected 的 md 高亮", () => {
    setup({ selected: "a.md" });
    expect(
      screen.getByText("a").closest('[role="option"]')?.getAttribute("aria-selected"),
    ).toBe("true");
  });

  it("空清单显示空态", () => {
    setup({ entries: [] });
    expect(screen.getByText("这个文件夹里还没有文件。")).toBeTruthy();
  });

  it("扫描警告可展开查看", () => {
    setup({ warnings });
    expect(screen.getByText("扫描警告（1）")).toBeTruthy();
    fireEvent.click(screen.getByText("扫描警告（1）"));
    expect(screen.getByText("case_conflict")).toBeTruthy();
    expect(screen.getByText("A.md")).toBeTruthy();
  });
});
