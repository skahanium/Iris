# v0.11.14 发布门自检修复 · 结果

> 补丁级（契约面不变：零行为变化，不新增命令、不改数据模型、不改用户可见能力面）。
> 本版修的是 v0.11.13 收口时暴露的一个**潜伏 7 个版本的发布门缺陷**，外加一处证据缺口。
> 原始输出见同目录 `gates.txt`。

**测量机**：Apple M2 / macOS 27.2.1 · rustc 1.94.0 · node v26.15.0 · pnpm 11.3.0
**被测树**：`head=2967666` · `dirty=no`

## 0. 缺陷：`gates.sh --self-test` 在 v0.11.13 的打 tag 提交上是红的

v0.11.13 入库 `gates.txt` 之后，`gates.sh --self-test` 的「发布层段名序列与已入库
gates.txt 逐字一致」断言转红：

```
自检失败：发布层段名序列与 docs/m4/evidence/v0.11.13/gates.txt 不一致（发布门步骤集合被改动）
28,30d27
< cargo bench -p iris-core --bench m0
< view_perf 2k（--ignored --nocapture --test-threads=1）===
< search_2k_p95_budget（--ignored --nocapture）===
门禁分层自检失败
```

**根因不在 v0.11.13**：v0.11.7 把「基准可编译」步骤的命令从 `cargo bench --no-run` 换成
`scripts/perf-headless.sh`，而该脚本自己打印 3 个 `=== … ===` 子段标题——与门禁每个步骤
打印的 `=== <名> ===` **格式相同**。自检用 `grep '^=== '` 从 `gates.txt` 提取期望序列，
于是把这 3 行算成了额外步骤。

v0.11.7 之后**没有任何版本入库过 `gates.txt`**，自检一直走「跳过段名对拍（gates.txt 尚未
入库）」分支——缺陷潜伏 7 个版本，v0.11.13 是第一个入库 gates.txt 的版本，才把它暴露出来。

## 1. 修法：不削弱断言

`perf-headless.sh` 的 3 个子段标题改 `--- … ---`。已 `grep` 确认**无人解析**这 3 行
（`scripts/` 与 `.github/` 全无引用），所以改格式零风险；门禁步骤集合真被改动时自检仍会红。

修复前后（两份 gates.txt 都是门禁的真实输出，历史证据未动）：

| | `^=== ` 行数 | 其中 perf-headless 子段 | `--self-test` |
|---|---|---|---|
| v0.11.13（修复前） | 32（28 步 + 汇总 + 3 子段） | 3 | **失败**（31 vs 28） |
| v0.11.14（修复后） | 29（28 步 + 汇总） | 0 | **通过** |

## 2. 证据缺口补记

`docs/m4/evidence/v0.11.11/result.md` 缺「明确不做」一节——方案要求把 3 项不做的理由写进
该文件，实际只写在了 `roadmap.md` §1.3 的 v0.11.11 行与提交 `0c1f8e5` 的信息里。已补记
（§4），内容与那两处一致，**未改动任何已记录的数字**。三项是：字体 `OnceLock` 缓存、
`resolve_doc_link` / `materialize_one` 记忆化、合并 3 个 AST 遍历。

## 3. 门禁

```
gates.sh --tier release    28 步  failed=0 skipped=1（黄金样例对拍：pypdf 不可用，既有环境条件）
  含：视觉回归 150 张 PASS
gates.sh --self-test       门禁分层自检全部通过
  含：发布层 28 步（实测 28）· 段名序列与 gates.txt 一致 · commit ∩ behavior = ∅
      · commit ∪ behavior ∪ {视觉回归} = release · commit 层不含可 SKIP 步骤
```

2k 无头性能（behavior 层自带，本版未改被测路径）：

| 指标 | v0.11.13 | v0.11.14 | 预算 |
|---|---|---|---|
| `index_2k_cold`（3000 篇含链接） | 0.503s | 0.494s | — |
| `save_30k` p95 | 15.8ms | 18.7ms | < 100ms ✓ |
| `save_id_2k` p95 | 14.4ms | 16.4ms | < 100ms ✓ |
| `save_hub_1000_inbound` p95 | 21.8ms | 22.6ms | < 100ms ✓ |
| `search_2k` p95 长 / 短 / 混合 | 0.80 / 0.68 / 0.93ms | 0.76 / 0.69 / 0.99ms | < 50ms ✓ |

全部达标；`save_*` 是 10 样本测量，±10% 属既有噪声，本版**不宣称改善**。

## 4. 一条过程记录

本次发布门第一次跑时**卡死**在视觉回归（`visual-regression.mjs` 39 分钟 0% CPU，日志停在
`23-s4-longform-views @ wide`）。终止后重跑一次通过（wide 45 个状态全过，继续 narrow /
medium / large）。**卡住的门禁不算通过**，所以没有沿用第一次那份不完整的 gates.txt。

## 5. 已知残余

- **debt G14 开着**：perf 脚本无机器负载守卫（v0.11.10 验收时踩到假回归）。
- **v0.11.13 的 gates.txt 保留为历史证据**：它记录的是当时门禁的真实输出（含那 3 行嵌套
  标题），不是错误证据。
- 视觉回归偶发卡死未复现，也未定位；本轮按「终止重跑」处理。
