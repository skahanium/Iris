// 看板视图（M2 S5）：`layout: board` + `group` 分组渲染。
// 列序 = group 字段 options 声明序 + 尾部「未分组」（commands 冻结）；
// 卡片 = 行摘要（屏 8 基线）；拖拽换列 = 写回 group 属性 + 单步撤销（上层 toast）。
// 列宽 220px 固定（v1 不进本地状态）；≤880px 横向滚动、列不塌陷。

import { useMemo, useRef, useState } from "react";
import type { DragEvent, KeyboardEvent as ReactKeyboardEvent } from "react";
import type { PropDef } from "../ipc/bindings/PropDef";
import type { RowOut } from "../ipc/bindings/RowOut";
import type { PropValue } from "./properties";

export interface BoardPaneProps {
  rows: RowOut[];
  /** 分组字段名（视图 `group` 子句）。 */
  groupField: string;
  /** 分组字段定义（options 声明序）；缺失时按值出现序。 */
  groupDef: PropDef | undefined;
  /** 卡片标题字段（默认 title）。 */
  titleField: string;
  /** 卡片元信息字段（除标题/分组外的 columns）。 */
  metaFields: string[];
  /** 拖拽/键盘换列 → 写回 group 属性。 */
  onMoveRow: (path: string, value: PropValue | null) => Promise<boolean>;
  onOpenDoc: (relPath: string) => void;
  onMarker?: (step: string, data?: unknown) => void;
}

const UNGROUPED = "未分组";

function cellText(value: unknown): string {
  if (value === null || value === undefined) return "—";
  if (Array.isArray(value)) return value.length === 0 ? "—" : value.join("、");
  if (typeof value === "boolean") return value ? "是" : "否";
  return String(value);
}

function groupKeyOf(row: RowOut, field: string): string {
  const v = row.fields[field];
  if (v === null || v === undefined || v === "") return UNGROUPED;
  if (Array.isArray(v)) return v.length === 0 ? UNGROUPED : String(v[0]);
  return String(v);
}

