# M1b 结果档案（v0.3.0）

> **归档说明**：本文件是 M1b 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-12-01 · 性能、残余与 M1c/M2 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟；**S** 环境性 SKIP。
> 证据目录：[evidence/v0.3.0/](evidence/v0.3.0/)；不覆盖 `docs/m1a/evidence/`。

## 1. 性能基线（2026-12-01）

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | GUI 冷启动 → 可输入（2k，debug strict） | <1s | **921ms**（进程树 RSS 130,688KB；击键 p95 22ms/100） | E1 |
| 2 | FTS 2k：≥3 标量 P95 | <50ms | **0.74ms**（长）/ **0.97ms**（多段） | E3 |
| 3 | FTS 2k：1–2 标量 P95 | <100ms | **0.64ms** | E3 |
| 4 | FTS 20k/500MB：≥3 标量 P95 | <50ms | **2.80ms**（长）/ **2.91ms**（多段） | E3 |
| 5 | FTS 20k：1–2 标量 | 只记录 | **872ms**（标 `short_query`，不判缺陷） | E3 |
| 6 | 2k 单文档属性读取 | 目标线 16ms（不判缺陷） | **p50 116µs / p95 125µs**（50 次） | E3 |
| 7 | 20k 单文档属性读取 | 目标线 16ms（不判缺陷） | **17.6µs**（20 次均值） | E3 |
| 8 | 2k 属性索引体积 | 记录 | 索引 5,218,304B / 文本 3,246,670B = **1.61×** | E3 |
| 9 | 20k/500MB 索引体积 | <文本 ×3 | 1,392,360,912B / 515,894,000B = **2.70×** | E3 |
| 10 | 20k 首索引 | 记录 | **93.5s**（生成 1.56s；扫描 205ms；20000 docs） | E3 |
| 11 | 20k outline / links_for_source | <50ms | **30.5µs / 10.0µs**（20 次均值） | E3 |
| 12 | curated DoD 语料 | ≥100 条 | **120 条文献**（+ README，索引 121 docs；9 属性/条） | E1/E2 |
| 13 | 20k 短查询观测 | 记录 | 872ms（索引含 120k+ 属性行后仍只记录） | E3 |

说明：

- FTS 采用 `detail=none` external-content 块表 + trigram；查询用 LIKE 下推 + `instr` 精确复核，不用 `bm25()`（其逐查询扫描 docsize，20k 实测 >200ms）。候选窗口内按命中密度排序，标题单独置顶。
- GUI strict 在本机并发负载下重复运行曾观测 1010–1319ms；`m1b-perf-gui.txt` 保存的是 strict 通过的一次 921ms。debug strict 不冒充 release 端到端冷启动。
- 20k 生成语料自 S6 起每条含 8 个 frontmatter 属性（`type/title/authors/year/rating/status/tags` 等），用于属性读取与体积门禁；文本总量 515.9MB。

## 2. 内容与规模

- **DoD（curated）**：`dogfood/m1b/` 120 条文献、每条 9 个属性键（`type` + 8 属性；部分条目多 `related` note_ref），覆盖 text/number/date/checkbox/select/multi_select/note_ref。
- 状态分布 40/40/40（待读/在读/已读）；全库搜索 "注意力机制" 返回 limit=50 条；lit-000 属性面板载入 9 字段。
- 120 条语料上连续 rename 20 次：文档数保持 121，入链全 `ok`，属性行不漂移。
- 真实个人文献 dogfood **未进行**；该 DoD 为 PARTIAL/curated，不冒充真实积累。

## 3. 残余与边界

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 口径 | 100 条真实文献 DoD 为 PARTIAL/curated | M4 真实 dogfood 收口 |
| 2 | 环境 | GUI debug strict 冷启动受宿主负载影响（921–1319ms） | 基准机复跑；release 端到端仍 PARTIAL |
| 3 | 边界 | 引用式链接定义 `[ref]: path` 不改写 | S5 明示边界；Iris 自身只生成行内链接 |
| 4 | 性能 | 20k 短查询 ~0.9s（全表 LIKE 扫描） | 20k 只记录；M2 若需即时短查询再评估二元索引 |
| 5 | 排序 | 有限候选窗口内命中密度，不是全局 bm25 | 20k 预算与 detail=none 的取舍；结果正确性由精确子串保证 |
| 6 | 平台 | Windows 未实测 | v1.1 真机验收 |
| 7 | 工具 | E1 依赖辅助功能权限与 CGEvent 坐标 | 沿用 M1a 脚本资产；基准机复跑 |

## 4. 版本、合并与 tag

- 版本：`Cargo.toml` workspace `0.3.0`；`package.json` 与 `src-tauri/tauri.conf.json` 同步；`scripts/check-version.sh 0.3.0` 通过。
- 分支：`v0.3.0`（S0–S6）；`main` 基线为 v0.2.6 合并提交。
- 合并：`v0.3.0` 以 `--no-ff` 合入 `main`，在合并提交打 annotated tag `v0.3.0`；v0.2.0–v0.2.6 tag 不动。
- 下一阶段从 `main` 新建版本分支；M1c/M2 不混入本分支。

## 5. M1c/M2 输入

- 属性面板已经可用于真实文献整理；下一步优先验证“按属性筛选/排序”的薄表格视图（M2），不等完整查询 DSL。
- 搜索排序为有限候选窗口命中密度；若真实语料出现“结果相关性不足”，先收集查询/期望结果，再评估扩大候选或换排序，不直接引入外部搜索引擎。
- 20k 属性/搜索已过预算；真实 100+ 文献 dogfood 应优先暴露“慢/丢/坏导出”三类问题。
- 引用式链接与短查询是已知边界；M2 若做“全库替换/短查询即时化”，先补语料与预算。
