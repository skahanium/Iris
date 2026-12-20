// 表格网格模型（M3 S5）：GFM 表格 / HTML table 子集 ↔ 可编辑网格，
// 合并/拆分/行列操作与升格/降格（spec §2.7，合并不丢）。
//
// 语义与内核 export/filter.rs 的 parse_html_table / layout_grid 同源（铁律 6）：
// HTML 子集只认 `<tr>` / `<td|th colspan rowspan>` / 纯文本单元格；span 下限 1；
// rowspan 覆盖计数口径一致。语义对拍走 tests/corpus/m3-table-roundtrip.json
// 双侧语料（Rust html_table_grid ↔ 本文件 parseHtml + toGridShape）。
//
// 编辑表示是「槽位矩阵」：每个槽位持有对锚点单元格的引用（被 rowspan/colspan
// 覆盖的续格与锚点同引用）。操作只改矩阵；序列化时按锚点左上角输出 tr/td。
//
// 本文件是门面：模型与序列化在 tableGridModel.ts，编辑操作在 tableGridOps.ts；
// 既有导出路径不变。

export {
  canDowngrade,
  gridEquals,
  hasMerges,
  htmlSubsetViolation,
  layout,
  parseGfm,
  parseHtml,
  parseHtmlRows,
  toGfm,
  toGridShape,
  toHtml,
} from "./tableGridModel";
export type { Align, Anchor, Grid, GridShapeCell, Slot } from "./tableGridModel";

export {
  deleteCol,
  deleteRow,
  insertCol,
  insertRow,
  mergeCells,
  setCellText,
  splitCell,
} from "./tableGridOps";
