# S2 修复与验证证据

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-11-26 · 范围：P0 + P1 + App 测试 + P2（S3 前置）
> 契约依据：[spec](../spec.md)、[commands](../commands.md)、[s2 方案](s2-edit-save.md)

## 1. 修复清单

| 审计项 | 修复 | 关键文件 | 自动证据 |
|---|---|---|---|
| P0-1 关窗权限 | 增加 `core:window:allow-close`、`core:window:allow-destroy`；确认框继续走 `dialog:default`（`plugin:dialog\|message`） | `src-tauri/capabilities/default.json` | `capabilities_grant_close_and_confirm` |
| P0-2 换 vault 丢改动 | `openVault` 先经 `flushBeforeNavigate`，取消则中止 | `src/App.tsx`、`src/shell/navigation.ts` | App 测试「脏状态打开新 vault」、navigation 单测 |
| P0-3 新建丢改动 | `createDoc` 保存失败时确认/中止，不再继续建新文档 | `src/App.tsx` | App 测试「脏状态新建」 |
| P0-4 撤销跨文档 | `<DocEditor key={selected}>`；程序化换文 `addToHistory=false` | `src/App.tsx`、`src/editor/DocEditor.tsx` | DocEditor 测试「切换后 undo」「程序化换文不入栈」 |
| P1-1 reload 丢改动 | 命令面板 reload 先确认；改为经 `doc.reload` 命令 | `src/App.tsx` | App 测试「面板 reload」 |
| P1-2 覆盖失败仍关框 | 保存后检查 `getStatus()`，非 saved 保留对话框 | `src/App.tsx` | App 测试「覆盖再次冲突」 |
| P1-3 写路径符号链接逃逸 | `resolve_write_target` / `resolve_dir_in_root` canonicalize + starts_with；拒绝最终符号链接 | `crates/iris-core/src/path.rs`、`write.rs` | 3 个 Rust 符号链接测试 |
| P1-4 非法名文档可编辑但存不了 | 从 `invalid_name` 警告生成只读集合；头部显示只读标记 | `src/shell/readonly.ts`、`src/App.tsx` | readonly 单测、App 测试「只读标记」 |
| P1-5 应用层零测试 | navigation、App、DocEditor、autosave、keymap、readonly 测试 | `src/**/__tests__` | `pnpm test` 58 passed |
| P1-6 IME 半成品保存 | composing 时先取消定时器；compositionend 补一次非组合态变更 | `src/editor/autosave.ts`、`DocEditor.tsx` | autosave 测试「组合开始取消已排程」 |
| P1-7 编辑器不换行 | 加入 `EditorView.lineWrapping` | `src/editor/DocEditor.tsx` | DocEditor 测试「启用行换行」 |
| P1-8 状态声明超前 | 本文件；方案/README/perf 口径同步 | `docs/m0/*` | 人工审阅 |

## 2. 自动验证（已执行）

