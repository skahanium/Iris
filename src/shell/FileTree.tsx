// 文件栏：单窗格递归树（v0.9.0 / M3e；此前是 Evernote 式双栏浏览器——上格文件夹树、
// 下格文件清单、中间一条可拖拽细线，见 spec §3.2「文件树（v0.46 修订）」）。
// 数据来自全库 file_list；排序 / 展开态等能力在此层收口（行内筛选 v0.11.19 起并入
// 统一搜索浮层，见 ADR-0038）。

import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent as ReactKeyboardEvent } from "react";
import type { FileEntry } from "../ipc/bindings/FileEntry";
import type { ScanWarning } from "../ipc/bindings/ScanWarning";
import {
  buildFolderTree,
  collectFolderPaths,
  fileBadge,
  filesInFolder,
  fileTitle,
  findNode,
  type FileSort,
  type FolderNode,
  type FolderSort,
} from "./tree";
import { newFolderErrorText, scanWarningLabel } from "./copy";
import { Button } from "./components/Button";
import {
  BoardIcon,
  CheckIcon,
  ChevronRightIcon,
  FileTextIcon,
  FolderIcon,
  MoreIcon,
  PlusIcon,
  SearchIcon,
  TableIcon,
} from "./icons";
import {
  loadBoolPref,
  loadNumberPref,
  loadTreePrefs,
  saveBoolPref,
  saveNumberPref,
  saveTreePrefs,
  type TreePrefs,
} from "./prefs";
import { Modal } from "./Modal";
import { Resizer } from "./Resizer";
import styles from "./FileTree.module.css";

/**
 * 单窗格递归树的行（v0.9.0）：文件夹行与其下嵌套的文件行共用一套模型，
 * 键盘光标与 aria-activedescendant 只需要一个 id。
 */
type Row =
  | {
      kind: "folder";
      id: string;
      node: FolderNode;
      depth: number;
      open: boolean;
      /** 有子文件夹**或**有文件——单窗格后「可展开」的判据不再只看子文件夹 */
      hasChildren: boolean;
    }
  | { kind: "file"; id: string; entry: FileEntry; depth: number };

/**
 * 渲染用的层级还原（v0.10.0 / M3f）：`rows` 是**扁平**数组——键盘导航、`aria-activedescendant`
 * 与 `tree-row-${index}` 都按扁平索引；这里只把「谁是谁的子行」按 depth 还原成层级，供渲染包
 * `.kids` 分组（父子引导竖线画在分组上，一条线覆盖该父的全部后代，任意深度连续）。
 */
/**
 * P3-2 窗口化的两个常量（v0.11.4 提到模块级：键盘滚动也要用）。
 *
 * `ROW_H` 必须与 `tokens.css` 的 `--row-h` 一致——`FileTree.module.css` 的行高是
 * `calc(var(--row-h) + var(--sp-px))`，窗口化的 spacer 与键盘滚动都按 `ROW_H + 1` 步进。
 */
const ROW_H = 32; // --row-h token 值
const OVERSCAN = 5;
/** 行步进：行高 + 行间 1px 间隙（`.rowWithGuides` 的 `gap: var(--sp-px)`）。 */
const ROW_PITCH = ROW_H + 1;

/**
 * P3-1：per-row 引导线段——替代 `.kids::before` 的嵌套分组。
 *
 * 行 `i`（depth `d`）在每个祖先深度 `a < d` 处画一条线段：
 * - tail（最后一行后代）：短线段 `calc(var(--row-h) - var(--sp-2))`（止于文字中线附近）
 * - continuing（非最后）：长线段 `calc(var(--row-h) + var(--sp-px))`（桥接行间距隙）
 */
function guideDepths(
  rows: Row[],
  index: number,
): { depth: number; tail: boolean }[] {
  const d = rows[index]?.depth ?? 0;
  const result: { depth: number; tail: boolean }[] = [];
  for (let a = 0; a < d; a++) {
    // 判断是否是祖先深度 a 的最后一个后代：
    // 向下扫描，若下一行 depth <= a，则当前行是尾部
    const isTail = index + 1 >= rows.length || rows[index + 1].depth <= a;
    result.push({ depth: a, tail: isTail });
  }
  return result;
}

export interface FileTreeProps {
  entries: FileEntry[];
  /** file_list 返回的空目录路径。 */
  folders?: string[];
  warnings: ScanWarning[];
  rootName: string;
  vaultRoot?: string;
  selected: string | null;
  onOpen: (entry: FileEntry) => void;
  /** 在当前文件夹新建笔记。 */
  onCreateDoc?: (folder: string) => void;
  /** 在当前文件夹新建文件夹；返回新路径，失败抛错。 */
  onCreateFolder?: (folder: string, name: string) => Promise<string>;
  /** 选中附件（只读，不打开内容）；宿主用于状态/证据。 */
  onSelectAttachment?: (relPath: string) => void;
  /** S5：请求重命名/移动指定文件（宿主弹窗并执行命令）。 */
  onRequestRename?: (relPath: string) => void;
  onRequestMove?: (relPath: string) => void;
  /** S6：请求导出指定文件（宿主导出浮层）。 */
  onRequestExport?: (relPath: string) => void;
  /** v0.11.0（ADR-0037）：请求删除指定文件（宿主确认后执行 doc.delete）。 */
  onRequestDelete?: (relPath: string) => void;
  /** S5 视图分区：视图清单（views_list）。 */
  views?: { path: string; name: string; layout: "table" | "board" }[];
  /**
   * 新建视图（view.create）；返回新视图路径。
   * v0.9.0：落点由调用方给定——此前 App 硬编码 `folder: "library"`，库内没有该目录时
   * 内核返回 `NOT_FOUND`（「目标不存在」）。`folder` 同时是视图 frontmatter 的
   * `folder`（新建行的落点），所以必须是用户当前所在目录，不能替用户猜。
   */
  onCreateView?: (folder: string) => Promise<string | null>;
  /**
   * v0.11.19（ADR-0038）：打开统一搜索浮层。侧栏原「筛选笔记…」行内输入框已改为
   * 假输入框按钮（SearchIcon + 「搜索笔记与内容」+ 快捷键角标）——文件名筛选语法
   * （all:/tag:/-/~）并入浮层的文档区，行内过滤不再存在。
   */
  onOpenSearch?: () => void;
  /** 假输入框上的快捷键角标（macOS「⌘P」/ Windows「Ctrl+P」），宿主按平台给。 */
  searchHint?: string;
  /** 测试 hook 的可断言状态；生产为 undefined。 */
  onTestMarker?: (step: string, data?: Record<string, unknown>) => void;
}

