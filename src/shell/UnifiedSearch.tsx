// 统一搜索浮层（v0.11.19，ADR-0038）：⌘P / ⌘⇧F / 侧栏搜索入口共用的**单一**搜索面。
// 此前是三面各自为政：⌘P 快速打开（文件名模糊）、⌘⇧F 全库检索（正文）、侧栏行内筛选
// （all:/tag:/-/~ 迷你语法）。现在单输入框 + 同屏分区：
//   · 文档区——文件名按词模糊匹配（空白拆词、各词 AND、`-词` 排除），空查询显示最近打开；
//     含 `all:` / `tag:` 的查询改走文件树的匹配语义；
//   · 内容区——`search_full_text`，输入防抖、结果按块返回，点击/Enter 交给宿主打开定位。
// ↑↓ 是跨两区的统一游标。游标有「家」：⌘P 在文档区首行，⌘⇧F 在内容区首条，改写查询即回家。
// 查询语义由内核冻结：≥3 标量 FTS5，1–2 标量标 short_query；本组件不重写规则。

import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { DocMeta } from "../ipc/bindings/DocMeta";
import type { FileEntry } from "../ipc/bindings/FileEntry";
import type { SearchHit } from "../ipc/bindings/SearchHit";
import type { SearchRange } from "../ipc/bindings/SearchRange";
import { searchFullText } from "../ipc/commands";
import { isImeComposing } from "../shared/ime";
import { fuzzyFilterTerms } from "./fuzzy";
import { Modal } from "./Modal";
import { filesInFolder, parseSearchQuery } from "./tree";
import styles from "./UnifiedSearch.module.css";

export interface UnifiedSearchProps {
  /** 已入索引库的文档：文档区的模糊匹配候选，空查询时按最近打开排序。 */
  docs: DocMeta[];
  /** 文件清单（md + 附件）；文档区只取 md，供 `tag:` 等筛选语法按 tags 过滤。 */
  entries: FileEntry[];
  /** 最近打开（相对路径，最新在前，内存记录） */
  recent: string[];
  /** `"content"`：打开后游标落在内容区（⌘⇧F 别名的锚定）。 */
  anchor?: "content";
  onPickDoc: (relPath: string) => void;
  onPickHit: (hit: SearchHit) => void;
  onClose: () => void;
  /** 测试构建专用：查询变化到文档区结果渲染的耗时。 */
  onMeasured?: (ms: number, count: number) => void;
  /** 测试构建专用：内容搜索的阶段标记。 */
  onMarker?: (step: string, data?: Record<string, unknown>) => void;
}

interface DocRow {
  relPath: string;
  /** 模糊命中下标（针对去扩展名的全路径）；筛选语法分支不高亮。 */
  indices: number[];
}

type ContentState = "idle" | "loading" | "ready" | "error";

/** 文档候选统一显示为去扩展名的全路径（文件夹段是同名笔记的区分依据）。 */
function docLabel(relPath: string): string {
  return relPath.replace(/\.md$/, "");
}

