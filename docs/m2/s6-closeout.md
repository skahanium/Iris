# M2 S6 · 收口与验收

> **归档说明**：本文件是 M2 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 所属：M2 · 依赖：S0–S5 · 规模：M（3–5 天） · 状态：**完成（2026-12-03）**；DoD/E1/性能/文档/版本全过，合入 main + tag 见 results §5
> 总纲：[plan.md](plan.md) · 验收：[acceptance.md](acceptance.md) · 结果：[results.md](results.md)

## 1. 目标

把 M2 从「功能可用」收成「可验收」：10 查询 DoD、视图文件 git 版本化、E1/性能证据、acceptance/results/evidence、文档与版本同步，最后合入并打 tag。

## 2. 做与不做

### 做

- DoD 证据：10 个代表性查询复现（金样 + 真实库抽样）；视图文件 git 版本化验证（提交/diff/合并样例）。
- E1 脚本与证据：设置、表格、单元格编辑/行创建、看板拖拽、`tag:` 过滤、错误/冲突。
- 性能：2k/20k 视图查询、`tag:` 过滤、设置即时生效；strict 门禁沿用/扩展。
- `docs/m2/acceptance.md`（唯一 pass/fail 矩阵）与 `results.md`；证据 `docs/m2/evidence/v0.4.0/`。
- 文档同步：README/roadmap/platforms/spec/decisions；步骤文档归档 `docs/m2/archive/`。
- 版本 0.4.0 三处同步；`check-version.sh 0.4.0`、`check-boundaries.sh`；合入 `main` + annotated tag `v0.4.0`。

### 不做

- 不扩 M3 导出、M4 打磨；不在收口阶段重写视图/设置架构；发现缺陷开 v0.4.x 补丁。
- 不把 curated/演示语料冒充真实 dogfood（真实 dogfood 仍归 M4）。

## 3. 前置条件

- S0–S5 各自退出条件通过；M2 命令目录与实现一致。
- v0.4.0 分支版本 0.4.0；工作区无未提交改动。
- E1 脚本可在本机运行；release 冷启动若仍 PARTIAL，继续如实标注。

## 4. 施工步骤

### 4.1 DoD 证据

- 10 查询：golden 金样执行日志 + 真实库（curated 120 条或用户库）抽样截图；每条标 PASS/PARTIAL。
- 视图文件 git 版本化：真实 `git` 提交/回 diff/合并样例入库（`docs/m2/evidence/v0.4.0/`）。
- 设置：四项 + 重启保持 + vault 零写入对账。

### 4.2 E1 脚本与证据

- `accept-m2-settings.sh`、`accept-m2-table.sh`、`accept-m2-edit.sh`（合并/拆分按实际）；覆盖成功路径与失败注入（prefs 写失败、`property.set` 冲突、`view.addRow` 无 folder、看板写回失败）。
- 证据写 `docs/m2/evidence/v0.4.0/`；不覆盖 M1a/M1b 证据。

### 4.3 性能与规模

- 2k/20k 视图查询、`tag:` 过滤、设置即时生效；strict 门禁沿用/扩展。
- 短查询/超预算项按 S0 口径记录（不冒充达标）。

### 4.4 文档与版本

- `acceptance.md`：唯一 pass/fail/证据矩阵；每行可追溯到测试名或证据文件。
- `results.md`：性能、残余、M3 输入；不重复 acceptance 的 pass/fail。
- `evidence/README.md`：版本、脚本、文件分组、证据边界。
- 同步 roadmap/README/platforms/spec/decisions；步骤文档归档 `docs/m2/archive/`。
- 版本 0.4.0 三处同步；门禁全绿。

### 4.5 合并与 tag

- 验收全过后：`v0.4.0` 合入 `main`（no-ff），合并提交打 annotated tag `v0.4.0`。
- 旧 tag 不动；M3 从新分支开始，不混入 M2 收口。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| DoD | 10 查询复现（或明确 PARTIAL）；视图文件 git 版本化证据 |
| E1 | 设置/表格/编辑/行创建/看板/`tag:`/错误矩阵均有数据断言与证据 |
| 性能 | 2k/20k 视图查询、`tag:`、设置即时生效；strict 全过或明确降级 |
| 文档 | acceptance/results/evidence/README/roadmap/spec 同步 |
| 版本 | 0.4.0 三处同步；tag 在 main 合并提交 |
| 门禁 | Rust/前端/版本/边界全绿 |

## 6. 风险与退出

- **风险**：10 查询中个别项（反链关联）只能 PARTIAL；20k 视图查询超预算；E1 UI 自动化抖动。
- **缓解**：S4 就压测；ADR-0012 表达定型；E1 数据断言 + 重试，不伪造通过。
- **退出**：M2 验收矩阵无未解释的 FAIL；残余项写入 results 并明确去向；tag `v0.4.0` 完成。
