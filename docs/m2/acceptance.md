# M2 macOS 验收档案（v0.4.0）

> **归档说明**：本文件是 M2 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 日期：2026-12-03（2026-12-04 复核）· 结论：**M2（macOS）技术验收通过，但 v0.4.0 的验收记录与实测存在偏差，由 v0.4.1 收口**；10 查询 DoD **PASS（金样 11/11 + `dogfood/m1b` 120 条 curated 语料全量执行，非真实个人 dogfood）**；视图文件 git 版本化 **PASS（证据为脚本自造 fixture，见 results §2）**；真实个人 dogfood 顺延 M4；Windows 未实测（platforms 承诺 v1.1）。S0–S3/S4 自检修复分别入册 spec v0.29/v0.30；v0.4.1 的契约修订入册 spec v0.31 / ADR-0015。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟
> 基线：`v0.4.0` 版本分支（S0–S6）· 契约：[spec](../spec.md)（v0.30 → v0.31）· [commands](../commands.md) · [platforms](../platforms.md)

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
| S5-2 | 单元格编辑：八类控件 + property.set + 单步撤销 + 失败保留草稿 | **PARTIAL（v0.4.1 修）** | 组件测试 4 项 + `accept-m2-edit.sh` 只覆盖命令级写盘。**复核发现：真实路径下单元格提交会 `attachDoc` 跳走到行笔记（视图消失），且视图路径未接单步撤销；`accept-m2-edit.sh` 的 fixture 专门注册了 `note` 类型才使写回成功** |
| S5-3 | 看板：group 列序/拖拽换列/键盘等价/空列「拖到此处」 | **FAIL（v0.4.1 修）** | 组件测试用 mock 行数据（fields 含 status），**未覆盖 `group` + `columns` 组合**。复核实测：仓库自带 `状态看板.md` 的 `group` 字段未进投影，全部卡片落入「未分组」，拖回「未分组」写 `null` 删键（spec v0.31 / ADR-0015 已修） |
| S5-4 | 视图管理：数据库分区 + 普通列表隐藏 view + view.create 入口 | PASS | FileTree 数据库分区；App 集成测试改走分区 |
| S6-1 | DoD：10 查询复现 | PASS（判据偏弱） | `m2-dod-report.txt`：金样 11/11 + `dogfood/m1b` 120 条 10/10（120/40/40/120/16/120/10/10/80/120 行）。**`dod_sample.rs` 只断言 `rows > 0`，行集退化成 1 行仍 PASS；v0.4.1 改为精确行数断言** |
| S6-2 | 视图文件 git 版本化（提交/diff/合并） | PASS（证据强度低） | `m2-dod-git.txt`（仅一行 `git_versioning_ok=true`）、`m2-dod-view.diff`（13 行）。**取证在临时仓库用脚本自造文件，未触及真实 vault；`MERGE=ok` 在成功/失败两分支都赋值。v0.4.1 改为真实 vault 副本 + 原始 git 输出落盘** |
| S6-3 | E1 成功路径 + 失败注入（prefs 写失败/property.set 冲突/view.addRow 无 folder/逃逸路径） | PASS | 三个 `accept-m2-*.sh` + `m2_error_matrix_failure_injection`（WRITE_CONFLICT 不落盘） |
| S6-4 | 性能：2k/20k 视图查询、`tag:`、DSL 全量、设置即时生效 | PASS | `m2-views-perf.txt`；设置即时生效见 `m2-settings-markers.jsonl`（`settings_effective`） |
| S6-5 | 文档同步：acceptance/results/evidence/roadmap/spec/README/归档 | **FAIL（v0.4.1 修）** | 复核发现：`README.md` / `docs/README.md` / `docs/platforms.md` 自 S0 起未同步（仍写 spec v0.26、M2 待评审）；`docs/m2/archive/*` 18 处相对链接断裂且缺归档 banner；`results.md §4` 悬空引用。均已在 v0.4.1 修复 |
| S6-6 | 版本/门禁：0.4.0 三处同步；fmt/clippy/test、typecheck/lint/test/build | **FAIL（v0.4.1 修）** | 复核实测：`cargo fmt --check` 退出 1（6 处 diff）、`cargo clippy -D warnings` 退出 101（`dod_sample.rs` 未使用参数）；见 §2 |
| S6-7 | 合入 `main` 并打 annotated tag `v0.4.0` | PASS | 合并提交 `d83f735` 与 annotated tag `v0.4.0`（见 [results §5](results.md)） |

