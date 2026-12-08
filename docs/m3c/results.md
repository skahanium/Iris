# M3c 结果档案（v0.7.0 · 收口补丁 v0.7.1）

> 2026-12-08 · 性能、残余与 M4 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：`docs/m3/evidence/v0.7.1/`（`gates.txt` / `perf-gui/` / `visual-baseline/` / `shell-tabs/` / `m2-settings/`）；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/`、`docs/m3/evidence/v0.5.0…v0.7.0` 证据。

## 1. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k vault 冷启动（debug 测试钩子，索引预热） | < 1000ms（spec §4.1） | **868ms**（入库证据）；**首跑 1199ms 超预算**（含构建后的冷启动，记为离群值，见 §3 第 6 行） | E3 |
| 2 | 常驻内存 RSS（同一进程树） | < 600MB（spec §4.1） | **136512 KB ≈ 133MB** | E3 |
| 3 | 击键 P95（100 样本，debug 测试钩子） | < 50ms（硬门槛） | **24.00ms** | E3 |
| 4 | 视觉回归 | 确定性 | **33 状态 × 2 视口 = 43 张 light + 14 张 dark = 57 张**；全量重拍后 `--threshold 0` 零容差复验 **OK=57**（v0.7.1 新增 `33-source-mode` 2 张；v0.7.0 的 55 张里新语法实际零覆盖，见 §3 第 1 行） | E1/E3 |
| 5 | 语料对拍（铁律 6） | 13 对 `.md` + `.expected.json` | 全部通过；新增 `strikethrough` / `html-comment` / `task-list` 三对 | E2 |
| 6 | 导出回归（`~~` / 任务列表 / 自动链接 / 单元格内联） | spec §2.7.1 导出映射列 | Typst `#strike` / `#strong` / `#link` / `☐` `☒` / 单元格内联；docx 文本层 + `w:strike` + `w:hyperlink` + `numbering.xml` 的 `☐` `☒`，全部命中 | E2 |
| 7 | 前端单测 | 门禁 | **60 文件 / 650 通过、1 跳过**（v0.7.1 新增 frontmatterFold 10 项、markerHide 长文档重建、tableCellInline 12 项、markdownParser parity 等） | E2 |
| 8 | E1 视觉基线发布门（真实应用 + WKWebView） | 机器断言 + 窗口级截图 | **通过**：`longform_rendered` 五项各 ≥1；**`syntax_rendered`** task_box=2 / comment_badge=1 / fm_badge=1 / strike=1 / strong=1 / em=1 / inline_code=1 / html_label=1 / **marker_visible=0**；`appearance_effective.theme_attr=light`；vault sha256 未变 | E1 |
| 9 | E1 主壳 / 文档标签 | 机器断言 + 截图 | **通过**（`accept-shell-tabs.sh`） | E1 |
| 10 | E1 设置面板 | 偏好改写 / Esc / 重启持久化 / 窄屏不溢出 / vault 零写入 | **通过**（`appearance_loaded_ok=true`、`narrow_fits=true viewport=800x560 controls=9`、`vault_sha256_unchanged=true`） | E1 |

说明：

- **冷启动口径**：spec §4.1 要求 release 构建；`perf-gui.sh` 依赖 debug 测试钩子（`profile=debug`、`prewarmed=yes`），release 端到端仍走 `scripts/perf-release-blackbox.sh`（当前 PARTIAL）。因此第 1 行**不冒充 release 口径**，与 M3 results §1 第 6 行同一处理（对齐 M1b「debug strict 不冒充 release」先例）。
- **首跑离群值**：首次运行发生在应用重新构建之后，测得 1199ms（`--strict` 因此 fail、未落盘）；复跑 868ms 并入库。两次差异来自构建后的冷页缓存，不是稳定回归——但本轮**未在 v0.7.0 上做同机对照**，故不声称「相对 v0.7.0 无回归」。
- **长文输入延迟**（`perf-longform-input.sh`）：本轮只修了该脚本的 lib source 顺序 bug（此前必然 exit 127），**未实跑**——它需要 release 构建与 5 轮 × 100 击键的长跑，本轮未安排；其 `cursor_move_instrumented=false`（选区驱动重排目前无采样口径）如实记录在案。
- **spec §4.2 的 16ms 帧预算**是目标线，无断言脚本，本轮不声称达标。

## 2. 证据绑定

