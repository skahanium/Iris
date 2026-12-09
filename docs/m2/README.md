# M2 入口：视图与设置（v0.4.0）

> **归档说明**：本文件是 M2 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**S0–S6 完成（2026-12-03）**。DoD 10/10 + git 版本化、E1 成功路径 + 失败注入、性能观测、acceptance/results/evidence 齐备。合入 `main` + tag 见 [results.md](results.md) §5；M3 入口从本文件接续。分步计划、决策与验收口径见 [plan.md](plan.md)；本文件只保留入口、范围与契约门槛。
> 前置：M1b v0.3.1 收口（[M1b acceptance](../m1b/acceptance.md)）；分支已从 `main` 新建 `v0.4.0`，版本 0.4.0。
> 契约：[spec.md](../spec.md)（v0.30）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M2](../roadmap.md)

## 1. 范围

- **设置**：设置面板薄壳（深浅主题、正文字号、正文栏宽、关于）；应用级偏好。
- **视图**：`type: view` 笔记解析与查询（DSL 最小集 → v0.5 全量）；表格视图（只读薄表格 → 单元格编辑/行创建）；看板（`group` 拖拽换列）；视图管理（`view.create`/`view.addRow`、侧栏数据库分区）。
- **查询**：`tag:` 文件树过滤；10 个代表性查询复现（类型/评分/状态过滤、多字段排序、分组、反向链接关联）。
- **DoD**：复现 10 个代表性查询；视图文件可被 git 版本化；设置不写 vault。

## 2. 非目标

导出（M3）、插件运行时（1.x）；字体/强调色/段首缩进（M4）；布局 DSL 扩展（gallery/list，v0.5 只有 table/board）；公式属性与 rollup（spec §2.5）；vault 级偏好（已废除）；真实个人 dogfood（M4 收口）；Windows 实测（v1.1）。

## 3. 编码前契约门槛

1. **spec**：§2.6 DSL 的最小集/全量分层标注、`tag:` 查询口径、§3.5 设置契约细化（偏好读写/错误态）、视图本地状态边界（`.iris` 可丢弃）；变更记录登记。
2. **commands**：`app.openSettings`、`view.create`、`view.addRow` 与只读 IPC（视图清单/视图查询）先登记再实现；公共/内部命令分栏；参数/返回/错误冻结。
3. **ADR**：反向链接关联查询的 DSL 表达（扩展保留字段或改关联表达）；注册表编辑 UI 的归属（ADR-0009 记 M2，roadmap 未列）；视图本地状态（列宽/排序）的存储位置。
4. **语料**：10 个代表性查询的 golden JSON（先于实现）；设置面板状态语料。
5. **设计**：**表格/看板无设计稿**（mockups 仅 1–6）——S0 补视图屏设计评审（新增屏 7/8 或并入屏 1/2）；屏 6 设置面板评审。

## 4. 设计屏与开放问题

- 屏 6（设置面板）是目标态；四项密度、错误态、窄屏降级在 S0 评审，S1 实现。
- 表格/看板设计基线已在 S0 产出（屏 7/8 + design README M2 对齐节）；S3/S5 只消费该基线，不另立视觉语言。
- S0 裁定已入册：反链关联 = 扩保留字段（ADR-0012）；注册表编辑 UI 后移 M3（ADR-0013）；视图本地状态落 `.iris/view_state.json`（ADR-0014）。实现中若推翻，先改 plan/decision 再写代码。
- 不做完整视觉重设计；样式走「砚」token，不引入组件库默认皮肤。

## 5. 步骤入口

总纲见 [plan.md](plan.md)；每步有独立施工文档，完成后归档到 `docs/m2/archive/`。

| 步骤 | 施工文档 | 一句话 |
|---|---|---|
| S0 | [s0-contract.md](archive/s0-contract.md) | 契约、命令、ADR、10 查询语料、视图/设置设计评审 |
| S1 | [s1-settings.md](archive/s1-settings.md) | 设置面板薄壳（深浅/字号/栏宽/关于） |
| S2 | [s2-view-kernel.md](archive/s2-view-kernel.md) | 视图解析与最小 where/sort 查询 |
| S3 | [s3-table-view.md](archive/s3-table-view.md) | 只读薄表格（列宽/排序/空态）——**完成 2026-12-03** |
| S4 | [s4-query-tag.md](archive/s4-query-tag.md) | DSL v0.5 全量、`tag:` 过滤、10 查询复现——**完成 2026-12-03** |
| S5 | [s5-board-edit.md](archive/s5-board-edit.md) | 单元格编辑、行创建、看板、视图管理——**完成 2026-12-03** |
| S6 | [s6-closeout.md](s6-closeout.md) | DoD、E1/性能、验收、tag——**完成 2026-12-03** |

## 6. 证据政策

沿用 M1b：E1 真实应用 + 真实 vault + 磁盘/审计；E2 内核/会话；E3 bench/模拟；S 环境性 SKIP。每个 DoD 必须有 E1 或明确降级理由；release 与 dogfood 不冒充。

## 7. 退出条件

[plan.md](plan.md) 的 S0–S6 验收通过；`v0.4.0` 合入 `main` 并打 annotated tag；更新 roadmap/README 的 M2 状态；M3 入口从本文件接续。
