---
kind: transient
owner: skahanium
review_when: M6-7D 收口时（验收通过并写入结论归宿后删除）
---

# M6-7D · runId 贯穿事件与外壳取消入口

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [commands.md](../commands.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- `KernelEvent` 的 `IndexProgress` / `IndexReady` / `ExportProgress` / `ExportDone` / `IndexError` 带 `runId`。
- `with_progress_forwarder` 带 runId；watcher 调用点传 `None`。
- `src-tauri/src/ipc.rs` 的 `attach_event_bridge` 按变体解构，字段与 JSON 键同步。规则 28b 比对桥、commands 事件表与前端三处 payload 键，三处要一起改。
- 前端 `src/ipc/events.ts` 的 `listenKernel` 按 runId 过滤。
- ExportDialog 按 runId 过滤进度并处理 `TIMED_OUT`。
- `index.rebuild` / `index.verify` 的确认 → 进度 → 取消入口；开库进度条移到顶层（不依赖已选文档）。
- 重复 runId 显式拒绝（`INVALID_PARAMS`）。现状：`RunRegistry::register` 失败后 `command_execute` 静默降级为无 token 执行，本阶段修掉。

## 2. 依赖

- 前置：M6-7C。
- 后置：M6-7E。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| commands.md | 事件表、事件载荷 | 事件载荷加 `runId`（watcher 来源为 `null`）；取消与超时的终态说明 |
| spec.md | — | 不改（沿用 M6-7B 条款） |

## 4. 实施步骤（分提交计划）

1. 内核事件带 `runId`；转发器与 watcher 调用点同步。
2. 事件桥 JSON 与 commands 表、前端 `listenKernel` 对齐（规则 28b/28c）。
3. 外壳：ExportDialog 按 runId 过滤并处理 `TIMED_OUT`；index.rebuild / index.verify 取消入口；开库进度条移到顶层。
4. 重复 runId 返回 `INVALID_PARAMS`；静默降级为不可取消执行算违反。

上限 3 次提交。

## 5. 验收清单

- 两个并发导出的进度互不串线；取消一个不影响另一个。
- 重复 runId 被显式拒绝，不再静默降级。
- `xtask doc-check`（事件表 ↔ bridge ↔ 前端三方一致）通过；前端相关测试通过。
- 不新增常驻断言。

## 6. 不做

- 不改公共命令语义。
- 不新增门禁、CI job、xtask 子命令。
- 不为事件加除 runId 外的字段。

## 7. 结论归宿（收口时填写）

- 契约：commands 事件表与事件载荷。
- 债项：C46 前置部分。
- 删除本文件时在提交信息声明上述归宿。
