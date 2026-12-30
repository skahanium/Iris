// 看板视图（M2 S5）：`layout: board` + `group` 分组渲染。
// 列序 = group 字段 options 声明序 + 尾部「未分组」（commands 冻结）；
// 卡片 = 行摘要（屏 8 基线）；拖拽换列 = 写回 group 属性 + 单步撤销（上层 toast）。
// 列宽 220px 固定（v1 不进本地状态）；≤880px 横向滚动、列不塌陷。
//
// v0.15.2 步骤 07：呈现打磨——列头是次要文字标签（与表格表头同一语言），
// 卡片分「标题 / 元信息」两层，空值元信息不占位；空列与「未分组」列有落区提示；
// 拖拽反馈改用中性虚线环 + 壳面压暗（朱砂唯一且克制，不用于状态）。
// 不改 group 语义、写回口径、键盘换列与列序。

import { useMemo, useRef, useState } from "react";
import type { DragEvent, KeyboardEvent as ReactKeyboardEvent } from "react";
import type { PropDef } from "../ipc/bindings/PropDef";
import type { RowOut } from "../ipc/bindings/RowOut";
import type { PropValue } from "./properties";
import styles from "./BoardPane.module.css";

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
const EMPTY_HINT = "拖到此处";
const UNGROUPED_HINT = "拖到此处移出分组";

function cellText(value: unknown): string {
  if (value === null || value === undefined) return "—";
  if (Array.isArray(value)) return value.length === 0 ? "—" : value.join("、");
  if (typeof value === "boolean") return value ? "是" : "否";
  return String(value);
}

/** 空值（null / undefined / 空串 / 空数组）在卡片元信息里不占位，也不挤占第二层。 */
function hasCellValue(value: unknown): boolean {
  if (value === null || value === undefined) return false;
  if (Array.isArray(value)) return value.length > 0;
  return String(value).trim() !== "";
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

  /** 卡片第二层字段（标题与分组值已经在标题 / 列位置上，不再重复）。 */
  const cardMetaFields = useMemo(
    () => metaFields.filter((f) => f !== groupField && f !== titleField),
    [metaFields, groupField, titleField],
  );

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
    <div className={styles.board} data-view-board={groupField} data-testid="view-board">
      {moveError ? (
        <div className={styles.moveError} role="alert">
          {moveError}
        </div>
      ) : null}
      <div className={styles.columns}>
        {columns.map((col, colIndex) => {
          const ungrouped = col.key === UNGROUPED;
          return (
            <div
              key={col.key}
              className={styles.column}
              data-board-column={col.key}
              data-ungrouped={ungrouped ? "true" : undefined}
              data-over={overColumn === col.key ? "true" : undefined}
              onDragOver={(e: DragEvent) => {
                e.preventDefault();
                if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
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
              <div className={styles.columnHead}>
                <span className={styles.columnTitle}>{col.key}</span>
                <span className={styles.columnCount}>{col.rows.length}</span>
              </div>
              {col.rows.length === 0 && (
                <div className={styles.emptyColumn} data-empty-hint="true">
                  {ungrouped ? UNGROUPED_HINT : EMPTY_HINT}
                </div>
              )}
              {col.rows.map((row) => {
                const meta = cardMetaFields.filter((f) =>
                  hasCellValue(row.fields[f]),
                );
                return (
                  <div
                    key={row.path}
                    className={styles.card}
                    data-board-card={row.path}
                    data-dragging={dragPath === row.path ? "true" : undefined}
                    data-busy={busyPath === row.path ? "true" : undefined}
                    draggable
                    tabIndex={0}
                    role="button"
                    aria-label={`打开 ${cellText(row.fields[titleField])}`}
                    onDragStart={(e) => {
                      setDragPath(row.path);
                      dragPathRef.current = row.path;
                      if (e.dataTransfer) {
                        e.dataTransfer.effectAllowed = "move";
                        e.dataTransfer.setData("text/plain", row.path);
                      }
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
                  >
                    <div className={styles.cardTitle} data-board-card-title="true">
                      {cellText(row.fields[titleField])}
                    </div>
                    {meta.length > 0 && (
                      <div className={styles.cardMeta} data-board-card-meta="true">
                        {meta.map((f) => (
                          <span key={f}>{cellText(row.fields[f])}</span>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          );
        })}
      </div>
    </div>
  );
}
