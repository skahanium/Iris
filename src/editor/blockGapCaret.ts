// 块分隔光标守卫（v0.12.16；spec §3.5「块分隔」、ADR-0045 的「光标不会掉进看不见的行」）。
//
// 问题：折叠为零高的块分隔行**没有盒**，CM6 的垂直移动（`moveVertically`）按坐标走，
// 天然跳过它；但水平 / 词级移动（`moveByChar` / `moveByGroup`）与指针定位走**逻辑位置**，
// 会把光标放到这一行上 → `isBlockGapLine` 的「触碰即展开」随即把空行撑成整行高，
// 后续内容下移一行；实测还伴随 `drawSelection` 光标层滞后一帧（旧坐标 + 新坐标同时
// 可见时表现为两条竖线）。
//
// 为什么不直接用 `EditorView.atomicRanges`（实测，jsdom + CM6，`A\n\nB`）：
//   原子 = 分隔整体 [1,3]：移动修好了（1→3 / 3→1），但 `@codemirror/commands` 的
//   `deleteBy` 会把落在原子内的端点扩到原子边界 —— Backspace@3 / Delete@1 / 词删@3
//   全部把 `A\n\nB` 变成 `AB`（列表项、标题结构被破坏，且绕过 `mergeBlockBackward`
//   的 ID 仲裁）。要保删除语义就得再接管 7 个删除命令。
//   原子 = 两个相邻单换行 [1,2]+[2,3]：删除语义保住了，但空行位置正好是两个原子的
//   公共边界，`skipAtomicRanges` 只在**严格内部**外推 → 移动完全不跳。
// 所以这里用「纯选择集事务」守卫：只拦**不改文档**的事务，把落在可折叠分隔行上的
// **折叠光标**推到行进方向的边界。删除、输入法组合、编辑后光标留在被清空的行上——
// 一律不碰（文档变更事务直接放行），删除语义零改动。
//
// 两个 CM6 契约坑（都实测过）：
//   - `transactionExtender` **改不了选择集**：运行时 `extendTransaction` 结尾固定用
//     `tr.changes` / `tr.selection` 重建事务（类型也只允许 effects / annotations）；
//   - `transactionFilter` 的**放行值是 `tr` 本身**：返回 `null` 不是「不干预」，而是
//     被 `asArray(null) → []` 当成空 spec 重放，事务的变更与选择集会被全部丢掉。
//     因此放行一律 `return tr`，改动时返回带 `selection` 的完整 spec，并搬运原事务的
//     注解（`carryAnnotations`：time / userEvent / addToHistory / remote / isolateHistory）。

import {
  EditorSelection,
  EditorState,
  type Extension,
  type Transaction,
} from "@codemirror/state";
import { carryAnnotations } from "./blockIds";
import { isCollapsibleGapLine } from "./typography";

/** 光标落在可折叠分隔行上时，行进方向的落点；两个方向都没有落点时返回 null。 */
function gapTarget(state: EditorState, lineNumber: number, forward: boolean): number | null {
  const doc = state.doc;
  if (forward && lineNumber < doc.lines) return doc.line(lineNumber + 1).from;
  if (!forward && lineNumber > 1) return doc.line(lineNumber - 1).to;
  // 单侧到头：文首空行只能前进，文末空行只能后退。
  if (lineNumber < doc.lines) return doc.line(lineNumber + 1).from;
  if (lineNumber > 1) return doc.line(lineNumber - 1).to;
  return null;
}

/**
 * 块分隔光标守卫：纯选择集事务里，折叠光标不得停留在可折叠的块分隔行上。
 *
 * - 只处理 `!tr.docChanged` 的事务；选区跨越分隔行（非空 range）按契约保持零高，不动
 *   （spec §3.5「块分隔」v0.54：非空选区触碰或跨越该行时不得展开）；
 * - 方向取「该 range 旧位置 → 新位置」：前进落到下一块首，后退落到上一块末；点击 /
 *   程序化定位无方向时取前进；
 * - 幂等：推出后光标已不在分隔行上，过滤器不会被自身结果再次触发。
 */
export const blockGapCaretGuard: Extension = EditorState.transactionFilter.of(
  (tr: Transaction) => {
    if (tr.docChanged) return tr;
    const sel = tr.selection;
    if (!sel || sel.ranges.length === 0) return tr;
    // 只读 `startState`：纯选择集事务不改文档，判据读的 facets（sourceMode / preserveRaw）、
    // 语法树与方言字段都与新状态一致——除非事务**重配置**了这些 compartment（切源码模式
    // 等），那种事务放行，判定交给装饰层兜底。在过滤器里读 `tr.state` 会**额外物化一次
    // 完整状态**（本编辑器状态字段很多，等于每次按方向键多建一遍），故不读。
    // 带 effects 的选择集事务（跳转到块、退出表格 UI 等）不受影响：那些 effect 不改上述判据。
    if (tr.reconfigured) return tr;
    const state = tr.startState;
    const doc = state.doc;
    const old = state.selection;
    let moved = false;
    const ranges = sel.ranges.map((range, i) => {
      if (!range.empty) return range;
      const pos = range.head;
      const line = doc.lineAt(pos);
      if (!isCollapsibleGapLine(state, line.from, line.to)) return range;
      const from = old.ranges[i]?.head ?? old.main.head;
      const target = gapTarget(state, line.number, pos >= from);
      if (target === null || target === pos) return range;
      moved = true;
      // assoc 与 CM6 自己的跨行移动一致（`moveByChar`：前进到下一行首用 -1、后退到上一行末
      // 用 +1），保证推出后的光标在边界编辑与折行渲染上与原生方向键完全同构。
      return EditorSelection.cursor(target, target > pos ? -1 : 1);
    });
    if (!moved) return tr;
    return {
      selection: EditorSelection.create(ranges, sel.mainIndex),
      effects: tr.effects,
      annotations: carryAnnotations(tr),
      scrollIntoView: tr.scrollIntoView,
    };
  },
);
