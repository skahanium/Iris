// 视图表格（M2 S3 只读 / S5 单元格编辑与行创建）：视图=笔记。
// 列宽/排序/折叠是视图本地状态（`.iris/view_state.json`，ADR-0014），不改视图文件。
// 单元格编辑走 property.set（活动缓冲协议），不进 CM6 撤销。

import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type {
  KeyboardEvent as ReactKeyboardEvent,
  PointerEvent as ReactPointerEvent,
} from "react";
import { errorText } from "../shared/errorText";
import { AlertIcon, ArrowDownIcon, ArrowUpIcon, PlusIcon } from "./icons";
import {
  setViewState,
  typesGet,
  viewNoteModel,
  viewQuery,
  viewStateGet,
} from "../ipc/commands";
import type { PropDef } from "../ipc/bindings/PropDef";
import type { RowOut } from "../ipc/bindings/RowOut";
import type { TypesSnapshot } from "../ipc/bindings/TypesSnapshot";
import type { ViewQueryResult } from "../ipc/bindings/ViewQueryResult";
import type { ViewSort } from "../ipc/bindings/ViewSort";
import type { ViewNoteModel } from "../ipc/bindings/ViewNoteModel";
import { CellEditor } from "./CellEditor";
import { BoardPane } from "./BoardPane";
import type { PropValue } from "./properties";
import { sortRows } from "./viewNote";
import styles from "./ViewPane.module.css";

export interface ViewPaneProps {
  docPath: string;
  /** 文档/索引/链接变化时递增，触发行集重查。 */
  refreshKey: number;
  onOpenDoc: (relPath: string) => void;
  /** 视图源码编辑入口（复用文档编辑器；S3 不做 DSL 编辑 UI）。 */
  onEditSource?: () => void;
  /**
   * 单元格/看板写回（property.set 活动缓冲协议）；返回是否成功。
   * `previous` 是写前的值，供上层提供单步撤销（spec §3.3）。
   */
  onCommitProperty?: (
    doc: string,
    key: string,
    value: PropValue | null,
    previous?: PropValue | null,
  ) => Promise<boolean>;
  /** 新建行（view.addRow）；成功后由上层刷新。 */
  onAddRow?: () => Promise<void>;
  /** note_ref 候选路径。 */
  docPaths?: string[];
  /**
   * 打开解析错误清单（v0.15.2 步骤 03 / debt C51）：复用状态栏浮层，不在视图里另造一份清单。
   * 缺省时提示条只给计数、不给入口——清单不可用时不能摆一个点了没反应的死控件。
   */
  onShowParseErrors?: () => void;
  onMarker?: (step: string, data?: unknown) => void;
}

const COLUMN_MIN = 60;
const COLUMN_MAX = 800;
const VIRTUAL_LABELS: Record<string, string> = {
  title: "标题",
  path: "路径",
  created: "创建",
  modified: "修改",
  backlinks: "反向链接",
  backlinks_count: "反链数",
};

function clampWidth(width: number): number {
  return Math.min(Math.max(Math.round(width), COLUMN_MIN), COLUMN_MAX);
}

function defaultWidth(field: string): number {
  switch (field) {
    case "title":
      return 220;
    case "authors":
      return 150;
    case "year":
    case "rating":
      return 72;
    case "status":
      return 88;
    case "tags":
      return 160;
    default:
      return 140;
  }
}

function labelsFromTypes(snapshot: TypesSnapshot): Record<string, string> {
  const out: Record<string, string> = {};
  for (const def of Object.values(snapshot.types)) {
    if (!def) continue;
    const keys = [
      ...def.property_order,
      ...Object.keys(def.properties).filter(
        (key) => !def.property_order.includes(key),
      ),
    ];
    for (const key of keys) {
      const label = def.properties[key]?.label;
      if (label && !out[key]) out[key] = label;
    }
  }
  for (const [key, label] of Object.entries(VIRTUAL_LABELS)) {
    out[key] ??= label;
  }
  return out;
}