function messageOf(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

/*
 * 视图分区高度（v0.15.2 步骤 04）：下限 80px（约两条行高，再少就只剩标题行）；
 * 上限 = 侧栏高度的 50%（运行时测得），保证文件树至少占一半。
 * 侧栏高度测不到时（首帧 / 测试环境）用兜底上限，避免把分区顶到不可用。
 */
const VIEW_SECTION_MIN = 80;
const VIEW_SECTION_DEFAULT = 160;
const VIEW_SECTION_MAX_FALLBACK = 480;
/**
 * 偏好值的存储上限，只是防御性夹取（防止坏值 / 手改 localStorage 变成 NaN/1e9）。
 * 不能拿「侧栏 50%」的运行时上限（VIEW_SECTION_MAX_FALLBACK=480）当读取夹取：
 * 高侧栏下用户拖到 650 会被读成 480 并在 200ms 后的去抖写回里永久覆盖原偏好。
 */
const VIEW_SECTION_LOAD_MAX = 4000;
/** 偏好键与应用级 `iris.*` 命名空间（与侧栏宽度同源，决策 3）。 */
const VIEW_SECTION_HEIGHT_PREF = "viewSectionHeight";
const VIEW_SECTION_COLLAPSED_PREF = "viewSectionCollapsed";

/** 单窗格递归树：文件夹与其下文件同级，层级只由缩进表达（v0.9.0）。 */
function FileTreeImpl({
  entries,
  folders = [],
  warnings,
  rootName,
  vaultRoot,
  selected,
  onOpen,
  onCreateDoc,
  onCreateFolder,
  onSelectAttachment,
  onRequestRename,
  onRequestMove,
  onRequestExport,
  onRequestDelete,
  views = [],
  onCreateView,
  onOpenSearch,
  searchHint = "⌘P",
  onTestMarker,
}: FileTreeProps) {
  const { prefs, seeded } = useMemo(() => loadTreePrefs(vaultRoot), [vaultRoot]);
  const [expanded, setExpanded] = useState<Set<string>>(
    () => new Set(prefs.expanded ?? []),
  );
  const [currentFolder, setCurrentFolder] = useState(prefs.currentFolder ?? "");
  const [focusRoot, setFocusRoot] = useState<string | null>(prefs.focusRoot ?? null);
  const [folderSort, setFolderSort] = useState<FolderSort>(prefs.folderSort ?? "name");
  const [folderReverse, setFolderReverse] = useState(prefs.folderReverse ?? false);
  const [fileSort, setFileSort] = useState<FileSort>(prefs.fileSort ?? "kind");
  const [fileReverse, setFileReverse] = useState(prefs.fileReverse ?? false);
  const [menu, setMenu] = useState<"folder" | "file" | null>(null);
  const [fileAction, setFileAction] = useState<{
    path: string;
    x: number;
    y: number;
  } | null>(null);
  const [warningsOpen, setWarningsOpen] = useState(false);
  /** 单窗格后只剩一套键盘光标（v0.9.0）：行 id（文件夹路径或文件 rel_path）。 */
  const [cursor, setCursor] = useState<string | null>(null);
  const [attachment, setAttachment] = useState<string | null>(null);
  const [newFolderOpen, setNewFolderOpen] = useState(false);
  const [newFolderName, setNewFolderName] = useState("");
  const [newFolderError, setNewFolderError] = useState<string | null>(null);
  const seededRef = useRef(seeded);
  const wrapRef = useRef<HTMLDivElement>(null);
  const treeRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const folderSortRef = useRef<HTMLButtonElement>(null);
  const newFolderInputRef = useRef<HTMLInputElement>(null);
  const markerRef = useRef(onTestMarker);
  markerRef.current = onTestMarker;
  // P3-2：窗口化滚动追踪
  const [scrollTop, setScrollTop] = useState(0);
  const [containerHeight, setContainerHeight] = useState(0);
  /** 视图分区高度（偏好值；渲染时再按当前侧栏高度钳制）。 */
  const [viewHeight, setViewHeight] = useState(() =>
    loadNumberPref(
      VIEW_SECTION_HEIGHT_PREF,
      VIEW_SECTION_DEFAULT,
      VIEW_SECTION_MIN,
      VIEW_SECTION_LOAD_MAX,
    ),
  );
  /** 视图分区折叠态：折叠后只剩标题行（列表 / 空态 / 新建入口 / 拖拽条都不渲染）。 */
  const [viewCollapsed, setViewCollapsed] = useState(() =>
    loadBoolPref(VIEW_SECTION_COLLAPSED_PREF, false),
  );
  /** 侧栏可用高度（ResizeObserver 测得）；0 = 尚未测到。 */
  const [sidebarHeight, setSidebarHeight] = useState(0);

  useEffect(() => {
    const el = wrapRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const measure = () => setSidebarHeight(el.clientHeight);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // 上限随侧栏高度变化：窗口变矮时分区自动收窄，不必等用户再拖一次。
  const viewMaxHeight =
    sidebarHeight > 0
      ? Math.max(VIEW_SECTION_MIN, Math.floor(sidebarHeight * 0.5))
      : VIEW_SECTION_MAX_FALLBACK;
  const viewListHeight = Math.min(Math.max(viewHeight, VIEW_SECTION_MIN), viewMaxHeight);

  // 拖拽期间每次 pointermove 都写偏好会打满 localStorage：去抖 200ms 落盘。
  useEffect(() => {
    const timer = setTimeout(() => {
      saveNumberPref(VIEW_SECTION_HEIGHT_PREF, viewHeight);
    }, 200);
    return () => clearTimeout(timer);
  }, [viewHeight]);
  // 卸载时补齐尚未落盘的最后一次高度（200ms 内切换库 / 卸载组件也不丢偏好）。
  const viewHeightRef = useRef(viewHeight);
  viewHeightRef.current = viewHeight;
  useEffect(
    () => () => {
      saveNumberPref(VIEW_SECTION_HEIGHT_PREF, viewHeightRef.current);
    },
    [],
  );

  useEffect(() => {
    saveBoolPref(VIEW_SECTION_COLLAPSED_PREF, viewCollapsed);
  }, [viewCollapsed]);


  const root = useMemo(
    () => buildFolderTree(entries, folders, { folderSort, folderReverse }),
    [entries, folders, folderSort, folderReverse],
  );
  const folderPaths = useMemo(() => collectFolderPaths(root), [root]);

  /*
   * 首次清单出现时默认展开一级；已有持久化状态时只剪除已消失路径。
   *
   * v0.9.0 修：此前把 `seededRef.current = true` 写在 **setExpanded 的 updater 里**——
   * React StrictMode 会双调用 updater 做纯性检查，第二次调用看到 ref 已为 true 就走
   * 「剪除」分支，并拿着**原始的 prev（空集）**返回空集，于是默认展开一级彻底失效。
   * 旧的双栏设计里这个缺陷不可见（下方文件清单不依赖 `expanded`），单窗格递归树把它暴露了。
   * 现在副作用留在 effect 体内，updater 保持纯函数。
   */
  useEffect(() => {
    if (!seededRef.current && root.children.length > 0) {
      seededRef.current = true;
      setExpanded(new Set(root.children.map((c) => c.path)));
      return;
    }
    // v0.9.0 修：清单尚未到达（重开库时 fileEntries 短暂为空）时**不剪除**——
    // 此前 folderPaths 为空集，`[...prev].filter(...)` 会把展开态整个清空。
    // 旧的双栏设计里这不可见（文件清单不依赖 expanded），单窗格递归树把它暴露了。
    if (folderPaths.size === 0) return;
    setExpanded((prev) => {
      const next = new Set([...prev].filter((path) => folderPaths.has(path)));
      return next.size === prev.size ? prev : next;
    });
  }, [root, folderPaths]);

  useEffect(() => {
    setAttachment(null);
  }, [selected]);

  useEffect(() => {
    if (attachment && !entries.some((e) => e.rel_path === attachment)) {
      setAttachment(null);
    }
  }, [entries, attachment]);

  useEffect(() => {
    if (currentFolder && !folderPaths.has(currentFolder)) setCurrentFolder("");
  }, [currentFolder, folderPaths]);

  useEffect(() => {
    if (focusRoot && !findNode(root, focusRoot)) setFocusRoot(null);
  }, [focusRoot, root]);

  useEffect(() => {
    if (!vaultRoot) return;
    const prefsOut: Omit<TreePrefs, "schema"> = {
      expanded: [...expanded],
      currentFolder,
      focusRoot,
      folderSort,
      folderReverse,
      fileSort,
      fileReverse,
      seeded: seededRef.current,
    };
    const timer = setTimeout(() => {
      saveTreePrefs(vaultRoot, prefsOut);
    }, 150);
    return () => clearTimeout(timer);
  }, [
    vaultRoot,
    expanded,
    currentFolder,
    focusRoot,
    folderSort,
    folderReverse,
    fileSort,
    fileReverse,
  ]);

  useEffect(() => {
    const emit = markerRef.current;
    if (!emit) return;
    const measure = () => {
      const rect = (selector: string) => {
        const el = wrapRef.current?.querySelector<HTMLElement>(selector);
        if (!el) return null;
        const b = el.getBoundingClientRect();
        // 相对 WebView viewport；E1 再加 System Events 的窗口位置。
        return { x: b.x, y: b.y, w: b.width, h: b.height };
      };
      emit("file_tree_geometry", {
        dpr: window.devicePixelRatio,
        // v0.9.0 单窗格：库头两个动作 + 搜索入口 + 一棵树（此前是两条工具栏 + 分隔条 + 文件清单）
        head: rect("[data-tree-head]"),
        newNote: rect('[data-action="new-note"]'),
        more: rect('[data-action="folder-sort"]'),
        search: rect("[data-tree-search]"),
        tree: rect("[data-tree-scroll]"),
        folderRow: rect("[data-folder-row]"),
        fileRow: rect("[data-file-path]"),
        fileRows: [...(wrapRef.current?.querySelectorAll<HTMLElement>("[data-file-path]") ?? [])].map(
          (el) => {
            const b = el.getBoundingClientRect();
            const action = el.querySelector<HTMLElement>("[data-file-action]");
            const ab = action?.getBoundingClientRect();
            return {
              path: el.dataset.filePath ?? "",
              x: b.x,
              y: b.y,
              w: b.width,
              h: b.height,
              action: ab ? { x: ab.x, y: ab.y, w: ab.width, h: ab.height } : null,
            };
          },
        ),
      });
    };
    const raf = requestAnimationFrame(measure);
    const timer = setTimeout(measure, 700);
    window.addEventListener("resize", measure);
    return () => {
      cancelAnimationFrame(raf);
      clearTimeout(timer);
      window.removeEventListener("resize", measure);
    };
  }, [currentFolder, entries, folders, selected]);

  const treeRoot: FolderNode = focusRoot === null ? root : (findNode(root, focusRoot) ?? root);

  /*
   * 单窗格递归树（v0.9.0）：此前是「文件夹树 + 当前文件夹文件清单」两个窗格，
   * 上窗格常空 40% 高度、下窗格另有一套工具栏与键盘光标。现在文件夹展开即见其下文件，
   * 一套行模型、一套光标。
   *
   * 先按父目录分组（一次 O(n)），再对**已渲染**的文件夹各调一次 `filesInFolder`
   * ——排序仍走既有纯函数，不复制逻辑。v0.11.19（ADR-0038）起本树不再行内筛选：
   * `all:` / `tag:` / 否定项那套查询语义整体并入统一搜索浮层的文档区。
   */
  const entriesByFolder = useMemo(() => {
    const groups = new Map<string, FileEntry[]>();
    for (const entry of entries) {
      const rel = entry.rel_path;
      const dir = rel.includes("/") ? rel.slice(0, rel.lastIndexOf("/")) : "";
      const list = groups.get(dir);
      if (list) list.push(entry);
      else groups.set(dir, [entry]);
    }
    return groups;
  }, [entries]);

  const rows = useMemo(() => {
    const out: Row[] = [];
    const push = (node: FolderNode, depth: number, open: boolean) => {
      const files = entriesByFolder.get(node.path) ?? [];
      out.push({
        kind: "folder",
        id: node.path,
        node,
        depth,
        open,
        hasChildren: node.children.length > 0 || files.length > 0,
      });
      if (!open) return;
      for (const child of node.children) {
        push(child, depth + 1, expanded.has(child.path));
      }
      const list = filesInFolder(files, node.path, {
        sort: fileSort,
        reverse: fileReverse,
      });
      for (const entry of list) {
        out.push({ kind: "file", id: entry.rel_path, entry, depth: depth + 1 });
      }
    };
    /*
     * v0.9.0：**不渲染根行**。vault 本身就是根，库名已经在库头（`test1 28`），根行是
     * 纯冗余的一层——它还让所有一级文件夹多缩进一级，并且它的 `open` 只能硬编码
     * （根没有「折叠」这个概念），于是 caret 成了点了没反应的死控件。
     * 现在树的顶层就是库根下的文件夹与文件。
     */
    for (const child of treeRoot.children) {
      push(child, 0, expanded.has(child.path));
    }
    for (const entry of filesInFolder(entriesByFolder.get(treeRoot.path) ?? [], treeRoot.path, {
      sort: fileSort,
      reverse: fileReverse,
    })) {
      out.push({ kind: "file", id: entry.rel_path, entry, depth: 0 });
    }
    return out;
  }, [treeRoot, expanded, entriesByFolder, fileSort, fileReverse]);

  const mark = useCallback(
    (step: string, data?: Record<string, unknown>) => onTestMarker?.(step, data),
    [onTestMarker],
  );

  useEffect(() => {
    const ids = new Set(rows.map((row) => row.id));
    if (cursor !== null && ids.has(cursor)) return;
    // v0.9.0：根行已删，`treeRoot.path`（库根 ""）不再是任何行 id——用它兜底会让光标
    // 恒为空、键盘在用户先点一下之前完全失效。改为落第一行。
    //
    // 只落**光标**，不落 currentFolder：currentFolder 是「新建笔记 / 新建文件夹 / 新建视图」
    // 的落点，属用户选择。库一打开就替用户选中第一个文件夹，会让新建默认落进 `assets`
    // 之类的目录，也让「无选中文件夹时禁用新建视图」永远走不到。
    // 光标位置由 aria-activedescendant 表达，不靠 aria-selected。
    setCursor(ids.has(currentFolder) ? currentFolder : (rows[0]?.id ?? null));
  }, [rows, cursor, currentFolder]);

  useEffect(() => {
    if (selected && rows.some((row) => row.kind === "file" && row.id === selected)) {
      setCursor(selected);
    }
  }, [selected, rows]);

  useEffect(() => {
    if (!menu) return;
    const frame = requestAnimationFrame(() => {
      menuRef.current
        ?.querySelector<HTMLElement>('[role^="menuitem"]')
        ?.focus();
      // E1：菜单项的视口矩形（菜单是点击后才渲染的，file_tree_geometry 里没有）
      const emit = markerRef.current;
      if (!emit) return;
      const items = [...(menuRef.current?.querySelectorAll<HTMLElement>("[data-menu-item]") ?? [])].map(
        (el) => {
          const b = el.getBoundingClientRect();
          return { key: el.dataset.menuItem ?? "", x: b.x, y: b.y, w: b.width, h: b.height };
        },
      );
      emit("file_tree_menu_geometry", { items });
    });
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (menuRef.current?.contains(target)) return;
      if (target && (target as HTMLElement).closest?.("[data-menu-trigger]")) {
        return;
      }
      setMenu(null);
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("pointerdown", onPointerDown);
    };
  }, [menu]);

  useEffect(() => {
    if (!fileAction) return;
    const frame = requestAnimationFrame(() => {
      document
        .querySelector<HTMLElement>("[data-file-action-menu] button")
        ?.focus();
    });
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Element | null;
      if (target?.closest?.("[data-file-action-menu]")) return;
      setFileAction(null);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setFileAction(null);
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("keydown", onKeyDown, true);
    };
  }, [fileAction]);

  // v0.11.4：以下四个 handler 稳定化（useCallback），行组件的 memo() 才能命中。
  // v0.11.3 给 FolderRow / FileRow 加了 memo()，但 renderRow 每次渲染都新建 5 个
  // 内联闭包（onClick / onDoubleClick / onCaret / onActivate / onAction），浅比较必然
  // 失败——memo 永不命中，提交信息「窗口化后可见行不重复渲染」与实现不符。
  const toggle = useCallback((path: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }, []);

  const focusTree = useCallback(() => {
    requestAnimationFrame(() => treeRef.current?.focus());
  }, []);

  const openFolder = useCallback(
    (path: string) => {
      setCurrentFolder(path);
      setCursor(path);
      mark("folder_selected", { path });
    },
    [mark],
  );

  const activateFile = useCallback(
    (entry: FileEntry) => {
      setCursor(entry.rel_path);
      if (entry.kind === "md") {
        setAttachment(null);
        onOpen(entry);
      } else {
        setAttachment(entry.rel_path);
        onSelectAttachment?.(entry.rel_path);
      }
    },
    [onOpen, onSelectAttachment],
  );

  /** 行组件按**自身数据**调用，handler 本身跨渲染稳定（memo 的前提）。 */
  const handleFolderClick = useCallback(
    (path: string) => {
      focusTree();
      openFolder(path);
      // 单窗格后点击标签即展开/折叠（此前是「选中 + 下方窗格换内容」）。
      // v0.9.0：根行已删，去掉 `depth > 0` 守卫——一级文件夹现在是 depth 0，
      // 留着守卫会让它们的点击变成「只选中、不展开/折叠」的死控件。
      toggle(path);
    },
    [focusTree, openFolder, toggle],
  );

  const handleFolderDoubleClick = useCallback((path: string) => {
    // 函数式更新：不依赖 focusRoot 的当前值，handler 才能跨渲染稳定。
    setFocusRoot((prev) => (prev === path ? null : path));
  }, []);

  const handleFolderCaret = useCallback(
    (path: string) => {
      focusTree();
      toggle(path);
    },
    [focusTree, toggle],
  );

  const handleFileActivate = useCallback(
    (entry: FileEntry) => {
      activateFile(entry);
      requestAnimationFrame(() => treeRef.current?.focus());
    },
    [activateFile],
  );

  const handleFileAction = useCallback(
    (relPath: string, x: number, y: number, source: "context" | "button") => {
      setCursor(relPath);
      setFileAction({ path: relPath, x, y });
      mark("file_action_opened", { path: relPath, source });
    },
    [mark],
  );

  /**
   * 把光标移到第 `index` 行，并**同步**滚动到可见。
   *
   * v0.11.4：此前是 `requestAnimationFrame(() => getElementById(...)?.scrollIntoView())`
   * —— 窗口化后目标行**不在 DOM 里**，`getElementById` 返回 null、`?.` 静默 no-op，
   * scrollTop 不变、窗口不变，光标从此不可见且不可达（>30 行的库里按 ↓ 越过
   * `ceil(containerH/33)+5` 即触发）。改为按行步进算术滚动：直接设 `scrollTop` 并
   * **同步** `setScrollTop`，与 `setCursor` 同批提交，窗口一次收敛，不产生「先渲染
   * 20k 行再滚回去」的中间帧。
   */
  const moveCursorTo = (index: number) => {
    if (index < 0 || index >= rows.length) return;
    const row = rows[index];
    setCursor(row.id);
    // v0.9.0：根行已删，所有文件夹行都是真文件夹——去掉 `depth > 0` 守卫，
    // 否则一级文件夹（现在 depth 0）会成为第二个「键盘移动不改当前目录」的死分支。
    if (row.kind === "folder") {
      setCurrentFolder(row.id);
    }
    const el = treeRef.current;
    // jsdom（clientHeight=0）走全量渲染，无需滚动。
    if (!el || el.clientHeight <= 0) return;
    const top = index * ROW_PITCH;
    const bottom = top + ROW_PITCH;
    let next = el.scrollTop;
    if (top < next) next = top;
    else if (bottom > next + el.clientHeight) next = bottom - el.clientHeight;
    if (next !== el.scrollTop) {
      el.scrollTop = next;
      setScrollTop(next);
    }
  };

  const moveCursor = (delta: number) => {
    if (rows.length === 0) return;
    const index = rows.findIndex((row) => row.id === cursor);
    const current = index < 0 ? 0 : index;
    moveCursorTo(Math.min(Math.max(current + delta, 0), rows.length - 1));
  };

  /**
   * 单窗格键盘导航（v0.9.0）：一套行模型、一套光标。
   * 文件夹：→ 展开 / 进入首个子行，← 折叠 / 回到父行，Enter 展开切换。
   * 文件：Enter 打开，ContextMenu / Shift+F10 打开操作菜单（键盘用户此前只能靠鼠标右键）。
   */
  const handleKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.nativeEvent.isComposing) return;
    const index = rows.findIndex((row) => row.id === cursor);
    const row = rows[index];
    if (!row) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveCursor(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveCursor(-1);
    } else if (event.key === "Home") {
      event.preventDefault();
      moveCursor(-rows.length);
    } else if (event.key === "End") {
      event.preventDefault();
      moveCursor(rows.length);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      if (row.kind === "file") return;
      // 用 hasChildren（含「只有文件、没有子文件夹」），不是 node.children.length——
      // 否则纯文件文件夹的 → / ← / Enter 全是死键（v0.9.0 S9 修）
      if (row.hasChildren && !expanded.has(row.node.path)) {
        toggle(row.node.path);
      } else {
        const next = rows[index + 1];
        if (next && next.depth > row.depth) moveCursorTo(index + 1);
      }
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      if (row.kind === "folder" && row.hasChildren && expanded.has(row.node.path)) {
        toggle(row.node.path);
      } else {
        for (let i = index - 1; i >= 0; i -= 1) {
          if (rows[i].depth < row.depth) {
            moveCursorTo(i);
            break;
          }
        }
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (row.kind === "folder") {
        openFolder(row.node.path);
        if (row.hasChildren) toggle(row.node.path);
      } else {
        activateFile(row.entry);
      }
    } else if (
      row.kind === "file" &&
      (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey))
    ) {
      event.preventDefault();
      const el = document.getElementById(`tree-row-${index}`);
      const rect = el?.getBoundingClientRect();
      setFileAction({
        path: row.id,
        x: Math.min((rect?.right ?? 0) - 180, window.innerWidth - 190),
        y: Math.min((rect?.bottom ?? 0) + 4, window.innerHeight - 90),
      });
      mark("file_action_opened", { path: row.id, source: "keyboard" });
    }
  };

  const expandAll = () => {
    setExpanded(new Set(folderPaths));
    mark("folders_bulk_toggled", { open: true, count: folderPaths.size });
    focusTree();
  };
  const collapseAll = () => {
    setExpanded(new Set());
    mark("folders_bulk_toggled", { open: false, count: 0 });
    focusTree();
  };

  const closeMenu = (restoreFocus: boolean) => {
    setMenu(null);
    if (!restoreFocus) return;
    // 单窗格后只有一个菜单触发器（v0.9.0 S9）：此前 `current === "file"` 分支恒不成立。
    requestAnimationFrame(() => folderSortRef.current?.focus());
  };

  const submitNewFolder = async () => {
    if (!onCreateFolder) return;
    const name = newFolderName.trim();
    if (!name) {
      setNewFolderError("请输入文件夹名称。");
      return;
    }
    setNewFolderError(null);
    try {
      await onCreateFolder(currentFolder, name);
      setNewFolderOpen(false);
      setNewFolderName("");
    } catch (error: unknown) {
      setNewFolderError(newFolderErrorText(messageOf(error)));
    }
  };

  const activeIndex = rows.findIndex((row) => row.id === cursor);

  /** 扁平行 → 行元素（props 与 v0.9.1 相同，只是从 `rows.map` 里抽出来）。 */
  const renderRow = (row: Row, index: number) =>
    row.kind === "folder" ? (
      <FolderRow
        key={`f-${row.id}`}
        id={`tree-row-${index}`}
        label={row.node.name || rootName}
        path={row.node.path || rootName}
        count={row.node.mdCount}
        depth={row.depth}
        open={row.open}
        hasChildren={row.hasChildren}
        selected={currentFolder === row.node.path}
        cursor={cursor === row.id}
        onClick={handleFolderClick}
        onDoubleClick={handleFolderDoubleClick}
        onCaret={handleFolderCaret}
      />
    ) : (
      <FileRow
        key={`d-${row.id}`}
        id={`tree-row-${index}`}
        entry={row.entry}
        depth={row.depth}
        selected={selected === row.id || attachment === row.id}
        cursor={cursor === row.id}
        onActivate={handleFileActivate}
        onAction={handleFileAction}
      />
    );

  /**
   * P3-1：per-row 引导线 + 行渲染（替代 `.kids` 嵌套分组）。
   * 每行渲染引导线段 span（按祖先深度），再渲染行本身。
   */
  // P3-2：窗口化——只渲染可见行 + overscan
  // jsdom 测试环境 clientHeight=0 → 渲染全量（回退）
  const visibleRange = useMemo(() => {
    if (containerHeight <= 0 || rows.length <= 30) {
      // jsdom / 少量行：渲染全量
      return { start: 0, end: rows.length };
    }
    let start = Math.max(0, Math.floor(scrollTop / ROW_PITCH) - OVERSCAN);
    let end = Math.min(
      rows.length,
      Math.ceil((scrollTop + containerHeight) / ROW_PITCH) + OVERSCAN,
    );
    // v0.11.4：光标行必须始终在窗口内。键盘光标可以落在窗口外（moveCursorTo 会同步
    // 滚动，但 scrollTop 状态与 DOM 之间仍有一帧差），目标行不在 DOM 里会让
    // `aria-activedescendant` 悬空、`getElementById` 静默返回 null。
    if (activeIndex >= 0) {
      start = Math.min(start, activeIndex);
      end = Math.max(end, activeIndex + 1);
    }
    return { start, end };
  }, [scrollTop, containerHeight, rows.length, activeIndex]);

  // 滚动事件（rAF 节流）
  const scrollRafRef = useRef(0);
  const handleScroll = useCallback(() => {
    if (scrollRafRef.current) return;
    scrollRafRef.current = requestAnimationFrame(() => {
      scrollRafRef.current = 0;
      const el = treeRef.current;
      if (!el) return;
      setScrollTop(el.scrollTop);
      setContainerHeight(el.clientHeight);
    });
  }, []);

  // 初次挂载 + 窗口变化时测量容器高度
  useEffect(() => {
    const el = treeRef.current;
    if (!el) return;
    setContainerHeight(el.clientHeight);
    // jsdom 无 ResizeObserver — 回退到 window.resize
    if (typeof ResizeObserver === "undefined") {
      const onResize = () => setContainerHeight(el.clientHeight);
      window.addEventListener("resize", onResize);
      return () => window.removeEventListener("resize", onResize);
    }
    const ro = new ResizeObserver(() => setContainerHeight(el.clientHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const renderRowWithGuides = (row: Row, index: number) => {
    const guides = guideDepths(rows, index);
    return (
      <div key={`${row.kind}-${row.id}`} className={styles.rowWithGuides}>
        {guides.map(({ depth, tail }) => {
          // x = sp-1 + depth × tree-indent + sp-2（与旧 .kids::before 同公式）
          const left = 4 + Math.min(depth, 8) * 14 + 8;
          return (
            <span
              key={`g-${depth}`}
              className={tail ? styles.guideTail : styles.guideLine}
              style={{ left: `${left}px` }}
            />
          );
        })}
        {renderRow(row, index)}
      </div>
    );
  };

  /*
   * v0.9.0 S9：单窗格后只剩一个「排序与更多」菜单，**文件夹排序与文件排序都在里面**
   * （spec §3.2「库头：…『排序与更多』菜单（新建文件夹… / 全部折叠 / 全部展开 /
   * 文件夹排序 / 文件排序）」）。
   * 此前这里是 `menu === "folder" ? [文件夹排序] : [文件排序]`，而 `menu` 只会被设成
   * "folder" 或 null——**文件排序那四个项从未渲染过**，`fileSort` 恒为缺省值、
   * `setFileSort` 从 UI 不可达（`closeMenu` 里 `current === "file"` 同样是死分支）。
   */
  const folderSortItems = [
    {
      checked: folderSort === "name",
      label: folderReverse ? "文件夹 名称 Z→A" : "文件夹 名称 A→Z",
      onSelect: () => setFolderSort("name"),
      markData: { target: "folder", sort: "name", reverse: folderReverse },
    },
    {
      checked: folderSort === "count",
      label: folderReverse ? "文件夹 条目数 少→多" : "文件夹 条目数 多→少",
      onSelect: () => setFolderSort("count"),
      markData: { target: "folder", sort: "count", reverse: folderReverse },
    },
  ];
  const fileSortItems = [
    {
      checked: fileSort === "kind",
      label: "文件 类型优先",
      onSelect: () => setFileSort("kind"),
      markData: { target: "file", sort: "kind", reverse: fileReverse },
    },
    {
      checked: fileSort === "name",
      label: fileReverse ? "文件 名称 Z→A" : "文件 名称 A→Z",
      onSelect: () => setFileSort("name"),
      markData: { target: "file", sort: "name", reverse: fileReverse },
    },
    {
      checked: fileSort === "size",
      label: fileReverse ? "文件 大小 小→大" : "文件 大小 大→小",
      onSelect: () => setFileSort("size"),
      markData: { target: "file", sort: "size", reverse: fileReverse },
    },
    {
      checked: fileSort === "mtime",
      label: fileReverse ? "文件 修改时间 旧→新" : "文件 修改时间 新→旧",
      onSelect: () => setFileSort("mtime"),
      markData: { target: "file", sort: "mtime", reverse: fileReverse },
    },
  ];
  const menuItems = [...folderSortItems, ...fileSortItems];

  return (
    <div className={styles.wrap} ref={wrapRef}>
      {warnings.length > 0 && (
        <div className={styles.warnBox}>
          <button
            type="button"
            className={styles.warnToggle}
            aria-expanded={warningsOpen}
            onClick={() => setWarningsOpen((open) => !open)}
          >
            扫描警告（{warnings.length}）
          </button>
          {warningsOpen && (
            <ul className={styles.warnList}>
              {warnings.map((warning, index) => (
                <li key={`${warning.path}-${index}`}>
                  <span className={styles.warnKind}>{scanWarningLabel(warning.kind)}</span>
                  <span className={styles.warnPath}>{warning.path}</span>
                  <span className={styles.warnMsg}>{warning.message}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}

      <div className={styles.explorer}>
        {/* 库头：库名 + 笔记数 + 两个动作（新建 / 更多）。此前是两条工具栏共 9 个无标签图标。 */}
        <div className={styles.head} data-tree-head>
          <span className={styles.headTitle} title={rootName}>
            {treeRoot.name || rootName}
          </span>
          <span className={styles.headCount}>{treeRoot.mdCount}</span>
          <span className={styles.headGrow} />
          <Button
            size="icon"
            type="button"
            className={styles.toolButton}
            aria-label="新建笔记"
            data-action="new-note"
            title="新建笔记"
            onClick={() => onCreateDoc?.(currentFolder)}
          >
            <PlusIcon />
          </Button>
          <div className={styles.menuAnchor}>
            <Button
              size="icon"
              type="button"
              ref={folderSortRef}
              className={styles.toolButton}
              aria-label="排序与更多"
              data-action="folder-sort"
              data-menu-trigger="folder"
              title="排序与更多"
              aria-haspopup="menu"
              aria-expanded={menu === "folder"}
              onClick={() => setMenu(menu === "folder" ? null : "folder")}
            >
              <MoreIcon />
            </Button>
            {menu === "folder" && (
              <div
                className={`${styles.menu} ${styles.menuEnd}`}
                role="menu"
                aria-label="排序与更多"
                ref={menuRef}
                onKeyDown={(event) => handleMenuKeyDown(event, "folder")}
              >
                {menuItems.map((item) => (
                  <button
                    key={item.label}
                    type="button"
                    role="menuitemradio"
                    aria-checked={item.checked}
                    data-menu-item={item.label}
                    onClick={() => {
                      item.onSelect();
                      mark("sort_changed", item.markData);
                      closeMenu(true);
                    }}
                  >
                    <span className={styles.menuMark}>
                      {item.checked && <CheckIcon size={14} />}
                    </span>
                    {item.label}
                  </button>
                ))}
                <div className={styles.menuSep} />
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={folderReverse}
                  data-menu-item="文件夹倒序"
                  onClick={() => {
                    setFolderReverse((value) => !value);
                    mark("sort_changed", { target: "folder", reverse: !folderReverse });
                  }}
                >
                  <span className={styles.menuMark}>
                    {folderReverse && <CheckIcon size={14} />}
                  </span>
                  文件夹倒序
                </button>
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={fileReverse}
                  data-menu-item="文件倒序"
                  onClick={() => {
                    setFileReverse((value) => !value);
                    mark("sort_changed", { target: "file", reverse: !fileReverse });
                  }}
                >
                  <span className={styles.menuMark}>
                    {fileReverse && <CheckIcon size={14} />}
                  </span>
                  文件倒序
                </button>
                <div className={styles.menuSep} />
                <button
                  type="button"
                  role="menuitem"
                  data-menu-item="全部展开"
                  onClick={() => {
                    closeMenu(false);
                    expandAll();
                  }}
                >
                  <span className={styles.menuMark} />
                  全部展开
                </button>
                <button
                  type="button"
                  role="menuitem"
                  data-menu-item="全部折叠"
                  onClick={() => {
                    closeMenu(false);
                    collapseAll();
                  }}
                >
                  <span className={styles.menuMark} />
                  全部折叠
                </button>
                {onCreateFolder && (
                  <button
                    type="button"
                    role="menuitem"
                    data-menu-item="新建文件夹…"
                    onClick={() => {
                      closeMenu(false);
                      setNewFolderName("");
                      setNewFolderError(null);
                      setNewFolderOpen(true);
                    }}
                  >
                    <span className={styles.menuMark} />
                    新建文件夹…
                  </button>
                )}
              </div>
            )}
          </div>
        </div>

        {/*
          v0.11.19（ADR-0038）：统一搜索入口的假输入框。看上去是搜索框（纸面 + 放大镜 +
          占位文案 + ⌘P 角标），实际是按钮：点击弹统一搜索浮层（文档 / 内容同屏分区）。
          原「筛选笔记…」行内输入框到此为止——all: / tag: / -词 那套语法并入浮层的文档区
          （v0.10.2 补的语法提示随 title 一起带过去）。
        */}
        <button
          type="button"
          className={styles.searchTrigger}
          data-tree-search
          onClick={() => onOpenSearch?.()}
          title="搜索笔记与内容；文档名支持 all:（全库）、tag:标签（精确成员）、-词（排除）"
        >
          <SearchIcon size={14} />
          <span className={styles.searchTriggerText}>搜索笔记与内容</span>
          <kbd className={styles.searchTriggerKey} aria-hidden="true">
            {searchHint}
          </kbd>
        </button>

        <div className={styles.secLabel}>
          <span>笔记</span>
          <span className={styles.secCount}>{treeRoot.mdCount}</span>
        </div>

        <div className={styles.treeWrap}>
          {focusRoot !== null && (
            <button
              type="button"
              className={styles.focusBack}
              onClick={() => {
                setFocusRoot(null);
                setCurrentFolder("");
                focusTree();
              }}
            >
              <ChevronRightIcon size={12} className={styles.focusBackIcon} />
              返回全部
            </button>
          )}
          <div
            ref={treeRef}
            className={styles.treeScroll}
            data-tree-scroll

            role="tree"
            aria-label="文件树"
            tabIndex={0}
            aria-activedescendant={
              activeIndex >= 0 ? `tree-row-${activeIndex}` : undefined
            }
            onKeyDown={handleKeyDown}
            onScroll={handleScroll}
            onFocus={() => {
              if (cursor === null && rows[0]) setCursor(rows[0].id);
            }}
          >
            {(() => {
              const { start, end } = visibleRange;
              const topPad = start * ROW_PITCH;
              const bottomPad = (rows.length - end) * ROW_PITCH;
              return (
                <>
                  {topPad > 0 && (
                    <div style={{ height: topPad, flex: "none" }} aria-hidden="true" />
                  )}
                  {rows.slice(start, end).map((row, i) => renderRowWithGuides(row, start + i))}
                  {bottomPad > 0 && (
                    <div style={{ height: bottomPad, flex: "none" }} aria-hidden="true" />
                  )}
                </>
              );
            })()}
            {/* 空库提示：v0.9.0 起不渲染根行，判据是「没有任何行」。
              v0.11.19 起行内筛选已并入统一搜索，「筛选无命中」的空态不再出现在这棵树里。 */}
            {rows.length === 0 && <p className={styles.empty}>这个库里还没有笔记。</p>}
          </div>
        </div>

        {/*
          v0.48/M4：0 个视图时显示空态（分区标题 + 新建按钮 + 提示），不隐藏整段——
          空态让分区可发现，用户知道视图功能存在。v0.9.0 曾整段隐藏（占三行且入口必败），
          但那是入口参数问题（已修好），不该连分区一起藏。
        */}
        <div
          className={styles.dbSection}
          data-db-section
          data-collapsed={viewCollapsed ? "true" : undefined}
        >
          <div className={styles.secLabel}>
            <button
              type="button"
              className={styles.secToggle}
              aria-expanded={!viewCollapsed}
              title={viewCollapsed ? "展开视图分区" : "折叠视图分区"}
              onClick={() => setViewCollapsed((prev) => !prev)}
              data-view-section-toggle
            >
              <ChevronRightIcon
                size={12}
                className={styles.secCaret}
                data-open={viewCollapsed ? undefined : "true"}
              />
              <span>视图</span>
            </button>
            <span className={styles.secCount}>{views.length}</span>
          </div>
          {!viewCollapsed &&
            (views.length > 0 ? (
            <>
              {/*
                拖拽条在标题行之下、列表之上：分隔条**不**压在区域线上（spec §3.5 要求
                区域线与相邻面直接相邻），它调的是列表高度上限，不是分区顶边。
              */}
              <Resizer
                orientation="horizontal"
                className={styles.dbResizer}
                value={viewListHeight}
                min={VIEW_SECTION_MIN}
                max={viewMaxHeight}
                label="调整视图分区高度"
                invert
                onChange={setViewHeight}
              />
              <ul
                className={styles.dbList}
                data-db-list
                // 用固定高度而非 maxHeight：视图少（1–2 条）时 maxHeight 拖拽没有任何
                // 可见反馈，拖拽条会表现成死控件；固定高度让拖拽始终改变分区高度。
                style={{ height: viewListHeight }}
              >
                {views.map((view) => (
                  <li key={view.path}>
                    <button
                      type="button"
                      className={
                        selected === view.path
                          ? `${styles.dbItem} ${styles.dbItemSelected}`
                          : styles.dbItem
                      }
                      data-db-view={view.path}
                      aria-current={selected === view.path ? "true" : undefined}
                      onClick={() =>
                        onOpen({
                          rel_path: view.path,
                          kind: "md",
                          size: 0,
                          mtime_ms: 0,
                          tags: [],
                        })
                      }
                      title={`${view.name}（${view.layout}）`}
                    >
                      <span className={styles.dbIcon}>
                        {view.layout === "board" ? <BoardIcon /> : <TableIcon />}
                      </span>
                      <span className={styles.dbName}>{view.name}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </>
          ) : (
            <p className={styles.empty} data-db-empty>
              还没有视图。
            </p>
          ))}
          {!viewCollapsed && onCreateView && (
            <button
              type="button"
              className={styles.dbCreate}
              title={
                currentFolder === ""
                  ? "选择视图落点（视图与它的新建行都会落在那里）"
                  : `在「${currentFolder}」下新建视图`
              }
              onClick={() => {
                void onCreateView(currentFolder).then((path) => {
                  if (path) onTestMarker?.("view_created", { path });
                });
              }}
            >
              <PlusIcon size={14} />
              新建视图
            </button>
          )}
        </div>

        {attachment && (
          <div className={styles.assetBar} role="status">
            只读附件 · {attachment}
          </div>
        )}
      </div>

      {fileAction && (
        <div
          className={styles.contextMenu}
          style={{ left: fileAction.x, top: fileAction.y }}
          role="menu"
          aria-label="文件操作"
          data-file-action-menu
        >
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              const path = fileAction.path;
              setFileAction(null);
              onRequestRename?.(path);
            }}
          >
            重命名…
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              const path = fileAction.path;
              setFileAction(null);
              onRequestMove?.(path);
            }}
          >
            移动…
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              const path = fileAction.path;
              setFileAction(null);
              onRequestExport?.(path);
            }}
          >
            导出…
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              const path = fileAction.path;
              setFileAction(null);
              onRequestDelete?.(path);
            }}
          >
            删除…
          </button>
        </div>
      )}

      <Modal
        open={newFolderOpen}
        onClose={() => setNewFolderOpen(false)}
        labelledBy="new-folder-title"
        describedBy="new-folder-hint"
        initialFocusRef={newFolderInputRef}
      >
        <h2 id="new-folder-title" className={styles.dialogTitle}>
          新建文件夹
        </h2>
        <p
          id="new-folder-hint"
          className={styles.dialogHint}
          title={currentFolder || rootName}
        >
          位置：{currentFolder || rootName}
        </p>
        <input
          ref={newFolderInputRef}
          className={styles.dialogInput}
          aria-label="文件夹名称"
          value={newFolderName}
          onChange={(event) => setNewFolderName(event.target.value)}
          onKeyDown={(event) => {
            event.stopPropagation();
            if (event.key === "Enter") void submitNewFolder();
          }}
        />
        {newFolderError && <p className={styles.dialogError}>{newFolderError}</p>}
        <div className={styles.dialogActions}>
          <Button variant="secondary" onClick={() => setNewFolderOpen(false)}>
            取消
          </Button>
          <Button variant="primary" onClick={() => void submitNewFolder()}>
            创建
          </Button>
        </div>
      </Modal>
    </div>
  );

  function handleMenuKeyDown(
    event: ReactKeyboardEvent<HTMLDivElement>,
    kind: "folder" | "file",
  ) {
    const items = Array.from(
      menuRef.current?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? [],
    );
    const index = items.indexOf(document.activeElement as HTMLElement);
    if (event.key === "Escape") {
      event.preventDefault();
      closeMenu(true);
    } else if (event.key === "Tab") {
      setMenu(null);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      items[(index + 1 + items.length) % items.length]?.focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      items[(index - 1 + items.length) % items.length]?.focus();
    } else if (event.key === "Home") {
      event.preventDefault();
      items[0]?.focus();
    } else if (event.key === "End") {
      event.preventDefault();
      items[items.length - 1]?.focus();
    } else if (event.key === "Enter" || event.key === " ") {
      // 按钮原生处理点击；这里只避免冒泡到树。
      event.stopPropagation();
    } else if (kind === "folder" && event.key === "ArrowLeft") {
      event.preventDefault();
      closeMenu(true);
    }
  }
}

export const FileTree = memo(FileTreeImpl);
FileTree.displayName = "FileTree";

const FolderRow = memo(function FolderRow({
  id,
  label,
  path,
  count,
  depth,
  open,
  hasChildren,
  selected,
  cursor,
  onClick,
  onDoubleClick,
  onCaret,
}: {
  id: string;
  label: string;
  path: string;
  count: number;
  depth: number;
  open: boolean;
  hasChildren: boolean;
  selected: boolean;
  cursor: boolean;
  // v0.11.4：handler 收 path 参数、由组件用自身数据调用——handler 引用跨渲染稳定，
  // memo 的浅比较才可能命中（此前 renderRow 每次渲染新建闭包，memo 永不命中）。
  onClick: (path: string) => void;
  onDoubleClick: (path: string) => void;
  onCaret?: (path: string) => void;
}) {
  return (
    <div
      id={id}
      role="treeitem"
      aria-level={depth + 1}
      aria-expanded={hasChildren ? open : undefined}
      data-depth={depth}
      aria-selected={selected}
      data-selected={selected}
      data-folder-row
      data-folder-path={path}
      className={
        selected ? styles.selectedFolder : cursor ? styles.cursorFolder : styles.folder
      }
      style={{ "--depth": Math.min(depth, 8) } as CSSProperties}
      title={path}
      onClick={() => onClick(path)}
      onDoubleClick={() => onDoubleClick(path)}
    >
      {hasChildren ? (
        <span
          className={styles.caret}
          aria-hidden="true"
          data-caret
          onClick={(event) => {
            event.stopPropagation();
            onCaret?.(path);
          }}
        >
          {/* v0.6.0 S3：此前是 ChevronDown / ChevronRight 二选一——展开/收起是硬切，
              没有过渡。改为单图标 + CSS rotate（data-open 由 CSS 消费）。 */}
          <ChevronRightIcon
            size={12}
            className={styles.caretIcon}
            data-open={open ? "true" : undefined}
          />
        </span>
      ) : (
        <span className={styles.caretSpacer} />
      )}
      <FolderIcon open={open} />
      <span className={styles.folderLabel}>{label}</span>
      <span className={styles.count} title={`${count} 篇笔记`}>
        {count}
      </span>
    </div>
  );
});

/**
 * 树里的文件行（v0.9.0）：此前文件在下方独立窗格的 listbox 里，现在嵌在所属文件夹下。
 * 行为不变——md 打开文档、附件只选中；右键 / ⋯ / Shift+F10 打开操作菜单。
 */
const FileRow = memo(function FileRow({
  id,
  entry,
  depth,
  selected,
  cursor,
  onActivate,
  onAction,
}: {
  id: string;
  entry: FileEntry;
  depth: number;
  selected: boolean;
  cursor: boolean;
  // v0.11.4：同 FolderRow——handler 由组件用自身数据调用，引用跨渲染稳定。
  onActivate: (entry: FileEntry) => void;
  onAction: (
    relPath: string,
    x: number,
    y: number,
    source: "context" | "button",
  ) => void;
}) {
  const badge = fileBadge(entry);
  return (
    <div
      id={id}
      role="treeitem"
      aria-selected={selected}
      data-selected={selected}
      data-file-path={entry.rel_path}
      data-depth={depth}
      className={
        selected ? styles.selectedDoc : cursor ? styles.cursorDoc : styles.doc
      }
      style={{ "--depth": Math.min(depth, 8) } as CSSProperties}
      title={entry.rel_path}
      onClick={() => onActivate(entry)}
      onContextMenu={(event) => {
        event.preventDefault();
        onAction(
          entry.rel_path,
          Math.min(event.clientX, window.innerWidth - 190),
          Math.min(event.clientY, window.innerHeight - 90),
          "context",
        );
      }}
    >
      {/* 文件行没有 caret，但必须占同样的位——否则子文件的图标会落到父文件夹图标的左边，层级反了 */}
      <span className={styles.caretSpacer} aria-hidden="true" />
      {badge ? <span className={styles.ext}>{badge}</span> : <FileTextIcon />}
      {/* v0.11.19（ADR-0038）：行内不再显示修改时间——日期列挤占文件名宽度，完整
          文件名优先；行 title 仍是完整路径，「修改时间」排序不受影响。 */}
      <span className={styles.fileName}>{fileTitle(entry.rel_path)}</span>
      <Button
        size="icon"
        type="button"
        tabIndex={-1}
        className={styles.rowAction}
        aria-label={`文件操作：${entry.rel_path}`}
        data-file-action={entry.rel_path}
        onClick={(event) => {
          event.stopPropagation();
          const rect = event.currentTarget.getBoundingClientRect();
          onAction(
            entry.rel_path,
            Math.max(8, Math.min(rect.right - 180, window.innerWidth - 190)),
            Math.min(rect.bottom + 4, window.innerHeight - 90),
            "button",
          );
        }}
      >
        <MoreIcon />
      </Button>
    </div>
  );
});
