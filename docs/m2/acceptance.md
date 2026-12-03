# M2 macOS 验收档案（v0.4.0）

> 日期：2026-12-03 · 结论：**M2（macOS）技术验收通过**；10 查询 DoD **PASS**（金样 11/11 + 真实库 120 条抽样）；视图文件 git 版本化 **PASS**；真实个人 dogfood 顺延 M4；Windows 未实测（platforms 承诺 v1.1）。S0–S3/S4 自检修复分别入册 spec v0.29/v0.30，未另开补丁分支（均在 v0.4.0 分支合入前完成）。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟
> 基线：`v0.4.0` 版本分支（S0–S6）· 契约：[spec](../spec.md)（v0.30）· [commands](../commands.md) · [platforms](../platforms.md)

本表是 M2 **唯一**的 pass/fail/证据矩阵；性能数字、残余项与 M3 输入只在 [results.md](results.md) 维护。步骤施工文档已归档到 [archive/](archive/)。

## 1. 验收矩阵

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | 契约冻结：spec §2.6 DSL 分层 / §3.5 设置 / `tag:` 口径 / view_state；commands 五命令+只读 IPC；ADR-0012–0014 | PASS | [archive/s0-contract.md](archive/s0-contract.md)；spec 变更 v0.26–v0.28 |
| S0-2 | 10 查询金样 + 反例 + 设置语料；Rust/TS 共享（m2-settings） | PASS | `tests/corpus/m2-queries.json` 11 条、`m2-settings.json`；`m2_corpus.rs` 6/6 |
| S0-3 | 视图/看板设计基线（屏 7/8）与屏 6 设置评审 | PASS | `design/mockups/7-view-table.html`/`8-view-board.html`；design README M2 对齐节 |
| S1-1 | 设置四项（深浅/字号/栏宽/关于）+ 即时生效 + 重启保持 | PASS | `accept-m2-settings.sh`；`m2-settings-window.png`、`m2-settings-summary.txt`（`dark/19/74` 重启保持） |
| S1-2 | prefs 应用级、读失败回退、写失败不崩溃、越界钳制、schema 写而必验 | PASS | `appearance.test.ts` 10 项（含语料共享/版本过新）；App 集成写失败回退 |
| S1-3 | 全程零 vault 写入 | PASS | `m2-settings-vault-{before,after}.sha256` 逐行一致 |
| S2-1 | `type: view` 解析 + DSL 最小集/全量 + 虚字段 + 三值求值 | PASS | `view.rs` 单测 22 项；`view_query.rs` 10 项 |
| S2-2 | 警告/错误分级（未知 layout 警告不清行集）；错误行号全文绝对 | PASS | `view_query_unknown_layout_warns_but_keeps_rows`；`parse_view_note_error_lines_are_document_absolute` |
| S2-3 | 只读 IPC `views_list`/`view_query` 冻结形状与错误码 | PASS | `session.rs`/`commands.md` 对账；`views_list_and_virtual_fields` |
| S2-4 | 2k/20k 视图查询 E3 观测 | PASS | `m2-views-perf.txt`：2k p50=5.5ms、20k p50=65.9ms（`limit:200`；S0 无数值预算，S6 记录） |
| S3-1 | 只读薄表格：列/行/排序三态/列宽拖拽/行跳转 | PASS | `accept-m2-table.sh`；`m2-table-view.png`/`m2-table-sorted.png`、`m2-table-summary.txt` |
| S3-2 | `.iris/view_state.json` 原子写/钳制/坏文件回默认/删后重建 | PASS | `view_state.rs` 10 项（含 `.iris` 整目录删除）；`m2-table-view-state.json` |
| S3-3 | 空态/错态/窄屏横向滚动/键盘可达/aria | PASS | 窗口级 E1 800×560 `558/1014` 横滚；ViewPane 11 项组件测试 |
| S4-1 | DSL v0.5 全量：not/or/括号/contains/starts_with/is_empty/in/列表 | PASS | `view.rs` 解析/求值 22 项（含优先级/深度上限 64/in 类型不符标错） |
| S4-2 | 金样 10/10（+q11 CJK）行序/行数/字段值对拍 | PASS | `query_golden_executes` 11/11；`m2-dod-report.txt` 金样段 |
| S4-3 | `tag:` 文件树过滤（精确成员/大小写/多 tag AND/与 all: 共存） | PASS | `tree.test.ts` 5 项；`accept-m2-s4.sh`（`tag:注意力` matched=lit-000/lit-001） |
| S4-4 | DSL 全量/`tag:` E3 观测 | PASS | `m2-views-perf.txt`：DSL 全量 2k p50=5.4ms、`tag:` 装配 2k p50=13.9ms |
| S5-1 | `view.create`/`view.addRow` 命令（参数/返回/错误与 commands.md 一致） | PASS | `view_create_and_add_row_commands`（模板/重名/空参/无 folder/非视图） |
| S5-2 | 单元格编辑：八类控件 + property.set + 单步撤销 + 失败保留草稿 | PASS | ViewPane 组件测试 4 项；`accept-m2-edit.sh`（`title=新建文献` 磁盘写入） |
| S5-3 | 看板：group 列序/拖拽换列/键盘等价/空列「拖到此处」 | PASS | BoardPane + ViewPane 看板换列测试（onMoveRow 写回 group） |
| S5-4 | 视图管理：数据库分区 + 普通列表隐藏 view + view.create 入口 | PASS | FileTree 数据库分区；App 集成测试改走分区 |
| S6-1 | DoD：10 查询复现 | PASS | `m2-dod-report.txt`：金样 11/11 + dogfood 120 条 10/10（120/40/40/120/16/120/10/10/80/120 行） |
| S6-2 | 视图文件 git 版本化（提交/diff/合并） | PASS | `m2-dod-git.txt`、`m2-dod-view.diff`（13 行，含 `-rating>=4/+rating>=3`） |
| S6-3 | E1 成功路径 + 失败注入（prefs 写失败/property.set 冲突/view.addRow 无 folder/逃逸路径） | PASS | 三个 `accept-m2-*.sh` + `m2_error_matrix_failure_injection`（WRITE_CONFLICT 不落盘） |
| S6-4 | 性能：2k/20k 视图查询、`tag:`、DSL 全量、设置即时生效 | PASS | `m2-views-perf.txt`；设置即时生效见 `m2-settings-markers.jsonl`（`settings_effective`） |
| S6-5 | 文档同步：acceptance/results/evidence/roadmap/spec/README/归档 | PASS | 本档案 + [results](results.md) + [evidence](evidence/README.md) + `archive/` |
| S6-6 | 版本/门禁：0.4.0 三处同步；fmt/clippy/test、typecheck/lint/test/build | PASS | `check-version.sh 0.4.0`、`check-boundaries.sh`；见 §2 |
| S6-7 | 合入 `main` 并打 annotated tag `v0.4.0` | PASS | 合并提交与 tag（见 results §4） |

