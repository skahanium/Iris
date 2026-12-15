# v0.12.10 验收结论（M5.5 B3 · 首开、CRLF 与 watcher/reconcile）

> 状态：**已完成**。所有验收条目有对应原始输出/测试；版本与 tag 状态以 [roadmap §1.3](../../../roadmap.md) 为准。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 本批完成

### 1. 20k 空库/大增量首开：reconcile 走批量+并行

- `crates/iris-core/src/index.rs`：`reconcile_with_budget` 拆为「只读检测」与「批写应用」两段。检测沿用 size+mtime 快判 + 预算内 hash 校验（`verified_docs`/`verify_partial` 语义不变），把需要重索引的文档收集为 `changed_docs`；应用段复用 `rebuild` 同一条 `write_batches`（rayon `parse_one` + `BATCH_FILES=200` 篇/事务 `index_parsed_batch`）。空库首开时全部文档 changed，等价于 `rebuild` 批路径；大增量对账走同一路径。单篇 changed 即批大小 1，行为等价。
- 进度：`write_batches` 的进度终点改为 `self.total`；reconcile 检测阶段按已完成（无需重索引）篇数单调推进，批阶段续到 `total`，最终 `self.done == total`。`IndexStatus` 字段不变。
- 大增量/批量首开后若 changed 或 stale 数 ≥ `BATCH_FILES`，在 `maybe_incremental_vacuum()` 后补 `checkpoint_truncate()`（与 `rebuild` 一致，避免 WAL 高水位）；零变更路径仍不写索引/WAL。
- 证据（同机 before/after，release，`--test-threads=1`，loadavg/date/head 在文件头）：
  - [open-20k-before.txt](open-20k-before.txt) / [open-20k-after.txt](open-20k-after.txt)：`open_20k_and_verify_baseline` 的 `open_20k_first` 显著下降并达到 ≥2× 目标、接近同机 `rebuild_20k`；`open_20k_existing` / `verify_20k` 同量级；after 于更高 loadavg 下测得（见文件头）。
  - [reconcile-delta-before.txt](reconcile-delta-before.txt) / [reconcile-delta-after.txt](reconcile-delta-after.txt)：新 ignored harness `reconcile_20k_large_delta_baseline`（改 5,000 篇 + 增 200 篇 + 删 200 篇后重开）显著下降。
  - [views-perf-before.txt](views-perf-before.txt) / [views-perf-after.txt](views-perf-after.txt)：`perf-views.sh --full`；各 20k 测试的 `index=`（空库首开）同步下降，查询 p95 仍在 spec §4.1 预算内；after 的 loadavg 明显更高（见文件头），查询对照受负载影响，不把跨负载差异当回归结论。查询代码路径未改动，且索引内容与 fresh rebuild 逐行一致（见下）。
  - [perf-headless-before.txt](perf-headless-before.txt) / [perf-headless-after.txt](perf-headless-after.txt)：`perf-headless.sh` 的 save_30k / save_id_2k / save_hub / 2k 视图 / search 全绿；保存/查询预算断言通过。

### 2. reconcile 去冗余全量链接 pass（C40）

- 删除 `reconcile_with_budget` 末尾的 `resolve_all_links()` 调用；`resolve_all_links` 仅保留为 `#[cfg(test)]` 对拍工具。链接状态由 `index_parsed_batch` 批末 `resolve_link_ids`（source / target-doc / block 三类）与 `remove_file` 的增量解析覆盖。
- 补上 `index_parsed_batch` 的 `old_ids` 块链接收集：`link_ids_for_block(old_ids ∪ new_ids)`。否则本文件移除重复候选 ID 后，另一文档同候选变为 effective 时，指向它的块引用会停在 dangling（此前靠全量 pass 兜底）。
- 测试（`index.rs` `#[cfg(test)]`）：
  - `reconcile_empty_index_matches_rebuild`、`reconcile_empty_index_matches_rebuild_across_batches`：空库 reconcile（含跨多个 `BATCH_FILES` 批次）与 fresh rebuild 的逻辑 dump 逐行一致；`index_file_calls == 0`（证明走批路径）；进度单调且最终 `(total,total)`。
  - `reconcile_incremental_matches_rebuild`：外部改链接/块 ID/重复候选生效方/note_ref/新增/删除后，reconcile 与 fresh rebuild 逻辑 dump 一致；锁 dup01 生效方翻转后 `linker.md` 块引用从 dangling 变 ok（old_ids 收集）。
  - `reconcile_does_not_run_full_link_pass`：有变更 reconcile 的 `full_link_passes == 0`（测试计数器）。
  - 既有 `batch_size_does_not_change_result`、`cross_batch_links_resolve_without_full_pass`、`rebuild_satisfies_block_id_and_link_invariants` 全绿。

### 3. CRLF 保存后索引 size 与磁盘一致（A68）

