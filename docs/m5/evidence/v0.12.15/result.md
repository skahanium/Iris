# v0.12.15 验收结论（M5.5 B6b 视图接入与块身份）

> 状态：**进行中**（门禁跑完后更新为最终结论）。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| A53 | 只读 IPC `view_note_model`（commands.md 先登记；内核 `ViewNoteModel` 复用 `syntax::iris::scan` + `parse_view_note`；ADR-0043 决定 7 兑现）；外壳删 `parseViewNote` 手写扫描，`ViewPane` 改用模型（删 `text` prop） | `view.rs` note_model 6 条；`ViewPane.test.tsx` +3；`App.test.tsx` fake 协调器改为真实落盘 |
| C31 | 语料 `expected_blocks`（6 条列表用例）双侧对拍；编辑器 `blockScan` 按内核 `visit_item` 分段 | `corpus.rs` + `blockIds.test.ts`「列表项块边界」；45 例全绿 |
| C32 | 视图笔记导出金样（typst 源 + docx 文本层，不进 PDF 三件套） | `export_pipeline::golden_view_note` |
| frontmatter | §2.5 补 `row_type` 保留键 + 互引段；§2.6 注明 IPC；§2.8 回指；§6 登记 | `check-doc-sync` 通过 |
| 视觉 | `12-view-table` / `13-view-board` / `22-cell-editing` 重拍（摘要从空变为真实 iris 查询） | [visual-before-after.md](visual-before-after.md) |

## 语义变化（有意）

- 视图「返回表格」后的说明文字来自**读盘**的 `view_note_model`，不再是编辑器缓冲：
  `returnToView` 先 `ensureSaved` 再切回，与铁律 1「文件是唯一真相」一致。此前的
  `App.test.tsx`「ViewPane 拿到最新缓冲文本」用例改名并改断言；测试夹具的 fake
  `SaveCoordinator.requestSave` 此前不落盘，现走真实 `doc.save`。
- 多个 `iris` 块：外壳此前「取第一块」，现按内核报结构化错误（摘要区显示「iris 查询块有误」）。

## 门禁 / 性能

（待填。）
