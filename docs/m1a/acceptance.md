# M1a macOS 验收档案（v0.2.6）

> **归档说明**：本文件是 M1a 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 日期：2026-11-30 · 结论：**M1a（macOS）技术验收通过；v0.2.6 自检补丁通过；release 冷启动与真实 dogfood 明确为 PARTIAL**
> 基线：`v0.2.0`–`v0.2.5` tag 不动；本档案对应 `v0.2.6` 补丁分支
> 机器：Apple Silicon（M 系，16GB）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟
> 契约：[spec](../spec.md)（v0.22）· [commands](../commands.md) · [platforms](../platforms.md)

本表是 M1a **唯一**的 pass/fail/证据矩阵；性能数字、残余项与 M1b 输入只在 [results.md](results.md) 维护。Windows 实测后置 v1.1；真实个人 dogfood 后置 M4。

## 1. 验收矩阵

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | R1 无头事务语料（拆分/合并/撤销/粘贴/跨行） | PASS | `tests/corpus/block-id-transactions.json` × `blockIds.test.ts` × Rust `corpus.rs` |
| S0-2 | 拆分留前块 ID、合并保前删后 | PASS | 语料 + CM6 事务测试 + `evidence/m1a-s0-r1-disk.txt`（v0.2.0 基线） |
| S0-3 | 冻结幂等、重复/非法永不 effective | PASS | `freeze_*`、`block_ids_are_indexed_and_duplicates_demoted_then_restored` |
| S0-4 | 光标不入 ID、源码模式可见 | PASS | atomicRanges 测试 + `m1a-s0-normal/source.png`（v0.2.0 基线） |
| S0-5 | 除 `block.freeze` 外无写入 | PASS | 写路径审计 + E1 磁盘校验 |
| S0-6 | `block.get` 双查询一致 | PASS | `block_get_by_address_and_id_agree` + E1 marker |
| S1-1 | 五类链接入库（doc/block/同文档/embed/附件排除） | PASS | golden `tests/fixtures/links/` + `indexes_five_link_kinds_*` |
| S1-2 | 路径逃逸拒绝（`../`、绝对、盘符、反斜杠、symlink） | PASS | `resolver::*`、`paths.rs` 8/8、symlink 测试 |
| S1-3 | 外部目标修改 1s 内状态更新 | PASS | `external_target_change_updates_links_within_one_second` |
| S1-4 | 双 rebuild 行集一致且文件 hash 不变 | PASS | `rebuild_links_are_stable_and_do_not_touch_files` |
| S1-5 | 坏链接不拖垮他文件 | PASS | `external_and_attachment_links_are_ignored_and_bad_link_isolated` |
| S1-6 | 2k 带链接首索引记录 | PASS | [results §1](results.md#1-性能基线2026-11-30)（bench 563.5ms） |
| S2-1 | 链接/块引用落盘标准 Markdown | PASS | E1 磁盘 `m1a-s2-disk.txt`（v0.2.0 基线） |
| S2-2 | `[[` 不落盘 wikilink | PASS | sanitizer 单测 + E1 全程磁盘无 `[[` |
| S2-3 | 首次引用经 freeze 写全库唯一 ID | PASS | E1 marker 与磁盘一致（v0.2.0 基线） |
| S2-4 | copyLink/徽记复制标准块引用 | PASS | E1 剪贴板校验 + 单测 |
| S2-5 | 链接插入只产生当前编辑事务；跨文件仅 freeze | PASS | 写路径审计 + 保存失败保留原文测试 |
| S2-6 | 命令目录/注册表/面板一致 | PASS | 命令面板 E1 + `commands.md` 登记 |
| S3-1 | 21 条真实链接/反链往返 | PASS | E1 21→22 条（`m1a-s3-backlinks.jsonl`，v0.2.0 基线） |
| S3-2 | 块引用反链定位到具体块 | PASS | `backlink_located` offset（`#1/¶2`） |
| S3-3 | 目标编辑不刷新历史快照 | PASS | E1 快照逐条相等 |
| S3-4 | 悬空不丢快照、可找回 | PASS | `m1a-s3-dangling.png` + 状态转换断言 |
| S3-5 | 面板 1s 内刷新不打断编辑 | PASS | `backlinks_loaded ms=122`（含 120ms 防抖） |
| S3-6 | 设计屏 4 核心结构一致 | PASS | `m1a-s3-panel*.png`、窄屏 880px 收起 |
| S4-1 | 大纲与标题树一致 | PASS | E1 `outline_probe` 3 标题；`v0.2.3/m1a-s4-outline-embeds.jsonl` |
| S4-2 | 30k 定位准确 | PASS | `outline_offsets_are_exact_in_30k_doc` + E1 `outline_located` |
| S4-3 | 嵌入只读且不写入 | PASS | E1 SHA256 前后一致（`v0.2.3/m1a-s4-disk.txt`） |
| S4-4 | 缺失目标/附件显示快照/占位 | PASS | `v0.2.3/m1a-s4-missing.png`、`m1a-s6-err-attachment.png` |
| S4-5 | 悬停卡来源 = 来源文档/块，不是目标 | PASS | `linkHover.test.ts` + E1 `links_for_source` source 字段断言 + `v0.2.3/m1a-s4-hover.png` |
| S4-6 | 设计屏 1/2 结构一致 | PASS | `v0.2.3/m1a-s4-*.png` |
| S5-1 | 附件进浏览器不增 docs/blocks | PASS | 单测 + E1 对照（`v0.2.3/m1a-s5-disk.txt`） |
| S5-2 | 2k 文档 + 附件可响应 | PASS | E1 `files_refreshed ms=283`（2000 md + 100 附件） |
| S5-3 | 路径逃逸不列出 | PASS | `file_list_skips_symlinks_and_never_escalates` + E1 |
| S5-4 | 外部变化 1s 内刷新 | PASS | E1 外部删除附件 1s 内 2→1 |
| S5-5 | 文件浏览器状态保持（折叠/附件条/当前目录） | PASS | `FileTree.test.tsx` 10/10（首次异步清单、刷新不重置折叠、切换清除附件、坏目录回退） |
| S5-6 | 设计屏 1 结构一致 | PASS | `v0.2.3/m1a-s5-*.png` |
| S6-1 | 摘录工作流（curated corpus，demo） | **PARTIAL** | 29→30 条、快照不刷新、点击定位、现场冻结 + `[[` 插入均过；语料为人工构造，不是真实个人 dogfood（`v0.2.3/m1a-s6-dogfood.jsonl`） |
| S6-2 | 29 条链接/反链往返（demo） | **PARTIAL** | 24 块 + 2 嵌入 + 3 文档，全 `ok`；计数与三类均由脚本精确断言 |
| S6-3 | 无数据丢失/半截写入 | PASS | `crash-write.sh` 50/50、`crash-app-e1.sh` 5/5、`disk-full-check.sh`；E1 审计与 hash 校验；v0.2.3 归档见 `v0.2.3/m1a-crash-*`、`m1a-disk-full.txt` |
| S6-4 | 错误矩阵有用户可见状态 | PASS | 八场景全部由 `accept-s6-errors.sh` 断言：`doc_save_error`、`doc_readonly`、`parse_errors=1`、`invalid_links` 占位；`v0.2.3/m1a-s6-err-*.png` |
| S6-5 | IME 回归（组合态不误触、拆分/合并不回退） | PASS | A1–A4 + A5 真实键入 `[[` 断言无 `completion_opened`；`v0.2.3/m1a-s6-ime.jsonl` |
| S6-6 | 性能硬门槛与新操作记录 | **PARTIAL** | v0.2.5 `perf-gui.sh --strict`：debug 2k 冷启动 900ms、内存 128MB、击键 p95 23ms；bench 保存 p95 17.1ms；20k/500MB 规模通过。release 端到端 AX 探针本机失败，release 冷启动不冒充达标 |
| S6-7 | 验收矩阵每行有证据 | PASS | 本表证据列全部可追溯至 `evidence/` 或测试名 |
| S6-8 | 分支无临时钩子/调试输出 | PASS | 测试钩子仅 `cfg!(debug_assertions)`；`check-boundaries` 通过；diff 审计无 console 业务输出 |

## 2. 自动门禁与回归（2026-11-30）

```text
cargo fmt --check                 通过
cargo clippy --workspace --all-targets -- -D warnings  零告警
cargo test --workspace --locked   224 passed / 5 ignored（194 lib + 9 app + 21 集成）
cargo bench -p iris-core --bench m0                    全项输出（见 results §1）
pnpm typecheck                    通过
pnpm lint                         通过
pnpm test                         31 文件 / 246 passed + 1 skipped
pnpm build                        通过
check-version.sh                  0.2.6 三处同步
check-boundaries.sh --self-test   通过（含 R4 平台 API 白名单）

S0–S2 在 v0.2.1 复跑通过；S3 在 v0.2.3 overlay 主壳下复跑通过（证据 `v0.2.3/m1a-s3-*`）；v0.2.4 主壳/文件树 E1 重跑通过（证据 `v0.2.4/`）；v0.2.5 主壳/文件树 E1 重跑通过（证据 `v0.2.5/`）；v0.2.6 无 UI 变更，沿用 v0.2.5 E1。S0–S2 证据仍引用 v0.2.0 顶层文件，未被覆盖。
```

## 3. 处置过的问题

1. **S4 悬停来源错误**：`linkHover` 曾用 `targetDoc/targetBlock` 当“来源”；已改为 `sourceDoc/sourceBlock/sourceTitle`，单测与 E1 数据断言同步。
2. **S5 文件树状态**：刷新重置折叠、附件路径条残留、当前目录不存在；已改为首次 seeding + prune、选择变化清附件、坏目录回退。
3. **E3 索引状态竞态**：`index.ready` 早于 vault epoch 更新，`index_status` 不刷新；打开 vault 后主动 `refreshIndex`，E3 的 `parse_errors=1` 可断言。
4. **E5 只读保存**：旧脚本只 chmod vault，索引也失效；现预建索引、只读根目录、保留 `.iris` 可写，保存失败有 `doc_save_error`、无 `doc_saved`、文件 hash 不变。
5. **E8 逃逸链接**：旧证据只证明不入表；现 `invalid_links` 只读查询 + `〔非法链接 · 路径〕` 可见占位，且原文保留。
6. **IME A5**：旧脚本只按一个 `[`；现真实键入 `[[` 并用 `completion_opened` marker 断言不误触。
7. **dogfood 口径**：`dogfood/m1a` 是 curated acceptance corpus，不是真实个人 dogfood；S6-1/2 标 PARTIAL，真实 dogfood 顺延 M4。
8. **release 冷启动**：release 禁用测试钩子，AX 自动打开路径在本机未稳定取得编辑器焦点；不再用 debug 876ms 代表 release，S6-6 标 PARTIAL。
9. **v0.2.2 主壳布局错误**：tab 栏在原生标题栏下方形成两层；侧栏保留 vault 头；分隔条用上下两条 border。v0.2.3 改为 titlebar overlay、删除 vault 头、单线分隔，并补齐 File Tree Alternative 双工具条与文件夹标题。

## 4. 降级口径

| 项 | 口径 |
|---|---|
| Windows | v1.1 真机验收，不在 M1a 承诺 |
| release 冷启动 | PARTIAL；脚本 `scripts/perf-release-blackbox.sh` 可复跑，需辅助功能权限 |
| 真实个人 dogfood | 顺延 M4；M1a 只证明 demo 语料上的功能/磁盘正确性 |
| DevTools Timeline 逐帧 | 沿用 M0 限制；击键→rAF 采样互证，不伪造 Timeline JSON |

## 5. v0.2.3 主壳与文件树补充验收

| 项目 | 结果 | 证据 |
|---|---|---|
| 窗口顶栏与红绿灯同层；无第二条正文顶栏 | PASS | `v0.2.3/m1a-tree-chrome.png`、`m1a-tabs-default.png`；窗口拖拽移动通过（`m1a-tree-dragged.png`） |
| 侧栏无独立 vault header；树根即库名 | PASS | `v0.2.3/m1a-tree-shell.png` |
| 文件夹工具条：新建文件夹/排序/全部折叠/全部展开 | PASS | `folder_created path=资料`、`folders_bulk_toggled`；空目录磁盘可验证 |
| 文件工具条：关闭/搜索/排序/eye/新建笔记 | PASS | `file_pane_toggled`、`file_search_changed`、`file_view_changed`、`doc_created` |
| 文件夹标题、单线分隔、文件行 1px 分隔 | PASS | `m1a-tree-shell.png`、`m1a-tree-folder-created.png`；`file_tree_geometry.divider.h=7` |
| `folder.create` 后端：单层 must-not-exist、非法名/父目录/重名 | PASS | `write::tests::create_folder_*`、`folder_create_command_creates_empty_folder` |
| `file_list` 返回空目录与 mtime | PASS | `vault::tests::file_list_includes_md_and_attachments_skips_hidden` |
| 文档标签/文件菜单/面板/设置齿轮回归 | PASS | `accept-shell-tabs.sh`、S3/S4/S5/S6 E1 重跑 |
| 窄屏 880×800 主壳可用 | PASS（截图） | `v0.2.3/m1a-tabs-narrow.png` |

v0.2.3 前端门禁：25 文件 / **221 passed + 1 skipped**；Rust：**214 passed / 5 ignored**。S3/S4/S5/S6 错误矩阵、IME、demo corpus 与崩溃/ENOSPC 均在 overlay 主壳下重跑通过；v0.2.2 及更早证据不被覆盖。

## 6. v0.2.4 视觉与交互精修验收

| 项目 | 结果 | 证据 |
|---|---|---|
| 顶栏 38px、tab 168×30、按钮 24×24 | PASS | `v0.2.4/m1a-shell-tabs.jsonl` 的 `chrome_geometry`；`m1a-chrome-zoom.png` |
| 红绿灯与栏中心对齐（误差 ≤1px） | PASS | 2x 特写实测中心 18.5 vs 栏中心 19；`m1a-chrome-zoom.png` |
| 文件树去三层胶囊；工具条 32、行 28、标题 28 | PASS | `v0.2.4/m1a-tree-shell.png`；`file_tree_geometry` 断言 |
| 文件面板关闭后“显示文件清单”可重开 | PASS | `m1a-tree-file-pane-closed.png`、`m1a-tree-file-pane-reopened.png` |
| 文件树/文件清单键盘 tree/listbox 与独立 cursor | PASS | `FileTree.test.tsx`（方向键/Home/End/Enter、附件选中） |
| 四类浮层统一焦点陷阱、`aria-modal`、Esc/焦点还原 | PASS | `Modal.test.tsx`、`ConflictDialog.test.tsx`、`CommandPalette.test.tsx`、`QuickOpen.test.tsx`；`m1a-tree-new-folder-dialog.png` |
| 880px 右栏自动收起，状态与视觉一致 | PASS | `m1a-tabs-narrow-panel.png`；`panel_toggled reason=narrow` |
| 左栏/右栏可调宽并记忆 | PASS | `Resizer` 单测；左右栏宽度 localStorage 持久化 |
| 次要文本对比度 ≥4.5:1 | PASS | `--text-secondary` 实测 5.46:1 on shell、6.14:1 on paper |
| 状态栏左右分组、错误 popover、齿轮 20px | PASS | `m1a-tree-shell.png`、`StatusBar.test.tsx` |
| 文案：扫描警告中文、去重复索引前缀、术语统一 | PASS | `copy.test.ts`、`FileTree.test.tsx` |

v0.2.4 前端门禁：28 文件 / **233 passed + 1 skipped**；Rust 未改，**214 passed / 5 ignored**。E1：`accept-shell-tabs.sh`、`accept-shell-tree.sh` 均通过，证据 `evidence/v0.2.4/`。

已知取舍：条件卸载模态的退出动画保持即时关闭（避免 160ms 内焦点/惰性悬空）；编辑器标题排版、语法标记显隐、深色主题切换仍归 M4。

## 7. v0.2.5 地基收口验收

| 项目 | 结果 | 证据 |
|---|---|---|
| NFC 身份键/磁盘原形 IO：NFD 文件可解析、可链接 | PASS | `path::tests::resolve_existing_nfc_finds_disk_form`、`index::tests::nfc_link_finds_nfd_target_file` |
| 重复 NFC 键不静默取第一行；链接悬空并告警 | PASS | `index::tests::duplicate_nfc_key_is_ambiguous_not_first_row`、`link.insert` 歧义返回悬空 |
| 符号链接全链路不跟随；`doc.create`/`folder.create` 拒绝内部 symlink 目录 | PASS | `write::tests::create_rejects_internal_symlink_dir`、`file_list_skips_symlinks_and_never_escalates`、路径解析测试 |
| 链接路径 `#`/`%` 编码与解析往返 | PASS | `resolver::tests::link_destinations_escape_hash_and_percent_roundtrip`、`commands::tests::link_insert_escapes_hash_in_filename` |
| 写入保留 mode；macOS ACL/xattr 尽力复制 | PASS | `write::tests::write_preserves_existing_mode`、`write_preserves_macos_xattr`、`write_rejects_non_markdown_and_iris_cache` |
| 可选参数类型严格校验 | PASS | `commands::tests::optional_params_wrong_type_are_invalid` |
| 外部修改数据 oracle：干净自动重载、脏缓冲冲突、保存中冲突、并发事件只取最新 | PASS | `App.test.tsx` 对应五条集成测试；断言编辑器/coordinator 内容与 `doc.save` 调用 |
| 标签切换先保存，保存失败不切换且保留缓冲 | PASS | `App.test.tsx` 标签切换用例（受控 coordinator）；真实 `SaveCoordinator` 由 `autosave.test.ts` 与 `commands.test.ts` 集成覆盖 |
| 切换文档后旧 outline/backlinks 不可返回 | PASS | `panelQueries.test.tsx`；面板查询按 doc/open/tab 失效 |
| 偏好坏数据不崩溃；折叠全部可跨重启；ErrorBoundary 可恢复 | PASS | `FileTree.test.tsx`、`AppErrorBoundary.test.tsx`、`prefs.ts` |
| 浮层焦点/冲突不可关闭/只读状态 | PASS | `Modal.test.tsx`、`ConflictDialog.test.tsx`、`DocEditor.test.tsx` |
| 性能 strict 门禁：冷启动 <1s、内存 <600MB、输入 P95 <50ms | PASS | `v0.2.5/m1a-perf-gui.txt`（900ms / 131488KB / 23ms，`ok=strict`） |
| 规模：20k 文档 / 约 500MB 文本，索引 < 文本 ×3 | PASS | `v0.2.5/m1a-scale-20k.txt`（513,727,000B 文本，索引 2.27×，生成 1.9s / 扫描 1.7s / 索引 259.8s） |
| 崩溃注入每轮覆盖真实写入，文件完整、索引可重建 | PASS | `v0.2.5/m1a-crash-session.txt`（10 轮 / 19 次写入） |
| E1 主壳/文件树回归 | PASS | `v0.2.5/m1a-shell-tabs.*`、`m1a-shell-tree.*` |
| 版本与边界 | PASS | `check-version.sh 0.2.5` 三处同步；`check-boundaries.sh --self-test` 与实跑通过（含 R4 平台 API 白名单） |

v0.2.5 前端门禁：31 文件 / **245 passed + 1 skipped**；Rust：**222 passed / 5 ignored**。视觉无变更，v0.2.4 的视觉基线继续有效。插件 caller/capability、FileTree 整体拆分与 release 冷启动仍明确留待后续。

## 8. v0.2.6 自检补丁验收

| 项目 | 结果 | 证据 |
|---|---|---|
| 原子写不得把旧 mtime 复制到新文件 | PASS | `write::tests::write_advances_mtime_on_save`；旧 `COPYFILE_METADATA` 下该测试失败（before == after），改为只复制 ACL/xattr 后通过 |
| 同字节长度保存不会被索引对账误判 | PASS | 索引对账使用 size + mtime；mtime 推进由上一行测试保证；spec §2.9 增补“写入时间戳” |
| 索引不可用时 `doc_exists` 按 NFC 回退 | PASS | `session::tests::doc_exists_falls_back_to_nfc_when_index_unavailable` |
| 真实 `SaveCoordinator` + 真实 `docSaveExecutor`，只 mock IPC 传输 | PASS | `commands.test.ts` “真实 SaveCoordinator 经 docSaveExecutor 只 mock 传输层即可落盘” |
| 写入路径崩溃安全不因 mtime 修正回退 | PASS | `v0.2.6/m1a-crash-session.txt`（10 轮 / 17 次写入，文件完整、索引可重建） |
| 文档与版本同步 | PASS | spec v0.22、ADR-0008、roadmap v0.2.6；`check-version.sh 0.2.6` 三处同步 |

v0.2.6 无 UI/视觉变更，E1 与 strict 性能沿用 v0.2.5 证据（`evidence/v0.2.5/`）。前端门禁：31 文件 / **246 passed + 1 skipped**；Rust：**224 passed / 5 ignored**。
