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
  const onRequestDelete = vi.fn();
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
    onRequestDelete,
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
  return { onOpen, onCreateDoc, onCreateFolder, onRequestDelete, rerender };
}

describe("FileTree 单窗格递归树（v0.9.0）", () => {
  it("默认展开一级：文件夹（名称/计数）与其下文件（md 去扩展名、附件徽标）同树", () => {
    setup();
    // v0.9.0：库根不再是一行（它恒为「展开」且 caret 点了没反应）——一级文件夹直接是首行
    expect(screen.queryByRole("treeitem", { name: /vault/ })).toBeNull();
    screen.getByText("sub");
    expect(screen.getByText("sub").closest('[role="treeitem"]')?.getAttribute("aria-level")).toBe("1");
    screen.getByText("a");
    // sub 默认展开 → 其下文件直接可见，无需先「选中文件夹」
    screen.getByText("x");
    screen.getByText("png");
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
    fireEvent.click(screen.getByText("png"));
    expect(screen.getByRole("status").textContent).toContain("sub/fig.png");
    rerender({ selected: "sub/x.md" });
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("当前文件夹被删除后回退到根", () => {
    const { rerender } = setup();
    screen.getByText("x");
    rerender({ entries: entries.filter((e) => !e.rel_path.startsWith("sub/")) });
    expect(screen.queryByText("x")).toBeNull();
    screen.getByText("a");
  });

  it("点击 md 触发 onOpen；点击附件只显示路径，不打开", () => {
    const { onOpen } = setup();
    fireEvent.click(screen.getByText("png"));
    expect(onOpen).not.toHaveBeenCalled();
    expect(screen.getByRole("status").textContent).toContain("sub/fig.png");
    expect(
      screen.getByText("png").closest('[role="treeitem"]')?.getAttribute("aria-selected"),
    ).toBe("true");
    fireEvent.click(screen.getByText("x"));
    expect(onOpen).toHaveBeenCalledWith(
      expect.objectContaining({ rel_path: "sub/x.md", kind: "md" }),
    );
  });

  it("单窗格一套键盘导航：方向键/Home/End/Enter 覆盖文件夹与文件", async () => {
    const { onOpen } = setup({ folders: ["sub/child"] });
    const tree = screen.getByRole("tree");
    tree.focus();
    // v0.9.0：根行已删 → 光标初始化直接落第一行（sub），不必先按方向键；
    // 光标由 aria-activedescendant 表达，不改动 currentFolder（那是用户的选择）
    expect(tree.getAttribute("aria-activedescendant")).toBe("tree-row-0");
    fireEvent.keyDown(tree, { key: "ArrowDown" }); // sub → sub/child
    fireEvent.keyDown(tree, { key: "ArrowUp" }); // 回到 sub
    // 键盘移动**是**用户选择：光标落在文件夹上时 currentFolder 跟着走
    expect(
      within(tree).getByText("sub").closest('[role="treeitem"]')?.getAttribute("data-selected"),
    ).toBe("true");
    fireEvent.keyDown(tree, { key: "End" }); // 最后一行：根层 a.md
    fireEvent.keyDown(tree, { key: "ArrowUp" }); // sub/fig.png
    fireEvent.keyDown(tree, { key: "ArrowUp" }); // sub/x.md
    fireEvent.keyDown(tree, { key: "Enter" });
    expect(onOpen).toHaveBeenCalledWith(
      expect.objectContaining({ rel_path: "sub/x.md" }),
    );
  });

  // v0.11.4：窗口化下键盘光标越界仍可达。
  // 修复前 `moveCursor` 是 `rAF → getElementById → scrollIntoView`，而 `visibleRange`
  // 只依赖 scrollTop / containerHeight / rows.length（不依赖 cursor）——目标行不在 DOM
  // 里，`getElementById` 返回 null、`?.` 静默 no-op，scrollTop 不变、窗口不变，光标从此
  // 不可见且不可达。jsdom 下 clientHeight=0 走全量回退，既有测试永远碰不到这条路径。
  it("窗口化（>30 行）下键盘光标越界仍可达，activedescendant 不悬空", () => {
    const many: FileEntry[] = Array.from({ length: 60 }, (_, i) => ({
      rel_path: `n${String(i).padStart(2, "0")}.md`,
      kind: "md" as const,
      size: 1,
      mtime_ms: 0,
      tags: [],
    }));
    const spy = vi
      .spyOn(Element.prototype, "clientHeight", "get")
      .mockReturnValue(600);
    try {
      setup({ entries: many });
      const tree = screen.getByRole("tree");
      tree.focus();
      // 窗口化确实生效：60 行里只渲染可见窗口 + overscan，不是全量。
      expect(within(tree).getAllByRole("treeitem").length).toBeLessThan(60);

      fireEvent.keyDown(tree, { key: "End" });

      // 光标落最后一行；该行必须在 DOM 里，否则 aria-activedescendant 悬空、
      // 键盘用户永远看不到光标（这正是修复前的失效模式）。
      expect(tree.getAttribute("aria-activedescendant")).toBe("tree-row-59");
      expect(document.getElementById("tree-row-59")).not.toBeNull();
    } finally {
      spy.mockRestore();
    }
  });

  // v0.11.4：`doc.delete` 的正确入口是文件行操作菜单（ADR-0037 声明的「⌘K 命令面板」
  // 入口已在 S10 归入 PALETTE_HIDDEN_IDS——面板给不出 path + expectedHash）。此前外壳侧
  // 零覆盖：删除是不可恢复操作，而它是本区间唯一一条既无内核测试也无外壳测试的写命令
  // （内核侧已在 S3 补 6 条）。
  it("文件行操作菜单的「删除…」回调 onRequestDelete（rel_path 原样传出）", () => {
    const { onRequestDelete } = setup();
    const actionBtn = document.querySelector<HTMLElement>('[data-file-action="sub/x.md"]');
    expect(actionBtn, "文件行应带操作按钮").toBeTruthy();
    fireEvent.click(actionBtn!);
    const item = screen.getByRole("menuitem", { name: "删除…" });
    fireEvent.click(item);
    expect(onRequestDelete).toHaveBeenCalledTimes(1);
    expect(onRequestDelete).toHaveBeenCalledWith("sub/x.md");
  });

  it("一级文件夹的 caret 与标签都能折叠/展开（不存在点了没反应的行）", () => {
    setup({ folders: ["sub/child"] });
    const sub = screen.getByText("sub").closest('[role="treeitem"]')!;
    expect(sub.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(sub.querySelector("[data-caret]")!);
    expect(sub.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("x")).toBeNull();
    fireEvent.click(screen.getByText("sub"));
    expect(sub.getAttribute("aria-expanded")).toBe("true");
    screen.getByText("x");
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
      screen.getByText("a").closest('[role="treeitem"]')?.getAttribute("aria-selected"),
    ).toBe("true");
  });

  it("空库显示空态", () => {
    setup({ entries: [] });
    screen.getByText("这个库里还没有笔记。");
  });

  it("单窗格结构：库头 + 搜索入口 + 一棵树，无分隔条与第二工具栏", () => {
    setup({ folders: ["empty"] });
    screen.getByRole("button", { name: "搜索笔记与内容" });
    // v0.11.19（ADR-0038）：行内筛选框已撤销——筛选语法并入统一搜索浮层
    expect(screen.queryByRole("searchbox")).toBeNull();
    screen.getByRole("tree", { name: "文件树" });
    expect(screen.queryByRole("toolbar", { name: "文件夹工具" })).toBeNull();
    expect(screen.queryByRole("toolbar", { name: "文件工具" })).toBeNull();
    expect(document.querySelector("[data-tree-divider]")).toBeNull();
    screen.getByText("empty");
  });

  it("全部折叠/展开与文件夹排序都在「更多」菜单里", () => {
    setup({ folders: ["sub/child"] });
    const sub = screen.getByText("sub").closest('[role="treeitem"]')!;
    fireEvent.click(screen.getByRole("button", { name: "排序与更多" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "全部折叠" }));
    expect(sub.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(screen.getByRole("button", { name: "排序与更多" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "全部展开" }));
    expect(sub.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "排序与更多" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "文件夹 条目数 多→少" }));
    screen.getByText("sub");
  });

  it("文件排序可达：菜单里选「文件 名称 A→Z」后文件行按名称排（v0.9.0 S9 修死控件）", () => {
    setup();
    // 缺省 fileSort=kind：md 在前、附件在后
    const names = () =>
      [...document.querySelectorAll('[data-file-path]')].map((n) => n.getAttribute("data-file-path"));
    expect(names()).toEqual(["sub/x.md", "sub/fig.png", "a.md"]);
    fireEvent.click(screen.getByRole("button", { name: "排序与更多" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "文件 名称 A→Z" }));
    // 排序作用于**每个文件夹内**（树按文件夹分组）：sub 下 fig.png < x.md
    expect(names()).toEqual(["sub/fig.png", "sub/x.md", "a.md"]);
  });

  it("子行有 per-row 引导线段（P3-1 替代 .kids 嵌套分组）", () => {
    setup();
    // 默认展开一级：sub 下的两个文件有引导线段（depth 0 的祖先）
    const subX = document.querySelector('[data-file-path="sub/x.md"]');
    const subFig = document.querySelector('[data-file-path="sub/fig.png"]');
    expect(subX).not.toBeNull();
    expect(subFig).not.toBeNull();
    // 每行包裹在 rowWithGuides 容器中，有引导线 span
    const rowWithGuides = subX?.closest("[class*='rowWithGuides']");
    expect(rowWithGuides).not.toBeNull();
    // 引导线 span 存在（guideLine 或 guideTail）
    const guides = rowWithGuides?.querySelectorAll("[class*='guide']");
    expect(guides!.length).toBeGreaterThan(0);
    // 根层文件（a.md）无引导线（depth 0 无祖先）
    const rootFile = document.querySelector('[data-file-path="a.md"]');
    const rootGuides = rootFile
      ?.closest("[class*='rowWithGuides']")
      ?.querySelectorAll("[class*='guide']");
    expect(rootGuides!.length).toBe(0);
  });

  // v0.11.19（ADR-0038）：原「all: 前缀搜全库并平铺」「筛选只过滤文件」两条随行内筛选框
  // 一并撤销——all: / tag: / -词 / ~词 的匹配语义并入统一搜索浮层的文档区
  // （见 UnifiedSearch.test.tsx；纯函数 filesInFolder 的用例仍在 tree.test.ts）。
  it("搜索入口是假输入框：带快捷键角标，点击打开统一搜索（v0.11.19）", () => {
    const onOpenSearch = vi.fn();
    render(
      <FileTree
        entries={entries}
        warnings={[]}
        rootName="vault"
        selected={null}
        onOpen={vi.fn()}
        onOpenSearch={onOpenSearch}
        searchHint="Ctrl+P"
      />,
    );
    const trigger = screen.getByRole("button", { name: "搜索笔记与内容" });
    // 角标由宿主按平台给，且对读屏隐藏（可访问名不混入快捷键）
    expect(trigger.textContent).toContain("Ctrl+P");
    // 语法提示随入口带过来：标签系统不再只有一个没人知道的前缀
    expect(trigger.getAttribute("title")).toContain("tag:");
    fireEvent.click(trigger);
    expect(onOpenSearch).toHaveBeenCalledTimes(1);
  });

  it("文件行不显示修改时间列（v0.11.19：宽度让给文件名）；title 仍是完整路径", () => {
    setup();
    const rows = document.querySelectorAll<HTMLElement>("[data-file-path]");
    expect(rows.length).toBeGreaterThan(0);
    for (const row of rows) {
      expect(row.querySelector("[class*='mtime']")).toBeNull();
    }
    expect(
      document.querySelector('[data-file-path="sub/x.md"]')?.getAttribute("title"),
    ).toBe("sub/x.md");
  });

  it("只有文件的文件夹也能用键盘展开/折叠（→ / ← / Enter）", () => {
    setup({ folders: ["sub/child"] });
    const tree = screen.getByRole("tree");
    tree.focus();
    // 光标初始化落第一行 sub；它默认展开，先折叠
    fireEvent.keyDown(tree, { key: "ArrowLeft" });
    const sub = screen.getByText("sub").closest('[role="treeitem"]')!;
    expect(sub.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("x")).toBeNull();
    fireEvent.keyDown(tree, { key: "ArrowRight" });
    expect(sub.getAttribute("aria-expanded")).toBe("true");
    screen.getByText("x");
  });

  it("嵌套：展开文件夹即见其下文件，折叠后隐藏", () => {
    setup({
      entries: [
        ...entries,
        { rel_path: "sub/deep/y.md", kind: "md", size: 1, mtime_ms: 0, tags: [] },
      ],
      folders: ["sub/deep"],
    });
    // 默认展开一级：sub 展开 → 其下文件与子文件夹可见
    screen.getByText("x");
    screen.getByText("deep");
    // deep 默认折叠 → 其下文件不可见
    expect(screen.queryByText("y")).toBeNull();
    fireEvent.click(screen.getByText("deep"));
    screen.getByText("y");
  });

  it("新建笔记使用当前文件夹；新建文件夹走回调", async () => {
    const { onCreateDoc, onCreateFolder } = setup();
    fireEvent.click(screen.getByText("sub"));
    fireEvent.click(screen.getByRole("button", { name: "新建笔记" }));
    expect(onCreateDoc).toHaveBeenCalledWith("sub");
    fireEvent.click(screen.getByRole("button", { name: "排序与更多" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "新建文件夹…" }));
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
    screen.getByText("sub");
  });

  it("扫描警告可展开查看，并显示中文类别", () => {
    setup({ warnings });
    screen.getByText("扫描警告（1）");
    fireEvent.click(screen.getByText("扫描警告（1）"));
    screen.getByText("大小写冲突");
    screen.getByText("A.md");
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

describe("FileTree 视图分区「新建视图」入口（v0.15.2 步骤 01）", () => {
  const renderWithCreateView = (folders: string[] = []) => {
    const onCreateView = vi.fn(async () => null);
    render(
      <FileTree
        entries={entries}
        folders={folders}
        warnings={[]}
        rootName="vault"
        selected={null}
        onOpen={vi.fn()}
        onCreateView={onCreateView}
      />,
    );
    return onCreateView;
  };

  it("未选中文件夹时入口不禁用，点击把空落点交给 onCreateView（宿主弹落点选择）", async () => {
    const onCreateView = renderWithCreateView();
    const btn = screen.getByRole("button", { name: /新建视图/ });
    expect((btn as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(btn);
    await waitFor(() => expect(onCreateView).toHaveBeenCalledWith(""));
  });

  it("选中文件夹后点击带当前文件夹路径", async () => {
    const onCreateView = renderWithCreateView(["sub/child"]);
    const tree = screen.getByRole("tree");
    tree.focus();
    // 键盘移动是用户选择：光标落到文件夹行时 currentFolder 跟着走
    fireEvent.keyDown(tree, { key: "ArrowDown" });
    fireEvent.keyDown(tree, { key: "ArrowUp" });
    fireEvent.click(screen.getByRole("button", { name: /新建视图/ }));
    await waitFor(() => expect(onCreateView).toHaveBeenCalledWith("sub"));
  });
});

describe("FileTree 视图分区折叠与高度（v0.15.2 步骤 04）", () => {
  const views = [
    { path: "视图-文献库.md", name: "文献库", layout: "table" as const },
    { path: "视图-状态看板.md", name: "状态看板", layout: "board" as const },
  ];

  const renderTree = (onCreateView?: (folder: string) => Promise<string | null>) =>
    render(
      <FileTree
        entries={entries}
        folders={[]}
        warnings={[]}
        rootName="vault"
        selected={null}
        onOpen={vi.fn()}
        views={views}
        onCreateView={onCreateView}
      />,
    );

  /** jsdom 没有 PointerEvent：造一个带 clientY 的原生事件（React 与 Resizer 都读 clientY）。 */
  const pointer = (type: string, clientY: number) => {
    const event = new Event(type, { bubbles: true, cancelable: true });
    Object.defineProperty(event, "clientY", { value: clientY });
    return event;
  };

  const separator = () =>
    screen.getByRole("separator", { name: "调整视图分区高度" });

  it("默认展开：标题行开关 aria-expanded=true，列表、拖拽条与新建入口都在", () => {
    renderTree(vi.fn(async () => null));
    const toggle = screen.getByRole("button", { name: "视图" });
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(document.querySelector("[data-db-list]")).toBeTruthy();
    separator();
    screen.getByRole("button", { name: /新建视图/ });
  });

  it("点开关折叠：只剩标题行（列表 / 拖拽条 / 新建入口都不渲染），再点恢复", () => {
    renderTree(vi.fn(async () => null));
    const toggle = screen.getByRole("button", { name: "视图" });
    fireEvent.click(toggle);

    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(document.querySelector("[data-db-list]")).toBeNull();
    expect(screen.queryByRole("separator", { name: "调整视图分区高度" })).toBeNull();
    expect(screen.queryByRole("button", { name: /新建视图/ })).toBeNull();
    // 标题行仍在：分区可发现，计数照常
    expect(document.querySelector("[data-db-section]")?.textContent).toContain("视图");

    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(document.querySelector("[data-db-list]")).toBeTruthy();
  });

  it("折叠态从偏好恢复（重启保持）", () => {
    localStorage.setItem("iris.viewSectionCollapsed", "true");
    renderTree();
    expect(screen.getByRole("button", { name: "视图" }).getAttribute("aria-expanded")).toBe(
      "false",
    );
    expect(document.querySelector("[data-db-list]")).toBeNull();
  });

  it("高度从偏好恢复并驱动列表高度（固定高度，短列表拖拽也有可见反馈）", () => {
    localStorage.setItem("iris.viewSectionHeight", "240");
    renderTree();
    const list = document.querySelector<HTMLElement>("[data-db-list]")!;
    expect(list.style.height).toBe("240px");
    expect(separator().getAttribute("aria-valuenow")).toBe("240");
  });

  it("高侧栏下保存的高度（>480）不会被读取夹取并回写覆盖", async () => {
    localStorage.setItem("iris.viewSectionHeight", "650");
    renderTree();
    // 偏好值不因当前兜底上限 480 被夹掉；200ms 去抖写回仍保持原值 650。
    await waitFor(
      () => expect(localStorage.getItem("iris.viewSectionHeight")).toBe("650"),
      { timeout: 1500 },
    );
  });

  it("键盘调整高度并在上下限内钳制（jsdom 无 ResizeObserver → 上限走兜底 480）", async () => {
    renderTree();
    const sep = separator();
    expect(sep.getAttribute("aria-valuenow")).toBe("160");
    expect(sep.getAttribute("aria-valuemin")).toBe("80");
    expect(sep.getAttribute("aria-valuemax")).toBe("480");

    // 分隔条在列表上沿：向上 = 列表更高
    fireEvent.keyDown(sep, { key: "ArrowUp" });
    await waitFor(() => expect(sep.getAttribute("aria-valuenow")).toBe("168"));
    fireEvent.keyDown(sep, { key: "End" });
    await waitFor(() => expect(sep.getAttribute("aria-valuenow")).toBe("480"));
    fireEvent.keyDown(sep, { key: "Home" });
    await waitFor(() => expect(sep.getAttribute("aria-valuenow")).toBe("80"));
  });

  it("指针拖拽：向上变高、向下变矮，并夹在上下限内", async () => {
    renderTree();
    const sep = separator();
    sep.dispatchEvent(pointer("pointerdown", 300));
    window.dispatchEvent(pointer("pointermove", 200)); // 向上 100px
    window.dispatchEvent(pointer("pointerup", 200));
    await waitFor(() => expect(sep.getAttribute("aria-valuenow")).toBe("260"));

    sep.dispatchEvent(pointer("pointerdown", 300));
    window.dispatchEvent(pointer("pointermove", 900)); // 向下拖过头 → 夹到下限
    window.dispatchEvent(pointer("pointerup", 900));
    await waitFor(() => expect(sep.getAttribute("aria-valuenow")).toBe("80"));
  });

  it("pointercancel 收尾：清掉 data-resizing 与监听，后续移动不再改高度", async () => {
    renderTree();
    const sep = separator();
    sep.dispatchEvent(pointer("pointerdown", 300));
    window.dispatchEvent(pointer("pointermove", 260));
    await waitFor(() => expect(sep.getAttribute("aria-valuenow")).toBe("200"));
    expect(document.documentElement.dataset.resizing).toBe("true");
    window.dispatchEvent(pointer("pointercancel", 260));
    expect(document.documentElement.dataset.resizing).toBeUndefined();
    window.dispatchEvent(pointer("pointermove", 100));
    expect(sep.getAttribute("aria-valuenow")).toBe("200");
  });

  it("拖拽中卸载（切库 / 折叠）清理 data-resizing 与监听", () => {
    const view = renderTree();
    const sep = separator();
    sep.dispatchEvent(pointer("pointerdown", 300));
    expect(document.documentElement.dataset.resizing).toBe("true");
    view.unmount();
    expect(document.documentElement.dataset.resizing).toBeUndefined();
  });

  it("高度改动去抖后写入偏好（重启保持）", async () => {
    renderTree();
    fireEvent.keyDown(separator(), { key: "ArrowUp" });
    await waitFor(() =>
      expect(localStorage.getItem("iris.viewSectionHeight")).toBe("168"),
    );
  });

  it("折叠后重新展开仍保留上次高度", async () => {
    renderTree();
    const toggle = screen.getByRole("button", { name: "视图" });
    fireEvent.keyDown(separator(), { key: "ArrowUp" });
    await waitFor(() => expect(separator().getAttribute("aria-valuenow")).toBe("168"));
    fireEvent.click(toggle);
    expect(document.querySelector("[data-db-list]")).toBeNull();
    fireEvent.click(toggle);
    expect(separator().getAttribute("aria-valuenow")).toBe("168");
  });
});
