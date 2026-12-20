---
kind: transient
owner: skahanium
review_when: M6-2 收口时（验收通过并写入结论归宿后删除）
---

# M6-2 · 锁边界与 coord

本文回答：本阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 新增 `crates/iris-core/src/coord.rs`（不超过 300 行）：`IndexHandle`（索引句柄）与 `lock_session`（会话锁取用）。
- 领域函数签名不出现锁类型：`*_with` 系列 40 处 `&Arc<Mutex<Indexer>>` 改 `&IndexHandle`；`ReadParts`、`Session.index`、watcher 的 index 字段同。
- `session.lock()` 调用点收敛：`src-tauri/src/ipc.rs` 30 处改 `iris_core::coord::lock_session(&state.session)`。
- 长任务保持「移出锁」的既有口径（[ADR-0049](../decisions.md)）。

## 2. 现状（开工时核验）

- 会话锁在壳层：`src-tauri/src/ipc.rs` 的 `AppState.session: Arc<Mutex<Session>>`；`state.session.lock().map_err(|_| lock_error())?` 30 处。
- `Session.index: Option<Arc<Mutex<Indexer>>>`（session.rs:49）；`ReadParts = (Option<Arc<Mutex<Indexer>>>, String)`（session.rs:44）。
- `lock_index(&Arc<Mutex<Indexer>>) -> Result<MutexGuard<Indexer>, CoreError>`（约 session.rs:1716）。
- 领域函数 40 处签名含 `&Arc<Mutex<Indexer>>`（`*_with` 系列，session.rs 约 1592–2056）。
- watcher.rs：`index: Arc<Mutex<Indexer>>`（57、91、449），`.lock()` 43 处。
- 锁外执行：`read_parts`、`view_query_parts`、`long_op_parts`、`export_parts`；`tests/lock_scope.rs` 两个测试守着「锁外只读」。

## 3. 设计

```rust
#[derive(Clone)]
pub struct IndexHandle(Arc<Mutex<Indexer>>);
impl IndexHandle {
    pub fn from_indexer(indexer: Indexer) -> Self;
    pub fn from_arc(arc: Arc<Mutex<Indexer>>) -> Self;
    /// 取索引锁；毒化 → CoreError::Internal("索引锁损坏")
    pub fn lock(&self) -> Result<MutexGuard<'_, Indexer>, CoreError>;
}
/// 取会话锁；毒化 → CoreError::Internal("会话锁损坏")
pub fn lock_session(session: &Mutex<Session>) -> Result<MutexGuard<'_, Session>, CoreError>;
```

- `Session.index`、`ReadParts`、`*_with` 系列、watcher 的 `index` 字段一律换 `IndexHandle`；`lock_index` 删除，调用点改 `index.lock()?`。
- `tests/lock_scope.rs` 的 `Arc<Mutex<Session>>` 自建锁是测试夹具，不动。
- 不改锁的作用域与顺序：`read_parts` → 锁外干活、`long_op_parts`、`open_vault_begin/finish` 三段、`take_retired_watchers` 在锁外 drop，一律照旧。
- 不引入新的并发原语 → architecture §6.1 不新增条目（「无新原语」）。

## 4. 依赖

- 前置：M6-1（解析次数与生产环）已收口。
- 后置：M6-7（内核异步 API 与取消点）。

## 5. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| architecture.md | §4 | 补锁边界条款：两把锁，锁只保护 handle，领域函数不持锁、签名不出现锁类型 |
| architecture.md | §6.1 | 不新增条目（不引入新并发原语） |
| spec.md | — | 不改（IPC 契约不变） |

## 6. 实施步骤（分提交计划）

1. 契约先行：architecture §4 锁边界条款。
2. `coord.rs` 落地 + `lib.rs` 挂模块：`IndexHandle` / `lock_session` / 毒化文案；session.rs 的字段、`ReadParts`、`lock_index` 同提交改完。
3. 领域函数签名去锁类型：`*_with` 系列 40 处、watcher.rs 的 index 字段与 `.lock()` 调用、测试随动。
4. ipc.rs 30 处 session 锁收敛到 `coord::lock_session`（含 `lock_error()` 清理）。
5. 收口：验收 grep + 测试 + perf；debt C46 处置追加；删 02-coord.md；README 表 / 进度。

## 7. 验收清单

- `cargo test --workspace` 全绿；`tests/lock_scope.rs` 通过。
- 人工核对：`grep -rn "Arc<Mutex<Indexer>>" crates/iris-core/src` → 只剩 coord.rs；`grep -rn "session.lock()" src-tauri/src` → 0；`grep -rn "lock_index" crates/iris-core/src` → 0。
- `xtask perf`（2k）不回归；`gates --tier commit` failed=0。
- 本阶段不新增常驻断言。

## 8. 不做

- 不做 async 化（M6-7）。
- 不改锁作用域与顺序；不改公共命令语义、IPC 契约。
- 不新增门禁、CI job、xtask 子命令。

## 9. 风险与缓解

- 40 签名 + 30 锁点 + watcher 43 锁点是大机械改动 → 同一提交内成对改。
- 毒化语义保持：`CoreError::Internal("索引锁损坏")` 文案不变。
- watcher 闭包里的 `.lock()` 要确认能传播 `CoreError`。
- 若 watcher 改造超预算：保留 watcher 的 `Arc<Mutex<Indexer>>` 字段，只改 session 的 40 处签名 + ipc 锁，在本文件记「watcher 未随动」。

## 10. 结论归宿（收口时填写）

- 契约：architecture §4 锁边界条款。
- 债项：debt C46 处置改写为「M6-2 已抽锁边界，M6-7 补异步 API 与取消点」。
- 删除本文件时在提交信息声明上述归宿。
