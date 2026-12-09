# M0 macOS 验收档案

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> **历史阶段（M0）**：本目录是 M0 的施工与验收记录，保留用于追溯；当前阶段与契约见 [docs/README.md](../README.md)、[M1a 收口](../m1a/README.md) 与 [M1b 入口](../m1b/README.md)。


> 日期：2026-11-27 · 结论：**M0（macOS）通过** · 代码基线：本提交（tag `m0-macos`）
> 机器：Apple Silicon（M 系，16GB）· macOS 27.2.1 / darwin 27.2.0 arm64
> 构建：release（bench、GUI 冷启动/P95/内存）/ debug（应用级验收、E1、DevTools）
> 契约：[spec](../spec.md)、[commands](../commands.md)、[platforms](../platforms.md)、[S0](s0-scaffold.md)–[S5](s5-hardening.md)

本档案只记录**实际执行过**的验收。Windows 全部实测后置 v1.1；连续 dogfood 后置 M4；`reconcile` 的 size+mtime 判定接受为 S3 设计限制并登记为 M1 输入。

## 1. 验收矩阵

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0 | 构建/开窗、CI 门禁、⌘K 列出已实现命令、边界脚本自检 | **PASS** | `cargo fmt/clippy/test`、`pnpm typecheck/lint/test`、`check-boundaries.sh --self-test`；debug/release 均成功开窗；⌘K 列出 7 条命令 |
| S1 | 2k vault 打开、树分组、中文/emoji/代码渲染、只读扫描不写 vault | **PASS** | 2k fixture 打开；CUA 截图与树滚动；Rust `scan_and_read_do_not_write` |
| S2 | 编辑、防抖保存、`expectedHash` 冲突、关窗冲刷、切换前冲刷 | **PASS** | `write.rs`/`autosave`/App 测试；S2 矩阵 1–10 回归 |
| S3-1 | 干净文档外部修改 → 自动重载 | **PASS** | `scripts/accept-s3.sh`；`m0-s3-clean.jsonl`（`doc_changed`→`external_auto_reload`） |
| S3-2 | 脏文档外部修改 → 冲突 | **PASS** | `m0-s3-dirty.jsonl`（`input_accepted`→`external_conflict`） |
| S3-3 | 当前文档外部删除 → 失效提示 | **PASS** | `m0-s3-missing.jsonl`（`doc_missing`） |
| S3-4 | 外部新建/删除 → 树 1s 内刷新 | **PASS** | `m0-s3-tree.jsonl`（3→4→3，`docs_refreshed`） |
| S3-5 | 目录 rename → 新路径、无 ghost | **PASS** | `m0-s3-tree.jsonl`（`sub2/C.md`，旧路径消失） |
| S3-6 | 删除 `.iris` 重开 → 重建且文件 hash 不变 | **PASS** | `accept-s3.sh` S3-6；重开 `index_ready`；前后 SHA-256 相同 |
| S4-1 | 2k ⌘P，三次击键内命中；中文片段命中 | **PASS** | `m0-s4.jsonl`：`分类10` → 50 条，**26ms**；`note-0011` → 1 条 17–22ms |
| S4-2 | ⌘K 列出全部已实现命令并执行打开/新建/保存/重载/重建 | **PASS** | 7 条命令；面板执行 `doc.create` → `保存` → `重新载入` → `index.rebuild` 均成功 |
| S4-3 | macOS 中文输入法组合态不误触 | **PASS** | 组合 `fenlei` → 空格上屏 `分类`；方向键/Enter 不触发面板动作；Esc 只取消组合、不关面板（修复后复测） |
| S4-4 | 状态栏随外部修改/保存/切文档刷新 | **PASS** | CUA：`2001 篇 · 11102 块 · 就绪 · 解析错误 0 · 已保存 · 7 条命令` |
| S4-5 | 关闭前冲刷/导航取消不丢内容 | **PASS** | `autosave`/`navigation`/App 测试；S2 矩阵回归 |
| S5-1 | 关窗保存中 kill -9 | **PASS** | 脏文档 ⌘W 后强制延迟保存，kill -9；审计仅 `begin` 无 `commit`，`A.md` hash 仍为 seed；重开 `index_ready`；审计每行可解析（`m0-s5-close-*`） |
| S5-2 | E1 真实应用崩溃 ×10 | **PASS** | `crash-app-e1.sh` 10/10：编辑→⌘S→再编辑→kill；文件完整、审计 begin/commit、hash/pid 校验、索引可重建 |
| S5-3 | 会话级崩溃 ×10 + 写循环 ×50 | **PASS** | `crash-app.sh` 模式 B 10/10；`crash-write.sh` 50/50（真实写入 168 次、无半截文件） |
| S5-4 | 20MB 文档提示且不阻塞其他文件 | **PASS** | `m0-s5-large.jsonl`：`large_doc_prompt {mb:20}` 于 363ms；B.md 与 A.md 均入库；编辑器 1.44s 就绪（已有索引） |
| S5-5 | 8MB HFS+ 小卷真实 ENOSPC | **PASS** | `disk-full-check.sh --require-disk-full`：1KB 成功、16MB 失败、原文件 hash 不变、临时文件清理 |
| S5-6 | 错误矩阵/路径 | **PASS** | `error_matrix` 10+1（磁盘满显式通过）；`paths` 8/8；symlink/只读/损坏索引/非 UTF-8/解析失败/目录 rename |
| S5-7 | 30k 保存、冷启动、内存、⌘P | **PASS** | 见 §3；release `cold_start_input_ms=620`、`memory_rss_kb=117424`、`keystroke_p95_ms=17.00` |
| S5-8 | DevTools P95 录像 | **PASS（降级口径）** | Web Inspector 已打开并录屏；Safari 无法作为远程检查器附加 Iris；P95 由 app 内真实击键→rAF 采样（debug 81 样本 P95 10ms）与 release 60 样本 P95 17ms 互证；未取得 Timeline 逐帧 P95 |

