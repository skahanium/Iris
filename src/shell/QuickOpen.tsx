import { useEffect, useMemo, useRef, useState } from "react";
import type { DocMeta } from "../ipc/bindings/DocMeta";
import { fuzzyFilter } from "./fuzzy";
import { isImeComposing } from "../shared/ime";
import { Modal } from "./Modal";
import styles from "./QuickOpen.module.css";

export interface QuickOpenProps {
  docs: DocMeta[];
  /** 最近打开（相对路径，最新在前，内存记录） */
  recent: string[];
  onPick: (relPath: string) => void;
  onClose: () => void;
  /** 测试构建专用：查询变化到结果渲染的耗时。 */
  onMeasured?: (ms: number, count: number) => void;
}

/** ⌘P 快速打开（S4 §4.2）：模糊评分、前 50 条、命中高亮。 */
export function QuickOpen({
  docs,
  recent,
  onPick,
  onClose,
  onMeasured,
}: QuickOpenProps) {
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const measureStart = useRef(0);
  const lastQuery = useRef("");
  const composingRef = useRef(false);
  const compositionEndedAt = useRef(Number.NEGATIVE_INFINITY);

  const trimmed = query.trim();
  if (lastQuery.current !== trimmed) {
    lastQuery.current = trimmed;
    measureStart.current = performance.now();
  }
  const results = useMemo(() => {
    if (!trimmed) {
      // 空查询：最近打开在前，其余按列表序随后
      const recentRank = new Map(recent.map((r, i) => [r, i]));
      const ordered = [
        ...docs
          .filter((d) => recentRank.has(d.rel_path))
          .sort(
            (a, b) => (recentRank.get(a.rel_path) ?? 0) - (recentRank.get(b.rel_path) ?? 0),
          ),
        ...docs.filter((d) => !recentRank.has(d.rel_path)),
      ];
      return ordered.slice(0, 50).map((doc) => ({ item: doc, score: 0, indices: [] as number[] }));
    }
    return fuzzyFilter(trimmed, docs, (d) => d.rel_path.replace(/\.md$/, ""));
  }, [trimmed, docs, recent]);

  useEffect(() => setSelectedIndex(0), [query, docs]);
  useEffect(() => {
    if (!onMeasured || measureStart.current === 0) return;
    const ms = performance.now() - measureStart.current;
    measureStart.current = 0;
    onMeasured(ms, results.length);
  }, [results, onMeasured]);
  // 依赖必须含 results：改查询词时 selectedIndex 从 0→0 不触发重渲染，滚动位置
  // 停在旧处而当前选中项（第 0 项）可能完全在可视区之外。
  useEffect(() => {
    const el = listRef.current?.querySelector<HTMLElement>('[data-selected="true"]');
    el?.scrollIntoView?.({ block: "nearest" });
  }, [selectedIndex, results]);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (isImeComposing(e.nativeEvent, composingRef.current, compositionEndedAt.current)) {
      return;
    }
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setSelectedIndex((i) => Math.min(i + 1, Math.max(results.length - 1, 0)));
        break;
      case "ArrowUp":
        e.preventDefault();
        setSelectedIndex((i) => Math.max(i - 1, 0));
        break;
      case "Enter": {
        e.preventDefault();
        const hit = results[selectedIndex];
        if (hit) onPick(hit.item.rel_path);
        break;
      }
      case "Tab":
        e.preventDefault(); // Tab 无行为
        break;
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      variant="palette"
      labelledBy="quick-open-title"
      initialFocusRef={inputRef}
      testId="quickopen-backdrop"
    >
      <h2 id="quick-open-title" className={styles.srTitle}>
        快速打开
      </h2>
      <input
        ref={inputRef}
        className={styles.input}
        value={query}
        placeholder="输入文档名…"
        aria-label="快速打开过滤"
        aria-controls="quick-open-list"
        aria-activedescendant={
          results[selectedIndex]
            ? `quick-open-option-${results[selectedIndex].item.rel_path}`
            : undefined
        }
        aria-autocomplete="list"
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={handleKeyDown}
        onCompositionStart={() => {
          composingRef.current = true;
        }}
        onCompositionEnd={() => {
          composingRef.current = false;
          compositionEndedAt.current = performance.now();
        }}
      />
      <ul
        ref={listRef}
        id="quick-open-list"
        className={styles.list}
        role="listbox"
        aria-label="文档列表"
      >
        {results.map((r, i) => (
          <li
            key={r.item.rel_path}
            id={`quick-open-option-${r.item.rel_path}`}
            role="option"
            aria-selected={i === selectedIndex}
            data-selected={i === selectedIndex}
            className={i === selectedIndex ? styles.selected : styles.item}
            onMouseMove={(event) => {
              // 只有指针真的移动才接管选中（静止指针滑过新行会劫持键盘选中）
              if (event.movementX === 0 && event.movementY === 0) return;
              setSelectedIndex(i);
            }}
            onClick={() => onPick(r.item.rel_path)}
          >
            <span className={styles.title}>
              {renderHighlight(r.item.rel_path.replace(/\.md$/, ""), r.indices)}
            </span>
          </li>
        ))}
        {results.length === 0 && (
          <li className={styles.empty} role="presentation">
            没有匹配的文档。
          </li>
        )}
      </ul>
      <div className={styles.footer} aria-hidden="true">
        <span>↑↓ 选择</span>
        <span>⏎ 打开</span>
        <span>Esc 关闭</span>
      </div>
    </Modal>
  );
}

/** 按命中下标高亮候选串。 */
function renderHighlight(candidate: string, indices: number[]) {
  if (indices.length === 0) return candidate;
  const hit = new Set(indices);
  const nodes: Array<{ text: string; marked: boolean }> = [];
  let buf = "";
  let bufMarked = hit.has(0);
  for (let i = 0; i < candidate.length; i += 1) {
    const marked = hit.has(i);
    if (marked !== bufMarked && buf) {
      nodes.push({ text: buf, marked: bufMarked });
      buf = "";
    }
    bufMarked = marked;
    buf += candidate[i];
  }
  if (buf) nodes.push({ text: buf, marked: bufMarked });
  return nodes.map((n, i) =>
    n.marked ? (
      <mark key={i} className={styles.mark}>
        {n.text}
      </mark>
    ) : (
      n.text
    ),
  );
}
