// 范围选区的呈现冻结（v0.15.0；spec §3.1「范围选区不展开沿途标记」、§3.5「块分隔」）。
//
// 背景（M-05 / M-06）：拖选跨过结构时，装饰层按 strict overlap 无差别展开沿途标记
// （`**` / 链接路径 / 列表标记列），折叠空行还会被撑成整行高——选区终点随之下移、
// 正文折行重排，复制一段文字引发整屏跳动。
//
// 判据：
// - **折叠光标**（`range.empty`）进入结构：照常展开（spec §3.1「显隐判据（折叠光标）」）；
// - **非空选区**：一律不按 strict overlap 展开；拖拽进行中连「完全落在单个行内结构内」
//   的选区也不展开，**拖拽结束后**仅当整个选区完整包含在单个**行内结构**区间内（含端点）
//   才展开该结构的标记；
// - 列表项标记列（`cm-ink-li-shown`）与折叠空行（`cm-ink-block-gap`）对非空选区一律不撤回 /
//   不展开。
//
// 拖拽状态存在 StateField 里（而不是模块级变量）：装饰层要在 `update` 里比较
// `tr.startState` / `tr.state` 决定是否重排，且测试可以脱离 DOM 事件直接 dispatch 效果。

import { StateEffect, StateField, type EditorState, type Extension } from "@codemirror/state";
import { EditorView, ViewPlugin } from "@codemirror/view";

/** 鼠标拖拽进行中（mousedown 已发生、mouseup / 失焦尚未发生）。 */
const setDragging = StateEffect.define<boolean>();

const draggingField = StateField.define<boolean>({
  create: () => false,
  update: (value, tr) => {
    let next = value;
    for (const effect of tr.effects) {
      if (effect.is(setDragging)) next = effect.value;
    }
    return next;
  },
});

/** 当前是否处于鼠标拖拽选择期间。字段未安装（极简测试组合）时恒为 false。 */
export function isDragging(state: EditorState): boolean {
  return state.field(draggingField, false) ?? false;
}

/** 供测试与程序化路径直接置位拖拽状态。 */
export const setDraggingEffect = setDragging;

/**
 * 非空选区是否应展开某个结构的标记：整个选区完整包含在**单个行内结构**区间内（含端点）
 * 且拖拽已结束。块级结构（标题 / 引用 / 列表项 / 围栏）一律不展开。
 */
export function rangeExpandsInline(
  state: EditorState,
  from: number,
  to: number,
  ownerFrom: number,
  ownerTo: number,
  ownerInline: boolean,
): boolean {
  if (!ownerInline || isDragging(state)) return false;
  return from >= ownerFrom && to <= ownerTo;
}

/**
 * 拖拽跟踪扩展：mousedown 置位、window mouseup / blur 复位。
 *
 * 复位挂在 window 上——拖选常常在编辑器之外松开鼠标，只听编辑器内的 mouseup 会把
 * 「拖拽中」永久留住（标记永久不展开）。两处 dispatch 都只带效果、不改文档与选区。
 */
export const selectionFreezeExtension: Extension = [
  draggingField,
  EditorView.domEventHandlers({
    mousedown: (_event, view) => {
      if (!isDragging(view.state)) view.dispatch({ effects: setDragging.of(true) });
      return false;
    },
  }),
  ViewPlugin.fromClass(
    class {
      private readonly release: () => void;
      constructor(view: EditorView) {
        this.release = () => {
          if (view.dom.isConnected && isDragging(view.state)) {
            view.dispatch({ effects: setDragging.of(false) });
          }
        };
        window.addEventListener("mouseup", this.release);
        window.addEventListener("blur", this.release);
      }
      destroy() {
        window.removeEventListener("mouseup", this.release);
        window.removeEventListener("blur", this.release);
      }
    },
  ),
];
