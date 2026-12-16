# v0.12.11 验收结论（M5.5 B4 长任务锁边界 + B3/B40/IR 残余收口）

> 状态：**已完成**。版本与 tag 状态以 [roadmap §1.3](../../../roadmap.md) 为准。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 本批完成

### 1. B4 长任务锁边界（ADR-0049；闭合 C38）

- **执行元数据替代 `LONG_OPS`**：`crates/iris-core/src/commands.rs` 的 `CommandDescriptor` 增加 `long_running: bool`（生成绑定 `src/ipc/bindings/CommandDescriptor.ts` 同步；TS 测试夹具补齐字段），只对 `index.rebuild`、`index.verify`、`export.docx/pdf/typst`、`app.openVault` 为 `true`；测试 `commands::tests::long_running_metadata_declares_exact_slow_commands` 锁定名单。`src-tauri/src/ipc.rs` 删除 `LONG_OPS`，只按 `desc.long_running` 分派；普通命令路径不变。
- **export 锁外**：`session.rs` 新增 `Session::export_parts()` 与静态的 `Session::export_doc_with(root, sink, ...)`（导出本体从 `export_doc` 抽出），`commands::export_args` 与 IPC 共用参数校验。IPC 锁内只取 root+sink，随后释放 session 锁跑 Pandoc/Typst；`commands::execute` 保留原同步路径。
- **rebuild 按批释放 index 锁**：`index.rs` 将 `Indexer::rebuild` 拆为 `rebuild_prepare` / `rebuild_apply_chunk` / `rebuild_finish`（`rebuild` 仍组合三段保持旧语义）；`session::rebuild_index_with` 在锁内 prepare、逐批（`BATCH_FILES`）apply、finish，批间释放 `Mutex<Indexer>` 并在锁外 emit `IndexProgress`。
- **开库对账移出 session 锁**：`Session::open_vault_begin` 在锁内扫描并设置 vault/index/watcher 状态，返回 `PendingVaultReconcile`；`run_open_vault_reconcile(job)` 在 session 锁外跑 reconcile；`open_vault_finish` 收尾发 IndexReady/IndexError。`Session::open_vault` 保持同步组合语义（测试/内嵌调用）；IPC `app.openVault` 走三段式，对账期间 `doc_read` 可用。
- **进度 emit 出 index 锁**：`event.rs` 新增 `with_progress_forwarder`，open 对账 / `verify_index_with` / watcher reconcile 的 `IndexProgress` 经转发线程 emit，不在持 index 锁时调 sink；rebuild 批间直接 emit。B3 残留的「reconcile 进度 emit 仍在 index 锁内」关闭。
- **锁作用域测试**（确定性，不靠计时）：
  - `crates/iris-core/src/session.rs`：`open_vault_begin_exposes_state_and_progress_off_lock_thread`（begin 后 state/doc_read 可用；对账进度不在持锁调用线程 emit、finish 发 IndexReady）、`rebuild_index_with_releases_lock_between_batches`（进度 sink 内 `index.try_lock()` 全部成功；旧实现失败）。
  - `src-tauri/src/ipc.rs`：`open_vault_reconcile_does_not_block_doc_read`（对账进度 sink 阻塞时 `doc_read` 仍返回；旧实现持 session 锁会卡住）、`export_runs_outside_session_lock`（导出进度 sink 阻塞时 `doc_read` 仍返回；旧实现持 session 锁）。另有 `commands::tests::long_running_metadata_declares_exact_slow_commands`。
- 既有 `crates/iris-core/tests/lock_scope.rs` 仍绿；`cargo test --workspace` 全绿（见 [gates-behavior.txt](gates-behavior.txt) 的 cargo test 段）。不拆 `Session`、不引连接池（ADR-0049 选 C）。

### 2. B3 残余：`reconcile_prefix` 批量化

- `crates/iris-core/src/index.rs::reconcile_prefix` 不再逐篇 `index_file`，改用与 rebuild/reconcile 相同的 `write_batches`（rayon `parse_one` + `BATCH_FILES=200` 篇/事务），仍只处理该前缀；`done/total` 进度、stale 清理、≥`BATCH_FILES` 时 vacuum/checkpoint 语义与旧路径一致。
- 测试：既有 `index::tests::reconcile_prefix_skips_appledouble_and_ds_store` 追加断言 `index_file_calls == 0` 且 `done == total`（`index_file_calls` 是测试计数器——旧实现逐篇会失败）；全部 `index::tests` 通过。
- 未新增 prefix 独立计时 harness；结论由「走批路径 + 与既有批写路径共用」的计数器/单测锁定，不手抄性能数字。

