# v0.4.1 证据目录（M2 收口补丁）

> 日期：2026-12-04 · 分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟；**S** 环境性 SKIP（不得计入通过）。
> 本目录只覆盖 v0.4.1；v0.4.0 的证据保留在 [../v0.4.0/](../v0.4.0/)，**不覆盖**（docs/README.md 维护规则 8）。

## 脚本与产出

| 脚本 | 覆盖 | 产出 | 等级 |
|---|---|---|---|
| `scripts/gates.sh` | 全部门禁原始输出（fmt / clippy / test / 绑定漂移 / 版本 / typecheck / lint / test / build / 边界 / 文档链接 / 文档同步 / diff --check） | `gates.txt` | 门禁 |
| `scripts/accept-m2-dod.sh` | 金样 11/11（逐条 `GOLDEN …` 自证）+ curated 语料 10 查询**精确行数** + 真实 vault 副本上的 git 版本化（原始 `git log` / `diff` / 合并后文件落盘） | `m2-dod-report.txt`、`m2-dod-git.txt`、`m2-dod-view.diff` | E2 + git 取证 |
| `scripts/accept-m2-edit.sh` | `view.addRow` + `property.set` 磁盘写入（行类型与 visible 新语义） | **本次未产出**：脚本已按 v0.4.1 语义更新（fixture 去掉专门注册的 `note` 类型、视图声明 `row_type: source`、断言改为 `type: source`），但当前环境无 GUI 会话，真实应用进程无输出/无 marker，**未复跑，不得计入通过** | — |
| `scripts/perf-views.sh --full` | 视图查询性能门（spec §4.1：2k p95 < 50ms / 20k p95 < 200ms） | `m2-views-perf.txt` | E3 |

## 与 v0.4.0 证据的差异（本次修复的正是这些）

| 项 | v0.4.0 | v0.4.1 |
|---|---|---|
| 门禁结论 | 手抄（`acceptance.md` §2 写「fmt 通过 / clippy 零告警 / 358 passed」，实测 fmt 退出 1、clippy 退出 101、357 passed） | `gates.txt` 落盘原始输出，验收档案只引用该文件 |
| DoD 真实库 | `assert!(rows > 0)`——行集退化成 1 行仍 PASS | 精确行数断言（120/40/40/120/16/120/10/10/80/120） |
| DoD git 版本化 | `mktemp` 里 heredoc 自造视图文件；`MERGE=ok` 在成功/失败两分支都赋值；证据只有一行 `git_versioning_ok=true` | 真实 `dogfood/m1b` 副本；`MERGE` 由 `git merge` 退出码决定；`git log` / `diff` / 合并后文件全部落盘 |
| 金样自证 | 报告只有 `test query_golden_executes ... ok` | 逐条 `GOLDEN <name> ok layout=… rows=…` |
| 视图查询预算 | spec §4 无条目；阈值 1s/5s（比实测宽 60 倍） | spec §4.1 有预算；阈值即预算（50ms / 200ms） |
| 措辞 | 「真实库 120 条抽样」 | 「curated 语料全量执行（人工构造，非真实 dogfood）」 |

## 证据边界

- 门禁与 DoD 的原始输出均可复跑：`bash scripts/gates.sh`、`bash scripts/accept-m2-dod.sh`。
- 真实个人 dogfood 仍未进行（curated 语料不冒充），按 roadmap 顺延 M4；本目录不声称 dogfood 通过。
- 视图查询性能为 release 单线程口径（`--test-threads=1`）：四个 perf 用例并行会互相抢 CPU，造成假回归。
- **E1 未复跑**：v0.4.1 的行创建/单元格写回语义变更由 E2 覆盖（`view_query.rs` 的 `add_row_derives_row_type_and_stays_editable`、`commands.rs` 的 `view_create_and_add_row_commands`、前端 `AppViewCommit.test.tsx` 的真实 IPC 接缝）。窗口级 E1 需在有显示会话的机器上补跑 `scripts/accept-m2-edit.sh` 与 `scripts/accept-m2-table.sh`。
- 已知缺口（不冒充已修）：编辑器 `textBlocks()` 与内核对 trailer 的块归属仍不一致（实测 Lezer 树中 trailer 是兄弟 `Paragraph`），已记入 [architecture.md](../../../architecture.md) §7.2 缺口表；共享 R1 语料已补 trailer 事务用例（35 例两侧全绿）。
