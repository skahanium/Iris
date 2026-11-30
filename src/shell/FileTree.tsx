// v0.2.3：Evernote 式双栏文件浏览器（参考 File Tree Alternative）。
// 上格：文件夹工具条 + 文件夹树；下格：文件工具条 + 文件夹标题 + 文件清单。
// 数据来自全库 file_list；文件夹工具条/文件工具条能力在此层收口。

import { useEffect, useMemo, useRef, useState } from "react";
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
  /** 测试 hook 的可断言状态；生产为 undefined。 */
  onTestMarker?: (step: string, data?: Record<string, unknown>) => void;
}

type Row = { kind: "folder"; node: FolderNode; depth: number } | { kind: "file"; entry: FileEntry };

interface TreePrefs {
  expanded: string[];
  currentFolder: string;
  focusRoot: string | null;
  split: number;
  filePaneOpen: boolean;
  folderSort: FolderSort;
  folderReverse: boolean;
  fileSort: FileSort;
  fileReverse: boolean;
  recursive: boolean;
}

function loadPrefs(vaultRoot?: string): Partial<TreePrefs> {
  if (!vaultRoot) return {};
  try {
    return JSON.parse(localStorage.getItem(`iris.fileTree.${vaultRoot}`) ?? "{}") as Partial<TreePrefs>;
  } catch {
    return {};
  }
}

