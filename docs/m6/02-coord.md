---
kind: transient
owner: skahanium
review_when: M6-2 收口时（验收通过并写入结论归宿后删除）
---

# M6-2 · 锁边界与 coord

本文回答：本阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 新增 `crates/iris-core/src/coord.rs`（不超过 300 行）：持有 `Session` 锁与 index handle。
- 领域函数签名不出现锁类型；`session.lock()` 调用点收敛到 coord 内部（数量以开工时 grep 为准）。
- 长任务保持「移出锁」的既有口径（[ADR-0049](../decisions.md)）。

## 2. 依赖

- 前置：M6-1（解析次数与生产环）。
- 后置：M6-7（内核异步 API 与取消点）。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| architecture.md | §4 | 补锁边界条款：锁只保护 handle，领域函数不持锁 |
| architecture.md | §6.1 | 按判据补一行：引入的并发原语替换了什么锁 |
| spec.md | — | 不改（IPC 契约不变） |

## 4. 实施步骤（分提交计划）

1. 契约先行：改 architecture §4 与 §6.1。
2. 建 `coord.rs`：把 `Session` 锁与 index handle 的持有集中到该模块。
3. 收敛调用点：领域函数改为接收已取出的 handle，签名去掉锁类型。
4. 长任务路径复核：确认移出锁的范围未被收窄。
5. 全量测试与 `xtask perf` 复核。

## 5. 验收清单

- `cargo test --workspace` 全绿；锁外执行测试通过。
- 人工核对：`grep -c "session.lock()" crates/iris-core/src` 的命中全部落在 coord 内部。
- `xtask perf`（2k）不回归。
- 本阶段不新增常驻断言。

## 6. 不做

- 不做 async 化（M6-7）。
- 不改公共命令语义、不改 IPC 契约。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：architecture §4 与 §6.1。
- 债项：debt C46 处置改写为「M6-2 已抽锁边界，M6-7 补异步 API 与取消点」。
- 删除本文件时在提交信息声明上述归宿。
