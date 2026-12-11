# v0.11.10 并行索引 · 结果

> 对照 [v0.11.9](../v0.11.9/result.md)。本版本契约面不变：不新增命令、不改数据模型、
> 不改任何预算阈值、不改用户可见能力面。原始输出见同目录各 `.txt`。
>
> **性能对照不在本版本做。** v0.11.11（解析器）与 v0.11.12（前端）都会改动被测路径，
> 20k 与 GUI 三项在序列收口（v0.11.13）统一测一次。本文件只记本版门禁与已采集的规模门数字。

**测量机**：Apple M2 / macOS 27.2.1 · rustc 1.94.0 · node v26.15.0 · pnpm 11.3.0
**树**：`head=d2baf7d` · `dirty=no`（各原始文件头部一致）

## 0. 改了什么

| 提交 | 内容 |
|---|---|
| `142d05a` | 版本分支 + 五处版本号 + roadmap §1.3 + architecture §6.1 并发原语豁免 |
| `0e6f574` | `parse_one` 纯函数 + rayon 并行 parse + 200 文件/事务批量提交 + 三个 hazard |
| `f9dd8f5` | watcher 前缀对账（`mkdir` 从 O(vault) 变 O(该目录)）+ mkdir 测试 + 测试隔离修复 |
| `d2baf7d` | 重建后 `wal_checkpoint(TRUNCATE)` + `rebuild_truncates_wal` 验收测试 |

**插件接缝全部未动**：`check_expected` 一字未改；`Actor::Plugin` / `Registry.plugins_enabled` /
`CommandVisibility` / `commands.md` 分栏 / S1–S12 均未触碰；未新增绕过命令注册表的写路径。
`rayon` 是内核并发原语，不是插件能力——S12「零插件可完整运行」不受影响。

## 1. 门禁

```
gates.sh --self-test      28 步活断言全过
gates.sh --tier commit    18 步  failed=0 skipped=0
gates.sh --tier behavior   9 步  failed=0 skipped=1（黄金样例对拍：pypdf 不可用，既有环境条件）
iris-core 全量测试        305 passed / 0 failed
```

behavior 层的「基准可编译」步骤**已含 2k 无头性能**（bench + 5 项视图 + 搜索），逐版回归
检测靠它；本版 2k 全部达标（`index_2k_cold` 0.994s → **0.531s**）。

## 2. 规模门（`scale_20k_docs_500mb_budget`，release）

| 指标 | v0.11.7 | v0.11.8 | v0.11.10 |
|---|---|---|---|
| `index_20k` | 99.35s | 72.39s | **51.21s** |
| `index_size_20k` ratio | 2.70 | 2.71 | **2.68** |
| `search_20k` p95 长 / 混合 | 3.20 / 3.46ms | 2.64 / 2.75ms | 2.62 / 2.78ms |
| `scan_20k` | 197ms | 211ms | 206ms |

## 3. 两条发现

**① 索引体积「上涨」是 WAL 残留，不是主库变大。** 批量提交让单事务写入的页数比逐文件
事务高一到两个数量级，而 SQLite 的 WAL 文件只增不减（自动检查点搬页但不截断）。实测：
关闭连接后主库 1,382,166,528B，而重建结束时量 `.iris/` 合计 1,471,715,296B——差值约
89MB 是尚未截断的 WAL。`d2baf7d` 末尾加 `wal_checkpoint(TRUNCATE)` 后，规模门量到
1,382,363,136B = **2.68×**。`rebuild_truncates_wal` 锁住它；变异验证：去掉
`checkpoint_truncate` 调用后该测试变红。

**② `index_20k` 的 20–30s 目标在当前搜索模型下达不到。** 实测三个数：带 FTS 49.8s /
去 FTS 插入 17.0s / 末尾 `VALUES('rebuild')` 批量构建 FTS 28.7s。剩余成本是 FTS5 trigram
逐块插入（20k 语料约 2.18 亿条 posting），**下限 ≈45.7s**；推迟 FTS 只省 4.2s，不值得
为此引入「重建中途 FTS 为空」的失败模式。v0.11.10 做到 51.2s，已在下限的 12% 以内。
architecture §6.1 原写的「压到 20–30s」已随本版订正。

## 4. 测量纪律（本版踩到的坑）

验收中出现过一次**假回归**：perf-views 首轮 8 个用例一致慢 10–20%，包括本版根本没碰的
`tag_filter_2k`。根因是机器负载——Spotlight 在扫实验语料、behavior 层门禁余热未退。
空闲后重测两轮与 v0.11.9 逐项吻合。**受污染的轮次未入库**，记为 [debt G14](../../../debt.md)
（perf 脚本无机器负载守卫）。

## 5. 已知残余

- v0.11.7–v0.11.10 都**没有独立的 release 证据**；按 debt §0.5 的先例，本轮序列收口时
  只给末端版本打 tag。
- 20k 与 GUI 三项的完整对照留到 v0.11.13。