function messageOf(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

function FolderIcon({ open }: { open: boolean }) {
  return (
    <svg
      className={styles.icon}
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {open ? (
        <path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" />
      ) : (
        <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
      )}
    </svg>
  );
}

function MdIcon() {
  return (
    <svg
      className={styles.icon}
      width="15"
      height="15"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" />
      <path d="M14 3v5h5" />
    </svg>
  );
}

function ToolIcon({ children }: { children: React.ReactNode }) {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

function FolderPlusIcon() {
  return (
    <ToolIcon>
      <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
      <path d="M12 10v6M9 13h6" />
    </ToolIcon>
  );
}

function SortIcon() {
  return (
    <ToolIcon>
      <path d="M4 6h16M4 12h10M4 18h6" />
    </ToolIcon>
  );
}

function ChevronsIcon({ up }: { up: boolean }) {
  return up ? (
    <ToolIcon>
      <path d="m17 11-5-5-5 5M17 18l-5-5-5 5" />
    </ToolIcon>
  ) : (
    <ToolIcon>
      <path d="m7 13 5 5 5-5M7 6l5 5 5-5" />
    </ToolIcon>
  );
}

function CloseCircleIcon() {
  return (
    <ToolIcon>
      <circle cx="12" cy="12" r="9" />
      <path d="m9 9 6 6M15 9l-6 6" />
    </ToolIcon>
  );
}

function EyeIcon({ off }: { off: boolean }) {
  return (
    <ToolIcon>
      <path d="M2.1 12s3.6-7 9.9-7 9.9 7 9.9 7-3.6 7-9.9 7-9.9-7-9.9-7Z" />
      <circle cx="12" cy="12" r="3" />
      {off && <path d="m4 4 16 16" />}
    </ToolIcon>
  );
}

function SearchIcon() {
  return (
    <ToolIcon>
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-4-4" />
    </ToolIcon>
  );
}

function PlusIcon() {
  return (
    <ToolIcon>
      <path d="M12 5v14M5 12h14" />
    </ToolIcon>
  );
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
  onTestMarker,
}: FileTreeProps) {
  const prefs = useMemo(() => loadPrefs(vaultRoot), [vaultRoot]);
  const [expanded, setExpanded] = useState<Set<string>>(
    () => new Set(prefs.expanded ?? []),
  );
  const [currentFolder, setCurrentFolder] = useState(prefs.currentFolder ?? "");
  const [focusRoot, setFocusRoot] = useState<string | null>(prefs.focusRoot ?? null);
  const [split, setSplit] = useState(prefs.split ?? 180);
  const [filePaneOpen, setFilePaneOpen] = useState(prefs.filePaneOpen ?? true);
  const [folderSort, setFolderSort] = useState<FolderSort>(prefs.folderSort ?? "name");
  const [folderReverse, setFolderReverse] = useState(prefs.folderReverse ?? false);
  const [fileSort, setFileSort] = useState<FileSort>(prefs.fileSort ?? "kind");
  const [fileReverse, setFileReverse] = useState(prefs.fileReverse ?? false);
  const [recursive, setRecursive] = useState(prefs.recursive ?? false);
  const [query, setQuery] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [menu, setMenu] = useState<"folder" | "file" | null>(null);
  const [warningsOpen, setWarningsOpen] = useState(false);
  const [cursorKey, setCursorKey] = useState<string | null>(null);
  const [attachment, setAttachment] = useState<string | null>(null);
  const [newFolderOpen, setNewFolderOpen] = useState(false);
  const [newFolderName, setNewFolderName] = useState("");
  const [newFolderError, setNewFolderError] = useState<string | null>(null);
  const seededRef = useRef((prefs.expanded?.length ?? 0) > 0);
  const draggingRef = useRef(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const markerRef = useRef(onTestMarker);
  markerRef.current = onTestMarker;

  const root = useMemo(
    () => buildFolderTree(entries, folders, { folderSort, folderReverse }),
    [entries, folders, folderSort, folderReverse],
  );
  const folderPaths = useMemo(() => collectFolderPaths(root), [root]);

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
    const prefsOut: TreePrefs = {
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
    };
    const timer = setTimeout(() => {
      localStorage.setItem(`iris.fileTree.${vaultRoot}`, JSON.stringify(prefsOut));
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
        fileToolbar: rect("[data-file-toolbar]"),
        closePane: rect('[data-action="close-pane"]'),
        eye: rect('[data-action="eye"]'),
        search: rect('[data-action="search"]'),
        fileSort: rect('[data-action="file-sort"]'),
        newNote: rect('[data-action="new-note"]'),
        tree: rect("[data-tree-scroll]"),
        divider: rect("[data-tree-divider]"),
        fileList: rect("[data-file-list]"),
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
  }, [filePaneOpen, currentFolder, entries.length, folders.length, selected, recursive]);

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
  const rows: Row[] = useMemo(
    () => [
      { kind: "folder" as const, node: treeRoot, depth: 0 },
      ...folderRows.map((r) => ({ kind: "folder" as const, node: r.node, depth: r.depth })),
      ...files.map((entry) => ({ kind: "file" as const, entry })),
    ],
    [treeRoot, folderRows, files],
  );

  const keyOf = (row: Row) =>
    row.kind === "folder" ? `f:${row.node.path}` : `d:${row.entry.rel_path}`;

  useEffect(() => {
    if (!searchOpen) return;
    mark("file_search_changed", {
      query,
      count: files.length,
      recursive,
      all: query.trim().toLowerCase().startsWith("all:"),
    });
  }, [searchOpen, query, files.length, recursive]);

  useEffect(() => {
    if (cursorKey && rows.some((r) => keyOf(r) === cursorKey)) return;
    setCursorKey(rows.length > 0 ? keyOf(rows[0]) : null);
  }, [rows, cursorKey]);

  useEffect(() => {
    const row = rows.find((r) => keyOf(r) === cursorKey);
    if (row && row.kind === "folder") setCurrentFolder(row.node.path);
  }, [rows, cursorKey]);

  const cursorIndex = rows.findIndex((r) => keyOf(r) === cursorKey);

  const toggle = (path: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const mark = (step: string, data?: Record<string, unknown>) =>
    onTestMarker?.(step, data);

  const setPaneOpen = (open: boolean) => {
    setFilePaneOpen(open);
    mark("file_pane_toggled", { open });
  };

  const openFolder = (path: string) => {
    setCurrentFolder(path);
    setPaneOpen(true);
    setCursorKey(`f:${path}`);
    mark("folder_selected", { path });
  };

  const actOn = (row: Row) => {
    if (row.kind === "folder") {
      openFolder(row.node.path);
      toggle(row.node.path);
      return;
    }
    setFilePaneOpen(true);
    if (row.entry.kind === "md") {
      setAttachment(null);
      onOpen(row.entry);
    } else {
      setAttachment(row.entry.rel_path);
      onSelectAttachment?.(row.entry.rel_path);
    }
  };

  const moveCursor = (delta: number) => {
    if (rows.length === 0) return;
    const next = Math.min(Math.max(cursorIndex + delta, 0), rows.length - 1);
    const row = rows[next];
    setCursorKey(keyOf(row));
    if (row.kind === "folder") setCurrentFolder(row.node.path);
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    const target = e.target as HTMLElement;
    if (target.closest("input, textarea, select, button, [role='menu']")) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      moveCursor(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      moveCursor(-1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      const row = rows[cursorIndex];
      if (row) actOn(row);
    }
  };

  const onDividerDown = (e: React.PointerEvent) => {
    e.preventDefault();
    draggingRef.current = true;
    const move = (ev: PointerEvent) => {
      if (!draggingRef.current || !wrapRef.current) return;
      const top = wrapRef.current.getBoundingClientRect().top;
      setSplit(Math.min(Math.max(ev.clientY - top, 80), wrapRef.current.clientHeight - 80));
    };
    const up = () => {
      draggingRef.current = false;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const expandAll = () => {
    setExpanded(new Set(folderPaths));
    mark("folders_bulk_toggled", { open: true, count: folderPaths.size });
  };
  const collapseAll = () => {
    setExpanded(new Set());
    mark("folders_bulk_toggled", { open: false, count: 0 });
  };


  const submitNewFolder = async () => {
    if (!onCreateFolder) return;
    const name = newFolderName.trim();
    if (!name) {
      setNewFolderError("文件夹名不能为空");
      return;
    }
    try {
      await onCreateFolder(currentFolder, name);
      setExpanded((prev) => new Set(prev).add(currentFolder));
      setNewFolderOpen(false);
      setNewFolderName("");
      setNewFolderError(null);
    } catch (error) {
      setNewFolderError(messageOf(error));
    }
  };

  return (
    <div className={styles.wrap} ref={wrapRef} tabIndex={0} onKeyDown={handleKeyDown}>
      {warnings.length > 0 && (
        <div className={styles.warnBox}>
          <button
            type="button"
            className={styles.warnToggle}
            onClick={() => setWarningsOpen((o) => !o)}
            aria-expanded={warningsOpen}
          >
            扫描警告（{warnings.length}）
          </button>
          {warningsOpen && (
            <ul className={styles.warnList}>
              {warnings.map((w, i) => (
                <li key={`${w.path}-${i}`}>
                  <span className={styles.warnKind}>{w.kind}</span>
                  <span className={styles.warnPath}>{w.path}</span>
                  <span className={styles.warnMsg}>{w.message}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}

      <div className={styles.explorer}>
        <div
          className={`${styles.folderPane} ${filePaneOpen ? "" : styles.folderPaneFull}`}
          style={filePaneOpen ? { height: split } : undefined}
        >
          <div className={styles.folderToolbar} data-folder-toolbar role="toolbar" aria-label="文件夹工具">
            <button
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
            </button>
            <button
              type="button"
              className={styles.toolButton}
              aria-label="文件夹排序"
              data-action="folder-sort"
              title="文件夹排序"
              aria-expanded={menu === "folder"}
              onClick={() => setMenu(menu === "folder" ? null : "folder")}
            >
              <SortIcon />
            </button>
            <button
              type="button"
              className={styles.toolButton}
              aria-label="全部折叠"
              data-action="collapse-all"
              title="全部折叠"
              onClick={collapseAll}
            >
              <ChevronsIcon up />
            </button>
            <button
              type="button"
              className={styles.toolButton}
              aria-label="全部展开"
              data-action="expand-all"
              title="全部展开"
              onClick={expandAll}
            >
              <ChevronsIcon up={false} />
            </button>
            {menu === "folder" && (
              <div className={styles.menu} role="menu" aria-label="文件夹排序">
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={folderSort === "name"}
                  onClick={() => {
                    setFolderSort("name");
                    mark("folder_sort_changed", { sort: "name", reverse: folderReverse });
                    setMenu(null);
                  }}
                >
                  名称 A–Z
                </button>
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={folderSort === "count"}
                  onClick={() => {
                    setFolderSort("count");
                    mark("folder_sort_changed", { sort: "count", reverse: folderReverse });
                    setMenu(null);
                  }}
                >
                  条目数优先
                </button>
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={folderReverse}
                  onClick={() => {
                    {
                      const next = !folderReverse;
                      setFolderReverse(next);
                      mark("folder_sort_changed", { sort: folderSort, reverse: next });
                    }
                    setMenu(null);
                  }}
                >
                  反向
                </button>
              </div>
            )}
          </div>

          <div className={styles.treeScroll} data-tree-scroll role="tree" aria-label="文件夹树">
            {focusRoot !== null && (
              <button
                type="button"
                className={styles.focusBack}
                onClick={() => {
                  setFocusRoot(null);
                  setCurrentFolder("");
                }}
              >
                ‹ 返回全部
              </button>
            )}
            <FolderRow
              label={treeRoot.name || rootName}
              count={treeRoot.mdCount + treeRoot.attachmentCount}
              depth={0}
              open
              selected={currentFolder === treeRoot.path}
              cursor={cursorKey === `f:${treeRoot.path}`}
              onClick={() => openFolder(treeRoot.path)}
              onDoubleClick={() => {
                if (treeRoot !== root) setFocusRoot(null);
              }}
            />
            {folderRows.map((r) => {
              const key = `f:${r.node.path}`;
              const open = expanded.has(r.node.path);
              return (
                <FolderRow
                  key={key}
                  label={r.node.name}
                  count={r.node.mdCount + r.node.attachmentCount}
                  depth={r.depth}
                  open={open}
                  selected={currentFolder === r.node.path}
                  cursor={cursorKey === key}
                  onClick={() => openFolder(r.node.path)}
                  onDoubleClick={() =>
                    setFocusRoot(focusRoot === r.node.path ? null : r.node.path)
                  }
                  onCaret={() => toggle(r.node.path)}
                />
              );
            })}
            {folderRows.length === 0 && treeRoot === root && (
              <p className={styles.empty}>还没有子文件夹。</p>
            )}
          </div>
        </div>

        {filePaneOpen && (
          <>
            <div
              className={styles.divider}
              data-tree-divider
              role="separator"
              aria-orientation="horizontal"
              onPointerDown={onDividerDown}
              title="拖动调整上下格高度"
            />
            <div className={styles.filePane}>
              <div className={styles.fileToolbar} data-file-toolbar role="toolbar" aria-label="文件工具">
                <button
                  type="button"
                  className={styles.toolButton}
                  aria-label="关闭文件面板"
              data-action="close-pane"
                  title="关闭文件面板"
                  onClick={() => setPaneOpen(false)}
                >
                  <CloseCircleIcon />
                </button>
                <span className={styles.toolbarGrow} />
                <button
                  type="button"
                  className={styles.toolButton}
                  aria-label={recursive ? "隐藏子文件夹文件" : "显示子文件夹文件"}
                  data-action="eye"
                  title={recursive ? "隐藏子文件夹文件" : "显示子文件夹文件"}
                  onClick={() => {
                  const next = !recursive;
                  setRecursive(next);
                  mark("file_view_changed", { recursive: next });
                }}
                >
                  <EyeIcon off={!recursive} />
                </button>
                <button
                  type="button"
                  className={styles.toolButton}
                  aria-label="搜索文件"
              data-action="search"
                  title="搜索文件"
                  aria-expanded={searchOpen}
                  onClick={() => {
                    setSearchOpen((v) => !v);
                    if (searchOpen) setQuery("");
                  }}
                >
                  <SearchIcon />
                </button>
                <button
                  type="button"
                  className={styles.toolButton}
                  aria-label="文件排序"
              data-action="file-sort"
                  title="文件排序"
                  aria-expanded={menu === "file"}
                  onClick={() => setMenu(menu === "file" ? null : "file")}
                >
                  <SortIcon />
                </button>
                <button
                  type="button"
                  className={styles.toolButton}
                  aria-label="新建笔记"
              data-action="new-note"
                  title="新建笔记"
                  onClick={() => onCreateDoc?.(currentFolder)}
                >
                  <PlusIcon />
                </button>
                {menu === "file" && (
                  <div className={styles.menu} role="menu" aria-label="文件排序">
                    <button
                      type="button"
                      role="menuitemradio"
                      aria-checked={fileSort === "name"}
                      onClick={() => {
                        setFileSort("name");
                        mark("file_sort_changed", { sort: "name", reverse: fileReverse });
                        setMenu(null);
                      }}
                    >
                      名称
                    </button>
                    <button
                      type="button"
                      role="menuitemradio"
                      aria-checked={fileSort === "size"}
                      onClick={() => {
                        setFileSort("size");
                        mark("file_sort_changed", { sort: "size", reverse: fileReverse });
                        setMenu(null);
                      }}
                    >
                      大小
                    </button>
                    <button
                      type="button"
                      role="menuitemradio"
                      aria-checked={fileSort === "mtime"}
                      onClick={() => {
                        setFileSort("mtime");
                        mark("file_sort_changed", { sort: "mtime", reverse: fileReverse });
                        setMenu(null);
                      }}
                    >
                      修改时间
                    </button>
                    <button
                      type="button"
                      role="menuitemcheckbox"
                      aria-checked={fileReverse}
                      onClick={() => {
                        {
                          const next = !fileReverse;
                          setFileReverse(next);
                          mark("file_sort_changed", { sort: fileSort, reverse: next });
                        }
                        setMenu(null);
                      }}
                    >
                      反向
                    </button>
                  </div>
                )}
              </div>
              {searchOpen && (
                <input
                  className={styles.searchInput}
                  aria-label="搜索文件"
                  placeholder="搜索文件名；all: 搜索全库"
                  autoFocus
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={(e) => {
                    e.stopPropagation();
                    if (e.key === "Escape") {
                      setQuery("");
                      setSearchOpen(false);
                    }
                  }}
                />
              )}
              <div className={styles.folderTitle} data-folder-title>
                {folderTitle(currentFolder, rootName)}
              </div>
              <div
                className={styles.fileList}
                data-file-list
                role="listbox"
                aria-label={`文件清单：${currentFolder || rootName}`}
              >
                {files.length === 0 ? (
                  <p className={styles.empty}>
                    {query ? "没有匹配的文件。" : "这个文件夹里还没有文件。"}
                  </p>
                ) : (
                  files.map((entry) => {
                    const key = `d:${entry.rel_path}`;
                    const isSel = selected === entry.rel_path;
                    const badge = fileBadge(entry);
                    return (
                      <div
                        key={key}
                        role="option"
                        aria-selected={isSel}
                        data-selected={isSel || cursorKey === key}
                        data-file-path={entry.rel_path}
                        className={
                          isSel
                            ? styles.selectedDoc
                            : cursorKey === key
                              ? styles.cursorDoc
                              : styles.doc
                        }
                        title={entry.rel_path}
                        onClick={() => {
                          setCursorKey(key);
                          if (entry.kind === "md") {
                            setAttachment(null);
                            onOpen(entry);
                          } else {
                            setAttachment(entry.rel_path);
                            onSelectAttachment?.(entry.rel_path);
                          }
                        }}
                      >
                        {badge ? (
                          <span className={styles.ext}>{badge}</span>
                        ) : (
                          <MdIcon />
                        )}
                        <span className={styles.fileName}>{fileTitle(entry.rel_path)}</span>
                      </div>
                    );
                  })
                )}
              </div>
              {attachment && (
                <div className={styles.assetBar} role="status">
                  只读附件 · {attachment}
                </div>
              )}
            </div>
          </>
        )}
      </div>

      {newFolderOpen && (
        <div className={styles.dialogBackdrop}>
          <div className={styles.dialog} role="dialog" aria-label="新建文件夹">
            <h2 className={styles.dialogTitle}>新建文件夹</h2>
            <p className={styles.dialogHint}>位置：{currentFolder || rootName}</p>
            <input
              className={styles.dialogInput}
              aria-label="文件夹名称"
              autoFocus
              value={newFolderName}
              onChange={(e) => setNewFolderName(e.target.value)}
              onKeyDown={(e) => {
                e.stopPropagation();
                if (e.key === "Escape") setNewFolderOpen(false);
                if (e.key === "Enter") void submitNewFolder();
              }}
            />
            {newFolderError && <p className={styles.dialogError}>{newFolderError}</p>}
            <div className={styles.dialogActions}>
              <button type="button" onClick={() => setNewFolderOpen(false)}>
                取消
              </button>
              <button type="button" onClick={() => void submitNewFolder()}>
                创建
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function FolderRow({
  label,
  count,
  depth,
  open,
  selected,
  cursor,
  onClick,
  onDoubleClick,
  onCaret,
}: {
  label: string;
  count: number;
  depth: number;
  open: boolean;
  selected: boolean;
  cursor: boolean;
  onClick: () => void;
  onDoubleClick: () => void;
  onCaret?: () => void;
}) {
  return (
    <div
      role="treeitem"
      aria-expanded={onCaret ? open : undefined}
      data-selected={selected || cursor}
      className={selected ? styles.cursorFolder : styles.folder}
      style={{ paddingLeft: depth * 14 + 6 }}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
    >
      {onCaret ? (
        <button
          type="button"
          className={styles.caret}
          aria-label={open ? "折叠" : "展开"}
          onClick={(e) => {
            e.stopPropagation();
            onCaret();
          }}
        >
          {open ? "▾" : "▸"}
        </button>
      ) : (
        <span className={styles.caretSpacer} />
      )}
      <FolderIcon open={open} />
      <span className={styles.folderLabel}>{label}</span>
      <span className={styles.count}>{count}</span>
    </div>
  );
}
