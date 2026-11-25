# M0 性能临时记录

> 汇入 S5 的 `results.md` 前的临时档案。每次测量注明步骤、机器与日期。

## S1 · 扫描

| 项 | 预算 | 实测 | 机器 | 日期 |
|---|---|---|---|---|
| 2k 文件扫描 | < 500ms | **151.9ms** | Apple Silicon（M 系） | 2026-11-25 |

- 测量方式：`cargo test -p iris-core perf_scan_2k_files -- --nocapture`（2,000 篇 × 20 个子目录，含嵌套）。
- DoD 5「全程无写入」由 `scan_and_read_do_not_write` 测试覆盖（marker 时间戳对比）。
