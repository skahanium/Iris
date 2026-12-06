// M1b S4：⌘⇧F 全库搜索。输入防抖、结果按块返回，点击/Enter 交给宿主打开定位。
// 查询语义由内核冻结：≥3 标量 FTS5，1–2 标量标 short_query；本组件不重写规则。

import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { SearchHit } from "../ipc/bindings/SearchHit";
import type { SearchRange } from "../ipc/bindings/SearchRange";
import { searchFullText } from "../ipc/commands";
import { isImeComposing } from "../shared/ime";
import { Modal } from "./Modal";
import styles from "./SearchPanel.module.css";

export interface SearchPanelProps {
  onPick: (hit: SearchHit) => void;
  onClose: () => void;
  onMarker?: (step: string, data?: Record<string, unknown>) => void;
}

type SearchState = "idle" | "loading" | "ready" | "error";

export function SearchPanel({ onPick, onClose, onMarker }: SearchPanelProps) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [state, setState] = useState<SearchState>("idle");
  const [error, setError] = useState("");
  const [selected, setSelected] = useState(0);
  /** 查询已变但结果尚未返回：保留上一轮渲染，禁止打开旧命中。 */
  const [stale, setStale] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const composingRef = useRef(false);
  const compositionEndedAt = useRef(Number.NEGATIVE_INFINITY);
  const markerRef = useRef(onMarker);
  markerRef.current = onMarker;

  const trimmed = query.trim();
  useEffect(() => {
    if (!trimmed) {
      setHits([]);
      setStale(false);
      setState("idle");
      setError("");
      return;
    }
    let alive = true;
    /*
     * 查询已变：**保留**上一轮结果继续渲染，只标记 stale。
     * 此前每次按键都 setHits([])，连续打字时列表反复「清空 → 150ms 空白 → 弹出」，
     * 视觉上持续闪烁。stale 期间 Enter / 点击不得打开旧命中——这才是当初清空的
     * 真实目的，用 stale 标记达成同样保证而不牺牲渲染连续性。
     */
    setStale(true);
    setSelected(0);
    setState("loading");
    setError("");
    const timer = setTimeout(() => {
      void searchFullText(trimmed)
        .then((rows) => {
          if (!alive) return;
          setHits(rows);
          setSelected(0);
          setStale(false);
          setState("ready");
          setError("");
          void markerRef.current?.("search_results", {
            query: trimmed,
            count: rows.length,
            short: rows.some((h) => h.short_query),
            paths: rows.map((h) => h.path),
            addresses: rows.map((h) => h.address),
          });
        })
        .catch((e: unknown) => {
          if (!alive) return;
          setHits([]);
          setStale(false);
          setState("error");
          setError((e as { message?: string })?.message ?? "搜索失败");
          void markerRef.current?.("search_error", {
            query: trimmed,
            message: (e as { message?: string })?.message ?? "",
          });
        });
    }, 150);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [trimmed]);

  useEffect(() => {
    setSelected((i) => Math.min(i, Math.max(hits.length - 1, 0)));
  }, [hits]);

  const keyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (isImeComposing(event.nativeEvent, composingRef.current, compositionEndedAt.current)) {
      return;
    }
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        setSelected((i) => Math.min(i + 1, Math.max(hits.length - 1, 0)));
        break;
      case "ArrowUp":
        event.preventDefault();
        setSelected((i) => Math.max(i - 1, 0));
        break;
      case "Enter": {
        event.preventDefault();
        if (stale) break;
        const hit = hits[selected];
        if (hit) {
          void markerRef.current?.("search_pick", {
            path: hit.path,
            address: hit.address,
          });
          onPick(hit);
        }
        break;
      }
      case "Tab":
        event.preventDefault();
        break;
    }
  };

  const shortHint = hits.some((h) => h.short_query);

  return (
    <Modal
      open
      onClose={onClose}
      variant="palette"
      labelledBy="search-panel-title"
      initialFocusRef={inputRef}
      testId="search-backdrop"
      className={styles.panel}
    >
      <h2 id="search-panel-title" className={styles.srTitle}>
        全库搜索
      </h2>
      <input
        ref={inputRef}
        className={styles.input}
        value={query}
        placeholder="搜索正文…"
        aria-label="全文搜索"
        aria-controls="search-panel-list"
        aria-activedescendant={
          hits[selected] ? `search-option-${selected}` : undefined
        }
        aria-autocomplete="list"
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={keyDown}
        onCompositionStart={() => {
          composingRef.current = true;
        }}
        onCompositionEnd={() => {
          composingRef.current = false;
          compositionEndedAt.current = performance.now();
        }}
      />
      <div className={styles.meta} role="status">
        {state === "loading" && "搜索中…"}
        {state === "ready" && trimmed && `${hits.length} 条结果`}
        {state === "ready" && hits.length >= 50 && "（仅显示前 50 条）"}
        {state === "ready" && shortHint && " · 短查询由字符扫描提供"}
        {state === "error" && <span className={styles.error}>{error}</span>}
        {state === "idle" && "输入关键词开始搜索"}
      </div>
      <ul
        id="search-panel-list"
        className={styles.list}
        role="listbox"
        aria-label="搜索结果"
        aria-busy={state === "loading"}
        data-stale={stale ? "true" : undefined}
      >
        {hits.map((hit, i) => (
          <li
            key={`${hit.path}\u0000${hit.address ?? ""}\u0000${i}`}
            id={`search-option-${i}`}
            role="option"
            aria-selected={i === selected}
            data-selected={i === selected}
            data-search-result
            className={i === selected ? styles.selected : styles.item}
            onMouseMove={(event) => {
              // 只有指针真的移动才接管选中（静止指针滑过新行会劫持键盘选中）
              if (event.movementX === 0 && event.movementY === 0) return;
              setSelected(i);
            }}
            onClick={() => {
              if (stale) return;
              void markerRef.current?.("search_pick", {
                path: hit.path,
                address: hit.address,
              });
              onPick(hit);
            }}
          >
            <div className={styles.rowHead}>
              <span className={styles.title}>{hit.title}</span>
              <span className={styles.path}>
                {hit.path}
                {hit.address ? ` · ${hit.address}` : " · 标题命中"}
              </span>
            </div>
            <p className={styles.snippet}>
              <HighlightedSnippet snippet={hit.snippet} ranges={hit.ranges} />
            </p>
          </li>
        ))}
        {trimmed && state === "ready" && hits.length === 0 && (
          <li className={styles.empty} role="presentation">
            没有匹配的结果。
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

function HighlightedSnippet({ snippet, ranges }: { snippet: string; ranges: SearchRange[] }) {
  const nodes = useMemo(() => {
    const sorted = [...ranges]
      .filter((r) => r.end > r.start)
      .sort((a, b) => a.start - b.start || a.end - b.end);
    const out: ReactNode[] = [];
    let pos = 0;
    sorted.forEach((range, i) => {
      const start = Math.max(pos, Math.min(range.start, snippet.length));
      const end = Math.max(start, Math.min(range.end, snippet.length));
      if (start > pos) out.push(snippet.slice(pos, start));
      if (end > start) {
        out.push(
          <mark key={`m${i}`} className={styles.mark}>
            {snippet.slice(start, end)}
          </mark>,
        );
      }
      pos = end;
    });
    if (pos < snippet.length) out.push(snippet.slice(pos));
    return out;
  }, [snippet, ranges]);
  return <>{nodes}</>;
}