## 2. 自动门禁与回归（2026-12-03）

```text
cargo fmt --check                                      通过
cargo clippy --workspace --all-targets -- -D warnings   零告警
cargo test --workspace                                 358 passed / 0 failed
pnpm typecheck                                         通过
pnpm lint                                              通过
pnpm test                                              39 文件 / 332 passed + 1 skipped
pnpm build                                             通过
check-version.sh 0.4.0                                 三处同步
check-boundaries.sh                                    通过
git diff --check                                       通过
```

E1 证据清单（`docs/m2/evidence/v0.4.0/`）：`accept-m2-settings.sh`（窗口级）、`accept-m2-table.sh`（窗口级）、`accept-m2-s4.sh`（查询+tag 抽样）、`accept-m2-edit.sh`（行创建+写回抽样）、`accept-m2-dod.sh`（DoD 金样+真实库+git 版本化）。

## 3. 残余与降级（详见 [results.md](results.md)）

| 项 | 状态 | 去向 |
|---|---|---|
| 真实个人 dogfood | 未进行 | M4 连续一周 dogfood（curated 120 条不冒充） |
| Windows 实测 | 未进行 | platforms 承诺 v1.1 |
| E1 键鼠/截图（设置/表格）已做；S4/S5 抽样为 headless 降级 | 记录 | 组件测试 + 命令级 E2 覆盖交互；窗口级抽查可后补 |
| 20k 视图查询 p50≈66ms | 记录 | S0 无数值预算；S6 已记录，M3/M4 若体感慢再定预算 |
| `fuzzy` 微基准偶发超时 | 已修（取 5 次最小） | — |