- `crates/iris-core/src/write.rs`：`WriteResult` 增加 `bytes: Vec<u8>`（`encode_content` 后实际落盘字节，含 CRLF）；`write_doc` 返回该值（`create_doc` 继承）。`WriteResult` 不序列化到 IPC/TS，JSON 形状不变。
- `crates/iris-core/src/session.rs`：六处 `after_write` 调用（`save_doc`、`freeze_block`、`create_doc`、`relocate_doc` 改链、`rewrite_links`、`set_property`）全部改传 `result.bytes`，不再传编辑器 LF 文本。`index_file_with` 的 `size = bytes.len()` 自然成为磁盘字节数，`parse_bytes` 仍去 BOM/CRLF→LF 归一，块偏移与编辑器缓冲坐标一致。
- 测试：`session::tests::crlf_save_index_matches_disk_and_reconcile_verifies`、`crlf_freeze_block_index_matches_disk_and_reconcile_verifies`（保存/freeze 后 `documents.size/hash == 磁盘`，对同一 Indexer 再跑 `reconcile` 只做 hash 校验：`verified_docs == 1`、`verify_partial == false`）；`property_set::crlf_preserved_on_disk` 追加 `verify_index().verified_docs == 1`；`rename::crlf_inlink_rewrite_keeps_index_in_sync`（CRLF 入链改链后 `verify_index().verified_docs == 2`）。既有 `write.rs::line_endings_preserved` 等保持通过。

### 4. watcher 复用已读 bytes/hash，emit 移出 index 锁（C40）

- `crates/iris-core/src/watcher.rs`：md 外部变更分支先 `fs::read` 一次、blake3 一次（自写过滤用同一 hash）；成功读到 bytes 时改调 `index_file_with` 复用 bytes/hash（不再 `index_file` 的二次读 + 二次哈希）；读取失败仍退回 `index_file` 以保持 NotFound→删行 / 读错→error 行语义。mtime 在 read 之后取。
- 锁内只做 `contains` + 索引写；`IndexError`（parse_error / Err）与 `DocChanged` 全部移到 guard drop 之后 emit。锁毒化分支的 sink 也在未持锁处。删除/符号链接/目录前缀/need_rescan 路径与 reconcile 进度 emit 不变（后者属 B4）。
- 测试（`watcher.rs` tests，17 项全绿）：新 `watcher_reuses_prefetched_bytes_and_hash`（外部改写后 `index_file_calls` 不增，旧实现会增）；新 `watcher_emits_events_outside_index_lock`（sink 内 `try_lock()` 观测到全部事件在锁外；非 UTF-8 `bad.md` 触发 IndexError）；既有自写过滤/外部改动竞态/目录前缀/前缀对账测试全过。

### 5. rename 双遍：实测后纳入并行扫描（C40）

- 新 ignored harness：`view_perf.rs::rename_20k_baseline`（20k `build_vault`，3 次单文件 rename，打印每次/中位/最小/最大）。
- 决策：before 中位超过 1.0s 决策线（见 [rename-20k-before.txt](rename-20k-before.txt) 文件头与输出）→ 按计划纳入最小修复：`session::link_source_docs` 的全库 `read_doc + parse_doc` 扫描用 rayon `par_iter` 并行（仍以磁盘为准、不改索引信任口径；输出保持排序去重）。after 中位低于 1.0s（[rename-20k-after.txt](rename-20k-after.txt)）；`tests/rename.rs` 9 项全绿（含 20 连改、大小写/NFC、CRLF 改链）。
- 旧 `link_source_docs` 二次扫描命中来源后仍逐篇 `read_doc` 改写（命中数少）；本次仅并行化主导的全库扫描，未改语义。

## 验证记录

- 测试：`cargo test -p iris-core --lib` 332 passed / 4 ignored；`cargo test -p iris-core`（全部 integration）通过；`cargo clippy -p iris-core --locked --all-targets -- -D warnings` 干净；`cargo fmt --check` 通过。
- 提交门禁：`bash scripts/gates.sh --tier commit` 18/18，见 [gates-commit.txt](gates-commit.txt)（head 以文件头为准，`dirty=no`，head=`56d1935`）。
- 行为层：`bash scripts/gates.sh --tier behavior` 见 [gates-behavior.txt](gates-behavior.txt)（8 步 PASS、1 步 SKIP：本机无 pypdf，`黄金样例对拍` 的 PDF 文本层未对拍；`failed=0 skipped=1 ok=gates-with-skips`，exit 3。B3 未触及导出/PDF 路径；behavior 其余步骤含 cargo test workspace、bindings、pnpm test、pnpm build、Tauri debug 构建、崩溃烟测、基准均 PASS）。
- 前端：`pnpm test`（前端未改动，回归确认）。
- 性能/规模：见 §1 的 before/after 原始文件；`perf-views.sh --full` 与 `perf-headless.sh` 断言全过。
- 等价证据口径（plan §2）：B3 无 UI/渲染改动，未跑 154 张视觉与完整 release 门；本次以 commit 18 步 + core 全量/集成测试 + 上面的性能 before/after 作为等价证据并在本文件显式列出。

## 闭合与残余

- **闭合**：A68（CRLF size）、C40（watcher / reconcile 全量链接 pass / rename 实测纳入）；`reconcile` 无全量链接 pass、watch 无二次读/锁内 emit。
- **不在本批**：`reconcile_prefix`（watcher 目录前缀）仍逐篇 `index_file`；B4 的锁边界（reconcile 进度 emit 仍在 index 锁内）；B40 真实 keydown→paint；`docs/m5/ir-allowlist.md` 脚注体 3 类残余。均未改动。
