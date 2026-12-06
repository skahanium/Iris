// v0.2.4：Evernote 式双栏文件浏览器（参考 File Tree Alternative）。
// 上格：文件夹工具条 + 文件夹树；下格：文件工具条 + 文件夹标题 + 文件清单。
// 数据来自全库 file_list；文件夹工具条/文件工具条能力在此层收口。

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import type { FileEntry } from "../ipc/bindings/FileEntry";
import type { ScanWarning } from "../ipc/bindings/ScanWarning";
import {
  buildFolderTree,
  collectFolderPaths,
  fileBadge,
  filesInFolder,
  fileTitle,
  findNode,
  flattenFolders,
  folderTitle,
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
  ChevronsDownIcon,
  ChevronsUpIcon,
  CloseIcon,
  EyeIcon,
  FileTextIcon,
  FolderIcon,
  FolderPlusIcon,
  MoreIcon,
  PanelBottomOpenIcon,
  PlusIcon,
  SearchIcon,
  SortIcon,
  TableIcon,
} from "./icons";
import { loadTreePrefs, saveTreePrefs, type TreePrefs } from "./prefs";
import { Modal } from "./Modal";
import { Resizer } from "./Resizer";
import styles from "./FileTree.module.css";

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
  /** S5 数据库分区：视图清单（views_list）。 */
  views?: { path: string; name: string; layout: "table" | "board" }[];
  /** 新建视图（view.create）；返回新视图路径。 */
  onCreateView?: () => Promise<string | null>;
  /** 测试 hook 的可断言状态；生产为 undefined。 */
  onTestMarker?: (step: string, data?: Record<string, unknown>) => void;
}

