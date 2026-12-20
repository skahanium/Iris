// 表格组件的编辑命令层：TableAction 命令表、目标判定与单事务表块重写。
// 由 tableViews.ts 门面 re-export，对外路径不变。

import { type EditorState, type StateEffect } from "@codemirror/state";
import { type EditorView } from "@codemirror/view";

import { replacedRangesOf, type Span } from "./replacedRanges";
import { type TableBlockDialect } from "./dialect";
import { dialectField } from "./longformViews";
import { editorModelOf } from "./editorModel";
import {
  canDowngrade,
  deleteCol,
  deleteRow,
  hasMerges,
  htmlSubsetViolation,
  insertCol,
  insertRow,
  mergeCells,
  splitCell,
  toGfm,
  toHtml,
  type Grid,
} from "./tableGrid";
import {
  anchorOrigin,
  parseBlock,
  tablesField,
} from "./tableViewsRender";
import { setTableUi, tableUiField, type TableUi } from "./tableViewsUi";

// ==================== 编辑命令 ====================

export type TableAction =
  | { type: "mergeCells" }
  | { type: "splitCell" }
  | { type: "insertRow"; where: "above" | "below" }
  | { type: "deleteRow" }
  | { type: "insertCol"; where: "left" | "right" }
  | { type: "deleteCol" };

/** 命令 ID → 表格动作（commands.md M3 登记的 8 条）。 */
export const TABLE_COMMAND_ACTIONS: Record<string, TableAction> = {
  "table.mergeCells": { type: "mergeCells" },
  "table.splitCell": { type: "splitCell" },
  "table.insertRowAbove": { type: "insertRow", where: "above" },
  "table.insertRowBelow": { type: "insertRow", where: "below" },
  "table.deleteRow": { type: "deleteRow" },
  "table.insertColLeft": { type: "insertCol", where: "left" },
  "table.insertColRight": { type: "insertCol", where: "right" },
  "table.deleteCol": { type: "deleteCol" },
};

/** 最近一次 runTableAction 的失败原因（供宿主给出可执行提示）；成功或无特定原因时为 null。 */
let lastActionError: string | null = null;

/** 最近一次表格命令的失败原因（子集闸门等需要区别于「不在可编辑表格中」的场景）。 */
export function lastTableActionError(): string | null {
  return lastActionError;
}

/**
 * 光标是否落在可操作的表格上（widget 交互态或源码态光标在表块区间内）。
 * v0.10.2：命令面板用它把 `table.*` 标成 aria-disabled——此前这 8 条命令
 * 恒可点，点了只弹「不在可编辑表格中」，看起来像坏控件（debt C5 的入口侧）。
 *
 * v0.12.20 / A44：判据统一走 `selection.ranges`（与 `runTableAction` 同口径）；
 * 多光标下非主选区在表里时不得把命令置灰。
 */
export function hasTableTarget(state: EditorState): boolean {
  if (state.field(tableUiField, false)) return true;
  const raw = editorModelOf(state).raw;
  const bom = raw.charCodeAt(0) === 0xfeff ? 1 : 0;
  const ranges = state.selection.ranges;
  if (
    tablesReplacedRanges(state).some((tr) =>
      ranges.some((r) => r.from <= tr.to && r.to >= tr.from),
    )
  ) {
    return true;
  }
  // 光标在表块源码内时表块可能未被替换；runTableAction 仍可用，面板不得误禁用。
  const d = state.field(dialectField, false) ?? editorModelOf(state);
  return d.tableBlocks.some((b) => selectionRangeInBlock(state, b, bom) !== null);
}

/**
 * 首个落在表块内（含端点，与 `runTableAction` 的块判据同口径）的选区，doc 坐标。
 * 多光标下「非主选区在表里」也返回它——调用方不能再看 `selection.main`。
 */
function selectionRangeInBlock(
  state: EditorState,
  block: TableBlockDialect,
  bom: number,
): { from: number; to: number } | null {
  const from = block.from + bom;
  const to = block.to + bom;
  return state.selection.ranges.find((r) => r.from <= to && r.to >= from) ?? null;
}

/**
 * 执行表格命令：以单条事务重写表块区间（写入边界）。
 * 当前单元格取 UI 选区/活动格，或光标所在的单元格（源码态）。
 * 无可操作目标返回 false（不发事务）。
 */