## 2. 自动门禁与回归（2026-12-03 记录 · 2026-12-04 复核）

```text
cargo fmt --check                                      通过  ← 复核：实测 6 处 diff，退出 1（不实）
cargo clippy --workspace --all-targets -- -D warnings   零告警  ← 复核：dod_sample.rs 未使用参数，退出 101（不实）
cargo test --workspace                                 358 passed / 0 failed  ← 复核：实测 357 passed / 10 ignored
pnpm typecheck                                         通过
pnpm lint                                              通过
pnpm test                                              39 文件 / 332 passed + 1 skipped
pnpm build                                             通过
check-version.sh 0.4.0                                 三处同步
check-boundaries.sh                                    通过
git diff --check                                       通过
```

> **本节为手抄记录，未经原始输出落盘，因此与实测不符（fmt/clippy 两项实际失败、测试数差 1）。** v0.4.1 起门禁原始输出落盘到 `evidence/v0.4.1/gates.txt`，验收档案只引用该文件，不再手抄数字；v0.4.0 的 fmt/clippy 失败由 v0.4.1 修复（见 [results.md](results.md) §5）。

E1 证据清单（`docs/m2/evidence/v0.4.0/`，脚本实际位于 `scripts/`）：`accept-m2-settings.sh`（窗口级）、`accept-m2-table.sh`（窗口级）、`accept-m2-s4.sh`（查询+tag 抽样）、`accept-m2-edit.sh`（行创建+写回抽样）、`accept-m2-dod.sh`（DoD 金样+curated 库+git 版本化）。

## 3. 残余与降级（详见 [results.md](results.md)）

| 项 | 状态 | 去向 |
|---|---|---|
| 真实个人 dogfood | 未进行 | M4 连续一周 dogfood（curated 120 条不冒充） |
| Windows 实测 | 未进行 | platforms 承诺 v1.1 |
| E1 键鼠/截图（设置/表格）已做；S4/S5 抽样为 headless 降级 | 记录 | 组件测试 + 命令级 E2 覆盖交互；窗口级抽查可后补 |
| 20k 视图查询 p50≈66ms | 记录 | S0 无数值预算；S6 已记录，M3/M4 若体感慢再定预算 |
| `fuzzy` 微基准偶发超时 | 已修（取 5 次最小） | — |

## 4. v0.4.1 收口补丁验收（2026-12-04）

> 本节记录 v0.4.1 对 v0.4.0 验收结论的修正与补充。**门禁原始输出见
> [evidence/v0.4.1/gates.txt](evidence/v0.4.1/gates.txt)**，不再手抄数字
> （v0.4.0 §2 的手抄记录与实测不符，见该节复核标注）。

