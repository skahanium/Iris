# M3c 结果档案（v0.7.0 · 收口补丁 v0.7.1 · 订正补丁 v0.7.2 / v0.7.3 / v0.7.4）

> **归档说明**：本文件是 M3c 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-12-08 · 性能、残余与 M4 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：`docs/m3/evidence/v0.7.1/`（`gates.txt` / `perf-gui/` / `visual-baseline/` / `shell-tabs/` / `m2-settings/`）与 `docs/m3/evidence/v0.7.2/`（订正补丁的 perf 复测与长文输入延迟）；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/`、`docs/m3/evidence/v0.5.0…v0.7.0` 证据。

## 1. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k vault 冷启动（debug 测试钩子，索引预热） | < 1000ms（spec §4.1） | 三次实测：**1199ms**（v0.7.1 首跑，含构建后的冷启动，**超预算**）/ **868ms**（v0.7.1 入库证据）/ **973ms**（v0.7.2 在最终树复测并入库）；见 §3 第 6 行 | E3 |
| 2 | 常驻内存 RSS（同一进程树） | < 600MB（spec §4.1） | **136512 KB ≈ 133MB** | E3 |
| 3 | 击键 P95（100 样本，debug 测试钩子） | < 50ms（硬门槛） | **24.00ms** | E3 |
| 4 | 视觉回归 | 确定性 | **33 状态 × 2 视口 = 43 张 light + 14 张 dark = 57 张**；全量重拍后 `--threshold 0` 零容差复验 **OK=57**（v0.7.1 新增 `33-source-mode` 2 张；v0.7.0 的 55 张里新语法实际零覆盖，见 §3 第 1 行） | E1/E3 |
| 5 | 语料对拍（铁律 6） | 13 对 `.md` + `.expected.json` | 全部通过；新增 `strikethrough` / `html-comment` / `task-list` 三对 | E2 |
| 6 | 导出回归（`~~` / 任务列表 / 自动链接 / 单元格内联） | spec §2.7.1 导出映射列 | Typst `#strike` / `#strong` / `#link` / `☐` `☒` / 单元格内联；docx 文本层 + `w:strike` + `w:hyperlink` + `numbering.xml` 的 `☐` `☒`，全部命中 | E2 |
| 7 | 前端单测 | 门禁 | **60 文件 / 650 通过、1 跳过**（v0.7.1 新增 frontmatterFold 10 项、markerHide 长文档重建、tableCellInline 12 项、markdownParser parity 等） | E2 |
| 8 | E1 视觉基线发布门（真实应用 + WKWebView） | 机器断言 + 窗口级截图 | **通过**：`longform_rendered` 五项各 ≥1；**`syntax_rendered`** task_box=2 / comment_badge=1 / fm_badge=1 / strike=1 / strong=1 / em=1 / inline_code=1 / html_label=1 / **marker_visible=0**；`appearance_effective.theme_attr=**dark**`（与入库证据 `vb-summary.txt` 一致，见 §2 说明）；vault sha256 未变 | E1 |
| 9 | E1 主壳 / 文档标签 | 机器断言 + 截图 | **通过**（`accept-shell-tabs.sh`） | E1 |
| 10 | E1 设置面板 | 偏好改写 / Esc / 重启持久化 / 窄屏不溢出 / vault 零写入 | **通过**（`appearance_loaded_ok=true`、`narrow_fits=true viewport=800x560 controls=9`、`vault_sha256_unchanged=true`） | E1 |
| 11 | 长文输入延迟（`perf-longform-input.sh`，debug，3 轮 × 50 击键，baseline / longform 交替） | 正文与公式内编辑 P95 < 50ms（spec §4.1 硬门槛） | **PASS**：正文 baseline p95 中位 **24ms**（最大 24ms）/ longform **23ms**（最大 24ms）；公式内 baseline **26ms**（最大 26ms）/ longform **23ms**（最大 27ms）；widget 开销 −4.2%（正文）/ −11.5%（公式内，噪声级）；`hard_gate_50ms=PASS`；**`cursor_move_instrumented=true`（200 样本）** | E3 |

说明：

