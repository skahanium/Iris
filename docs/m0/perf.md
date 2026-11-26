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