export function BoardPane({
  rows,
  groupField,
  groupDef,
  titleField,
  metaFields,
  onMoveRow,
  onOpenDoc,
  onMarker,
}: BoardPaneProps) {
  const [dragPath, setDragPath] = useState<string | null>(null);
  const [overColumn, setOverColumn] = useState<string | null>(null);
  const [busyPath, setBusyPath] = useState<string | null>(null);
  // 写回失败必须有用户可见反馈（spec §3.3）；此前只落 onMarker，界面毫无反应。
  const [moveError, setMoveError] = useState<string | null>(null);
  const dragPathRef = useRef<string | null>(null);
  dragPathRef.current = dragPath;

  const columns = useMemo(() => {
    const present = new Map<string, RowOut[]>();
    for (const row of rows) {
      const key = groupKeyOf(row, groupField);
      const list = present.get(key) ?? [];
      list.push(row);
      present.set(key, list);
    }
    const ordered: { key: string; rows: RowOut[] }[] = [];
    const options = groupDef?.options ?? [];
    // 所有 options 都建列（空列显示「拖到此处」），列序 = 声明序
    for (const opt of options) {
      ordered.push({ key: opt, rows: present.get(opt) ?? [] });
    }
    // options 未覆盖的值（按出现序），最后是「未分组」
    for (const [key, list] of present) {
      if (options.includes(key) || key === UNGROUPED) continue;
      ordered.push({ key, rows: list });
    }
    if (present.has(UNGROUPED) || options.length === 0) {
      ordered.push({ key: UNGROUPED, rows: present.get(UNGROUPED) ?? [] });
    }
    return ordered;
  }, [rows, groupField, groupDef]);

  /**
   * 换列写回值（spec §3.3 / v0.31）：
   * - `select`：写目标值；「未分组」写 `null`（删键）。
   * - `multi_select`：**只移除把卡片放进当前列的那个成员**再加入目标值；
   *   「未分组」只移除该成员——绝不写 `null` 把整个列表删掉（静默丢数据）。
   */
  const nextValue = (row: RowOut, columnKey: string): PropValue | null => {
    const current = row.fields[groupField];
    if (!Array.isArray(current)) {
      return columnKey === UNGROUPED ? null : columnKey;
    }
    const from = groupKeyOf(row, groupField);
    const rest = current.filter(
      (v) => !(from !== UNGROUPED && String(v) === from),
    );
    if (columnKey === UNGROUPED) return rest as PropValue;
    if (rest.some((v) => String(v) === columnKey)) return rest as PropValue;
    return [...rest, columnKey] as PropValue;
  };

  const moveTo = async (row: RowOut, columnKey: string) => {
    const path = row.path;
    if (busyPath) return;
    setBusyPath(path);
    try {
      const value = nextValue(row, columnKey);
      const ok = await onMoveRow(path, value);
      onMarker?.("board_move", { path, column: columnKey, ok });
      setMoveError(ok ? null : "换列写入失败，卡片未移动");
    } finally {
      setBusyPath(null);
      setDragPath(null);
      setOverColumn(null);
    }
  };

  const onColumnKeyDown = (
    event: ReactKeyboardEvent<HTMLDivElement>,
    row: RowOut,
    colIndex: number,
  ) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const next = colIndex + (event.key === "ArrowRight" ? 1 : -1);
    if (next < 0 || next >= columns.length) return;
    void moveTo(row, columns[next].key);
  };

  return (
    <div data-view-board={groupField} data-testid="view-board">
      {moveError ? (
        <div role="alert" style={{ padding: "4px 8px", color: "var(--danger, #b33)" }}>
          {moveError}
        </div>
      ) : null}
      <div
        style={{
          display: "flex",
          gap: 12,
          overflowX: "auto",
          alignItems: "flex-start",
          paddingBottom: 8,
        }}
      >
        {columns.map((col, colIndex) => (
          <div
            key={col.key}
            data-board-column={col.key}
            style={{
              width: 220,
              minWidth: 220,
              flex: "0 0 220px",
              border: "1px solid var(--hairline, #ddd)",
              borderRadius: "var(--radius-md, 6px)",
              background: "var(--shell, #fafafa)",
              display: "flex",
              flexDirection: "column",
              gap: 8,
              padding: 8,
              minHeight: 120,
              outline:
                overColumn === col.key
                  ? "2px dashed var(--accent, #c23)"
                  : undefined,
            }}
            onDragOver={(e: DragEvent) => {
              e.preventDefault();
              setOverColumn(col.key);
            }}
            onDragLeave={() => {
              setOverColumn((c) => (c === col.key ? null : c));
            }}
            onDrop={(e: DragEvent) => {
              e.preventDefault();
              const path = dragPathRef.current;
              const row = path ? rows.find((r) => r.path === path) : undefined;
              if (row) void moveTo(row, col.key);
            }}
          >
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "baseline",
                fontSize: 12,
                fontWeight: 600,
                padding: "2px 4px",
              }}
            >
              <span>{col.key}</span>
              <span style={{ color: "var(--muted, #777)" }}>{col.rows.length}</span>
            </div>
            {col.rows.length === 0 && (
              <div
                style={{
                  color: "var(--muted, #888)",
                  fontSize: 11,
                  textAlign: "center",
                  padding: "12px 4px",
                }}
              >
                拖到此处
              </div>
            )}
            {col.rows.map((row) => (
              <div
                key={row.path}
                data-board-card={row.path}
                draggable
                tabIndex={0}
                role="button"
                aria-label={`打开 ${cellText(row.fields[titleField])}`}
                onDragStart={() => {
                  setDragPath(row.path);
                  dragPathRef.current = row.path;
                }}
                onDragEnd={() => {
                  setDragPath(null);
                  setOverColumn(null);
                }}
                onClick={() => onOpenDoc(row.path)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    onOpenDoc(row.path);
                  } else {
                    onColumnKeyDown(e, row, colIndex);
                  }
                }}
                style={{
                  border: "1px solid var(--hairline, #ddd)",
                  borderRadius: "var(--radius-md, 6px)",
                  padding: "10px 12px",
                  background: "var(--paper, #fff)",
                  cursor: "grab",
                  outline:
                    dragPath === row.path
                      ? "2px dashed var(--accent, #c23)"
                      : undefined,
                  opacity: busyPath === row.path ? 0.6 : 1,
                }}
              >
                <div style={{ fontSize: 12.5, fontWeight: 500 }}>
                  {cellText(row.fields[titleField])}
                </div>
                <div
                  style={{
                    fontSize: 11,
                    color: "var(--muted, #777)",
                    marginTop: 4,
                    display: "flex",
                    flexWrap: "wrap",
                    gap: 6,
                  }}
                >
                  {metaFields
                    .filter((f) => f !== groupField && f !== titleField)
                    .map((f) => (
                      <span key={f}>{cellText(row.fields[f])}</span>
                    ))}
                </div>
              </div>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}
