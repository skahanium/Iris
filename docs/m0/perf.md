# M0 性能记录

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 口径以 [spec §4](../spec.md) 为准；测量必须 release + 固定脚本。debug 数值只作观察。
> 机器：Apple Silicon（M 系）· 日期：2026-11-26

## 固定基准

```bash
cargo bench -p iris-core --bench m0
```

| 项 | 实测 | 预算/说明 |
|---|---|---|
| 2k 扫描 | 19.4–20.3ms | 记录项 |
| 2k 首次索引（含 10 篇长文） | 287–300ms | 首次索引记录项；不是冷启动 |
| 30k 保存（写盘 + 索引） | p50 10.1ms / p95 13.9ms | <100ms ✅ |
| 冷启动 2k → 输入（release，已有索引） | 477ms | <1s ✅ |
| 30k 击键 P95（release，keydown→rAF） | 13.0ms / 60 samples | <16ms ✅（DevTools 逐帧录像仍可补） |
| 常驻内存（2k，release 进程树） | 118,464KB ≈ 116MB | <600MB ✅ |
| ⌘P 2k 合成评分 | 约 24–32ms（debug 测试） | <50ms；真实首结果另测 |

## 说明

- 冷启动/内存/P95 由 `scripts/perf-gui.sh`（`IRIS_PERF_PROFILE=release`）通过 debug 测试钩子驱动真实 release 应用测得；测试钩子只在 `IRIS_TEST_HOOK=1` 时启用。
- `.iris` 体积：逻辑文本 1,479,620B，`.iris` 约 2.6MB ≈ 1.8×；旧 0.23× 的 du 口径作废。
- P95 是 keydown→下一帧的 UI 路径代理；DevTools 逐帧绘制录像仍可在发布前补一次。

## 历史记录

旧 perf.md 中 S1/S2 的扫描/1MB 写入数值保留为历史观察，不再作为 S3–S5 预算结论。