function messageOf(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

/** 双栏文件浏览器：文件夹树 + 当前文件夹文件清单。 */
export function FileTree({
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
  views = [],
  onCreateView,
  onTestMarker,
}: FileTreeProps) {
  const { prefs, seeded } = useMemo(() => loadTreePrefs(vaultRoot), [vaultRoot]);
  const [expanded, setExpanded] = useState<Set<string>>(
    () => new Set(prefs.expanded ?? []),
  );
  const [currentFolder, setCurrentFolder] = useState(prefs.currentFolder ?? "");
  const [focusRoot, setFocusRoot] = useState<string | null>(prefs.focusRoot ?? null);
  const [split, setSplit] = useState(prefs.split ?? 180);
  const [wrapHeight, setWrapHeight] = useState(0);
  const [filePaneOpen, setFilePaneOpen] = useState(prefs.filePaneOpen ?? true);
  const [folderSort, setFolderSort] = useState<FolderSort>(prefs.folderSort ?? "name");
  const [folderReverse, setFolderReverse] = useState(prefs.folderReverse ?? false);
  const [fileSort, setFileSort] = useState<FileSort>(prefs.fileSort ?? "kind");
  const [fileReverse, setFileReverse] = useState(prefs.fileReverse ?? false);
  const [recursive, setRecursive] = useState(prefs.recursive ?? false);
  const [query, setQuery] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [menu, setMenu] = useState<"folder" | "file" | null>(null);
  const [fileAction, setFileAction] = useState<{
    path: string;
    x: number;
    y: number;
  } | null>(null);
  const [warningsOpen, setWarningsOpen] = useState(false);
  const [treeCursor, setTreeCursor] = useState<string | null>(null);
  const [fileCursor, setFileCursor] = useState<string | null>(null);
  const [attachment, setAttachment] = useState<string | null>(null);
  const [newFolderOpen, setNewFolderOpen] = useState(false);
  const [newFolderName, setNewFolderName] = useState("");
  const [newFolderError, setNewFolderError] = useState<string | null>(null);
  const seededRef = useRef(seeded);
  const wrapRef = useRef<HTMLDivElement>(null);
  const treeRef = useRef<HTMLDivElement>(null);
  const fileListRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const folderSortRef = useRef<HTMLButtonElement>(null);
  const fileSortRef = useRef<HTMLButtonElement>(null);
  const newFolderInputRef = useRef<HTMLInputElement>(null);
  const markerRef = useRef(onTestMarker);
  markerRef.current = onTestMarker;

  const root = useMemo(
    () => buildFolderTree(entries, folders, { folderSort, folderReverse }),
    [entries, folders, folderSort, folderReverse],
  );
  const folderPaths = useMemo(() => collectFolderPaths(root), [root]);

  useEffect(() => {
    const el = wrapRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => setWrapHeight(el.clientHeight));
    observer.observe(el);
    setWrapHeight(el.clientHeight);
    return () => observer.disconnect();
  }, []);

  // 首次清单出现时默认展开一级；已有持久化状态时只剪除已消失路径。
  useEffect(() => {
    setExpanded((prev) => {
      if (!seededRef.current && root.children.length > 0) {
        seededRef.current = true;
        return new Set(root.children.map((c) => c.path));
      }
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
      split,
      filePaneOpen,
      folderSort,
      folderReverse,
      fileSort,
      fileReverse,
      recursive,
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
    split,
    filePaneOpen,
    folderSort,
    folderReverse,
    fileSort,
    fileReverse,
    recursive,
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
        folderToolbar: rect("[data-folder-toolbar]"),
        folderNew: rect('[data-action="new-folder"]'),
        folderSort: rect('[data-action="folder-sort"]'),
        collapseAll: rect('[data-action="collapse-all"]'),
        expandAll: rect('[data-action="expand-all"]'),
        openFilePane: rect('[data-action="open-file-pane"]'),
        folderRow: rect("[data-folder-row]"),
        fileToolbar: rect("[data-file-toolbar]"),
        closePane: rect('[data-action="close-pane"]'),
        eye: rect('[data-action="eye"]'),
        search: rect('[data-action="search"]'),
        fileSort: rect('[data-action="file-sort"]'),
        newNote: rect('[data-action="new-note"]'),
        tree: rect("[data-tree-scroll]"),
        divider: rect("[data-tree-divider]"),
        fileList: rect("[data-file-list]"),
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
        title: rect("[data-folder-title]"),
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
  }, [filePaneOpen, currentFolder, entries, folders, selected, recursive]);

  const treeRoot: FolderNode = focusRoot === null ? root : (findNode(root, focusRoot) ?? root);
  const folderRows = useMemo(
    () => flattenFolders(treeRoot, expanded, 1),
    [treeRoot, expanded],
  );
  const files = useMemo(
    () =>
      filesInFolder(entries, currentFolder, {
        recursive,
        query,
        sort: fileSort,
        reverse: fileReverse,
      }),
    [entries, currentFolder, recursive, query, fileSort, fileReverse],
  );
  const treeRows = useMemo(
    () => [
      { node: treeRoot, depth: 0 },
      ...folderRows.map((r) => ({ node: r.node, depth: r.depth })),
    ],
    [treeRoot, folderRows],
  );

  const mark = useCallback(
    (step: string, data?: Record<string, unknown>) => onTestMarker?.(step, data),
    [onTestMarker],
  );

  useEffect(() => {
    if (searchOpen) {
      mark("file_search_changed", {
        query,
        count: files.length,
        recursive,
        all: query.trim().toLowerCase().startsWith("all:"),
        tags: query
          .split(/\s+/)
          .filter((t) => t.startsWith("tag:") && t.length > 4)
          .map((t) => t.slice(4)),
        paths: files.map((file) => file.rel_path).slice(0, 20),
      });
    }
  }, [searchOpen, query, files, recursive, mark]);

  useEffect(() => {
    const paths = new Set(treeRows.map((row) => row.node.path));
    if (treeCursor !== null && paths.has(treeCursor)) return;
    setTreeCursor(paths.has(currentFolder) ? currentFolder : treeRoot.path);
  }, [treeRows, treeCursor, currentFolder, treeRoot.path]);

  useEffect(() => {
    if (fileCursor !== null && files.some((file) => file.rel_path === fileCursor)) {
      return;
    }
    setFileCursor(files[0]?.rel_path ?? null);
  }, [files, fileCursor]);

  useEffect(() => {
    if (selected && files.some((file) => file.rel_path === selected)) {
      setFileCursor(selected);
    }
  }, [selected, files]);

  useEffect(() => {
    if (!menu) return;
    const frame = requestAnimationFrame(() => {
      menuRef.current
        ?.querySelector<HTMLElement>('[role^="menuitem"]')
        ?.focus();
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

  const maxSplit = Math.max(80, (wrapHeight || 600) - 160);

  useEffect(() => {
    setSplit((value) => Math.min(value, maxSplit));
  }, [maxSplit]);

  const toggle = (path: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const setPaneOpen = (open: boolean) => {
    setFilePaneOpen(open);
    mark("file_pane_toggled", { open });
  };

  const focusTree = () => {
    requestAnimationFrame(() => treeRef.current?.focus());
  };
  const focusFileList = () => {
    requestAnimationFrame(() => fileListRef.current?.focus());
  };

  const openFolder = (path: string) => {
    setCurrentFolder(path);
    setTreeCursor(path);
    setPaneOpen(true);
    mark("folder_selected", { path });
  };

  const activateFile = (entry: FileEntry) => {
    setPaneOpen(true);
    setFileCursor(entry.rel_path);
    if (entry.kind === "md") {
      setAttachment(null);
      onOpen(entry);
    } else {
      setAttachment(entry.rel_path);
      onSelectAttachment?.(entry.rel_path);
    }
  };

  const moveTreeCursor = (delta: number) => {
    if (treeRows.length === 0) return;
    const index = treeRows.findIndex((row) => row.node.path === treeCursor);
    const current = index < 0 ? 0 : index;
    const next = Math.min(Math.max(current + delta, 0), treeRows.length - 1);
    const row = treeRows[next];
    setTreeCursor(row.node.path);
    if (row.depth > 0) setCurrentFolder(row.node.path);
  };

  const handleTreeKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.nativeEvent.isComposing) return;
    const index = treeRows.findIndex((row) => row.node.path === treeCursor);
    const row = treeRows[index];
    if (!row) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveTreeCursor(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveTreeCursor(-1);
    } else if (event.key === "Home") {
      event.preventDefault();
      moveTreeCursor(-treeRows.length);
    } else if (event.key === "End") {
      event.preventDefault();
      moveTreeCursor(treeRows.length);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      const open = expanded.has(row.node.path);
      if (row.node.children.length > 0 && !open) {
        toggle(row.node.path);
      } else if (open) {
        const next = treeRows[index + 1];
        if (next && next.depth > row.depth) {
          setTreeCursor(next.node.path);
          setCurrentFolder(next.node.path);
        }
      }
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      if (row.node.children.length > 0 && expanded.has(row.node.path)) {
        toggle(row.node.path);
      } else {
        for (let i = index - 1; i >= 0; i -= 1) {
          if (treeRows[i].depth < row.depth) {
            setTreeCursor(treeRows[i].node.path);
            setCurrentFolder(treeRows[i].node.path);
            break;
          }
        }
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      openFolder(row.node.path);
      if (row.node.children.length > 0) toggle(row.node.path);
    }
  };

  const moveFileCursor = (delta: number) => {
    if (files.length === 0) return;
    const index = files.findIndex((file) => file.rel_path === fileCursor);
    const current = index < 0 ? 0 : index;
    const next = Math.min(Math.max(current + delta, 0), files.length - 1);
    setFileCursor(files[next].rel_path);
  };

  const handleFileKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveFileCursor(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveFileCursor(-1);
    } else if (event.key === "Home") {
      event.preventDefault();
      moveFileCursor(-files.length);
    } else if (event.key === "End") {
      event.preventDefault();
      moveFileCursor(files.length);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const file = files.find((item) => item.rel_path === fileCursor);
      if (file) activateFile(file);
    } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      /*
       * 键盘打开文件操作菜单。行内「⋯」按钮是 tabIndex={-1}（焦点由 listbox 以
       * aria-activedescendant 持有），此前键盘用户**完全无法**打开重命名/移动菜单
       * ——只能靠鼠标右键或悬停出现的 ⋯。
       */
      event.preventDefault();
      const file = files.find((item) => item.rel_path === fileCursor);
      if (!file) return;
      const row = document.getElementById(
        `file-row-${files.indexOf(file)}`,
      );
      const rect = row?.getBoundingClientRect();
      setFileAction({
        path: file.rel_path,
        x: Math.min((rect?.right ?? 0) - 180, window.innerWidth - 190),
        y: Math.min((rect?.bottom ?? 0) + 4, window.innerHeight - 90),
      });
      mark("file_action_opened", { path: file.rel_path, source: "keyboard" });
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
    const current = menu;
    setMenu(null);
    if (!restoreFocus) return;
    requestAnimationFrame(() => {
      if (current === "folder") folderSortRef.current?.focus();
      else if (current === "file") fileSortRef.current?.focus();
      else focusTree();
    });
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

  const treeActiveIndex = treeRows.findIndex((row) => row.node.path === treeCursor);
  const fileActiveIndex = files.findIndex((file) => file.rel_path === fileCursor);

  const menuItems =
    menu === "folder"      ? [
          {
            checked: folderSort === "name",
            label: folderReverse ? "名称 Z→A" : "名称 A→Z",
            onSelect: () => setFolderSort("name"),
            markData: { sort: "name", reverse: folderReverse },
          },
          {
            checked: folderSort === "count",
            label: folderReverse ? "条目数 少→多" : "条目数 多→少",
            onSelect: () => setFolderSort("count"),
            markData: { sort: "count", reverse: folderReverse },
          },
        ]
      : [
          {
            checked: fileSort === "kind",
            label: "类型优先",
            onSelect: () => setFileSort("kind"),
            markData: { sort: "kind", reverse: fileReverse },
          },
          {
            checked: fileSort === "name",
            label: fileReverse ? "名称 Z→A" : "名称 A→Z",
            onSelect: () => setFileSort("name"),
            markData: { sort: "name", reverse: fileReverse },
          },
          {
            checked: fileSort === "size",
            label: fileReverse ? "大小 小→大" : "大小 大→小",
            onSelect: () => setFileSort("size"),
            markData: { sort: "size", reverse: fileReverse },
          },
          {
            checked: fileSort === "mtime",
            label: fileReverse ? "修改时间 旧→新" : "修改时间 新→旧",
            onSelect: () => setFileSort("mtime"),
            markData: { sort: "mtime", reverse: fileReverse },
          },
        ];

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

      {views.length > 0 || onCreateView ? (
        <div className={styles.dbSection} data-db-section>
          <div
            className={styles.dbHeader}
            role="toolbar"
            aria-label="数据库"
          >
            <span className={styles.dbTitle}>数据库</span>
            {onCreateView && (
              <Button size="icon"
                type="button"
                className={styles.toolButton}
                aria-label="新建视图"
                data-action="new-view"
                title="新建视图"
                onClick={() => {
                  void onCreateView().then((path) => {
                    if (path) {
                      onTestMarker?.("view_created", { path });
                    }
                  });
                }}
              >
                <PlusIcon />
              </Button>
            )}
          </div>
          {views.length === 0 ? (
            <div className={styles.dbEmpty}>暂无视图</div>
          ) : (
            <ul className={styles.dbList} data-db-list>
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
                    onClick={() => onOpen({ rel_path: view.path, kind: "md", size: 0, mtime_ms: 0, tags: [] })}
                    title={`${view.name}（${view.layout}）`}
                  >
                    <span className={styles.dbIcon}>
                      {view.layout === "board" ? (
                        <BoardIcon />
                      ) : (
                        <TableIcon />
                      )}
                    </span>
                    <span className={styles.dbName}>{view.name}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      ) : null}

      <div className={styles.explorer}>
        <div
          className={`${styles.folderPane} ${filePaneOpen ? "" : styles.folderPaneFull}`}
          style={filePaneOpen ? { height: split } : undefined}
        >
          <div className={styles.folderToolbar} data-folder-toolbar role="toolbar" aria-label="文件夹工具">
            <Button size="icon"
              type="button"
              className={styles.toolButton}
              aria-label="新建文件夹"
              data-action="new-folder"
              title="新建文件夹"
              onClick={() => {
                setNewFolderName("");
                setNewFolderError(null);
                setNewFolderOpen(true);
              }}
            >
              <FolderPlusIcon />
            </Button>
            <div className={styles.menuAnchor}>
              <Button size="icon"
                ref={folderSortRef}
                type="button"
                className={styles.toolButton}
                aria-label="文件夹排序"
                data-action="folder-sort"
                data-menu-trigger="folder"
                title="文件夹排序"
                aria-haspopup="menu"
                aria-expanded={menu === "folder"}
                onClick={() => setMenu(menu === "folder" ? null : "folder")}
              >
                <SortIcon />
              </Button>
              {menu === "folder" && (
                <div
                  ref={menuRef}
                  className={`${styles.menu} ${styles.menuStart}`}
                  role="menu"
                  aria-label="文件夹排序"
                  onKeyDown={(event) => handleMenuKeyDown(event, "folder")}
                >
                  {menuItems.map((item) => (
                    <button
                      key={item.label}
                      type="button"
                      role="menuitemradio"
                      aria-checked={item.checked}
                      onClick={() => {
                        item.onSelect();
                        mark("folder_sort_changed", item.markData);
                        closeMenu(true);
                      }}
                    >
                      <span className={styles.menuMark}>
                        {item.checked && <CheckIcon size={12} />}
                      </span>
                      {item.label}
                    </button>
                  ))}
                  <button
                    type="button"
                    role="menuitemcheckbox"
                    aria-checked={folderReverse}
                    onClick={() => {
                      const next = !folderReverse;
                      setFolderReverse(next);
                      mark("folder_sort_changed", { sort: folderSort, reverse: next });
                      closeMenu(true);
                    }}
                  >
                    <span className={styles.menuMark}>
                      {folderReverse && <CheckIcon size={12} />}
                    </span>
                    倒序
                  </button>
                </div>
              )}
            </div>
            <Button size="icon"
              type="button"
              className={styles.toolButton}
              aria-label="全部折叠"
              data-action="collapse-all"
              title="全部折叠"
              onClick={collapseAll}
            >
              <ChevronsUpIcon />
            </Button>
            <Button size="icon"
              type="button"
              className={styles.toolButton}
              aria-label="全部展开"
              data-action="expand-all"
              title="全部展开"
              onClick={expandAll}
            >
              <ChevronsDownIcon />
            </Button>
            {!filePaneOpen && (
              <Button size="icon"
                type="button"
                className={styles.toolButton}
                aria-label="显示文件清单"
                data-action="open-file-pane"
                title="显示文件清单"
                onClick={() => {
                  setPaneOpen(true);
                  focusFileList();
                }}
              >
                <PanelBottomOpenIcon />
              </Button>
            )}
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
              aria-label="文件夹树"
              tabIndex={0}
              aria-activedescendant={
                treeActiveIndex >= 0 ? `tree-row-${treeActiveIndex}` : undefined
              }
              onKeyDown={handleTreeKeyDown}
              onFocus={() => {
                if (treeCursor === null && treeRows[0]) {
                  setTreeCursor(treeRows[0].node.path);
                }
              }}
            >
              <FolderRow
                id="tree-row-0"
                label={treeRoot.name || rootName}
                path={treeRoot.path || rootName}
                count={treeRoot.mdCount}
                depth={0}
                open
                hasChildren={treeRoot.children.length > 0}
                selected={currentFolder === treeRoot.path}
                cursor={treeCursor === treeRoot.path}
                onClick={() => {
                  focusTree();
                  openFolder(treeRoot.path);
                }}
                onDoubleClick={() => {
                  if (treeRoot !== root) setFocusRoot(null);
                }}
              />
              {folderRows.map((row, index) => (
                <FolderRow
                  key={row.node.path}
                  id={`tree-row-${index + 1}`}
                  label={row.node.name}
                  path={row.node.path}
                  count={row.node.mdCount}
                  depth={row.depth}
                  open={expanded.has(row.node.path)}
                  hasChildren={row.node.children.length > 0}
                  selected={currentFolder === row.node.path}
                  cursor={treeCursor === row.node.path}
                  onClick={() => {
                    focusTree();
                    openFolder(row.node.path);
                  }}
                  onDoubleClick={() =>
                    setFocusRoot(focusRoot === row.node.path ? null : row.node.path)
                  }
                  onCaret={() => {
                    focusTree();
                    toggle(row.node.path);
                  }}
                />
              ))}
            </div>
          </div>
        </div>

        {filePaneOpen && (
          <>
            <Resizer
              orientation="horizontal"
              className={styles.divider}
              data-tree-divider
              value={split}
              min={80}
              max={maxSplit}
              label="调整文件树高度"
              onChange={setSplit}
            />
            <div className={styles.filePane}>
              <div className={styles.fileToolbar} data-file-toolbar role="toolbar" aria-label="文件工具">
                <Button size="icon"
                  type="button"
                  className={styles.toolButton}
                  aria-label="关闭文件面板"
                  data-action="close-pane"
                  title="关闭文件面板"
                  onClick={() => setPaneOpen(false)}
                >
                  <CloseIcon />
                </Button>
                <span className={styles.toolbarGrow} />
                <Button size="icon"
                  type="button"
                  className={styles.toolButton}
                  aria-label={recursive ? "隐藏子文件夹文件" : "显示子文件夹文件"}
                  aria-pressed={recursive}
                  data-action="eye"
                  title={recursive ? "隐藏子文件夹文件" : "显示子文件夹文件"}
                  onClick={() => {
                    const next = !recursive;
                    setRecursive(next);
                    mark("file_view_changed", { recursive: next });
                  }}
                >
                  <EyeIcon off={!recursive} />
                </Button>
                <Button size="icon"
                  type="button"
                  className={styles.toolButton}
                  aria-label="搜索文件"
                  data-action="search"
                  title="搜索文件"
                  aria-expanded={searchOpen}
                  onClick={() => {
                    setSearchOpen((value) => !value);
                    if (searchOpen) setQuery("");
                  }}
                >
                  <SearchIcon />
                </Button>
                <div className={styles.menuAnchor}>
                  <Button size="icon"
                    ref={fileSortRef}
                    type="button"
                    className={styles.toolButton}
                    aria-label="文件排序"
                    data-action="file-sort"
                    data-menu-trigger="file"
                    title="文件排序"
                    aria-haspopup="menu"
                    aria-expanded={menu === "file"}
                    onClick={() => setMenu(menu === "file" ? null : "file")}
                  >
                    <SortIcon />
                  </Button>
                  {menu === "file" && (
                    <div
                      ref={menuRef}
                      className={`${styles.menu} ${styles.menuEnd}`}
                      role="menu"
                      aria-label="文件排序"
                      onKeyDown={(event) => handleMenuKeyDown(event, "file")}
                    >
                      {menuItems.map((item) => (
                        <button
                          key={item.label}
                          type="button"
                          role="menuitemradio"
                          aria-checked={item.checked}
                          onClick={() => {
                            item.onSelect();
                            mark("file_sort_changed", item.markData);
                            closeMenu(true);
                          }}
                        >
                          <span className={styles.menuMark}>
                            {item.checked && <CheckIcon size={12} />}
                          </span>
                          {item.label}
                        </button>
                      ))}
                      <button
                        type="button"
                        role="menuitemcheckbox"
                        aria-checked={fileReverse}
                        onClick={() => {
                          const next = !fileReverse;
                          setFileReverse(next);
                          mark("file_sort_changed", { sort: fileSort, reverse: next });
                          closeMenu(true);
                        }}
                      >
                        <span className={styles.menuMark}>
                          {fileReverse && <CheckIcon size={12} />}
                        </span>
                        倒序
                      </button>
                    </div>
                  )}
                </div>
                <Button size="icon"
                  type="button"
                  className={styles.toolButton}
                  aria-label="新建笔记"
                  data-action="new-note"
                  title="新建笔记"
                  onClick={() => onCreateDoc?.(currentFolder)}
                >
                  <PlusIcon />
                </Button>
              </div>
              {searchOpen && (
                <input
                  className={styles.searchInput}
                  type="search"
                  aria-label="搜索文件"
                  placeholder="搜索文件名（all: 全库 · tag:标签）"
                  autoFocus
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Escape") {
                      event.stopPropagation();
                      setQuery("");
                      setSearchOpen(false);
                      focusFileList();
                    }
                  }}
                />
              )}
              <div
                className={styles.folderTitle}
                data-folder-title
                title={currentFolder || rootName}
              >
                {folderTitle(currentFolder, rootName)}
              </div>
              {files.length === 0 ? (
                <p className={styles.empty}>
                  {query ? "没有匹配的文件。" : "这个文件夹里还没有文件。"}
                </p>
              ) : (
                <div
                  ref={fileListRef}
                  className={styles.fileList}
                  data-file-list
                  role="listbox"
                  aria-label={`文件清单：${currentFolder || rootName}`}
                  tabIndex={0}
                  aria-activedescendant={
                    fileActiveIndex >= 0 ? `file-row-${fileActiveIndex}` : undefined
                  }
                  onKeyDown={handleFileKeyDown}
                >
                  {files.map((entry, index) => {
                    const isSelected =
                      selected === entry.rel_path || attachment === entry.rel_path;
                    const isCursor = fileCursor === entry.rel_path;
                    const badge = fileBadge(entry);
                    return (
                      <div
                        key={entry.rel_path}
                        id={`file-row-${index}`}
                        role="option"
                        aria-selected={isSelected}
                        data-selected={isSelected}
                        data-file-path={entry.rel_path}
                        className={
                          isSelected
                            ? styles.selectedDoc
                            : isCursor
                              ? styles.cursorDoc
                              : styles.doc
                        }
                        title={entry.rel_path}
                        onClick={() => {
                          setFileCursor(entry.rel_path);
                          activateFile(entry);
                          requestAnimationFrame(() => fileListRef.current?.focus());
                        }}
                        onContextMenu={(event) => {
                          event.preventDefault();
                          setFileCursor(entry.rel_path);
                          setFileAction({
                            path: entry.rel_path,
                            x: Math.min(event.clientX, window.innerWidth - 190),
                            y: Math.min(event.clientY, window.innerHeight - 90),
                          });
                          mark("file_action_opened", {
                            path: entry.rel_path,
                            source: "context",
                          });
                        }}
                      >
                        {badge ? (
                          <span className={styles.ext}>{badge}</span>
                        ) : (
                          <FileTextIcon />
                        )}
                        <span className={styles.fileName}>{fileTitle(entry.rel_path)}</span>
                        <Button size="icon"
                          type="button"
                          tabIndex={-1}
                          className={styles.rowAction}
                          aria-label={`文件操作：${entry.rel_path}`}
                          data-file-action={entry.rel_path}
                          onClick={(event) => {
                            event.stopPropagation();
                            setFileCursor(entry.rel_path);
                            const rect = event.currentTarget.getBoundingClientRect();
                            setFileAction({
                              path: entry.rel_path,
                              x: Math.max(8, Math.min(rect.right - 180, window.innerWidth - 190)),
                              y: Math.min(rect.bottom + 4, window.innerHeight - 90),
                            });
                            mark("file_action_opened", {
                              path: entry.rel_path,
                              source: "button",
                            });
                          }}
                        >
                          <MoreIcon />
                        </Button>
                      </div>
                    );
                  })}
                </div>
              )}
              {attachment && (
                <div className={styles.assetBar} role="status">
                  只读附件 · {attachment}
                </div>
              )}
            </div>
          </>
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

function FolderRow({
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
  onClick: () => void;
  onDoubleClick: () => void;
  onCaret?: () => void;
}) {
  return (
    <div
      id={id}
      role="treeitem"
      aria-level={depth + 1}
      aria-expanded={hasChildren ? open : undefined}
      aria-selected={selected}
      data-selected={selected}
      data-folder-row
      data-folder-path={path}
      className={
        selected ? styles.selectedFolder : cursor ? styles.cursorFolder : styles.folder
      }
      style={{ paddingLeft: Math.min(depth, 8) * 14 + 4 }}
      title={path}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
    >
      {hasChildren ? (
        <span
          className={styles.caret}
          aria-hidden="true"
          data-caret
          onClick={(event) => {
            event.stopPropagation();
            onCaret?.();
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
}