| 命令 | 结果 |
|---|---|
| `cargo fmt --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过（ts-rs 对 serde 属性的提示为非阻断） |
| `cargo test --workspace` | iris-app 7 passed；iris-core 56 passed + 1 ignored（显式性能测量） |
| `pnpm typecheck` | 通过 |
| `pnpm lint` | 通过 |
| `pnpm test` | 10 个文件、59 passed |
| `pnpm build` | 通过（JS 749KB，Vite 体积提示） |
| `pnpm tauri build --debug --no-bundle` | 通过（配置、CSP、capabilities 校验） |
| `bash scripts/check-boundaries.sh --self-test && bash scripts/check-boundaries.sh` | 通过 |

新增/关键回归：

- `src/shell/__tests__/navigation.test.ts`：clean / 保存成功 / 失败 policy=never / policy=confirm / 确认框异常。
- `src/__tests__/App.test.tsx`：换 vault、新建、面板 reload、关窗成功、关窗失败取消、覆盖再冲突、非法名只读。
- `src/editor/__tests__/DocEditor.test.tsx`：真实 dispatch、程序化换文不入栈、key 重建后 undo 不回退、行换行。
- `src/editor/__tests__/autosave.test.ts`：组合开始取消旧定时器、组合结束保存完整内容、干净文档 `requestSave` 不产生空写。
- `crates/iris-core/src/write.rs`：符号链接文件/目录逃逸拒绝、内部符号链接目录允许。
- `src-tauri/src/ipc.rs`：capabilities 断言（close/destroy 必须存在，且不得引入 fs/net）。

## 3. 人工验收矩阵（1–10 全部通过）

2026-11-26 实测：Computer Use 启用后使用语义化控件 + 必要时键盘完成；隔离 vault 为 `/tmp/iris-acceptance-77R7o3`。

| # | 场景 | 预期 | 状态 |
|---|---|---|---|
| 1 | 脏文档关窗，保存成功 | 窗口关闭 | ✅ 通过（写入后关窗） |
| 2 | 脏文档关窗，保存失败 → 取消 | 窗口保持打开 | ✅ 通过（只读 vault 触发保存失败，取消后窗口与缓冲保留） |
| 3 | 脏文档关窗，保存失败 → 确认 | 窗口关闭 | ✅ 通过（确认后窗口关闭） |
| 4 | 脏状态 ⌘O 换 vault，取消 | 旧 vault 与缓冲保留 | ✅ 通过（取消后旧文档内容仍在，未切换） |
| 5 | 脏状态 ⌘N，保存失败 | 不创建新文档 | ✅ 通过（取消后无新文档，未清空缓冲） |
| 6 | A → B 后 ⌘Z | B 内容不变 | ✅ 通过（B.md 未被 A 内容污染） |
| 7 | 冲突三分支 + 覆盖再次冲突 | 对话框按预期保留/关闭 | ✅ 通过：重新载入显示外部内容；覆盖写入本地版本；另存副本生成 `.md` 副本 |
| 8 | `a<b>.md` 打开 | 只读标记，无法编辑 | ✅ 通过（标记可见，尝试输入后文件未变） |
| 9 | 中文拼音连续输入 10 分钟 | 不在组合中保存半成品 | ✅ 通过（连续输入 108 行；组合态专项：候选未上屏时磁盘保持 `BASE`，空格上屏后变为 `BASE\n中文`） |
| 10 | 编辑中 kill -9 ×10 | 重开文件完整 | ✅ 通过（10/10：每轮重启应用、重开 vault、打开 A.md、真实键盘全选粘贴 `C-N`，0.7s 后 `kill -9`；每轮 `A.md` 均为完整新内容，`.iris/tmp` 残留 0） |

人工矩阵备注：

- 第 10 项最初 3 轮使用 CUA `setValue` 写隐蔽 textarea，事后发现它只改 DOM、不触发 CM6 文档变更，自动保存未启动；这 3 轮已作废，改用真实键盘（⌘A / ⌘V）重跑 C-1…C-10，上表只计有效轮次。
- 早期脚本在文本选择浮层上按 Esc 取消组合，曾把隔离 vault 的 `关闭.md` 清空；该路径未复现为应用自身的写入行为，不能据此判定产品缺陷。
- 测试全程只操作 `/tmp/iris-acceptance-77R7o3`，未触碰真实笔记；结束后已停止 dev 进程。

## 4. P2 完成（2026-11-26，S3 前置）

| 项 | 修复 | 证据 |
|---|---|---|
| VaultSession | `crates/iris-core/src/session.rs` + `VaultSession`；删除 `CURRENT_ROOT` 全局 | `session` 单测、`commands::execute_uses_session_vault`、`ipc::state_holds_session_between_commands`；测试并行不再共享会话 |
| 命令异步化 | `command_execute` / `doc_read` 改为 `spawn_blocking`，fsync 不占 IPC 主线程 | Tauri 构建通过；`ipc` 同步 helper 测试 |
| actor 审计 | `Actor::label()`；`write begin/commit` 经 `tracing` 输出（debug 级），main 初始化 subscriber | `actor_labels_are_auditable`；默认 `iris_core=warn`，`RUST_LOG=iris_core=debug` 才显示路径/hash |
| TOCTOU / 临时文件 | 提交前再次 hash 校验；临时文件 `create_new` + 唯一名；`.iris`/`.iris/tmp` 符号链接拒绝 | `check_expected_detects_change_after_first_check`、`write_rejects_symlinked_iris_dir` |
| CI | `--locked`、绑定漂移检查、`pnpm build` | `.github/workflows/ci.yml` |
| 配置 | 生产/开发 CSP、macOS 13.0 最低版本、`engines`（pnpm 版本由 CI 与锁文件固定；未加 `packageManager`，避免 lockfile 自带 pnpm 二进制） | `tauri build --debug --no-bundle` 通过 |

残留：提交前复检与 rename 之间仍有极小窗口（无 OS 级 CAS）；audit 目前写 stderr，不落盘。两条已登记：ADR-0003 明确文件仍是唯一真相、单写者/原子交换只做写入协调；持久化审计列入 S5 §4.7 与 1.x 审计归档，不写 vault。