### 3. B40 真实 keydown→paint（闭合 B40）

- `src/editor/perfPaint.ts`：接入浏览器 Event Timing API——观察 `name === "keydown"` 的 `event` entry，`entry.duration` 即事件开始到下一次绘制的时长（spec §4.2 口径），**不是** keydown→rAF。`durationThreshold: 16`（规范最小值，仅上报 ≥16ms 的交互；因此是有下限的趋势值，不冒充全量分布）；不支持 Event Timing 时返回 null。
- `src/editor/DocEditor.tsx`：新增 `onPerfPaint` 测试钩子，仅当测试构建传入它时才挂 observer（生产零 observer）；`src/App.tsx` 在 `perf` 测试模式下将 `onPerfPaint` 记成 `perf_paint` marker（`source=event_timing`）。
- `scripts/perf-gui.sh` 新增 `paint_p95_ms=... samples=... source=event_timing` 输出（同时保留 `frame_proxy_p95_ms` 为 double-rAF 趋势代理，两者都不参与 `--strict`，不得互相冒充）；`docs/spec.md` §4.2、`docs/m5/hardening.md`、`docs/debt.md` B40 同步更新。
- 证据：[perf-gui.txt](perf-gui.txt)（macOS release 基线机、`--strict`，`ok=strict`；head/loadavg/夹具/样本数/已知偏差见文件头；`paint_p95_ms` 与 `frame_proxy_p95_ms` 分行原样记录）。`perfPaint.test.ts` 锁定只接受 keydown 的 event entry 且 duration>0。

### 4. IR allowlist 清零（IR-ALLOW-1/2/3；B49 残余）

- `src/editor/ir.ts`：新增 `isFootnoteBoundaryNode`——只跳过「起点落在脚注定义区间内、终点越过区间末尾」的顶层误并节点（不误伤包含脚注定义的 Blockquote 等正常容器）；`pushFootnoteTails` 在定义行之后的 tail 做 fragment 子文档解析并映射回原文坐标（列表起点裁到列表标记，对齐 comrak 块 span）。所有 `inFootnoteDefinition` 跳过点改为 `skipFootnoteBoundary`，避免误并节点污染 masks/引用等。
- 语料：`tests/corpus/syntax-constructs.json` 追加 `footnote-empty-first-tail-word`、`footnote-empty-first-tail-text`、`footnote-ordered-list-tail`（footnote 组 20 条、全语料 68 条），`expect_filtered` 由 `IRIS_UPDATE_FILTERED=1` 生成并合并；`tests/corpus/syntax-constructs.ir.json` 由 `IRIS_UPDATE_SYNTAX_IR=1` 重生成。Rust `syntax_corpus`、`syntax_filtered` 全过；TS `irCorpus.test.ts` 对全部 68 case 严格 `toEqual` 通过。
- [docs/m5/ir-allowlist.md](../../ir-allowlist.md) 3 行清零并写明关闭证据；`docs/debt.md` B49 更新。

### 5. 收口门禁

- 提交层：`bash scripts/gates.sh --tier commit` 18/18，见 [gates-commit.txt](gates-commit.txt)（head/`dirty=no` 以文件头为准）。
- 行为层：`MIMO_PYTHON=<带 pypdf 的 venv> bash scripts/gates.sh --tier behavior` 9/9（本机已装 pypdf，黄金样例 PDF 文本层对拍不再 SKIP），见 [gates-behavior.txt](gates-behavior.txt)。
- 发布层：`bash scripts/gates.sh --tier release` 28/28（含 154 张视觉回归），见 [gates.txt](gates.txt)。前批 B3 未跑的 154 视觉与完整 release 门在 v0.12.11 补齐。
- 其余：`cargo test --workspace --locked`（iris-core lib 335 passed / 4 ignored，另含新增集成测试）、`cargo clippy -p iris-core --locked --all-targets -- -D warnings`、`cargo fmt --check`、`pnpm typecheck`、`pnpm lint`（0 error；既有 hook warnings 不计）、`pnpm test`、`pnpm build` 均包含在 behavior/release 门中并通过。

## 闭合与残余

- **闭合**：C38（B4 锁边界）、B40（真实 keydown→paint）、B49 残余 IR-ALLOW-1/2/3、B3 的 `reconcile_prefix` 逐篇索引；B3 遗留的「154 视觉 + 完整 release 门未跑」在本批补齐。
- **残余**：无（本批清单内）。未把已登记的未来工作（B5 前端渲染/IPC 第二真相、B6 呈现与视图收口等，见 [plan.md](../../plan.md)）算入本批。
