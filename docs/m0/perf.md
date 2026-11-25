# M0 性能临时记录

> 汇入 S5 的 `results.md` 前的临时档案。每次测量注明步骤、机器与日期。

## S1 · 扫描

| 项 | 预算 | 实测 | 机器 | 日期 |
|---|---|---|---|---|
| 2k 文件扫描 | < 500ms | **151.9ms** | Apple Silicon（M 系） | 2026-11-25 |

- 测量方式：`cargo test -p iris-core perf_scan_2k_files -- --nocapture`（2,000 篇 × 20 个子目录，含嵌套）。
- DoD 5「全程无写入」由 `scan_and_read_do_not_write` 测试覆盖（marker 时间戳对比）。

## S2 · 写入

| 项 | 预算 | 实测 | 机器 | 日期 |
|---|---|---|---|---|
| 1MB 单次原子写（含 fsync + 目录 fsync） | 方案观察线 50ms | **38.8ms**（1MB × 100 均值） | Apple Silicon（M 系） | 2026-11-25 |

- 测量方式：`cargo test -p iris-core write_1mb_x100_no_corruption -- --nocapture`。
- 常规笔记体积（KB 级）远低于此值；单次 > 50ms 时按方案 §8 评估去掉目录 fsync。
- 崩溃注入：`bash scripts/crash-write.sh`，50 轮 kill -9 全过（无半截文件、清理后无残留临时文件）。
