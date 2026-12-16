# v0.12.12 perf-gui strict 运行记录（3 次）

同一 commit（`aabcb4c`，`branch-v0.12.12`，`dirty=no`）、同一机器（Apple M2）、同一 release 构建
（`--features perf-probe`，`IRIS_PERF_PROFILE=release`）、同一夹具（2k sparse + 3 万字长文）。
每次均为独立进程冷启动；`cua` 注入 100 次 `a`（替代被 TCC 拒绝的 osascript，与 v0.12.11 同法）。

| 尝试 | 语境 | cold_start_input_ms | memory_rss_kb | keystroke_p95_ms | frame_proxy_p95_ms | paint_p95_ms | 结论 |
|---|---|---|---|---|---|---|---|
| 1 | release 构建完成后首跑 | 1181 | 158832 | 31.00 | 61.00 | 64.00 | **strict FAIL**（冷启动超预算，未写 perf-gui.txt） |
| 2 | 同构建复跑 | 702 | 158688 | 31.00 | 60.00 | 56.00 | strict OK（写入 perf-gui.txt，后被第 3 次覆盖） |
| 3 | 同构建复跑 | 705 | 158512 | 31.00 | 59.00 | 40.00 | strict OK（当前 perf-gui.txt） |

结论：冷启动存在首跑（尤其紧跟 release 构建后）偏高的已知波动；第 2/3 次与 v0.12.11 基线
（697ms）同量级。入库的 [perf-gui.txt](perf-gui.txt) 是第 3 次；本记录保留第 1 次失败，避免只报成功。
