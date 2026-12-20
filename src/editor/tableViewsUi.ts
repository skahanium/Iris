// 表格组件的 UI 状态（widget 选区 / 活动单元格）：TableUi 的 StateEffect 与 StateField。
// 由 tableViews.ts 门面 re-export，对外路径不变。

import { StateEffect, StateField } from "@codemirror/state";

// ==================== UI 状态（widget 选区 / 活动单元格） ====================

export interface TableUi {
  /** 所属表块起点（doc 偏移） */
  blockFrom: number;
  /** 选区（网格坐标，含端点）；null = 未选 */
  sel: { r0: number; c0: number; r1: number; c1: number } | null;
  /** 最近点选的单元格（行列命令的「当前」） */
  active: { r: number; c: number } | null;
}

export const setTableUi = StateEffect.define<TableUi | null>();

const tableUiField = StateField.define<TableUi | null>({
  create: () => null,
  update: (value, tr) => {
    if (tr.docChanged) return null;
    for (const e of tr.effects) if (e.is(setTableUi)) return e.value;
    // 光标移动即离开 widget 交互（避免残留选区改错表）
    return tr.selection ? null : value;
  },
});

export { tableUiField };