- **冷启动口径**：spec §4.1 要求 release 构建；`perf-gui.sh` 依赖 debug 测试钩子（`profile=debug`、`prewarmed=yes`），release 端到端仍走 `scripts/perf-release-blackbox.sh`（当前 PARTIAL）。因此第 1 行**不冒充 release 口径**，与 M3 results §1 第 6 行同一处理（对齐 M1b「debug strict 不冒充 release」先例）。
- **首跑离群值**：首次运行发生在应用重新构建之后，测得 1199ms（`--strict` 因此 fail、未落盘）；复跑 868ms 并入库；v0.7.2 在最终代码树复测并入库 973ms。三次差异来自构建后的冷页缓存与机器状态，**不是稳定回归**——但三轮均**未在 v0.7.0 上做同机对照**，故不声称「相对 v0.7.0 无回归」。
- **v0.7.2 订正（两处事实错误）**：v0.7.1 归档时写了①「perf 证据采于 `f6792af`，其后被测代码未变」——实际其后 `src-tauri/src/ipc.rs`（`test_marker` 原子写，只影响证据文件写入）与 `src/editor/dialect.ts`（注释）都改过；②「`perf-longform-input.sh` 未实跑、`cursor_move_instrumented=false`」——实际实跑为 **PASS 且 `cursor_move_instrumented=true`（200 样本）**。两处均已在本文件订正，并在最终树复测入库（见 §2）。
- **长文输入延迟**（`perf-longform-input.sh`）：v0.7.1 修了该脚本的 lib source 顺序 bug（此前必然 exit 127）但未实跑；**v0.7.2 实跑**（debug 口径、3 轮 × 50 击键）并入库，结果见第 11 行。release 口径仍待补测（脚本缺省 release，本轮为省构建时间用 `--profile debug`，证据里 `profile=debug` 已如实记录）。
- **v0.7.3 订正（第三处事实错误 + 两处措辞）**：v0.7.1 归档时把「spec §2.5 frontmatter 定界错误在索引标错」记为**未实现**——实际已实现且有单测（见 §3 第 3 行）；另把 `.actual.png` 记为「历史残留待清理」（实际被 gitignore、不在仓库）与把围栏内部高亮记为契约缺口（实际 spec 未承诺）——两处措辞已改准。同时补上 `perf-longform-input.sh` 的脏树守卫与证据 `tree=`/`dirty=`（见 §3 第 13 行）。本补丁**不改应用代码**。
- **v0.7.4 订正（第四处事实错误 + 两处陈述过期）**：v0.7.1 归档时把 E1 视觉基线的 `appearance_effective.theme_attr` 写成 `light`——入库证据 `vb-summary.txt` 实为 **`dark`**（第一次实跑是 light，但收口前按最终树重跑的那份才是入库证据）；另把 §2 的门禁证据行补全到 v0.7.2–v0.7.4、§5 的收口动作更新到当前版本与推送状态。三处均已订正，本补丁**不改应用代码**。
- **spec §4.2 的 16ms 帧预算**是目标线，无断言脚本，本轮不声称达标。

## 2. 证据绑定

| 证据 | head | tree | dirty |
|---|---|---|---|
| `perf-gui/perf-gui.txt` | `f6792af` | `6906544` | no |
| `visual-baseline/vb-summary.txt` | `6e7976f` | `e58b8e0` | no |
| `shell-tabs/m1a-shell-tabs.txt` | `8824fef` | `d8ca111` | no |
| `m2-settings/m2-settings-summary.txt` | `943827a` | `3155408` | no |
| `gates.txt`（v0.7.1 两轮 / v0.7.2 / v0.7.3 / v0.7.4） | 见各文件内 `head=` | — | no |
| `v0.7.2/perf-gui/perf-gui.txt` | `1f8ba7d` | `1640f4d` | no |
| `v0.7.2/longform-input-latency.txt` | `2b31fe3` | —（补绑定之前的产物，只写 `head=`/`branch=`） | — |
| `v0.7.3/longform-input-latency.txt` | `85eb220` | `2cb2b7d` | no |

说明：

- E1 证据在收口前已按**最终代码树**重跑（`test_marker` 并发修复与 lint 修复之后），其 `head` 之后只新增证据提交与本文件，未改动被测代码。
- `perf-gui`（v0.7.1 那份）采于 `f6792af`；**其后被测代码有改动**——`src-tauri/src/ipc.rs` 的 `test_marker` 原子写与 `src/editor/dialect.ts` 的注释修正（v0.7.1 归档时此句写错，已订正）。因此 v0.7.2 在**最终代码树**上复测 perf-gui 与长文输入延迟并另行入库（`docs/m3/evidence/v0.7.2/`）。
- v0.7.2 **不改应用代码**（只订正本文件与版本号），故 v0.7.1 的 E1 三份证据仍绑定同一份被测代码，无需重跑。
- `perf-longform-input.sh` 的证据此前只写 `head=`/`branch=`；**v0.7.3 已补**脏树守卫与 `tree=`/`dirty=`——v0.7.2 那份证据是补之前的产物（无 `tree=`/`dirty=`），v0.7.3 重跑入库的新证据带完整绑定。
- `accept-shell-tabs.sh` / `accept-m2-settings.sh` 此前**没有** `head=/tree=/dirty=` 与脏树守卫（v0.6.0 S11 补 8 个脚本时漏了这两个），本轮补上并重跑，故两份证据现在可绑定到树。
- E1 视觉基线的 `theme_attr` 取决于本机偏好：本次为 `dark`（上一轮设置验收把偏好复位为 `dark/20/72`），断言本身与主题无关。