/** 字段 → PropDef（单元格控件用；跨类型同名取先声明者）。 */
function defsFromTypes(snapshot: TypesSnapshot): Record<string, PropDef> {
  const out: Record<string, PropDef> = {};
  for (const def of Object.values(snapshot.types)) {
    if (!def) continue;
    for (const [key, prop] of Object.entries(def.properties)) {
      if (prop && !out[key]) out[key] = prop;
    }
  }
  return out;
}

function formatCell(value: unknown): string {
  if (value === null || value === undefined) return "—";
  if (Array.isArray(value)) {
    return value.length === 0 ? "—" : value.join("、");
  }
  if (typeof value === "boolean") return value ? "是" : "否";
  return String(value);
}

/**
 * 空值（null / undefined / 空数组）：渲染为占位破折号并弱化。
 * 「缺失 = 空」是视图查询的既有语义（spec §2.6），界面上它与真实值同色会让表格
 * 读起来像「有内容」—— 06 步把占位退到 --text-secondary（可读文本仍 ≥4.5:1）。
 */
function isEmptyCell(value: unknown): boolean {
  if (value === null || value === undefined) return true;
  if (Array.isArray(value)) return value.length === 0;
  return false;
}

function rectOf(el: Element | null) {
  if (!el) return null;
  const r = el.getBoundingClientRect();
  return { x: r.x, y: r.y, w: r.width, h: r.height };
}

