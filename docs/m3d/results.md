# M3d 结果档案（v0.8.0）

> 2026-12-08 · 性能、残余与 M4 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：`docs/m3/evidence/v0.8.0/`；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/`、`docs/m3/evidence/v0.5.0…v0.7.4` 证据。

## 1. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k vault 冷启动（debug 测试钩子，索引预热） | < 1000ms（spec §4.1） | 待跑（关闭章节编号不应影响冷启动；与 v0.7.4 的 973ms 对照） | E3 |
| 2 | 常驻内存 RSS | < 600MB | 待跑 | E3 |
| 3 | 击键 P95（100 样本） | < 50ms（硬门槛） | 待跑 | E3 |
| 4 | 长文输入延迟（debug，3 轮 × 50 击键） | 正文 / 公式内 P95 < 50ms | 待跑（与 v0.7.3 的 24ms / 26ms 对照） | E3 |
| 5 | 视觉回归 | 确定性 | 待跑（全量重拍后 `--threshold 0` 零容差复验） | E1/E3 |

## 2. 证据绑定

| 证据 | head | tree | dirty |
|---|---|---|---|
| `gates.txt`（两轮） | 见文件内 `head=` | — | no |
| `visual-baseline/vb-summary.txt` | 见文件内 `head=` | — | no |
| `shell-tabs/`、`m2-settings/`、`perf-gui/` | 见各目录内摘要 | — | no |

## 3. 残余与边界

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 呈现 | **大纲不显示编号**（既有不一致）：开关关闭时两侧都无编号（一致）；**开启时大纲仍不显示编号**——`outline` 的 `OutlineItem` 无编号字段，本次不改 | M4 候选 |
| 2 | 能力 | 围栏内部语法高亮（需语言包） | M4 |
| 3 | 契约 | spec §2.5 的 `frontmatter_error` 索引标错已实现（v0.7.3 订正），无缺口 | 已闭合 |
| 4 | 口径 | release 口径的长文延迟与冷启动硬门槛（`perf-release-blackbox.sh` PARTIAL） | M4 |
| 5 | 平台 | `visual-baseline-win32/` 随重拍失效 | v1.1 |
| 6 | 契约 | 导出参数表新增 `numbering?`（缺省 `false`）：插件侧需知晓缺省语义 | 已在 commands.md 登记 |

## 4. M4 输入

- 大纲显示章节编号（开启开关时与正文一致）。
- 字体 / 强调色 / 段首缩进等外观偏好（ADR-0025 的 M4 实现层范围）。
- 文档级（frontmatter）章节编号覆盖——若真实使用提出需求，按版本纪律另开分支并先改 spec。

## 5. 收口动作

- 门禁两轮证据见 `docs/m3/evidence/v0.8.0/gates.txt`；E1 三脚本与 perf 证据见 §2。
- 合入 `main`（`--no-ff`）+ annotated tag `v0.8.0` + 删除同名版本分支；**push 待用户确认**。
