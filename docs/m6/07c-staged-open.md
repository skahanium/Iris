---
kind: transient
owner: skahanium
review_when: M6-7C 收口时（验收通过并写入结论归宿后删除）
---

# M6-7C · 开库对账分阶段提交

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[commands.md](../commands.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 现状：`open_vault_begin` 在 session 锁内就安装 vault / index / watcher。锁外跑 `run_open_vault_reconcile`，再由 `open_vault_finish` 收尾。本阶段改成候选状态提交点前不安装。
- 会话代数计数器：候选 vault 状态在 session 锁外构建，提交点前不安装；旧库到提交点仍可读。
- 首次开库在提交点前不暴露半成品 vault；watcher 在提交点启动。
- `PendingVaultReconcile` 按新契约重设计。
- `app.openVault` 可取消、预算 300s（`execution_budget_ms` 与 `commands.rs` 的 `cancelable` 断言同步）。
- 改写 session.rs:2694 的 `open_vault_begin_exposes_state_and_progress_off_lock_thread`（编码旧契约）。
- 改写 ipc.rs:1351 的 `open_vault_reconcile_does_not_block_doc_read`（编码旧契约）。

## 2. 依赖

- 前置：M6-7B。
- 后置：M6-7D。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| commands.md | 命令表 | `app.openVault` 标可取消、预算 300s |
| spec.md | §3.2 | 不改（沿用 M6-7B 的取消与超时条款） |

## 4. 实施步骤（分提交计划）

1. 会话代数：每次开库递增代数；候选状态构建、校验与对账在锁外完成，旧 vault 在提交点前保持可读。
2. 提交点：成功才安装新 vault 并启动 watcher；首次开库失败不留下半成品状态。
3. `app.openVault` 接取消与 300s 预算；取消 / 超时清理候选；`cancelable` 断言与 budget 表同步。
4. 按新契约改写两条旧测试。

上限 2 次提交。

## 5. 验收清单

- 取消 / 超时后旧 vault 仍可读写；首次开库取消后无 vault。
- 两条旧测试按新契约改写并通过；`cargo test --workspace` 全绿。
- `long_running_metadata_declares_exact_slow_commands` 覆盖 `app.openVault` 的 `cancelable: true`。
- 不新增常驻断言。

## 6. 不做

- 不改公共命令语义。
- 不新增门禁、CI job、xtask 子命令。
- 不做全量 async 化。

## 7. 结论归宿（收口时填写）

- 契约：commands 命令表。
- 债项：C46 前置部分。
- 删除本文件时在提交信息声明上述归宿。