export function ViewPane({
  docPath,
  refreshKey,
  onOpenDoc,
  onEditSource,
  onCommitProperty,
  onAddRow,
  docPaths,
  onShowParseErrors,
  onMarker,
}: ViewPaneProps) {
  const [result, setResult] = useState<ViewQueryResult | null>(null);
  const [note, setNote] = useState<ViewNoteModel | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [retry, setRetry] = useState(0);
  const [stateReady, setStateReady] = useState(false);
  const [labels, setLabels] = useState<Record<string, string>>({});
  const [defs, setDefs] = useState<Record<string, PropDef>>({});
  const [widths, setWidths] = useState<Record<string, number>>({});
  const [localSort, setLocalSort] = useState<ViewSort | null>(null);
  /** 查询摘要折叠态（`.iris` 本地状态，spec v0.29）；默认折叠。 */
  const [queryCollapsed, setQueryCollapsed] = useState(true);
  /** 正在编辑的单元格（S5）；null = 无编辑。 */
  const [editing, setEditing] = useState<{ path: string; field: string } | null>(
    null,
  );
  const [addingRow, setAddingRow] = useState(false);
  const [resizing, setResizing] = useState<{
    field: string;
    startX: number;
    startWidth: number;
    pointerId: number;
  } | null>(null);

  const widthsRef = useRef(widths);
  widthsRef.current = widths;
  const markerRef = useRef(onMarker);
  markerRef.current = onMarker;
  const containerRef = useRef<HTMLDivElement>(null);
  const seqRef = useRef(0);
  const resizeRef = useRef<{
    field: string;
    startX: number;
    startWidth: number;
    pointerId: number;
  } | null>(null);
  const saveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // 新建行需要 folder（落点）与 row_type（行类型，commands.md / ADR-0015）；
  // 两者任一缺失时内核会返回 INVALID_PARAMS，界面必须提前禁用并说明原因。
  const canAddRow = Boolean(onAddRow) && Boolean(result?.folder) && Boolean(result?.row_type);
  // 包一层 useMemo：`result?.columns ?? []` 每次渲染都产生新数组身份，会让下游
  // useMemo / useEffect 的依赖每次都失效（v0.4.1）。
  const columns = useMemo(() => result?.columns ?? [], [result]);

  // 查询：docPath/原文/外部失效信号变化时重查。查询语法错误由 result.errors 展示。
  useEffect(() => {
    const seq = ++seqRef.current;
    let cancelled = false;
    setLoading(true);
    setLoadError(null);
    const started = performance.now();
    void Promise.all([viewQuery(docPath), viewNoteModel(docPath)])
      .then(([value, model]) => {
        if (cancelled || seq !== seqRef.current) return;
        setResult(value);
        setNote(model);
        setLoading(false);
        markerRef.current?.("view_loaded", {
          path: docPath,
          name: value.name,
          layout: value.layout,
          columns: value.columns,
          rows: value.rows.length,
          errors: value.errors.length,
          truncated: value.truncated,
          ms: Math.round(performance.now() - started),
        });
      })
      .catch((error: unknown) => {
        if (cancelled || seq !== seqRef.current) return;
        setLoadError(errorText(error));
        setLoading(false);
        markerRef.current?.("view_load_error", {
          path: docPath,
          message: errorText(error),
        });
      });
    return () => {
      cancelled = true;
    };
  }, [docPath, refreshKey, retry]);

  // 本地状态与字段标签：视图路径变化时载入一次；查询刷新不重读。
  useEffect(() => {
    let cancelled = false;
    setStateReady(false);
    void viewStateGet()
      .then((store) => {
        if (cancelled) return;
        const entry = store.views[docPath];
        const saved: Record<string, number> = {};
        for (const [field, width] of Object.entries(entry?.columns ?? {})) {
          if (typeof width === "number" && Number.isFinite(width)) {
            saved[field] = width;
          }
        }
        setWidths(saved);
        widthsRef.current = saved;
        setLocalSort(entry?.sort ?? null);
        setQueryCollapsed(entry?.collapse?.query ?? true);
        setStateReady(true);
        markerRef.current?.("view_state_loaded", {
          path: docPath,
          columns: saved,
          sort: entry?.sort ?? null,
          collapse: entry?.collapse ?? null,
        });
      })
      .catch(() => {
        if (cancelled) return;
        setWidths({});
        widthsRef.current = {};
        setLocalSort(null);
        setQueryCollapsed(true);
        setStateReady(true);
        markerRef.current?.("view_state_load_failed", { path: docPath });
      });
    return () => {
      cancelled = true;
    };
  }, [docPath]);

  useEffect(() => {
    let cancelled = false;
    void typesGet()
      .then((snapshot) => {
        if (cancelled) return;
        setLabels(labelsFromTypes(snapshot));
        setDefs(defsFromTypes(snapshot));
      })
      .catch(() => {
        if (!cancelled) setLabels({ ...VIRTUAL_LABELS });
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(
    () => () => {
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    },
    [],
  );

  const labelOf = useCallback(
    (field: string) => labels[field] ?? field,
    [labels],
  );
  const widthOf = useCallback(
    (field: string) => clampWidth(widths[field] ?? defaultWidth(field)),
    [widths],
  );

  const effectiveSort =
    localSort && columns.includes(localSort.field) ? localSort : null;
  const rows = useMemo(
    () => sortRows(result?.rows ?? [], effectiveSort),
    [result, effectiveSort],
  );
  const numericColumns = useMemo(() => {
    const set = new Set<string>();
    for (const column of columns) {
      let hasNumber = false;
      let allNumeric = true;
      for (const row of result?.rows ?? []) {
        const value = row.fields[column];
        if (value === null || value === undefined) continue;
        if (typeof value === "number") hasNumber = true;
        else allNumeric = false;
      }
      if (hasNumber && allNumeric) set.add(column);
    }
    return set;
  }, [columns, result]);

  /** 一行摘要（与编辑器 `irisBlockDecor.irisSummary` 同口径）。 */
  const querySummary = useMemo(() => {
    const text = (note?.iris?.query ?? "")
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean)
      .join(" · ");
    if (!text) return "（空查询）";
    return text.length > 120 ? `${text.slice(0, 117)}…` : text;
  }, [note]);

  const displaySort = useMemo(() => {
    const map = new Map<string, "asc" | "desc">();
    if (effectiveSort) map.set(effectiveSort.field, effectiveSort.dir);
    else if (note) {
      for (const [field, desc] of note.sort) map.set(field, desc ? "desc" : "asc");
    }
    return map;
  }, [effectiveSort, note]);

  const saveState = useCallback(
    async (patch: {
      columns?: Record<string, number>;
      sort?: ViewSort | null;
      clearSort?: boolean;
      collapse?: { query: boolean };
    }) => {
      try {
        await setViewState(docPath, patch);
        markerRef.current?.("view_state_saved", {
          path: docPath,
          columns: patch.columns ?? null,
          sort: patch.sort ?? null,
          clearSort: patch.clearSort ?? false,
          collapse: patch.collapse ?? null,
        });
      } catch (error: unknown) {
        markerRef.current?.("view_state_save_error", {
          path: docPath,
          message: errorText(error),
        });
      }
    },
    [docPath],
  );

  /** 单元格写回（property.set 活动缓冲协议）；成功后关闭编辑器并重查。 */
  const commitCell = useCallback(
    async (path: string, field: string, value: PropValue | null): Promise<boolean> => {
      if (!onCommitProperty) return false;
      try {
        const previous =
          result?.rows.find((r) => r.path === path)?.fields[field] ?? null;
        const ok = await onCommitProperty(path, field, value, previous);
        if (ok) {
          setEditing(null);
          markerRef.current?.("view_cell_committed", { path, field, value });
          // 写后行集字段变化：触发上层 refreshKey 或本地重查
          setRetry((n) => n + 1);
        }
        return ok;
      } catch (error: unknown) {
        markerRef.current?.("view_cell_error", {
          path,
          field,
          message: errorText(error),
        });
        return false;
      }
    },
    [onCommitProperty, result],
  );

  const persistWidth = useCallback(
    (field: string, width: number) => {
      if (saveTimerRef.current) {
        clearTimeout(saveTimerRef.current);
        saveTimerRef.current = null;
      }
      const next = { ...widthsRef.current, [field]: clampWidth(width) };
      widthsRef.current = next;
      setWidths(next);
      void saveState({ columns: { [field]: next[field] } });
    },
    [saveState],
  );

  const changeWidth = useCallback(
    (field: string, width: number) => {
      const next = { ...widthsRef.current, [field]: clampWidth(width) };
      widthsRef.current = next;
      setWidths(next);
      if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
      saveTimerRef.current = setTimeout(() => {
        saveTimerRef.current = null;
        void saveState({ columns: { [field]: next[field] } });
      }, 250);
    },
    [saveState],
  );

  const beginResize = (
    event: ReactPointerEvent<HTMLDivElement>,
    field: string,
  ) => {
    event.preventDefault();
    event.stopPropagation();
    const start = {
      field,
      startX: event.clientX,
      startWidth: widthOf(field),
      pointerId: event.pointerId,
    };
    resizeRef.current = start;
    setResizing(start);
    event.currentTarget.setPointerCapture(event.pointerId);
    markerRef.current?.("view_resize_start", {
      path: docPath,
      field,
      width: start.startWidth,
    });
  };

  const moveResize = (event: ReactPointerEvent<HTMLDivElement>) => {
    const active = resizeRef.current;
    if (!active) return;
    const width = clampWidth(
      active.startWidth + (event.clientX - active.startX),
    );
    const next = { ...widthsRef.current, [active.field]: width };
    widthsRef.current = next;
    setWidths(next);
  };

  const finishResize = (event: ReactPointerEvent<HTMLDivElement>) => {
    const active = resizeRef.current;
    if (!active) return;
    resizeRef.current = null;
    setResizing(null);
    try {
      event.currentTarget.releasePointerCapture(event.pointerId);
    } catch {
      // 指针捕获已释放时忽略。
    }
    const width = widthsRef.current[active.field] ?? active.startWidth;
    markerRef.current?.("view_resize_end", {
      path: docPath,
      field: active.field,
      width,
    });
    void saveState({ columns: { [active.field]: width } });
  };

  const cancelResize = () => {
    const active = resizeRef.current;
    if (active) {
      const next = { ...widthsRef.current };
      delete next[active.field];
      if (active.startWidth !== defaultWidth(active.field)) {
        next[active.field] = active.startWidth;
      }
      widthsRef.current = next;
      setWidths(next);
      resizeRef.current = null;
    }
    setResizing(null);
  };

  useEffect(() => {
    if (!resizing) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        cancelResize();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [resizing]);

  const onResizerKey = (
    event: ReactKeyboardEvent<HTMLDivElement>,
    field: string,
  ) => {
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      event.preventDefault();
      changeWidth(field, widthOf(field) + (event.key === "ArrowRight" ? 8 : -8));
    } else if (event.key === "Home") {
      event.preventDefault();
      persistWidth(field, defaultWidth(field));
    }
  };

  const cycleSort = (field: string) => {
    const current = effectiveSort?.field === field ? effectiveSort.dir : null;
    let next: ViewSort | null;
    if (current === null) next = { field, dir: "asc" };
    else if (current === "asc") next = { field, dir: "desc" };
    else next = null;
    setLocalSort(next);
    markerRef.current?.("view_sorted", {
      path: docPath,
      field,
      dir: next?.dir ?? null,
    });
    void saveState({
      sort: next,
      clearSort: next === null,
    });
  };

  const headerRefs = useRef(new Map<string, HTMLTableCellElement>());
  const resizerRefs = useRef(new Map<string, HTMLDivElement>());
  const rowRefs = useRef(new Map<string, HTMLTableRowElement>());
  // P4-1：表格窗口化（spacer <tr> 模式）
  const [scrollTop, setScrollTop] = useState(0);
  const [containerH, setContainerH] = useState(0);
  const TABLE_ROW_H = 32; // --table-row-h token 值
  const OVERSCAN = 5;
  const visibleRange = useMemo(() => {
    if (containerH <= 0 || rows.length <= 30) {
      return { start: 0, end: rows.length };
    }
    const start = Math.max(0, Math.floor(scrollTop / TABLE_ROW_H) - OVERSCAN);
    const end = Math.min(
      rows.length,
      Math.ceil((scrollTop + containerH) / TABLE_ROW_H) + OVERSCAN,
    );
    return { start, end };
  }, [scrollTop, containerH, rows.length]);

  // P4-1：滚动追踪（rAF 节流）+ 容器高度测量
  const scrollRafRef = useRef(0);
  const handleTableScroll = useCallback(() => {
    if (scrollRafRef.current) return;
    scrollRafRef.current = requestAnimationFrame(() => {
      scrollRafRef.current = 0;
      const el = containerRef.current;
      if (!el) return;
      setScrollTop(el.scrollTop);
      setContainerH(el.clientHeight);
    });
  }, []);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    setContainerH(el.clientHeight);
    if (typeof ResizeObserver === "undefined") {
      const onResize = () => setContainerH(el.clientHeight);
      window.addEventListener("resize", onResize);
      return () => window.removeEventListener("resize", onResize);
    }
    const ro = new ResizeObserver(() => setContainerH(el.clientHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, [result]);

  // E1：输出表头/行/列宽几何；窗口尺寸变化时重测。
  useEffect(() => {
    if (!result || loading) return;
    const emit = () => {
      const headers = columns.map((field) => {
        const th = headerRefs.current.get(field) ?? null;
        return {
          field,
          header: rectOf(th),
          sort: rectOf(th?.querySelector("button") ?? null),
          resizer: rectOf(resizerRefs.current.get(field) ?? null),
        };
      });
      // P4-2：窗口化后 rowRefs 只含可见行——改用前 5 个数据行（按索引）查 Map，
      // 保持 E1 契约（geo.rows 按 path 查找）。未挂载的行 rectOf 返回 null。
      const rowItems = rows.slice(0, 5).map((row) => ({
        path: row.path,
        ...rectOf(rowRefs.current.get(row.path) ?? null),
      }));
      markerRef.current?.("view_geometry", {
        path: docPath,
        viewport: { w: window.innerWidth, h: window.innerHeight },
        table: rectOf(containerRef.current),
        scroll: containerRef.current
          ? {
              clientWidth: containerRef.current.clientWidth,
              scrollWidth: containerRef.current.scrollWidth,
              clientHeight: containerRef.current.clientHeight,
              scrollHeight: containerRef.current.scrollHeight,
            }
          : null,
        headers,
        rows: rowItems,
        rowCount: rows.length,
        columns,
        widths: Object.fromEntries(
          columns.map((field) => [field, widthOf(field)]),
        ),
        sort: effectiveSort,
      });
    };
    const frame = requestAnimationFrame(emit);
    const onResize = () => requestAnimationFrame(emit);
    window.addEventListener("resize", onResize);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", onResize);
    };
  }, [result, loading, resizing, rows, columns, effectiveSort, docPath, widthOf]);

  const name =
    result?.name ??
    docPath.split("/").pop()?.replace(/\.md$/, "") ??
    docPath;
  const queryErrors = result?.errors ?? [];
  const queryWarnings = result?.warnings ?? [];
  const totalWidth = columns.reduce((sum, field) => sum + widthOf(field), 0);

  return (
    <div
      className={styles.view}
      data-view-pane={docPath}
      data-resizing={resizing ? "true" : undefined}
      aria-busy={loading || !stateReady}
    >
      <div className={styles.toolbar}>
        <span className={styles.meta} data-testid="view-meta">
          {name} · {rows.length} 行
          {result?.truncated ? "（已截断）" : ""}
        </span>
        {note?.iris ? (
          <details
            className={styles.query}
            open={!queryCollapsed}
            onToggle={(event) => {
              const open = (event.target as HTMLDetailsElement).open;
              if (open === !queryCollapsed) return;
              setQueryCollapsed(!open);
              void saveState({ collapse: { query: !open } });
            }}
            data-testid="view-query-details"
          >
            <summary className={styles.querySummary} title={querySummary}>
              {querySummary}
            </summary>
            <pre className={styles.querySource}>{note.iris.query}</pre>
          </details>
        ) : (
          <span className={styles.querySummary}>
            {note?.errors.length ? "iris 查询块有误" : "缺少 iris 查询块"}
          </span>
        )}
        {onAddRow && result && !canAddRow && (
          <span className={styles.rowHint} data-view-row-hint>
            {result.folder
              ? "视图未声明行类型，无法新建行"
              : "视图未声明 folder，无法新建行"}
          </span>
        )}
        {onEditSource && (
          <button
            type="button"
            className={styles.sourceButton}
            onClick={onEditSource}
            data-view-edit-source
          >
            编辑源码
          </button>
        )}
        <button
          type="button"
          className={styles.newRow}
          disabled={!canAddRow || addingRow}
          title={
            canAddRow
              ? "按视图 folder 新建行"
              : !result?.folder
                ? "视图未声明 folder，无法新建行"
                : "视图未声明行类型（row_type 或 where 的 type =），无法新建行"
          }
          onClick={() => {
            if (!canAddRow || addingRow) return;
            setAddingRow(true);
            void onAddRow?.().finally(() => setAddingRow(false));
          }}
        >
          <PlusIcon />
          新建行
        </button>
      </div>

      {loadError && (
        <div className={styles.error} role="alert">
          <span>{loadError}</span>
          <button
            type="button"
            className={styles.retry}
            onClick={() => setRetry((n) => n + 1)}
          >
            重试
          </button>
        </div>
      )}
      {!loadError && queryErrors.length > 0 && (
        <div className={styles.error} role="alert">
          <div className={styles.errorTitle}>查询错误</div>
          {queryErrors.map((error) => (
            <div key={error}>{error}</div>
          ))}
        </div>
      )}
      {!loadError && queryErrors.length === 0 && queryWarnings.length > 0 && (
        <div className={styles.notice} role="status">
          {queryWarnings.map((warning) => (
            <div key={warning}>{warning}</div>
          ))}
        </div>
      )}
      {!loadError && result && result.excluded_parse_errors > 0 && (
        <div className={styles.excluded} role="status" data-view-excluded>
          <span
            title="这些笔记的 frontmatter 无法解析或文档读不出来，因此不进入任何视图；完整清单见状态栏「解析错误」"
          >
            {result.excluded_parse_errors} 篇笔记因解析失败未入集
          </span>
          {onShowParseErrors && (
            <button
              type="button"
              className={styles.excludedButton}
              onClick={onShowParseErrors}
              data-view-excluded-open
            >
              查看解析错误
            </button>
          )}
        </div>
      )}

      {result?.layout === "board" && result.group && rows.length > 0 && (
        <BoardPane
          rows={rows}
          groupField={result.group}
          groupDef={defs[result.group]}
          titleField={columns.includes("title") ? "title" : (columns[0] ?? "title")}
          metaFields={columns}
          onMoveRow={async (path, value) => {
            if (!onCommitProperty) return false;
            const previous =
              rows.find((r) => r.path === path)?.fields[result.group!] ?? null;
            const ok = await onCommitProperty(path, result.group!, value, previous);
            if (ok) setRetry((n) => n + 1);
            return ok;
          }}
          onOpenDoc={(path) => {
            markerRef.current?.("view_row_open", { path });
            onOpenDoc(path);
          }}
          onMarker={onMarker}
        />
      )}

      {!loadError && queryErrors.length === 0 && loading && !result && (
        <div className={styles.status} role="status">
          正在查询视图…
        </div>
      )}

      {!loadError &&
        queryErrors.length === 0 &&
        result &&
        rows.length === 0 && (
          <div className={styles.status} role="status">
            没有符合条件的笔记
          </div>
        )}

      {/* 看板有 group 时渲染 BoardPane；其余（table / 看板缺 group）走表格 */}
      {!loadError &&
        queryErrors.length === 0 &&
        rows.length > 0 &&
        !(result?.layout === "board" && result.group) && (
        <div className={styles.tableWrap} ref={containerRef} onScroll={handleTableScroll}>
          <table
            className={styles.table}
            style={{ minWidth: totalWidth > 0 ? totalWidth : undefined }}
          >
            <colgroup>
              {columns.map((field) => (
                <col key={field} style={{ width: widthOf(field) }} />
              ))}
            </colgroup>
            <thead>
              <tr>
                {columns.map((field) => {
                  const dir = displaySort.get(field);
                  const label = labelOf(field);
                  return (
                    <th
                      key={field}
                      ref={(el) => {
                        if (el) headerRefs.current.set(field, el);
                        else headerRefs.current.delete(field);
                      }}
                      className={styles.headerCell}
                      data-view-header={field}
                      aria-sort={
                        dir === "asc"
                          ? "ascending"
                          : dir === "desc"
                            ? "descending"
                            : "none"
                      }
                    >
                      <button
                        type="button"
                        className={styles.sortButton}
                        onClick={() => cycleSort(field)}
                        aria-label={`按「${label}」排序`}
                        title={`按「${label}」排序：升序 → 降序 → 文件顺序`}
                      >
                        <span>{label}</span>
                        {dir && (
                          <span className={styles.sortArrow} aria-hidden>
                            {dir === "asc" ? (
                              <ArrowUpIcon size={12} />
                            ) : (
                              <ArrowDownIcon size={12} />
                            )}
                          </span>
                        )}
                      </button>
                      <div
                        ref={(el) => {
                          if (el) resizerRefs.current.set(field, el);
                          else resizerRefs.current.delete(field);
                        }}
                        className={styles.resizer}
                        role="separator"
                        tabIndex={0}
                        aria-orientation="vertical"
                        aria-label={`调整「${label}」列宽`}
                        aria-valuemin={COLUMN_MIN}
                        aria-valuemax={COLUMN_MAX}
                        aria-valuenow={widthOf(field)}
                        data-view-resizer={field}
                        onPointerDown={(event) => beginResize(event, field)}
                        onPointerMove={moveResize}
                        onPointerUp={finishResize}
                        onPointerCancel={finishResize}
                        onDoubleClick={() =>
                          persistWidth(field, defaultWidth(field))
                        }
                        onKeyDown={(event) => onResizerKey(event, field)}
                      />
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              {/* P4-1：spacer <tr> 窗口化——上下补位撑起滚动高度 */}
              {visibleRange.start > 0 && (
                <tr aria-hidden="true" className={styles.spacerRow}>
                  <td colSpan={columns.length} style={{ height: visibleRange.start * TABLE_ROW_H, padding: 0, border: "none" }} />
                </tr>
              )}
              {rows.slice(visibleRange.start, visibleRange.end).map((row: RowOut) => (
                <tr
                  key={row.path}
                  ref={(el) => {
                    if (el) rowRefs.current.set(row.path, el);
                    else rowRefs.current.delete(row.path);
                  }}
                  className={styles.row}
                  data-view-row={row.path}
                  data-error={row.error ? "true" : undefined}
                  data-editing={
                    editing?.path === row.path ? "true" : undefined
                  }
                  tabIndex={0}
                  aria-label={`打开 ${formatCell(row.fields.title) === "—" ? row.path : formatCell(row.fields.title)}`}
                  onClick={(event) => {
                    const cell = (event.target as HTMLElement).closest("td");
                    const field = cell?.getAttribute("data-field") ?? "";
                    // 首列（身份列）点击 = 打开笔记；其余可编辑列 = 进编辑（spec §3.3）
                    const isIdentity = field === columns[0];
                    const editable =
                      !isIdentity &&
                      Boolean(onCommitProperty) &&
                      Boolean(defs[field]);
                    if (editable && cell) {
                      event.stopPropagation();
                      setEditing({ path: row.path, field });
                      markerRef.current?.("view_cell_edit", {
                        path: row.path,
                        field,
                      });
                      return;
                    }
                    markerRef.current?.("view_row_open", { path: row.path });
                    onOpenDoc(row.path);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") {
                      event.preventDefault();
                      markerRef.current?.("view_row_open", { path: row.path });
                      onOpenDoc(row.path);
                    }
                  }}
                >
                  {columns.map((field, index) => {
                    const isEditing =
                      editing?.path === row.path && editing.field === field;
                    const isIdentity = index === 0;
                    const editable =
                      !isIdentity &&
                      Boolean(onCommitProperty) &&
                      Boolean(defs[field]);
                    return (
                      <td
                        key={field}
                        data-field={field}
                        data-editable={editable ? "true" : undefined}
                        data-empty={
                          isEmptyCell(row.fields[field]) && !isEditing
                            ? "true"
                            : undefined
                        }
                        className={
                          numericColumns.has(field) ? styles.numeric : undefined
                        }
                        onClick={
                          editable
                            ? (e) => {
                                e.stopPropagation();
                                setEditing({ path: row.path, field });
                              }
                            : undefined
                        }
                      >
                        {isEditing && editable ? (
                          <CellEditor
                            value={(row.fields[field] ?? null) as PropValue}
                            def={defs[field]}
                            readOnly={false}
                            docPaths={docPaths ?? []}
                            onCommit={(value) =>
                              commitCell(row.path, field, value)
                            }
                            onCancel={() => setEditing(null)}
                          />
                        ) : (
                          <>
                            {formatCell(row.fields[field])}
                            {index === 0 && row.error && (
                              <span
                                className={styles.rowError}
                                title={row.error}
                                aria-label={row.error}
                              >
                                <AlertIcon size={12} />
                              </span>
                            )}
                          </>
                        )}
                      </td>
                    );
                  })}
                </tr>
              ))}
              {/* P4-1：底部 spacer */}
              {visibleRange.end < rows.length && (
                <tr aria-hidden="true" className={styles.spacerRow}>
                  <td colSpan={columns.length} style={{ height: (rows.length - visibleRange.end) * TABLE_ROW_H, padding: 0, border: "none" }} />
                </tr>
              )}
            </tbody>
          </table>
        </div>
      )}

      {note?.explanation && (
        <div className={styles.explanation}>{note.explanation}</div>
      )}
    </div>
  );
}
