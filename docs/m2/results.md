# M2 结果档案（v0.4.0）

> **归档说明**：本文件是 M2 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-12-03 · 性能、残余与 M3 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟；**S** 环境性 SKIP。
> 证据目录：[evidence/v0.4.0/](evidence/v0.4.0/)；不覆盖 `docs/m1a/`、`docs/m1b/` 证据。

## 1. 性能基线（2026-12-03 · release）

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 视图查询 2k（`limit:200`） | S0 无数值预算，只记录 | **p50 5.50ms / p95 5.63ms**（索引 538ms） | E3 |
| 2 | 视图查询 20k（`limit:200`） | 只记录 | **p50 65.91ms / p95 66.80ms**（索引 5.55s） | E3 |
| 3 | DSL 全量查询 2k（contains/in/or/not/括号） | 只记录 | **p50 5.44ms / p95 5.51ms** | E3 |
| 4 | `tag:` 过滤装配 2k（file_list+tags） | 只记录 | **p50 13.86ms / p95 14.51ms** | E3 |
| 5 | 设置即时生效 | 观察 | `settings_effective` 同 tick 内（token 覆盖，无 IO） | E1 |
| 6 | 20k 全量重建索引 | 记录 | 5.55s（含视图行集装配） | E3 |
| 7 | curated 库 DoD 10 查询（`dogfood/m1b` 120 条，人工构造语料，**全量执行非抽样**） | 10/10 非空 | 120/40/40/120/16/120/10/10/80/120 行 | E2 |

说明：

- S0/S2 未给视图查询的数值预算（plan §7 风险表「E3 预算先行」在 S0 缺位，S6 统一为「记录观测」）；20k `limit:200` 的 p50≈66ms 若 M3 体感慢，先定预算再优化（当前走 `view_rows` 全表装配 + 三值求值，未做谓词下推）。**v0.4.1 已补 spec §4.1「视图查询」预算并做下推/缓存/锁外求值，见 `docs/m2/evidence/v0.4.1/`。**
- `tag:` 过滤在 UI 侧为已加载清单上的 O(n) 精确匹配；13.9ms 是 `file_list` 全量装配成本（含 tags_by_path），非过滤本身。
- 谓词深度上限 64（`not`/括号炸弹防栈溢出）；超出报结构化错误。

## 2. 内容与规模

- **10 查询 DoD**：金样 `tests/corpus/m2-queries.json` 11/11 行序/行数/字段值对拍（含反链 `contains`、标签成员、`in`、CJK 字段）；`dogfood/m1b` 120 条 curated 语料上 10 条查询全量执行、10/10 非空命中（`m2-dod-report.txt`）。**该语料是人工构造的 acceptance corpus，不是真实个人 dogfood；「非空」只是 smoke 判据，v0.4.1 已改为精确行数断言。**
- **视图文件 git 版本化**：`accept-m2-dod.sh` 在临时仓库用脚本自造的视图文件做提交 → 改查询条件 diff 13 行（`-rating >= 4` / `+rating >= 3`）→ 两分支改不同子句合并成功。**该证据验证的是「Markdown 视图文件可被 git 正常提交/diff/合并」，未触及真实 vault 中的视图文件；v0.4.1 改为在真实 vault 副本上取证并落盘原始 git 输出。**
- **设置**：四项（深浅/字号/栏宽/关于）；`dark/19/74` 重启保持；vault sha256 不变。
- **表格/看板**：排序三态、列宽 60–800 持久化、看板 group 列序 + 拖拽/键盘换列、单元格编辑 + 单步撤销。
- 真实个人 dogfood **未进行**；curated 120 条不冒充真实积累（M4 收口）。

## 3. 残余与边界

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 口径 | 真实个人 dogfood 未进行 | M4 连续一周 dogfood（roadmap §M4） |
| 2 | 环境 | Windows 未实测 | platforms 承诺 v1.1 |
| 3 | 性能 | 20k 视图查询 p50≈66ms 无数值预算 | **v0.4.1 已定预算（spec §4.1）并做下推/缓存/锁外求值** |
| 4 | 证据 | S4/S5 的 E1 抽样为 headless（无键鼠/截图）；设置/表格有窗口级 E1 | 组件测试覆盖交互；窗口级抽查可后补 |
| 5 | 边界 | 金样自洽校验迷你求值器只支持 and 链（or/not/括号已显式防漏） | 若金样引入 or/not 先升级 `eval_conjunct` |
| 6 | 边界 | `in` 数组语义 = 任一元素命中；`starts_with` 仅 text | spec v0.30 已冻结；S6 复核无异议 |
| 7 | 工程 | 长 where 子句退化 | 原归因为 `split_keyword` O(n²)，实测主因是 `rows × terms` 的内存求值（2k×4000≈8M 次）；`split_keyword` 另在每字符位置重建剩余串（长谓词 O(n²)）。**v0.4.1 改线性扫描并加 where 长度/合取项数硬上限** |

## 4. M3 输入

- **导出（M3）**：视图文件已是 Markdown + `iris` 块（CommonMark 退化 = 代码块），导出映射按 spec §2.7 三形态续做；表格/看板的导出呈现未定（M3 定）。
- **注册表编辑 UI**（ADR-0013 后移 M3 评估）：M2 维持只读 + 手编 `iris.yaml`。
- **命令对账**：`view.create`/`view.addRow` 已实现并与 commands.md 对账；M3 不新增视图命令（导出命令待 spec §2.8 登记）。
- **性能**：20k 视图查询 66ms 是 M3 唯一观察项；其余预算充足。

## 5. 合入与 tag

- `v0.4.0` 分支自 `main`（`8342b5e`）新建，S0–S6 提交后以 `--no-ff` 合入 `main`，合并提交 `d83f735`（双亲 `8342b5e` + `70d862b`），并在该合并提交上打 annotated tag `v0.4.0`（tagger 日期 2026-12-04 00:43 +0800；文档日期用 2026-12-03 UTC，存在时区错位）。
- 遗留问题：`refs/heads/v0.4.0` 合入后未删除，与同名 tag 造成 `refname 'v0.4.0' is ambiguous`；**v0.4.1 起删除该分支**，并在本节记录合入信息以免再次出现「results §4」式的悬空引用。
- v0.4.0 的发布树**跑不过自身声明通过的门禁**（`cargo fmt --check` 6 处 diff、`cargo clippy -D warnings` 因 `dod_sample.rs` 未使用参数失败），由 v0.4.1 修复；门禁原始输出见 `evidence/v0.4.1/gates.txt`。
- **v0.4.1**：分支自 `main`（`d83f735`）新建，按 G0–G4 五组提交（`432306d` / `f52c570` / `f243abe` / `c95ed2e` / `d5c394a` / `b5976c9`），以 `--no-ff` 合入 `main`（合并提交 `8b23281`）并打 annotated tag `v0.4.1`；合入后删除同名分支以避免 refname 歧义（AGENTS.md 版本纪律）。验收见 [acceptance.md](acceptance.md) §4，证据见 [evidence/v0.4.1/](evidence/v0.4.1/README.md)。
