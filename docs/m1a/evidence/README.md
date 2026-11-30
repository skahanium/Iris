# M1a 证据 manifest

> 这里只登记证据的版本、来源与用途；具体断言与结论以 [../acceptance.md](../acceptance.md) 为准。
> `v0.2.0/` 的旧证据不在本目录（它们仍在 `evidence/` 顶层，保持原样）。`v0.2.1/` 是补丁收口的重跑证据；`v0.2.2/` 是主壳/tab 补丁证据；`v0.2.3/` 是 overlay 主壳与 File Tree Alternative 文件树证据；`v0.2.4/` 是顶栏/文件树/浮层视觉精修证据；`v0.2.5/` 是路径/写入/会话/门禁地基证据。v0.2.6 是单元回归补丁，不新增 E1，E1/性能证据仍引用 `v0.2.5/`；新增写入路径崩溃 E2 证据 `v0.2.6/m1a-crash-session.txt`。

## 版本与复跑

- 版本：v0.2.6（最终 tag 的提交见仓库 `refs/tags/v0.2.6`）；E1/性能证据来自 v0.2.5。
- 构建：debug（E1 应用级）；release 仅在 `m1a-release-cold.txt` 记录，且当前为 PARTIAL。
- 机器：Apple Silicon，macOS；中文输入法组合态只在 IME 脚本中要求。
- 复跑：脚本见 `scripts/accept-s4.sh`、`accept-s5.sh`、`accept-s6-errors.sh`、`accept-s6-ime.sh`、`accept-s6-dogfood.sh`、`accept-shell-tabs.sh`、`accept-shell-tree.sh`、`crash-app.sh`、`disk-full-check.sh`、`perf-gui.sh`、`perf-release-blackbox.sh`。
- `accept-shell-tabs.sh` / `accept-shell-tree.sh` / `perf-gui.sh` 写 `docs/m1a/evidence/v0.2.5/`；20k 规模与崩溃 trace 证据为 `m1a-scale-20k.txt`、`m1a-crash-session.txt`（分别由 `cargo test -p iris-core --lib scale_20k_docs_500mb_budget -- --ignored --nocapture` 与 `FORCE_SESSION=1 bash scripts/crash-app.sh` 生成）。其他阶段脚本仍写各自版本。不要用新脚本覆盖 v0.2.0–v0.2.5 证据。

## 文件分组

| 组 | 文件 | 用途 |
|---|---|---|
| S4 | `m1a-s4-*.jsonl/png/txt` | 大纲、嵌入、悬停来源、缺失占位、零写入 |
| S5 | `m1a-s5-*.jsonl/png/txt` | 双栏浏览器、附件、2k 清单、零写入 |
| S6 错误 | `m1a-s6-errors.jsonl`、`m1a-s6-err-*.png`、`m1a-s6-errors.txt` | 八场景 marker + 截图 + 恢复路径 |
| S6 IME | `m1a-s6-ime.jsonl/png/txt` | A1–A5 组合态与 `[[` 不误触 |
| S6 demo | `m1a-s6-dogfood.jsonl`、`m1a-s6-*.png`、`m1a-s6-dogfood-disk.txt` | curated corpus 工作流（PARTIAL/demo） |
| 崩溃/ENOSPC | `m1a-crash-*.jsonl/txt`、`m1a-disk-full.txt` | kill -9 完整性、ENOSPC |
| 性能 | `m1a-perf-gui.txt`、`m1a-release-cold.txt` | debug 观察值；release 端到端（PARTIAL） |
| v0.2.2 主壳（历史） | `m1a-shell-tabs.jsonl/txt`、`m1a-tabs-*.png` | 已被 v0.2.3 取代 |
| v0.2.3 主壳/文件树 | `m1a-shell-tabs*`、`m1a-shell-tree*`、`m1a-tree-*`、`m1a-s3-*`/`m1a-s4-*`/`m1a-s5-*`/`m1a-s6-*` | overlay、双工具条、folder.create、空目录、搜索/排序/eye/拖拽与回归 |
| v0.2.4 视觉精修 | `m1a-chrome-zoom.png`、`m1a-tabs-*`、`m1a-tree-*`、`m1a-shell-tabs*`、`m1a-shell-tree*` | 顶栏几何/红绿灯、文件树 28px 行、显式重开、880px 窄屏 |
| v0.2.5 地基 | `m1a-perf-gui.txt`、`m1a-scale-20k.txt`、`m1a-crash-session.txt`、`m1a-shell-tabs*`、`m1a-shell-tree*`、`m1a-tabs-*.png`、`m1a-tree-*.png` | strict 性能、20k/500MB、崩溃写入 trace、主壳/文件树回归 |
| v0.2.6 自检 | `m1a-crash-session.txt` | mtime 对账、`doc_exists` NFC 回退、真实 coordinator + docSaveExecutor；写入路径崩溃注入 10 轮/17 次；测试名见 [../acceptance.md](../acceptance.md) §8 |

## 证据边界

- `marker` 是 debug 测试钩子写入的一行 JSON，不是生产事件；release 不产生 marker。
- `m1a-s6-dogfood*` 对应人工构造的 curated corpus，不是真实个人 dogfood；S6-1/2 因此是 PARTIAL。
- `m1a-release-cold.txt` 若为 PARTIAL，不能用它宣称 release 冷启动达标；也不能用 debug 900ms 替代 release 结论。
- `m1a-perf-gui.txt` 的 `ok=strict` 只证明 debug 测试钩子下三项硬门槛通过，不等于 release 发布级结论。
