import { useEffect, useMemo, useState } from "react";
import type { ScanWarning } from "../ipc/bindings/ScanWarning";
import type { DocMeta } from "../ipc/bindings/DocMeta";
import { buildTree, defaultExpanded, flattenTree } from "./tree";
import styles from "./FileTree.module.css";

export interface FileTreeProps {
  docs: DocMeta[];
  warnings: ScanWarning[];
  selected: string | null;
  onSelect: (relPath: string) => void;
}

export function FileTree({ docs, warnings, selected, onSelect }: FileTreeProps) {
  const root = useMemo(() => buildTree(docs), [docs]);
  const [expanded, setExpanded] = useState<Set<string>>(() => defaultExpanded(root));
  const [cursor, setCursor] = useState(0);
  const [warningsOpen, setWarningsOpen] = useState(false);

  const items = useMemo(() => flattenTree(root, expanded), [root, expanded]);

  // 折叠/数据变化后游标不越界
  useEffect(() => {
    setCursor((c) => Math.min(c, Math.max(items.length - 1, 0)));
  }, [items]);

  const toggle = (path: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const actOn = (index: number) => {
    const item = items[index];
    if (!item) return;
    if (item.kind === "folder") toggle(item.node.path);
    else onSelect(item.doc.rel_path);
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setCursor((c) => Math.min(c + 1, Math.max(items.length - 1, 0)));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setCursor((c) => Math.max(c - 1, 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      actOn(cursor);
    }
  };

  return (
    <div className={styles.wrap}>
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

      {docs.length === 0 ? (
        <div className={styles.empty}>这个文件夹里没有 Markdown 文档</div>
      ) : (
        <div
          className={styles.tree}
          role="tree"
          tabIndex={0}
          onKeyDown={handleKeyDown}
          aria-label="文件树"
        >
          {items.map((item, i) => {
            const isCursor = i === cursor;
            if (item.kind === "folder") {
              const open = expanded.has(item.node.path);
              return (
                <div
                  key={`f:${item.node.path}`}
                  role="treeitem"
                  aria-expanded={open}
                  data-selected={isCursor}
                  className={isCursor ? styles.cursorFolder : styles.folder}
                  style={{ paddingLeft: depthOf(item.node.path) * 14 + 8 }}
                  onClick={() => {
                    setCursor(i);
                    toggle(item.node.path);
                  }}
                >
                  <span className={styles.caret}>{open ? "▾" : "▸"}</span>
                  {item.node.name}
                </div>
              );
            }
            const sel = selected === item.doc.rel_path;
            return (
              <div
                key={`d:${item.doc.rel_path}`}
                role="treeitem"
                data-selected={sel || isCursor}
                className={
                  sel ? styles.selectedDoc : isCursor ? styles.cursorDoc : styles.doc
                }
                style={{ paddingLeft: depthOf(item.doc.rel_path) * 14 + 8 }}
                title={item.doc.rel_path}
                onClick={() => {
                  setCursor(i);
                  onSelect(item.doc.rel_path);
                }}
              >
                {item.doc.title}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

function depthOf(path: string): number {
  return path.split("/").length - 1;
}