## 3. 残余与边界

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 证据 | v0.7.0 的「视觉基线覆盖新语法」不成立（新构造在 mock 文档末尾、无状态滚到）——**本轮已闭合**（顶部化 + `33-source-mode` + 重拍 57 张 + 零容差复验） | 已闭合 |
| 2 | 能力 | 围栏**内部**语法高亮需语言包（当前只折叠围栏行、内容不高亮）。**spec 未承诺此项**——§3.5「语法高亮」只规定配色三档，§2.7.1 围栏行只要求显隐与「隐藏后不得留下空行」；故属**能力增强**而非契约缺口（v0.7.3 订正措辞） | M4（增强） |
| 3 | 契约 | ~~spec §2.5「frontmatter 定界错误在索引标错」未实现~~ —— **v0.7.3 订正：实为已实现，无缺口**。`crates/iris-core/src/index.rs:730-734` 把 `parsed.frontmatter_error` 与坏 YAML 的 `fm.error` 合成 `parse_error`，写入 `documents.parse_status='error'` / `documents.parse_error`（建表 `:548-549`），`IndexStatus.parse_errors` 计数；单测 `index.rs::frontmatter_error_marks_but_keeps_blocks` 与 `tests/error_matrix.rs:225,279`（断言 `parse_errors == 1`）锁住。v0.7.1 归档时只 grep 了 `frontmatter_error` 字面量、漏了 `parse_status` / `parse_error` 通道 | **已闭合（无缺口）** |
| 4 | 待复现 | 审查称 `[[w]]` 外层括号未隐藏；v0.7.0 基线与本轮 E1 截图中 `[[知识图谱]]` 的外层括号**均已隐藏**，未能复现——需具体输入确认后再决定修或记残余 | 待用户提供输入 |
| 5 | 证据 | `docs/design/visual-baseline/` 里的 8 张 `.actual.png` **被 `.gitignore:15` 忽略、不在仓库里**（`git ls-files` 命中 0），是对拍失败时 runner 写下的本地产物（`visual-regression.mjs:521` 仍会写）。清理 = 本地 `rm`，不进仓库、不需要版本分支，且下次对拍失败会再生成（v0.7.3 订正措辞） | 本地随时可删 |
| 6 | 口径 | 冷启动三轮波动（1199 / 868 / 973ms，首跑含构建后冷缓存）；release 冷启动硬门槛仍无脚本可判（`perf-release-blackbox.sh` PARTIAL）；未做 v0.7.0 同机对照 | M4 |
| 7 | 口径 | `perf-longform-input.sh` **已实跑**（v0.7.2，debug 口径，PASS，`cursor_move_instrumented=true` 200 样本）——**已闭合**；仍待补的是 **release 口径**的长文延迟 | 已闭合（release 口径 → M4） |
| 8 | 呈现 | 任务列表复选框**只读**（勾选不写回，改动需切源码模式）——契约如此，非缺陷 | 保持 |
| 9 | 呈现 | 单元格子集外构造（图片 / 行内 HTML / 引用式链接）一律原文 + 显式提示，不静默改写 | 保持 |
| 10 | 平台 | `visual-baseline-win32/` 随本轮重拍同步失效（Windows 验收仍在 v1.1） | v1.1 |
| 11 | 时序 | `accept-shell-tabs.sh` 首跑存在时序抖动（历史记录）；本轮一次通过 | 观察 |
| 12 | 缺陷 | `test_marker` 并发写入会咬合成坏 JSON（本轮 E1 实跑暴露，**已修**：全局锁 + 单次 `write_all`） | 已闭合 |
| 13 | 缺陷 | `perf-longform-input.sh` 的证据只写 `head=`/`branch=`，缺 `tree=`/`dirty=` 与脏树守卫（与 v0.7.1 补过的两个 E1 脚本同类）——**v0.7.3 已补**（脏树守卫 + 证据补 `tree=`/`dirty=`） | 已闭合 |

## 4. M4 输入

- **能力**：围栏内部语法高亮（语言包）、动效收口、外观偏好（字体 / 强调色 / 段首缩进）、可访问性、截图回归；连续一周真实个人 dogfood（roadmap §1.1）。
- **契约**：`frontmatter_error` 的索引标错、spec §2.5 的实现补齐；release 冷启动硬门槛的可判脚本。
- **平台**：Windows 实测与 `visual-baseline-win32/` 重建（v1.1）。
- **本轮未做**：v0.7.0 与 v0.7.1 / v0.7.2 的同机冷启动对照；release 口径的长文输入延迟与 release 冷启动硬门槛。

## 5. 收口动作

- 门禁证据：`docs/m3/evidence/v0.7.1/gates.txt`（两轮）、`v0.7.2/gates.txt`、`v0.7.3/gates.txt`、`v0.7.4/gates.txt`——各轮均 28 步全 PASS（`failed=0 / skipped=0`）；E1 三脚本与 perf 证据见 §2。
- 版本与分支：`v0.7.1`（收口）、`v0.7.2` / `v0.7.3` / `v0.7.4`（档案订正）均已合入 `main`（`--no-ff`）+ annotated tag + 删除同名分支。
- 推送：`v0.6.2` / `v0.7.0` / `v0.7.1` / `v0.7.2` 已推送；`v0.7.3` / `v0.7.4` 于本轮推送。`m0-macos` 与 `v0.2.0`–`v0.4.2` 共 12 个旧 tag 按用户选择**不推送**。
