# v0.11.9 锁分层 · 结果与对照

> 对照 [v0.11.8](../v0.11.8/result.md)。本版本**零行为变化**（除「失败时不再静默少做事」
> 这一处修正）：不新增命令、不改数据模型、不改任何预算阈值、不改用户可见能力面。
> 原始输出见同目录各 `.txt`。

**测量机**：Apple M2 / macOS 27.2.1 · rustc 1.94.0 · node v26.15.0 · pnpm 11.3.0

## 0. 本版解决的问题

v0.11.8 的基线显示 2k 规模用户体验已在预算内，而架构审计的 Critical 1 是
**「全应用单把 `Mutex<Session>` + 单线程内核」**：25 处 `session.lock()`、28 个 command
全串行。后果是：

- 冷开库期间（`open_vault_impl` 全程持 session 锁跑 reconcile）`doc_read` /
  `command_list` / `file_list` 全部阻塞——**而 spec §4.1 的冷启动口径（「编辑器已挂载、
  获得焦点且首个输入事务被接受」）本身就要求 `doc.read` 可用**，此前结构上做不到。
- 一次 `export.pdf` 阻塞全部 IPC。
- watcher `reconcile_all` 期间到达的保存在**持 session 锁**的状态下排队。
- 20k 重建 72s 内整个应用冻结。

## 1. 改了什么

| # | 改动 | 落点 |
|---|---|---|
| 1 | IPC 25 处 `session.lock()` 中 24 处改为「锁内只取 handle，重活放锁外」 | `ipc.rs` |
| 2 | `Session::read_parts() -> ReadParts`（`(Option<Arc<Mutex<Indexer>>>, String)`） | `session.rs` |
| 3 | 18 个锁外自由函数；`Session` 同名方法委托过去（单一实现） | `session.rs` |
| 4 | `doc_read` 只取 root 字符串（`resolve_read_target` + `fs::read` + `blake3` 全在锁外） | `ipc.rs` |
| 5 | `asset_url` 补 `spawn_blocking`（此前是唯一在 async 线程上直接 `session.lock()` 的命令） | `ipc.rs` |
| 6 | `index.rebuild` / `index.verify` 在 session 锁外执行（`LONG_OPS` 旁路） | `ipc.rs` |
| 7 | `WatcherHandle::signal_stop()` + `Session::retired_watchers`：join 移到锁外 | `watcher.rs` / `session.rs` |
| 8 | `after_write` / `relocate_doc` 的 emit 移到 drop guard 之后 | `session.rs` |
| 9 | 保存路径 `LinksChanged` 合并（与 watcher 路径同口径，≥2 → 一条空 relPath） | `session.rs` |
| 10 | 毒化处理统一：3 处 `let … && let Ok(idx)` 静默跳过 → 显式发 `IndexError` | `session.rs` |

**S2「命令是唯一功能入口」不变**：`index.rebuild` / `index.verify` 的 `when` 校验仍走
注册表（`commands::registry()` + `when_satisfied`），IPC 只决定**怎么执行**。

**S1 / S5 / S11 / S12 与全部插件接缝未动**：`check_expected` 一字未改；`Actor::Plugin` /
`Registry.plugins_enabled` / `CommandVisibility` / `commands.md` 分栏均未触碰；未新增绕过
命令注册表的写路径。**这是朝 S11「宿主 API 全异步、长任务不得阻塞内核与 UI」走的前置，
不是 S11 本身**——真正的异步 API + 超时 + 取消需单独评估。

## 2. 验收：只读路径不依赖 session 锁

`crates/iris-core/tests/lock_scope.rs`（3 例全绿）：

1. `read_path_completes_without_session_lock` —— 拿到 `read_parts()` 之后，10 个只读入口
   全部能在**不持 session 锁**的情况下完成。
2. `reads_proceed_while_session_lock_is_held` —— 另一个线程**确定性**持住 session 锁
   （阻塞在 channel 上，不靠 sleep 计时），只读路径仍完成全部工作。
3. `long_op_parts_need_no_session_after_fetch` —— `rebuild` / `verify` 拿到 parts 之后
   不再需要 `Session`。

**测试边界（如实记录）**：这三条锁的是**内核侧契约**——自由函数不依赖 `Session`。IPC 侧
「锁内只取 handle」是结构性改动，由代码审查与 clippy 保证，不由本测试覆盖。

## 3. 性能对照（确认无回归）

| 指标 | v0.11.8 | v0.11.9 | 变化 |
|---|---|---|---|
| 冷启动到可输入（warm binary，中位） | 624ms | **629ms** | 持平 |
| 常驻内存 | 158.0 MB | 157.3 MB | 持平 |
| 输入 P95（3 万字含公式/表格） | 21ms | 21ms | 持平 |
| `index_2k_cold` | 1.064s | 0.994s | -7% |
| `save_30k` p95 | 16.9ms | 16.5ms | 持平 |
| `view_query_2k` p95 | 0.64ms | 0.58ms | -10% |
| `view_query_20k` p95 | 6.22ms | 5.61ms | -10% |
| `view_query_no_limit_20k` p95 | 20.53ms | 16.99ms | -17% |
| `view_query_backlinks_20k` p95 | 19.55ms | 17.94ms | -8% |
| `search_2k` p95 long / short / mixed | 0.78 / 0.69 / 1.12ms | 0.66 / 0.60 / 0.86ms | -15% / -13% / -23% |

性能不是本版的目标（目标是不阻塞），这些数字确认**没有回归**，且部分路径因锁竞争减少
而略好。

## 4. 验证

```
gates.sh --self-test     28 步活断言全过
gates.sh --tier commit   18 步  failed=0 skipped=0
gates.sh --tier behavior  9 步  failed=0 skipped=1（黄金样例对拍：pypdf 不可用，既有环境条件）
cargo fmt --check / clippy --workspace --all-targets -D warnings   零告警
iris-core 全量测试   无 FAILED（含 lock_scope 3 例）
```

## 5. 已知残余

- 重建期间 **index 锁**仍被 `Indexer::rebuild` 全程持有，所以依赖索引的读
  （search / outline / backlinks）仍会等；本版解放的是不依赖索引的那批——文件树、文档
  读取、命令面板——它们恰好是首屏要的东西。index 锁的收窄留给 v0.11.10（并行 parse +
  批量提交）与后续。
- 写命令（`execute_request`）仍在 session 锁内执行：`commands::execute` 需要
  `&mut Session`。要拆开需要改命令分发的签名，属更大改动，不在本版。
