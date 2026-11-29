// S5：双栏文件浏览器 —— 上格文件夹树（开/关两态图标、笔记数、子层引导线），
// 下格当前文件夹的文件清单（md 折角页图标 / 附件格式徽标）。
// 键盘导航语义与旧文件树一致：↑↓ 移动、Enter 折叠文件夹或打开文档。

import { useEffect, useMemo, useRef, useState } from "react";
import type { FileEntry } from "../ipc/bindings/FileEntry";
import type { ScanWarning } from "../ipc/bindings/ScanWarning";
import {
  buildFolderTree,
  fileBadge,
  filesInFolder,
  fileTitle,
  flattenFolders,
  type FolderNode,
} from "./tree";
import styles from "./FileTree.module.css";

export interface FileTreeProps {
  entries: FileEntry[];
  warnings: ScanWarning[];
  rootName: string;
  selected: string | null;
  onOpen: (entry: FileEntry) => void;
  /** 选中附件（只读，不打开内容）；宿主用于状态/证据。 */
  onSelectAttachment?: (relPath: string) => void;
}

type Row = { kind: "folder"; node: FolderNode; depth: number } | { kind: "file"; entry: FileEntry };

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

/** 双栏文件浏览器（设计屏 1）：文件夹树 + 当前文件夹清单。 */
export function FileTree({
  entries,
  warnings,
  rootName,
  selected,
  onOpen,
  onSelectAttachment,
}: FileTreeProps) {
  const root = useMemo(() => buildFolderTree(entries), [entries]);
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [currentFolder, setCurrentFolder] = useState("");
  const [focusRoot, setFocusRoot] = useState<string | null>(null);
  const [split, setSplit] = useState(() => 180);
  const [warningsOpen, setWarningsOpen] = useState(false);
  const [cursorKey, setCursorKey] = useState<string | null>(null);
  const [attachment, setAttachment] = useState<string | null>(null);
  const seededRef = useRef(false);
  const draggingRef = useRef(false);
  const wrapRef = useRef<HTMLDivElement>(null);

  // 首次清单出现时默认展开一级；后续刷新只剪除已消失路径，保留用户折叠状态。
  const folderPaths = useMemo(() => {
    const paths = new Set<string>();
    const visit = (node: FolderNode) => {
      for (const child of node.children) {
        paths.add(child.path);
        visit(child);
      }
    };
    visit(root);
    return paths;
  }, [root]);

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

  // 切换文档时清除附件只读条；附件文件被外部删除/移出白名单时也清除。
  useEffect(() => {
    setAttachment(null);
  }, [selected]);

  useEffect(() => {
    if (attachment && !entries.some((e) => e.rel_path === attachment)) {
      setAttachment(null);
    }
  }, [entries, attachment]);

  // 当前文件夹被外部删除/改名后回退到根，避免文件格停留在不存在的目录。
  useEffect(() => {
    if (currentFolder && !folderPaths.has(currentFolder)) {
      setCurrentFolder("");
    }
  }, [currentFolder, folderPaths]);

  const treeRoot: FolderNode =
    focusRoot === null
      ? root
      : findNode(root, focusRoot) ?? root;

  // 根行由 rows[0] 提供；其后代统一从深度 1 起（focus 模式同一口径）。
  const folderRows = useMemo(
    () => flattenFolders(treeRoot, expanded, 1),
    [treeRoot, expanded],
  );
  const files = useMemo(
    () => filesInFolder(entries, currentFolder),
    [entries, currentFolder],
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

  // 数据变化后按 key 恢复游标；恢复不到则钳位。游标落在文件夹上即成为当前文件夹。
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

  const actOn = (row: Row) => {
    if (row.kind === "folder") {
      toggle(row.node.path);
      return;
    }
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
    // 游标走到文件夹即成为当前文件夹（文件清单跟随，双栏浏览的键盘路径）。
    if (row.kind === "folder") setCurrentFolder(row.node.path);
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      moveCursor(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      moveCursor(-1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      const row = rows[cursorIndex];
      if (row) {
        if (row.kind === "folder") setCurrentFolder(row.node.path);
        actOn(row);
      }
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
        {/* 上格：文件夹树 */}
        <div
          className={styles.folderPane}
          style={{ height: split }}
          role="tree"
          aria-label="文件夹树"
        >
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
            onClick={() => {
              setCursorKey(`f:${treeRoot.path}`);
              setCurrentFolder(treeRoot.path);
            }}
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
                onClick={() => {
                  setCursorKey(key);
                  setCurrentFolder(r.node.path);
                }}
                onDoubleClick={() => setFocusRoot(focusRoot === r.node.path ? null : r.node.path)}
                onCaret={() => toggle(r.node.path)}
              />
            );
          })}
          {folderRows.length === 0 && treeRoot === root && (
            <p className={styles.empty}>还没有子文件夹。</p>
          )}
        </div>

        <div
          className={styles.divider}
          role="separator"
          aria-orientation="horizontal"
          onPointerDown={onDividerDown}
          title="拖动调整上下格高度"
        >
          ⌟
        </div>

        {/* 下格：当前文件夹文件清单 */}
        <div className={styles.filePane}>
          <div className={styles.fileToolbar}>
            <span className={styles.folderName}>
              {currentFolder === "" ? rootName : currentFolder}
            </span>
          </div>
          <div className={styles.fileList} role="listbox" aria-label="文件清单">
            {files.length === 0 ? (
              <p className={styles.empty}>这个文件夹里还没有文件。</p>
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
                    className={
                      isSel ? styles.selectedDoc : cursorKey === key ? styles.cursorDoc : styles.doc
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
      </div>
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

function findNode(node: FolderNode, path: string): FolderNode | null {
  if (node.path === path) return node;
  for (const child of node.children) {
    const hit = findNode(child, path);
    if (hit) return hit;
  }
  return null;
}
