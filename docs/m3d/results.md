# M3d 结果档案（v0.8.0）

> **归档说明**：本文件是 M3d 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-12-08 · 性能、残余与 M4 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：`docs/m3/evidence/v0.8.0/`；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/`、`docs/m3/evidence/v0.5.0…v0.7.4` 证据。

## 1. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k vault 冷启动（debug 测试钩子，索引预热） | < 1000ms（spec §4.1） | **892ms**（与 v0.7.4 的 973ms 同口径；关闭章节编号不影响冷启动） | E3 |
| 2 | 常驻内存 RSS | < 600MB | **137664 KB ≈ 134MB** | E3 |
| 3 | 击键 P95（100 样本） | < 50ms（硬门槛） | **24.00ms** | E3 |
| 4 | 长文输入延迟（debug，3 轮 × 50 击键） | 正文 / 公式内 P95 < 50ms | **本轮未重跑**（v0.7.3 已有同口径证据：正文 p95 中位 24ms / 公式内 26ms，`hard_gate_50ms=PASS`；本轮改动不触碰输入路径） | E3 |
| 5 | 视觉回归 | 确定性 | **34 状态 = 44 light + 15 dark = 59 张**；全量重拍后 `--threshold 0` 零容差复验 **OK=59**（新增 `34-heading-numbering-on` 开启态对照） | E1/E3 |

## 2. 证据绑定

| 证据 | head | tree | dirty |
|---|---|---|---|
| `gates.txt`（两轮） | 见文件内 `head=` | — | no |
| `perf-gui/perf-gui.txt` | `3534bcd` | `9339727` | no |
| `visual-baseline/vb-summary.txt` | 见文件内 `head=` | — | no |
| `shell-tabs/`、`m2-settings/` | 见各目录内摘要 | — | no |
| `shell-tabs/`、`m2-settings/` | 见各目录内摘要 | — | no |

## 3. 残余与边界

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 呈现 | **大纲不显示编号**（既有不一致）：开关关闭时两侧都无编号（一致）；**开启时大纲仍不显示编号**——`outline` 的 `OutlineItem` 无编号字段，本次不改 | M4 候选 |
| 2 | 能力 | 围栏内部语法高亮（需语言包） | M4 |
| 3 | 契约 | spec §2.5 的 `frontmatter_error` 索引标错已实现（v0.7.3 订正），无缺口 | 已闭合 |
| 4 | 口径 | release 口径的长文延迟与冷启动硬门槛（`perf-release-blackbox.sh` PARTIAL） | M4 |
| 5 | 平台 | `visual-baseline-win32/` 随重拍失效 | v1.1 |
| 6 | 契约 | 导出参数表新增 `numbering?`（缺省 `false`）：插件侧需知晓缺省语义 | 已在 commands.md 登记 |
| 7 | 脚本 | `accept-m2-settings.sh` / `accept-visual-baseline.sh` 曾出现「未定义变量报错但仍 exit 0」的假绿（`$VAR` 紧跟多字节字符被并入变量名）与误写入的反斜杠引号——**本轮已修**（变量一律 `${}` 界定 + 切换后打印可见回显） | 已闭合 |
| 8 | 脚本 | `accept-shell-tabs.sh` 首跑撞已知时序抖动（「关闭 b.md tab」未发 marker），复跑通过 | 观察（历史已记录） |
| 9 | 缺陷 | v0.8.0 的 `settings_drive` 第 4 段只认 `on`/`off`，而验收脚本传 `true`/`false`——headless E1 直接失败、窗口版「复位」静默失效（**v0.8.1 已修**：两种写法都认，并给复位加 `reset_ok` 留痕与告警） | 已闭合 |
| 10 | 证据 | `accept-m3-s4.sh` / `accept-m3-s7.sh` 本轮只改了 `heading_number` 判据分支（按偏好），**未重跑**；两者不在 gates.sh 内 | M4 复跑 |

## 4. M4 输入

- 大纲显示章节编号（开启开关时与正文一致）。
- 字体 / 强调色 / 段首缩进等外观偏好（ADR-0025 的 M4 实现层范围）。
- 文档级（frontmatter）章节编号覆盖——若真实使用提出需求，按版本纪律另开分支并先改 spec。

## 5. 收口动作

- 门禁两轮证据见 `docs/m3/evidence/v0.8.0/gates.txt`；E1 三脚本与 perf 证据见 §2；v0.8.1 的修复与复跑证据见 `docs/m3/evidence/v0.8.1/`。
- `v0.8.0` 与 `v0.8.1`（自查修复）均已合入 `main`（`--no-ff`）+ annotated tag + 删除同名版本分支；**本轮推送**（`v0.8.0` / `v0.8.1`）。
