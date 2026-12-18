# v0.12.15 视觉变更记录（B6b）

> 纪律：[ADR-0028](../../../decisions.md)「先查根因，不重拍掩盖」。本批只有一类像素变化，
> 且全部先看过 `.actual.png` 再重拍。

| 来源 | 变化 | 状态（重拍张数） |
|---|---|---|
| A53 | mock `文献库.md` 改为真视图（`where` / `sort` / `columns` 搬进 `iris` 块）；`ViewPane` 摘要改由 `view_note_model` 提供，工具行由「缺少 iris 查询块」变为真实的 `where: … · sort: … · columns: …`，表下说明「评分 ≥4 的文献。」照常 | `12-view-table`、`13-view-board`、`22-cell-editing`（11 张，0.18%–0.21%） |
| A53（同一根因，漏网后补） | `19-hover-selected-view` 的动作链会打开视图（`ready: "table"`）再悬停侧栏视图项，主区同样渲染 `ViewPane` → 摘要区同一变化 | `19-hover-selected-view`（3 张，0.185%–0.196%） |

## 复核过程

1. 首次全量对拍：`12` / `13` / `22` 三态 DIFF（预期），重拍。
2. 重拍后全量对拍发现 `19-hover-selected-view` 在 wide / large / medium 仍 DIFF —— **不是新回归**：
   该状态包含视图区，根因与上表同一行；看 `.actual.png` 确认后重拍。
3. `blockScan` 列表项分段重写后**再跑一次全量对拍**：`OK=154`（块徽记位置未变，无新增像素差）。

## 结论

- 重拍合计 14 张；其余 140 张对拍 `0.000%`，未动基线。
- 最终全量对拍 `OK=154`（`node scripts/visual-regression.mjs`，exit 0）。
- 抽检：`12-view-table.wide.png`（工具行摘要 + 表下说明）、`19-hover-selected-view.medium.png`
  （侧栏视图项悬停态 + 同一摘要区）。
