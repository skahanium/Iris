// M3 S5 表格组件：GFM/HTML 表格块的视口渲染（widget）与编辑命令。
//
// 文本是真相：widget 只读渲染；一切编辑以**单条 CM6 事务**重写表块区间
// （spec §3.1 写入边界/撤销/IME 口径——撤销即该事务的逆，组合输入不触碰结构）。
// 升格/降格由操作结果决定（spec §2.7）：出现合并 → HTML table 块；拆除最后一个
// 合并且可由 GFM 表达 → 回 GFM；任何丢合并的转换拒绝执行（tableGrid 层把关）。
// 坏 HTML 表 fail-closed（§2.7 v0.36 口径）：不替换、显示原文 + 标错徽记。
//
// 本文件是门面：UI 状态在 tableViewsUi.ts，渲染层在 tableViewsRender.ts，
// 编辑命令在 tableViewsCommands.ts；既有导出路径不变。

export { tableViewsExtension } from "./tableViewsRender";
export { setTableUi, tableUiField } from "./tableViewsUi";
export type { TableUi } from "./tableViewsUi";
export {
  TABLE_COMMAND_ACTIONS,
  hasTableTarget,
  lastTableActionError,
  runTableAction,
  tableUiEffect,
  tablesReplacedRanges,
} from "./tableViewsCommands";
export type { TableAction } from "./tableViewsCommands";