export function runTableAction(view: EditorView, action: TableAction): boolean {
  lastActionError = null;
  const state = view.state;
  const raw = editorModelOf(state).raw;
  const bom = raw.charCodeAt(0) === 0xfeff ? 1 : 0;
  const at = (p: number) => p + bom;
  const d = state.field(dialectField);
  const ui = state.field(tableUiField);
  const block =
    d.tableBlocks.find(
      (b) => ui?.blockFrom === b.from || selectionRangeInBlock(state, b, bom) !== null,
    ) ?? null;
  if (!block) return false;
  // 子集闸门：结构合法但超出建模子集的 HTML 表，任何结构命令都会整块重写并静默丢弃
  // caption / colgroup / thead / tbody / 属性 / 单元格内联标签——spec §2.7 要求「丢表
  // 结构必须拒绝执行并保持原形态」。此前 fail-closed 只覆盖「结构残缺」。
  if (block.kind === "html") {
    const violation = htmlSubsetViolation(raw.slice(at(block.from), at(block.to)));
    if (violation) {
      lastActionError = `表格含组件不支持的构造（${violation}），改写会丢失内容；请切源码模式手动编辑`;
      return false;
    }
  }
  let grid: Grid;
  try {
    grid = parseBlock(block, raw, bom);
  } catch {
    return false; // 坏表 fail-closed：不改写
  }
  // A44：取首个落在表块内的 range 作为目标（非主选区进入表格时也按它解析单元格）。
  const targetRange = selectionRangeInBlock(state, block, bom) ?? state.selection.main;
  const target = resolveCell(grid, block, ui, targetRange.from, bom);
  if (!target) return false;

  const before = grid;
  let after: Grid;
  switch (action.type) {
    case "mergeCells": {
      const s = ui?.sel;
      if (!s || ui?.blockFrom !== block.from) return false; // 合并需要选区
      after = mergeCells(grid, s.r0, s.c0, s.r1, s.c1);
      break;
    }
    case "splitCell":
      after = splitCell(grid, target.r, target.c);
      break;
    case "insertRow":
      after = insertRow(grid, action.where === "above" ? target.r : target.r + 1);
      break;
    case "deleteRow":
      after = deleteRow(grid, target.r);
      break;
    case "insertCol":
      after = insertCol(grid, action.where === "left" ? target.c : target.c + 1);
      break;
    case "deleteCol":
      after = deleteCol(grid, target.c);
      break;
  }

  let text: string;
  try {
    text = serializeAfter(block.kind, before, after);
  } catch (e) {
    // 合并不丢：结果无法安全落盘 → 拒绝执行、保持原形态
    const reason = e instanceof Error ? e.message : String(e);
    lastActionError = `表格无法安全改写（${reason}）；请切源码模式手动编辑`;
    return false;
  }
  view.dispatch({
    changes: { from: at(block.from), to: at(block.to), insert: text },
    // 操作后光标留在表块内（可连续操作）；UI 选区清空
    selection: {
      anchor:
        at(block.from) +
        Math.max(0, Math.min(targetRange.from - at(block.from), text.length)),
    },
    effects: setTableUi.of(null),
  });
  return true;
}

/** 落盘形态（spec §2.7）：合并 → 升格 HTML；拆掉最后一个合并且可表达 → 降格 GFM。 */
function serializeAfter(kind: "gfm" | "html", before: Grid, after: Grid): string {
  const beforeM = hasMerges(before);
  const afterM = hasMerges(after);
  if (kind === "gfm" && afterM) return toHtml(after);
  if (kind === "html" && beforeM && !afterM && canDowngrade(after)) return toGfm(after);
  return kind === "gfm" ? toGfm(after) : toHtml(after);
}

/** 解析「当前单元格」：UI 选区/活动格优先，否则光标所在单元格（按内容区间）。 */
function resolveCell(
  grid: Grid,
  block: TableBlockDialect,
  ui: TableUi | null,
  cursor: number,
  bom = 0,
): { r: number; c: number } | null {
  if (ui && ui.blockFrom === block.from) {
    if (ui.sel) return { r: ui.sel.r0, c: ui.sel.c0 };
    if (ui.active) return ui.active;
  }
  // cursor 是 doc 坐标、block.from 是已剥 BOM 的 dialect 坐标，必须先对齐
  const at = cursor - block.from - bom;
  for (let r = 0; r < grid.rows; r++) {
    for (let c = 0; c < grid.cols; c++) {
      const a = grid.slot[r][c].anchor;
      if (a.from !== undefined && a.to !== undefined && at >= a.from && at <= a.to) {
        const [ar, ac] = anchorOrigin(grid, r, c);
        return { r: ar, c: ac };
      }
    }
  }
  return null;
}

// ==================== 测试钩子 ====================

/** 供测试/上层构造 UI 状态（真实交互走 widget DOM 事件）。 */
export function tableUiEffect(ui: TableUi | null): StateEffect<TableUi | null> {
  return setTableUi.of(ui);
}

export { tableUiField };

/** 本层当前**实际替换**的区间（v0.7.1 S3；供 markerHide / htmlBlocks 让位）。 */
export function tablesReplacedRanges(state: EditorState): Span[] {
  const v = state.field(tablesField, false);
  return v ? replacedRangesOf(v.deco, state.doc.length) : [];
}
