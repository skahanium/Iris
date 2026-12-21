---
kind: transient
owner: skahanium
review_when: M6-7B 收口时（验收通过并写入结论归宿后删除）
---

# M6-7B · 取消点补全：影子索引与 Pandoc

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[commands.md](../commands.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 契约先行：spec §3.2 补「长任务异步可取消」条款与反例；commands 约定补「长任务命令的取消与超时」；spec 升 v0.52（首次登记）。
- 影子索引：`index.rebuild` / `index.verify` 在 `.iris/` 下的影子库上执行，成功后原子换入；取消或失败清理影子，现库不动。
- 两个命令 `cancelable: true`，预算 600s；取消 / 超时分别以 `CANCELLED` / `TIMED_OUT` 结束；`verified_docs` 口径保留。
- Pandoc 子进程：取消即终止并清临时目录；`typst_source` / `export_typst_source` 一并接取消（当前未接）。
- 连带改动一：rusqlite 补 `backup` 特性（`crates/iris-core/Cargo.toml` 现为 `["bundled"]`）。
- 连带改动二：`src-tauri/src/ipc.rs` 的 `execution_budget_ms` 补两条 index 命令。
- 连带改动三：`commands.rs` 的 `long_running_metadata_declares_exact_slow_commands` 断言同步（现只允许 export 三条可取消）。
- 影子路径的 `.iris` 字面量若落在 `index/mod.rs` 之外，需在 boundaries 既有 R9 白名单登记写入面（登记不算新增规则）。
- 不做：事件带 runId、外壳取消入口（M6-7D）；开库对账（M6-7C）。

## 2. 依赖

- 前置：M6-7A（取消原语与导出取消点）。
- 后置：M6-7C。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | §3.2、头部 | 长任务命令可取消、可超时；`command_cancel` 只取消自己发起的 run；原调用以 `CANCELLED` / `TIMED_OUT` 结束，或更早的成功为准；已过提交点的任务返回 `accepted: false`。反例：取消后仍写出半截产物或替换现库。版本行 v0.51 → v0.52 |
| commands.md | 约定 | 补「长任务命令的取消与超时」：`runId` 关联、预算、终态；`index.rebuild` / `index.verify` 标可取消 |
| spec-history.md | — | 登记 v0.52 行（M6-7、M6-8 共版本，本阶段首次） |
| docs/README.md、README.md | — | spec 版本指针 v0.51 → v0.52 |

## 4. 实施步骤（分提交计划）

1. 契约先行：spec §3.2 与 commands 约定，v0.52 首登记。
2. 影子索引：rusqlite `backup` 生成影子库。`rebuild_index_with` / `verify_index_with` 接受取消与超时，循环内检查点。提交点前取消即清理影子，`verified_docs` 不丢。同步 budget 与 `cancelable` 断言。
3. 取消点补全：Pandoc 子进程取消即终止并清临时文件；typst 源路径接取消。

上限 3 次提交。

## 5. 验收清单

- `index.rebuild` / `index.verify` 取消后现库不变、影子被清理；超时同。
- 导出中取消 Pandoc 阶段：无半截产物、临时目录清理。
- `long_running_metadata_declares_exact_slow_commands` 与新预算表一致。
- `cargo test --workspace` 全绿；`xtask doc-check` 通过（含 spec 版本指针 v0.52）。
- 本子阶段不新增常驻断言（断言归 M6-7E）。

## 6. 不做

- 不新增门禁、CI job、xtask 子命令。
- 不改公共命令语义与既有 IPC 字段。
- 不做全量 async 化。

## 7. 结论归宿（收口时填写）

- 契约：spec §3.2、commands 约定、spec-history v0.52。
- 债项：C46 前置部分（与 M6-7C–E 合并改写）。
- 删除本文件时在提交信息声明上述归宿。