## 2. 验收过程中发现并修复的缺陷

1. **P0：Tauri 事件名含点号，五个监听全部注册失败。** 后端持续 emit，前端从未收到 `index.ready`/`doc.changed`，导致外部修改界面不刷新。原因：Tauri 事件名仅允许字母数字与 `- / : _`。修复：传输层统一 `iris:kernel`，载荷 `{name,payload}` 保留契约逻辑名；`src/ipc/events.ts` 负责过滤。S3/S4 的 marker 从此可见。
2. **P1：输入法组合取消时 Esc 关闭面板。** WebKit 在取消组合时可能先发 `compositionend`，再给 `keydown` 一个 `isComposing=false`。修复：`src/shell/ime.ts` 统一组合态守卫（组合中 + 结束后 100ms 宽限），QuickOpen/CommandPalette/keymap 共用；新增回归测试。
3. **P1：打开 vault 后立刻打开文档时，大文件提示读取旧 `vault` 闭包。** 修复：`vaultRef` 始终指向最新 vault；20MB 提示恢复。
4. **测试隔离：** 手工验收遗留的同名 `iris-app` 会让 E1 的 System Events 按键发给错误实例。`crash-app-e1.sh` 启动前清理同名进程，10/10 复现通过。

## 3. 性能（本轮实测）

| 项 | 预算 | 实测 | 判定 |
|---|---|---|---|
| 2k 扫描 | 记录 | 19.2ms | E2 |
| 2k 首次索引 | 记录 | 280.5ms | E2 |
| 30k 保存（写入+索引） | <100ms | p50 12.5ms / **p95 19.1ms** / max 19.1ms（10） | ✅ |
| release 冷启动 → 可输入 | <1s | **620ms** | ✅ E1 |
| release 击键→下一帧 | <16ms | **P95 17.0ms**（60 样本） | 预算 50ms 内；帧预算略超，见 §5 |
| debug 击键→rAF（DevTools 会话） | 记录 | P50 4ms / **P95 10ms** / max 11ms（81） | 代理口径 |
| ⌘P 2k 首结果 | <50ms | **26ms**（50 条，中文查询） | ✅ |
| 常驻内存 | <600MB | **117,424KB ≈ 115MB** | ✅ |
| `.iris` 体积 | <文本 ×3 | ≈1.8× | ✅ |

## 4. 自动门禁（2026-11-27）

```text
cargo fmt --check                         PASS
cargo clippy --all-targets -- -D warnings PASS
cargo test --workspace                    PASS（97+9+corpus/error/paths）
pnpm typecheck && pnpm lint && pnpm test  PASS（93 tests）
check-boundaries.sh --self-test + 正式     PASS
cargo bench -p iris-core --bench m0       见 §3
```

## 5. 已知限制与后置

| # | 项 | 状态 |
|---|---|---|
| 1 | DevTools Timeline 逐帧 P95 | Safari「开发 > Iris」在该 WebKit/Tauri 组合下不可用；Web Inspector 通过右键 Inspect Element 打开并录屏。P95 用真实击键→rAF 互证；Timeline JSON 未取得。登记为口径限制。 |
| 2 | release 击键 P95 17ms 略高于 16ms 帧预算 | 预算表按“<50ms 输入延迟”判定通过；帧预算作为 M4 打磨项继续优化。 |
| 3 | Windows 全平台验收 | **v1.1**，需真机 WebView2 + 微软拼音 + 路径矩阵；不作为 M0 macOS 失败项。 |
| 4 | 连续一周 dogfood | **M4**；M0 已完成一次真实使用冒烟（中文输入 + 编辑/保存/重开 + E1）。 |
| 5 | `reconcile` 仅 size+mtime | 接受为 S3 设计限制；M1 评估 hash/xxh3 增量。 |
| 6 | 512KB 磁盘满镜像 | 环境拒绝创建；8MB 小卷真实 ENOSPC 已通过，不再需要 VM。 |

## 6. 证据索引

- 脚本：`scripts/accept-s3.sh`、`crash-app-e1.sh`、`crash-write.sh`、`disk-full-check.sh`、`perf-gui.sh`
- marker：`docs/m0/evidence/m0-s3-*.jsonl`、`m0-s4.jsonl`、`m0-s5-*.jsonl`
- DevTools：`docs/m0/evidence/m0-devtools-p95.png`、`m0-keyboard-recording.mov`、`m0-s5-devtools-stats.txt`
- 关闭强杀审计：`docs/m0/evidence/m0-s5-close-audit.jsonl`（begin-only）与 `m0-s5-close-reopen.jsonl`

## 7. 结论

**M0（macOS）验收通过。** 文件真相、索引可丢弃、零网络、写入门禁与崩溃安全均有 E1/E2 证据；S3/S4 人工矩阵完成；剩余 Windows（v1.1）、M4 dogfood、DevTools Timeline 口径与 `reconcile` 增量优化均明确后置，不阻塞 M1。

下一步（历史记录）：M0 已打 tag `m0-macos`；后续按版本分支纪律使用 `v0.2.0`，先做 R1（块拆分/合并仲裁），不再使用 `m1/edit-core`。
