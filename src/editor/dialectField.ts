// 解析层缓存的独立宿主（v0.12.9 B2：升级为 EditorModel 唯一宿主）。
//
// 字段定义已随 EditorModel 搬到 `./editorModel`（避免 editorModel ↔ dialectField 的
// 环）；本模块保留旧的 import 路径，供 App.tsx / longformViews / tableViews 使用。

export { editorModelField, dialectField, editorModelOf } from "./editorModel";
export type { DialectStructure } from "./dialect";
export type { EditorModel } from "./editorModel";
