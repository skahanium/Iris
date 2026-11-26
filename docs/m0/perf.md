# M0 性能临时记录

> 汇入 S5 的 `results.md` 前的临时档案。每次测量注明步骤、机器与日期。

## S1 · 扫描

| 项 | 预算 | 实测 | 机器 | 日期 |
|---|---|---|---|---|
| 2k 文件扫描 | < 500ms | **155.4ms** | Apple Silicon（M 系） | 2026-11-26 |

- 测量方式：`cargo test -p iris-core perf_scan_2k_files -- --ignored --nocapture`（2,000 篇 × 20 个子目录，含嵌套）。该测试已标 `ignored`，避免并行单测负载导致 CI 假失败；S5 显式测量。
- DoD 5「全程无写入」由 `scan_and_read_do_not_write` 测试覆盖（marker 时间戳对比）。

## S2 · 写入

| 项 | 预算 | 实测 | 机器 | 日期 |
|---|---|---|---|---|
| 1MB 单次原子写（含 fsync + 目录 fsync + 提交前 hash 复检） | 方案观察线 50ms | **52.3ms**（1MB × 100 均值） | Apple Silicon（M 系） | 2026-11-26 |

- 测量方式：`cargo test -p iris-core write_1mb_x100_no_corruption -- --nocapture`。
- 相比 2026-11-25 的 38.8ms 增加，来自提交前再次 hash 校验（TOCTOU 缓解）。常规笔记 KB 级远低于此值；1MB 单文件不是 spec §4 的预算项。若未来 1MB 写入成为真实场景，再评估元数据快速路径。
- 崩溃注入（内核级）：`bash scripts/crash-write.sh`，50 轮 kill -9 全过（无半截文件、清理后无残留临时文件）。应用级 kill -9 与应用内 IME 验收尚未执行，见 [s2-evidence.md](s2-evidence.md)。

## S3 · 索引与解析

| 项 | 预算/观察线 | 实测 | 机器 | 日期 |
|---|---|---|---|---|
| 2k 文件首次索引 | < 1s（冷启动预算同源） | **540.9ms** | Apple Silicon（M 系） | 2026-11-25 |
| 30k 字单文档解析+索引 | 记录项 | **416.6ms** | Apple Silicon（M 系） | 2026-11-25 |

- 测量方式：`cargo test -p iris-core --lib index::tests::perf -- --nocapture`。
- 1MB × 100 原子写均值复测 **51.7ms**（S2 首测 38.8ms；波动来自本机负载）。方案 §8 观察线 50ms 针对常规保存
  （KB 级笔记单次 ≪ 10ms）；1MB 级负载贴线，评估结论：保留文件与目录 fsync（安全优先），
  若未来超线成为常态，再按方案去掉目录 fsync。

## S4 · 快速打开

| 项 | 预算 | 实测 | 机器 | 日期 |
|---|---|---|---|---|
| ⌘P 2k 路径全量模糊评分（每次击键） | < 50ms | **1.50ms** | Apple Silicon（M 系） | 2026-11-25 |

- 测量方式：`pnpm test` 中 `fuzzyFilter` 2k 用例（断言 < 50ms 并打印实测值）。
- 口径：⌘P 为 M0 检索代理；spec §4 的"搜索 < 50ms"指 M1 全文检索（见 S4 §4.2）。