export function UnifiedSearch({
  docs,
  entries,
  recent,
  anchor,
  onPickDoc,
  onPickHit,
  onClose,
  onMeasured,
  onMarker,
}: UnifiedSearchProps) {
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [contentState, setContentState] = useState<ContentState>("idle");
  const [error, setError] = useState("");
  /** 查询已变但结果尚未返回：保留上一轮渲染，禁止打开旧命中。 */
  const [stale, setStale] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const docListRef = useRef<HTMLUListElement>(null);
  const hitListRef = useRef<HTMLUListElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const measureStart = useRef(0);
  const lastQuery = useRef("");
  const composingRef = useRef(false);
  const compositionEndedAt = useRef(Number.NEGATIVE_INFINITY);
  const markerRef = useRef(onMarker);
  markerRef.current = onMarker;

  const trimmed = query.trim();
  if (lastQuery.current !== trimmed) {
    lastQuery.current = trimmed;
    measureStart.current = performance.now();
  }
  const parsed = useMemo(() => parseSearchQuery(trimmed), [trimmed]);
  /*
   * 只有 `all:` / `tag:` 需要文件清单（tags 在 FileEntry 上），走文件树的匹配语义。
   * 其余查询走按词模糊匹配：原筛选框「按空白拆词、各词 AND、`-词` 排除、`~词` 子序列」
   * 的语义都在（子序列匹配是子串与子序列的超集），并保留相关度排序与命中高亮。
   * 此前 `-` / `~` 也被送进文件树语义，普通多词查询则整串交给 fuzzyFilter——空格被当成
   * 要逐字命中的字符，`知识 图谱` 搜不到「知识图谱」，与 spec「迷你语法原样并入」相悖。
   */
  const useSyntax = parsed.all || parsed.tags.length > 0;

  const docRows = useMemo<DocRow[]>(() => {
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
      return ordered.slice(0, 50).map((doc) => ({ relPath: doc.rel_path, indices: [] }));
    }
    if (useSyntax) {
      // `all:` / `tag:`：沿用文件树的匹配语义。统一搜索不绑定文件夹——
      // 空文件夹 + recursive 即全库；查询原样传入，不改写成 `all:` 前缀。
      return filesInFolder(entries, "", { recursive: true, query: trimmed, sort: "name" })
        .filter((entry) => entry.kind === "md")
        .slice(0, 50)
        .map((entry) => ({ relPath: entry.rel_path, indices: [] }));
    }
    return fuzzyFilterTerms(
      parsed.terms.filter((t) => !t.neg).map((t) => t.raw),
      parsed.terms.filter((t) => t.neg).map((t) => t.raw),
      docs,
      (d) => docLabel(d.rel_path),
    ).map((r) => ({ relPath: r.item.rel_path, indices: r.indices }));
  }, [trimmed, docs, recent, entries, useSyntax, parsed.terms]);

  /**
   * 内容区只收自由词：剔除 `tag:` 段、`all:` 前缀与 `-` 取反词——FTS5 不认这套语法
   * （`tag:x` 会被当成列过滤），纯语法查询（如只有 `tag:x`）时不发起内容搜索。
   */
  const contentQuery = useMemo(
    () =>
      parsed.terms
        .filter((t) => !t.neg)
        .map((t) => t.raw.replace(/^~/, ""))
        .filter(Boolean)
        .join(" "),
    [parsed],
  );

  useEffect(() => {
    if (!contentQuery) {
      setHits([]);
      setStale(false);
      setContentState("idle");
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
    setContentState("loading");
    setError("");
    const timer = setTimeout(() => {
      void searchFullText(contentQuery)
        .then((rows) => {
          if (!alive) return;
          setHits(rows);
          setStale(false);
          setContentState("ready");
          setError("");
          void markerRef.current?.("search_results", {
            query: contentQuery,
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
          setContentState("error");
          setError((e as { message?: string })?.message ?? "搜索失败");
          void markerRef.current?.("search_error", {
            query: contentQuery,
            message: (e as { message?: string })?.message ?? "",
          });
        });
    }, 150);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [contentQuery]);

  /*
   * 游标的「家」：⌘P 以文档区首行为家；⌘⇧F（anchor="content"）以内容区首条为家——
   * 内容区还没有行时先落在文档区首行。每次改写查询都回一次家；结果异步到达让家的
   * 位置变了（内容区从无到有 / 从有到无），也跟着落位。
   *
   * 此前是「每次查询变化重置到文档区 + 锚定只消费一次」：⌘⇧F 之后只要再改一个字
   * （或中文输入法组词途中有一次查询返回了结果），游标就退回文档区不再回来，回车
   * 打开的成了文档名匹配。
   *
   * 用户已显式移动游标（方向键 / 指针，见 movedRef）则不抢：家的位置变了也不动。
   */
  const contentHome = anchor === "content";
  const homeIndex = contentHome && hits.length > 0 ? docRows.length : 0;
  /** 当前查询内用户是否已显式移动过游标；改写查询时清零。 */
  const movedRef = useRef(false);
  const movedQuery = useRef(trimmed);
  // 内容结果异步到达**不重置**游标（否则打字时选中项会从文档区跳走），只夹紧到不越界。
  const flatCount = docRows.length + hits.length;
  useEffect(() => {
    setSelectedIndex((i) => Math.min(i, Math.max(flatCount - 1, 0)));
  }, [flatCount]);
  // 回家：查询变了（先清「用户移动过」），或家的位置变了（内容区从无到有 / 从有到无）。
  // 声明在夹紧 effect 之后——同一次提交里两者的更新按声明序入队，回家盖过夹紧。
  useEffect(() => {
    if (movedQuery.current !== trimmed) {
      movedQuery.current = trimmed;
      movedRef.current = false;
    }
    if (!movedRef.current) setSelectedIndex(homeIndex);
  }, [trimmed, homeIndex]);
  useEffect(() => {
    // 依赖必须含 docRows / hits：改查询词时 selectedIndex 从 0→0 不触发重渲染，滚动位置
    // 停在旧处而当前选中项（第 0 项）可能完全在可视区之外。
    const el =
      docListRef.current?.querySelector<HTMLElement>('[data-selected="true"]') ??
      hitListRef.current?.querySelector<HTMLElement>('[data-selected="true"]');
    el?.scrollIntoView?.({ block: "nearest" });
  }, [selectedIndex, docRows, hits]);
  useEffect(() => {
    if (!onMeasured || measureStart.current === 0) return;
    const ms = performance.now() - measureStart.current;
    measureStart.current = 0;
    onMeasured(ms, docRows.length);
  }, [docRows, onMeasured]);
  // ⌘⇧F 锚定：打开时把内容区滚入视野（组件每次打开重新挂载，anchor 挂载期内不变）。
  useEffect(() => {
    if (anchor === "content") contentRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [anchor]);

  const selectedDocIndex = selectedIndex < docRows.length ? selectedIndex : -1;
  const selectedHitIndex = selectedIndex - docRows.length;
  const activeId =
    selectedDocIndex >= 0
      ? `unified-doc-${selectedDocIndex}`
      : hits[selectedHitIndex]
        ? `unified-hit-${selectedHitIndex}`
        : undefined;
  const shortHint = hits.some((h) => h.short_query);

  const openSelected = () => {
    if (selectedDocIndex >= 0) {
      const row = docRows[selectedDocIndex];
      if (row) onPickDoc(row.relPath);
      return;
    }
    if (stale) return;
    const hit = hits[selectedHitIndex];
    if (hit) {
      void markerRef.current?.("search_pick", {
        path: hit.path,
        address: hit.address,
      });
      onPickHit(hit);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (isImeComposing(e.nativeEvent, composingRef.current, compositionEndedAt.current)) {
      return;
    }
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        if (selectedIndex < flatCount - 1) movedRef.current = true;
        setSelectedIndex((i) => Math.min(i + 1, Math.max(flatCount - 1, 0)));
        break;
      case "ArrowUp":
        e.preventDefault();
        // 顶上按 ↑ 游标没动，不算「用户移动过」——否则之后到达的内容结果无法落位
        if (selectedIndex > 0) movedRef.current = true;
        setSelectedIndex((i) => Math.max(i - 1, 0));
        break;
      case "Enter":
        e.preventDefault();
        openSelected();
        break;
      case "Tab":
        e.preventDefault(); // Tab 无行为
        break;
    }
  };

  /*
   * 内容区状态文案。idle 且已有自由词 = effect 尚未把它标成 loading 的那一拍，
   * 直接显示「搜索中…」，避免首次击键闪一下「无内容查询词」。
   */
  const contentStatus = (() => {
    if (contentState === "loading") return "搜索中…";
    if (contentState === "error") return null;
    if (contentState === "ready") {
      const parts = [`${hits.length} 条`];
      if (hits.length >= 50) parts.push("（仅显示前 50 条）");
      if (shortHint) parts.push("· 短查询由字符扫描提供");
      return parts.join(" ");
    }
    if (!trimmed) return "输入关键词开始搜索";
    return contentQuery ? "搜索中…" : "无内容查询词";
  })();

  return (
    <Modal
      open
      onClose={onClose}
      variant="palette"
      labelledBy="unified-search-title"
      initialFocusRef={inputRef}
      testId="unified-search-backdrop"
      className={styles.panel}
    >
      <h2 id="unified-search-title" className={styles.srTitle}>
        搜索笔记与内容
      </h2>
      <input
        ref={inputRef}
        className={styles.input}
        value={query}
        placeholder="搜索笔记与内容…"
        role="combobox"
        aria-label="搜索笔记与内容"
        aria-expanded="true"
        aria-autocomplete="list"
        aria-controls="unified-doc-list unified-hit-list"
        aria-activedescendant={activeId}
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

      <div className={styles.section}>
        <div className={styles.sectionHead}>
          <span>文档</span>
          <span className={styles.sectionMeta}>
            {docRows.length >= 50 ? "前 50 篇" : `${docRows.length} 篇`}
          </span>
        </div>
        <ul
          ref={docListRef}
          id="unified-doc-list"
          className={styles.list}
          role="listbox"
          aria-label="文档"
        >
          {docRows.map((row, i) => (
            <li
              key={row.relPath}
              id={`unified-doc-${i}`}
              role="option"
              aria-selected={i === selectedDocIndex}
              data-selected={i === selectedDocIndex}
              className={i === selectedDocIndex ? styles.selected : styles.item}
              onMouseMove={(event) => {
                // 只有指针真的移动才接管选中（静止指针滑过新行会劫持键盘选中）
                if (event.movementX === 0 && event.movementY === 0) return;
                movedRef.current = true;
                setSelectedIndex(i);
              }}
              onClick={() => onPickDoc(row.relPath)}
            >
              <span className={styles.title}>{renderHighlight(docLabel(row.relPath), row.indices)}</span>
            </li>
          ))}
          {trimmed && docRows.length === 0 && (
            <li className={styles.empty} role="presentation">
              没有匹配的文档。
            </li>
          )}
        </ul>
      </div>

      <div ref={contentRef} className={styles.section}>
        <div className={styles.sectionHead}>
          <span>内容</span>
          <span className={styles.sectionMeta} role="status">
            {contentState === "error" ? <span className={styles.error}>{error}</span> : contentStatus}
          </span>
        </div>
        <ul
          ref={hitListRef}
          id="unified-hit-list"
          className={styles.list}
          role="listbox"
          aria-label="内容搜索结果"
          aria-busy={contentState === "loading"}
          data-stale={stale ? "true" : undefined}
        >
          {hits.map((hit, i) => {
            const selected = i === selectedHitIndex;
            return (
              <li
                key={`${hit.path}\u0000${hit.address ?? ""}\u0000${i}`}
                id={`unified-hit-${i}`}
                role="option"
                aria-selected={selected}
                data-selected={selected}
                data-search-result
                className={selected ? styles.selected : styles.item}
                onMouseMove={(event) => {
                  // 只有指针真的移动才接管选中（静止指针滑过新行会劫持键盘选中）
                  if (event.movementX === 0 && event.movementY === 0) return;
                  movedRef.current = true;
                  setSelectedIndex(docRows.length + i);
                }}
                onClick={() => {
                  if (stale) return;
                  void markerRef.current?.("search_pick", {
                    path: hit.path,
                    address: hit.address,
                  });
                  onPickHit(hit);
                }}
              >
                <div className={styles.rowHead}>
                  <span className={styles.hitTitle}>{hit.title}</span>
                  <span className={styles.path}>
                    {hit.path}
                    {hit.address ? ` · ${hit.address}` : " · 标题命中"}
                  </span>
                </div>
                <p className={styles.snippet}>
                  <HighlightedSnippet snippet={hit.snippet} ranges={hit.ranges} />
                </p>
              </li>
            );
          })}
          {contentState === "ready" && hits.length === 0 && (
            <li className={styles.empty} role="presentation">
              没有匹配的内容。
            </li>
          )}
        </ul>
      </div>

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

/** 正文片段按 ranges 高亮；区间排序并夹到片段长度内，重叠部分不重复输出。 */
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