| 项目 | v0.4.0 结论 | v0.4.1 复核与处置 | 证据 |
|---|---|---|---|
| 门禁 | §2 记「fmt 通过 / clippy 零告警 / 358 passed」 | **实测 fmt 退出 1（6 处 diff）、clippy 退出 101（`dod_sample.rs` 未使用参数）、357 passed**；已修，`gates.sh` 全绿并落盘原始输出 | `evidence/v0.4.1/gates.txt` |
| S5-2 单元格编辑 | PASS | **PARTIAL → 已修**：真实路径下提交会 `attachDoc` 跳走到行笔记；视图路径未接单步撤销。两者均已修，并新增不 mock IPC 的 App 级集成测试（还原修复即失败） | `src/__tests__/AppViewCommit.test.tsx` |
| S5-3 看板 | PASS | **FAIL → 已修**：`group` 未进投影，整列塌成「未分组」，拖回「未分组」写 `null` 删键；`multi_select` 换列会静默丢其它成员。均已修（spec v0.31 / ADR-0015） | `view_query.rs` 看板投影用例、ViewPane multi_select 用例 |
| S6-1 DoD | PASS（`rows > 0`） | 改为**精确行数断言**；金样逐条 `GOLDEN …` 自证 | `evidence/v0.4.1/m2-dod-report.txt` |
| S6-2 git 版本化 | PASS（自造 fixture + 恒真 MERGE） | 改为真实 `dogfood/m1b` 副本 + `git merge` 退出码判定 + 原始 git 输出落盘 | `evidence/v0.4.1/m2-dod-git.txt` |
| S6-5 文档同步 | PASS | **FAIL → 已修**：入口文档自 S0 未同步、archive 18 处断链、缺归档 banner；新增 `check-doc-links.sh` / `check-doc-sync.sh` 进 CI | 两个脚本的自检与实跑 |
| 视图查询性能 | 无预算，阈值宽 60 倍 | spec §4.1 新增预算（2k p95 < 50ms / 20k p95 < 200ms）；下推 + 缓存 + 锁外求值后实测 2k 5.50→1.04ms、20k 65.91→13.66ms | `crates/iris-core/tests/view_perf.rs`、`scripts/perf-views.sh` |
| E1 窗口级 | 设置/表格有窗口级 E1 | **本次未复跑**（当前环境无 GUI 会话）；行创建/写回语义变更由 E2 与前端真实 IPC 集成测试覆盖 | `evidence/v0.4.1/README.md` |

未修复并已登记的缺口见 [architecture.md](../architecture.md) §7.2（编辑器 `textBlocks()` 与内核对 trailer 的块边界归属不一致）与 [results.md](results.md) §3。

## 5. v0.4.2 自检补丁验收（2026-12-04）

> v0.4.1 合入后对照计划与契约自检，发现三处「契约已写、实现未改」的不一致（违反铁律 3）
> 与两处 UI 未消费新契约、一项计划内语料补强未做。门禁原始输出见
> [evidence/v0.4.2/gates.txt](evidence/v0.4.2/gates.txt)（14 项全 PASS）。

| 项目 | v0.4.1 状态 | v0.4.2 处置 | 证据 |
|---|---|---|---|
| spec v0.31「排序缺失值恒在尾部」 | 未实现（null 仍最小） | 已实现；金样自洽求值器拆出排序专用比较器 | `view.rs` `missing_values_sort_last_in_both_directions` |
| spec v0.31「`created/modified` 本地时区」 | 未实现（仍 UTC） | 已实现（`localtime_r`，回退 UTC）；`auto_row_name` 同口径 | `view.rs` `epoch_ms_to_date_uses_local_timezone` |
| commands.md「列宽数值钳制不报错」 | 未实现（按 u32 反序列化） | 已实现；非数值与非法列名仍报错 | `commands.rs` `view_state_columns_clamp_numeric_and_reject_non_numeric` |
| spec v0.31「`row_type` 缺失时禁用新建行」 | 未消费 | ViewPane 按 `folder` + `row_type` 禁用并给出准确 tooltip | `ViewPane.test.tsx` 禁用用例 |
| spec v0.31「`visible=false` 提示 + 打开入口」 | 未消费 | toast 说明 + 「打开」动作 | `App.tsx` `addViewRow` |
| 计划 G4-7 语料边界用例 | 未做 | 6 个边界语料 + 期望文件 + `corpus.rs` 存在性自检（下限提到 10） | `tests/corpus/`、`corpus.rs` `corpus_covers_boundary_cases` |
| 计划「明确不做」登记 §7.2 | 只登记 trailer | 补登 9 项 | `architecture.md` §7.2 |
