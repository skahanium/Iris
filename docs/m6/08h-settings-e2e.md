---
kind: transient
owner: skahanium
review_when: M6-8H 收口时（验收通过并写入结论归宿后删除）
---

# M6-8H · 设置页、安全模式、端到端验收与收口

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[commands.md](../commands.md)、[roadmap.md](../roadmap.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 设置页插件管理（`src/shell/SettingsPanel.tsx`）：启停、授权、撤权、状态；新增平台 API 导入需在 boundaries 既有 R4 白名单登记。
- **设置页插件管理入口与运行时联动**：开库激活、启停触发激活 / 停用的接线已在 M6-8A–D 复核后续落地（开库成功且锁释放后按 `plugins.enabled` + 准入激活；`app.pluginSetEnabled` 停用即撤、启用即激活；切库先停用旧库实例；激活失败只告警）。安全模式的启动标志（`--safe-mode` / `IRIS_SAFE_MODE=1`）也已落地；本阶段补设置页 UI 与剩余两个安全模式入口，并做端到端验收。
- 安全模式剩余入口：「下次以安全模式启动」、「立即卸载全部」。
- 真实 fixture 插件端到端测试与视觉验收。
- 验收：`gates --tier behavior`、`gates --tier release`（视觉回归）与 `xtask verify-merge`。
- v0.13.3 合入 `main`、打 tag、删分支、roadmap 状态。
- 收口：删 08a–08h 并声明归宿；README 进度与计数。

## 2. 依赖

- 前置：M6-8G。
- 后置：M6-11。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| — | — | 安全模式条款已在 M6-8A 落定（`docs/plugins.md`），本阶段不改契约文档 |
| docs/m6/README.md | §3、§8 | M6-8 各子阶段标已完成；计数回填 |
| roadmap.md | §1.3 | v0.13.3 状态改「已合入，tag 保留」 |

## 4. 实施步骤（分提交计划）

1. 设置页与安全模式入口。
2. fixture 插件端到端与视觉验收。
3. 收口：behavior / release / verify-merge；合入、tag、删分支、roadmap；删 08a–08h。

上限 3 次提交。

## 5. 验收清单

- 设置页启停 / 授权 / 撤权可用；启用后插件命令出现在命令清单并可执行，停用后撤回；安全模式禁用全部插件（不加载、不执行、不贡献）；零插件可完整运行。
- fixture 插件端到端通过；视觉验收通过；`gates --tier release` 全绿；`verify-merge` 通过。
- 本阶段不新增常驻断言（M6-8 全程 0 条）。
- v0.13.3 已合入 main 并打 tag；08a–08h 已删。

## 6. 不做

- 不做官方市场、签名与自动更新、插件 UI 框架、热重载。
- 不新增公共命令（M6-8A–D 复核后续已把 `doc.save` 升为公共命令，不属本阶段）。

## 7. 结论归宿（收口时填写）

- 契约：`docs/plugins.md` 插件条款域、spec 指针与反例、commands 插件命令分栏、architecture §7.1 / §7.2、新 ADR（M6-8A 登记）、spec-history v0.52、AGENTS 铁律 2。
- 债项：无新增。
- 删除本文件时在提交信息声明上述归宿。
