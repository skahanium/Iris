import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { FileTree } from "../FileTree";
import type { FileEntry } from "../../ipc/bindings/FileEntry";
import type { ScanWarning } from "../../ipc/bindings/ScanWarning";

const entries: FileEntry[] = [
  { rel_path: "a.md", kind: "md", size: 1, mtime_ms: 0, tags: [] },
  { rel_path: "sub/x.md", kind: "md", size: 1, mtime_ms: 0, tags: [] },
  { rel_path: "sub/fig.png", kind: "attachment", size: 3, mtime_ms: 0, tags: [] },
];

const warnings: ScanWarning[] = [
  {
    kind: "case_conflict",
    path: "A.md",
    message: "仅大小写不同的同名文件：A.md、a.md",
  },
];

afterEach(() => {
  cleanup();
  localStorage.clear();
});

function setup(
  over?: Partial<{
    entries: FileEntry[];
    folders: string[];
    warnings: ScanWarning[];
    selected: string | null;
    vaultRoot: string;
  }>,
) {
  const onOpen = vi.fn();
  const onCreateDoc = vi.fn();
  const onCreateFolder = vi.fn(async () => "new");
  const props = {
    entries: over?.entries ?? entries,
    folders: over?.folders ?? [],
    warnings: over?.warnings ?? [],
    rootName: "vault",
    vaultRoot: over?.vaultRoot,
    selected: over?.selected ?? null,
    onOpen,
    onCreateDoc,
    onCreateFolder,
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
  return { onOpen, onCreateDoc, onCreateFolder, rerender };
}

describe("FileTree 双栏浏览器（S5）", () => {
  it("上格文件夹树（名称/计数），下格当前文件夹清单（md 去扩展名、附件徽标）", () => {
    setup();
    expect(screen.getByRole("treeitem", { name: /vault/ })).toBeTruthy();
    expect(screen.getByText("sub")).toBeTruthy();
    expect(screen.getByText("a")).toBeTruthy();
    fireEvent.click(screen.getByText("sub"));
    expect(screen.getByText("x")).toBeTruthy();
    expect(screen.getByText("png")).toBeTruthy();
  });

  it("entries 刷新保留用户折叠状态，首次异步清单仍默认展开一级", () => {
    const { rerender } = setup({ folders: ["sub/child"] });
    const sub = screen.getByText("sub").closest('[role="treeitem"]')!;
    expect(sub.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(sub.querySelector("[data-caret]")!);
    expect(sub.getAttribute("aria-expanded")).toBe("false");

    rerender({ entries: [...entries, { rel_path: "sub/new.md", kind: "md", size: 1, mtime_ms: 0, tags: [] }] });
    expect(screen.getByText("sub").closest('[role="treeitem"]')?.getAttribute("aria-expanded")).toBe(
      "false",
    );

    cleanup();
    const first = setup({ entries: [], folders: ["sub/child"] });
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
    expect(
      screen.getByText("png").closest('[role="option"]')?.getAttribute("aria-selected"),
    ).toBe("true");
    fireEvent.click(screen.getByText("x"));
    expect(onOpen).toHaveBeenCalledWith(
      expect.objectContaining({ rel_path: "sub/x.md", kind: "md" }),
    );
  });

  it("树与文件清单各自支持方向键/Home/End/Enter", async () => {
    const { onOpen } = setup({ folders: ["sub/child"] });
    const tree = screen.getByRole("tree");
    tree.focus();
    fireEvent.keyDown(tree, { key: "ArrowDown" }); // root → sub
    const sub = within(tree).getByText("sub").closest('[role="treeitem"]')!;
    expect(sub.getAttribute("data-selected")).toBe("true");
    fireEvent.keyDown(tree, { key: "Enter" }); // 打开 sub 并折叠
    await waitFor(() =>
      expect(
        within(tree).getByText("sub").closest('[role="treeitem"]')?.getAttribute("aria-expanded"),
      ).toBe("false"),
    );
    expect(screen.getByText("x")).toBeTruthy();

    const list = screen.getByRole("listbox");
    list.focus();
    fireEvent.keyDown(list, { key: "End" }); // 最后一个：fig.png
    fireEvent.keyDown(list, { key: "ArrowUp" }); // x.md
    fireEvent.keyDown(list, { key: "Enter" });
    expect(onOpen).toHaveBeenCalledWith(
      expect.objectContaining({ rel_path: "sub/x.md" }),
    );
  });

  it("双击文件夹进入聚焦（只看该夹），再返回", () => {
    setup();
    fireEvent.doubleClick(screen.getByText("sub"));
    const back = screen.getByRole("button", { name: "返回全部" });
    expect(back).toBeTruthy();
    fireEvent.click(back);
    expect(screen.queryByRole("button", { name: "返回全部" })).toBeNull();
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

  it("两条工具条、文件夹标题与单线分隔结构", () => {
    setup({ folders: ["empty"] });
    expect(screen.getByRole("toolbar", { name: "文件夹工具" })).toBeTruthy();
    expect(screen.getByRole("toolbar", { name: "文件工具" })).toBeTruthy();
    expect(screen.getByText("empty")).toBeTruthy();
    expect(screen.getByText("vault", { selector: "[data-folder-title]" })).toBeTruthy();
    expect(document.querySelector('[role="separator"]')).toBeTruthy();
  });

  it("全部折叠/展开与文件夹排序", () => {
    setup({ folders: ["sub/child"] });
    const sub = screen.getByText("sub").closest('[role="treeitem"]')!;
    fireEvent.click(screen.getByRole("button", { name: "全部折叠" }));
    expect(sub.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(screen.getByRole("button", { name: "全部展开" }));
    expect(sub.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "文件夹排序" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "条目数 多→少" }));
    expect(screen.getByText("sub")).toBeTruthy();
  });

  it("文件搜索只过滤文件列表，不触发树折叠", () => {
    setup({ folders: ["sub/child"] });
    fireEvent.click(screen.getByText("sub"));
    fireEvent.click(screen.getByRole("button", { name: "搜索文件" }));
    fireEvent.change(screen.getByRole("searchbox", { name: "搜索文件" }), {
      target: { value: "x" },
    });
    expect(screen.getByText("x")).toBeTruthy();
    expect(screen.queryByText("fig.png")).toBeNull();
    const sub = within(screen.getByRole("tree")).getByText("sub").closest('[role="treeitem"]')!;
    expect(sub.getAttribute("aria-expanded")).toBe("true");
  });

  it("眼睛递归包含子文件夹文件；关闭文件面板后可显式重开", () => {
    setup({
      entries: [
        ...entries,
        { rel_path: "sub/deep/y.md", kind: "md", size: 1, mtime_ms: 0, tags: [] },
      ],
    });
    fireEvent.click(screen.getByText("sub"));
    expect(screen.queryByText("y")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "关闭文件面板" }));
    expect(screen.queryByRole("toolbar", { name: "文件工具" })).toBeNull();
    const reopen = screen.getByRole("button", { name: "显示文件清单" });
    fireEvent.click(reopen);
    expect(screen.getByRole("toolbar", { name: "文件工具" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "显示子文件夹文件" }));
    expect(screen.getByText("y")).toBeTruthy();
  });

  it("新建笔记使用当前文件夹；新建文件夹走回调", async () => {
    const { onCreateDoc, onCreateFolder } = setup();
    fireEvent.click(screen.getByText("sub"));
    fireEvent.click(screen.getByRole("button", { name: "新建笔记" }));
    expect(onCreateDoc).toHaveBeenCalledWith("sub");
    fireEvent.click(screen.getByRole("button", { name: "新建文件夹" }));
    const input = screen.getByRole("textbox", { name: "文件夹名称" });
    fireEvent.change(input, { target: { value: "新夹" } });
    fireEvent.click(screen.getByRole("button", { name: "创建" }));
    await waitFor(() => expect(onCreateFolder).toHaveBeenCalledWith("sub", "新夹"));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });


  it("显式折叠全部后重启不再自动展开一级", () => {
    localStorage.setItem(
      "iris.fileTree.v",
      JSON.stringify({
        schema: 2,
        expanded: [],
        seeded: true,
        currentFolder: "",
        focusRoot: null,
        split: 180,
        filePaneOpen: true,
        folderSort: "name",
        folderReverse: false,
        fileSort: "kind",
        fileReverse: false,
        recursive: false,
      }),
    );
    setup({ vaultRoot: "v", folders: ["sub/child"] });
    expect(
      screen.getByText("sub").closest('[role="treeitem"]')?.getAttribute("aria-expanded"),
    ).toBe("false");
  });

  it("旧版空 expanded 也视为已初始化；坏类型不崩溃", () => {
    localStorage.setItem("iris.fileTree.v1", JSON.stringify({ expanded: [] }));
    setup({ vaultRoot: "v1", folders: ["sub/child"] });
    expect(
      screen.getByText("sub").closest('[role="treeitem"]')?.getAttribute("aria-expanded"),
    ).toBe("false");

    cleanup();
    localStorage.setItem("iris.fileTree.v2", JSON.stringify({ schema: 2, expanded: 42 }));
    setup({ vaultRoot: "v2", folders: ["sub/child"] });
    expect(screen.getByText("sub")).toBeTruthy();
  });

  it("扫描警告可展开查看，并显示中文类别", () => {
    setup({ warnings });
    expect(screen.getByText("扫描警告（1）")).toBeTruthy();
    fireEvent.click(screen.getByText("扫描警告（1）"));
    expect(screen.getByText("大小写冲突")).toBeTruthy();
    expect(screen.getByText("A.md")).toBeTruthy();
  });
});

describe("FileTree S5 文件操作菜单", () => {
  it("右键文件行提供重命名/移动，回调携带路径", () => {
    const onRequestRename = vi.fn();
    const onRequestMove = vi.fn();
    const { container } = render(
      <FileTree
        entries={entries}
        warnings={[]}
        rootName="vault"
        selected={null}
        onOpen={() => undefined}
        onRequestRename={onRequestRename}
        onRequestMove={onRequestMove}
      />,
    );
    const row = container.querySelector<HTMLElement>('[data-file-path="a.md"]');
    expect(row).toBeTruthy();
    fireEvent.contextMenu(row!, { clientX: 20, clientY: 30 });
    fireEvent.click(screen.getByText("重命名…"));
    expect(onRequestRename).toHaveBeenCalledWith("a.md");

    fireEvent.contextMenu(row!, { clientX: 20, clientY: 30 });
    fireEvent.click(screen.getByText("移动…"));
    expect(onRequestMove).toHaveBeenCalledWith("a.md");
  });
});

describe("FileTree S5 行内操作按钮", () => {
  it("点击 ⋯ 打开菜单且不打开文件", () => {
    const onOpen = vi.fn();
    const onRequestRename = vi.fn();
    const { container } = render(
      <FileTree
        entries={entries}
        warnings={[]}
        rootName="vault"
        selected={null}
        onOpen={onOpen}
        onRequestRename={onRequestRename}
      />,
    );
    const btn = container.querySelector<HTMLElement>('[data-file-action="a.md"]');
    expect(btn).toBeTruthy();
    fireEvent.click(btn!);
    expect(onOpen).not.toHaveBeenCalled();
    fireEvent.click(screen.getByText("重命名…"));
    expect(onRequestRename).toHaveBeenCalledWith("a.md");
  });
});
