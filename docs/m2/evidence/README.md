# M2 证据目录（v0.4.0）

> 日期：2026-12-03 · 分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟；**S** 环境性 SKIP（不得计入通过）。
> 本目录只覆盖 M2（v0.4.0）；M1a/M1b 证据在 `docs/m1a/evidence/`、`docs/m1b/evidence/`，**不覆盖**。

## 脚本与产出

| 脚本 | 覆盖 | 产出 | 等级 |
|---|---|---|---|
| `scripts/accept-m2-settings.sh` | 设置四项 + 重启保持 + 窄屏 + vault 零写入 | `m2-settings-window.png`、`m2-settings-narrow.png`、`m2-settings-markers.jsonl`、`m2-settings-summary.txt`、`m2-settings-vault-{before,after}.sha256` | E1（窗口级） |
| `scripts/accept-m2-settings-headless.sh` | 设置持久化（无窗口降级） | `m2-settings-headless-*` | **S**（环境性降级，不计入 E1） |
| `scripts/accept-m2-table.sh` | 表格排序/列宽/重启/窄屏/行跳转/vault 零写入 | `m2-table-view.png`、`m2-table-sorted.png`、`m2-table-narrow.png`、`m2-table-markers.jsonl`、`m2-table-summary.txt`、`m2-table-view-state.json`、`m2-table-vault-{before,after}.sha256` | E1（窗口级） |
| `scripts/accept-m2-s4.sh` | DSL 全量查询 + `tag:` 过滤抽样 | `m2-s4-e1-sample.txt`、`m2-s4-markers.jsonl` | E1（headless 抽样） |
| `scripts/accept-m2-edit.sh` | `view.addRow` + `property.set` 磁盘写入 | `m2-s5-e1-sample.txt`、`m2-s5-markers.jsonl` | E1（headless 抽样） |
| `scripts/accept-m2-dod.sh` | 金样 11/11 + 真实库 10 查询 + 视图 git 版本化 | `m2-dod-report.txt`、`m2-dod-git.txt`、`m2-dod-view.diff` | E2 + git 取证 |
| `scripts/perf-views.sh --full` | 视图查询/DSL/`tag:` 2k/20k 观测 | `m2-views-perf.txt` | E3 |

## 文件分组

- **设置**：`m2-settings-*`（窗口级 E1 为主；headless 为 S 级降级）
- **表格**：`m2-table-*`（窗口级 E1）
- **S4 抽样**：`m2-s4-*`（查询 + tag:）
- **S5 抽样**：`m2-s5-*`（行创建 + 写回）
- **DoD**：`m2-dod-*`（金样 + 真实库 + git 版本化）
- **性能**：`m2-views-perf.txt`
- **浏览器渲染（非 E1）**：`browser-settings-*`、`browser-render-notes.md`（真实 Chrome + 模拟 IPC，明确标注不替代窗口级 E1）

## 证据边界

- 金样语料在 `tests/corpus/m2-queries.json`（执行对拍由 `view_query.rs` 断言，不靠人工抄录）。
- 每份 `*-summary.txt` 的字段与 `*-markers.jsonl` 事件可交叉核验；vault sha256 前后逐行比对。
- headless E1（S4/S5）驱动的是真实应用进程 + 真实 IPC/磁盘，但无键鼠/截图；窗口级 E1（设置/表格）覆盖键鼠与窄屏截图。
- 20k 视图查询 66ms 为记录值（S0 无数值预算），不冒充达标或超标。
