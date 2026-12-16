# v0.12.15 视觉变更记录（B6b）

> 纪律：[ADR-0028](../../../decisions.md)「先查根因，不重拍掩盖」。本批只有一类像素变化。

| 来源 | 变化 | 状态 |
|---|---|---|
| A53 | mock `文献库.md` 改为真视图（where/sort/columns 进 `iris` 块）；`ViewPane` 摘要来自 `view_note_model`，工具行由「缺少 iris 查询块」变为真实的 `where: … · sort: … · columns: …` | `12-view-table`、`13-view-board`、`22-cell-editing`（11 张，0.18%–0.21%） |

其余 143 张对拍 OK，未重拍。before/after 抽检：`12-view-table.wide.png` 工具行摘要 + 表下说明「评分 ≥4 的文献。」。