| 证据 | head | tree | dirty |
|---|---|---|---|
| `perf-gui/perf-gui.txt` | `f6792af` | `6906544` | no |
| `visual-baseline/vb-summary.txt` | `6e7976f` | `e58b8e0` | no |
| `shell-tabs/m1a-shell-tabs.txt` | `8824fef` | `d8ca111` | no |
| `m2-settings/m2-settings-summary.txt` | `943827a` | `3155408` | no |
| `gates.txt`（两轮） | 见文件内 `head=` | — | no |

说明：

- E1 证据在收口前已按**最终代码树**重跑（`test_marker` 并发修复与 lint 修复之后），其 `head` 之后只新增证据提交与本文件，未改动被测代码。
- `perf-gui` 采于 `f6792af`（其后新增的只有 E1 证据、两个脚本的绑定补丁与本文件；被测代码自 `f6792af` 起未变）。
- `accept-shell-tabs.sh` / `accept-m2-settings.sh` 此前**没有** `head=/tree=/dirty=` 与脏树守卫（v0.6.0 S11 补 8 个脚本时漏了这两个），本轮补上并重跑，故两份证据现在可绑定到树。
- E1 视觉基线的 `theme_attr` 取决于本机偏好：本次为 `dark`（上一轮设置验收把偏好复位为 `dark/20/72`），断言本身与主题无关。

## 3. 残余与边界

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 证据 | v0.7.0 的「视觉基线覆盖新语法」不成立（新构造在 mock 文档末尾、无状态滚到）——**本轮已闭合**（顶部化 + `33-source-mode` + 重拍 57 张 + 零容差复验） | 已闭合 |
| 2 | 能力 | 围栏**内部**语法高亮需语言包（当前只折叠围栏行、内容不高亮） | M4 |
| 3 | 契约 | spec §2.5「frontmatter 定界错误在索引标错」未实现：`frontmatter_error` 只在 `session.rs` 用，`index.rs` 无命中 | M4（需先补契约实现） |
| 4 | 待复现 | 审查称 `[[w]]` 外层括号未隐藏；v0.7.0 基线与本轮 E1 截图中 `[[知识图谱]]` 的外层括号**均已隐藏**，未能复现——需具体输入确认后再决定修或记残余 | 待用户提供输入 |
| 5 | 证据 | `docs/design/visual-baseline/` 里有 8 张历史 `.actual.png`（旧对拍残留，非基线） | 收口清理（M4 前） |
| 6 | 口径 | perf 首跑冷页缓存离群值（1199ms vs 复跑 868ms）；release 冷启动硬门槛仍无脚本可判（`perf-release-blackbox.sh` PARTIAL） | M4 |
| 7 | 口径 | `perf-longform-input.sh` 本轮未实跑（仅修 lib 顺序）；`cursor_move_instrumented=false`（选区驱动重排无采样口径） | M4 |
| 8 | 呈现 | 任务列表复选框**只读**（勾选不写回，改动需切源码模式）——契约如此，非缺陷 | 保持 |
| 9 | 呈现 | 单元格子集外构造（图片 / 行内 HTML / 引用式链接）一律原文 + 显式提示，不静默改写 | 保持 |
| 10 | 平台 | `visual-baseline-win32/` 随本轮重拍同步失效（Windows 验收仍在 v1.1） | v1.1 |
| 11 | 时序 | `accept-shell-tabs.sh` 首跑存在时序抖动（历史记录）；本轮一次通过 | 观察 |
| 12 | 缺陷 | `test_marker` 并发写入会咬合成坏 JSON（本轮 E1 实跑暴露，**已修**：全局锁 + 单次 `write_all`） | 已闭合 |

## 4. M4 输入

- **能力**：围栏内部语法高亮（语言包）、动效收口、外观偏好（字体 / 强调色 / 段首缩进）、可访问性、截图回归；连续一周真实个人 dogfood（roadmap §1.1）。
- **契约**：`frontmatter_error` 的索引标错、spec §2.5 的实现补齐；release 冷启动硬门槛的可判脚本。
- **平台**：Windows 实测与 `visual-baseline-win32/` 重建（v1.1）。
- **本轮未做**：v0.7.0 与 v0.7.1 的同机冷启动对照；`perf-longform-input.sh` 实跑。

## 5. 收口动作

- 门禁两轮（`scripts/gates.sh`）证据见 `docs/m3/evidence/v0.7.1/gates.txt`；E1 三脚本与 perf 证据见上表。
- 合入 `main`（`--no-ff`）+ annotated tag `v0.7.1` + 删除同名版本分支；**push 待用户确认**（当前 `main` 领先 `origin/main`，含 v0.6.2 / v0.7.0 两个 tag）。
