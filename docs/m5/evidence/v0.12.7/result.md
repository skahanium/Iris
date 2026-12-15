# v0.12.7 验收结论（M5.5 B0 · 盘账与基线）

> 结论只引用证据文件，不手抄数字（[docs/README 维护规则 1/9](../../../README.md)）。
> 本版只改文档、ADR、债务台账、测量装置与 CI 路由，不改应用行为；`branch-v0.12.7` 已合入 main 并打 annotated tag `v0.12.7`（2026-12-15）。

## 结论

- **文档/契约**：新增 ADR-0047/0048/0049/0050；v0.12.1–v0.12.4 退役重编；spec I11/I12/§2.7.2 版本指针订正；roadmap/M5 入口/plan/hardening/debt/architecture/design 对齐。
- **tag 盘账**：按 [tags.txt](tags.txt) 补齐有历史依据的历史 tag（`m0-macos` + 20 个版本 tag）；目标提交、补打依据与「不能复原原 tag 对象」的限制均在该文件。`v0.11.0–v0.11.3`、`v0.11.7–v0.11.12`、`v0.11.20` 按原文档保持未打；`v0.3.1`/`v0.4.2` 无 tag 记载，不补造。补打时点本地与 origin 均为 46 个 tag；`v0.12.7` 发布后为 47 个（`tags.txt` 记录 46 的盘账快照）。
- **门禁**：commit 层本机 Windows 与 macOS CI 均通过（[gates-commit.txt](gates-commit.txt)、[gates-commit-macos-ci.txt](gates-commit-macos-ci.txt)）；behavior 层在本机 Windows 受导出依赖/Tauri 平台限制未全绿（[gates-behavior-windows.txt](gates-behavior-windows.txt)），但在 macOS CI 上 9 步全绿（[gates-behavior-macos-ci.txt](gates-behavior-macos-ci.txt)，run 49494044099）。B0 是工具/测量批，按 plan §2 以 commit + behavior 证据验收，不冒充 28 步 release 门。另修 CI 路由 G21（此前 `behavior=true` 被重复拼成 `behavior=behavior=true`，behavior 层从未被路由）。
- **基线**：2k、20k 小文档首开/已有索引重开/verify/rebuild 与 20k/500MB 均有本机实测；数值、平台与负载见 [hardening §3](../../hardening.md)、[platform.txt](platform.txt)、[perf-headless.txt](perf-headless.txt)、[views-perf.txt](views-perf.txt)、[open-20k-rerun.txt](open-20k-rerun.txt)、[scale-20k-500mb.txt](scale-20k-500mb.txt)。20k 首开两次复核与 B0 首测差异未定位，B3 的 before/after 必须同场次交替复测。
- **测量装置**：`view_perf::open_20k_and_verify_baseline` 覆盖空索引首开/已有索引重开/verify/显式 rebuild；`perf_frame` 代理已接线，本机未取得数值。
- **未关闭/接受**：GUI 三项与帧代理数值已按用户 2026-12-15 决定由 [debt B48](../../../debt.md) 接受后置（v0.12.9 输入性能批复核）；真实 keydown→paint（B40）仍开；v0.12.6 无独立 evidence 作为历史缺口接受。

## 本版交付

- **ADR**：[ADR-0047](../../../decisions.md)（M5.5/版本退役/文档/债策略）、ADR-0048（IR 单入口 + R7 换代）、ADR-0049（长任务锁边界）、ADR-0050（GPU 边界）。
- **契约**：[spec.md](../../../spec.md) I11/I12/§2.7.2 与 §6；命令/数据模型/视图/导出零变化。
- **文档**：[m5/README.md](../../README.md)、[m5/plan.md](../../plan.md)、[m5/hardening.md](../../hardening.md)（§3 基线 / §4 债政策）、[roadmap](../../../roadmap.md) §M5/§M5.5/§1.3（tag 盘账注）、[docs/README](../../../README.md)、根 [README.md](../../../../README.md)、[debt.md](../../../debt.md)（B47 闭合、B48 新增、G21 修复）、[architecture.md](../../../architecture.md) 计数/边界、[design/README.md](../../../design/README.md) 基线计数。
- **tag**：[tags.txt](tags.txt) 记录 21 个 tag 的目标、依据与限制；本地与 origin 均已补打并核对 46 个 tag。
- **测量与门禁**：
  - `crates/iris-core/tests/view_perf.rs`：`open_20k_and_verify_baseline` 扩展为空索引首开 / 已有索引重开 / verify / 显式 rebuild；
  - `scripts/check-design-consistency.sh`：强制 UTF-8 I/O，修 Windows cp936 下门禁自检的 `UnicodeEncodeError`；
  - `.github/workflows/ci.yml`：修复 behavior 路由（G21），输出不合约定时 fail-closed；
  - `scripts/perf-views.sh --full` 接线 20k 基线；`scripts/perf-gui.sh` 输出 `keydown→double-rAF` 代理（本机未执行）；
  - 原始输出：[gates-commit.txt](gates-commit.txt)、[gates-commit-macos-ci.txt](gates-commit-macos-ci.txt)、[gates-behavior-macos-ci.txt](gates-behavior-macos-ci.txt)、[gates-behavior-windows.txt](gates-behavior-windows.txt)、[perf-headless.txt](perf-headless.txt)、[views-perf.txt](views-perf.txt)、[open-20k-rerun.txt](open-20k-rerun.txt)、[scale-20k-500mb.txt](scale-20k-500mb.txt)、[platform.txt](platform.txt)。
- **本批闭合/新增**：B47 已修（盘账与 tag 补打）；G21 已修（CI behavior 路由）；B48 新增并接受后置（GUI 三项/帧代理，需 macOS 基线机）。

## 验证记录

- **提交层**：本机 `bash scripts/gates.sh --tier commit`，18 步全绿（head 见 [gates-commit.txt](gates-commit.txt)）；macOS CI run 49494044099 同层通过（[gates-commit-macos-ci.txt](gates-commit-macos-ci.txt)）。
- **行为层**：本机 Windows 原始输出 [gates-behavior-windows.txt](gates-behavior-windows.txt)（导出依赖/Tauri 平台限制，不作为通过）；macOS CI run 49494044099 的 behavior 9 步通过（[gates-behavior-macos-ci.txt](gates-behavior-macos-ci.txt)）。
- **测量**：`scripts/perf-headless.sh`、`scripts/perf-views.sh --full`、`open_20k_and_verify_baseline` 复核、`scale_20k_docs_500mb_budget` 均成功；平台/负载/原始输出见 [platform.txt](platform.txt) 与上列 perf 文件。
- **文档门禁**：`check-doc-links.sh`、`check-doc-sync.sh` 通过（已纳入 commit 层）；tag 对拍见 [tags.txt](tags.txt)。
- **CI 修复验证**：修复后的 run 49494044099 已实际执行 behavior 9 步并全绿（[gates-behavior-macos-ci.txt](gates-behavior-macos-ci.txt)）；此前 run 49493096018 的 `force_behavior=true` 仍显示 behavior 步骤为 `-`，即 G21 的现场证据。

## 说明与残余

- **GUI/帧**：`perf_frame` 只发射 keydown→double-rAF 代理，已在 `IRIS_TEST_PERF=1` 下接线；本机无 macOS/可用图形会话，代理数值未取，真实 keydown→paint 仍未采样。B40 保持开启；B48 的 GUI 三项与代理值已按用户 2026-12-15 决定接受后置，v0.12.9 输入性能批复核。
- **20k 首开**：上一轮 B0 首测的 23.35s 未在两次复核中复现；复核值、差异与「B3 同场 A/B」要求见 hardening §3。本轮未改应用代码，变化只能是机器/磁盘状态。
- **tag 补打**：原 tag ref 与 tag 对象均不可得；补打对象的 tagger 日期为 2026-12-15，目标取发布收口/版本最终提交，不能保证与原 tag 对象逐字节一致。`v0.11.17/18/21` 的版本最终提交本身仍写「进行中」，其存在性由后续 gates 规则 27 反推；详见 tags.txt。
- **v0.12.6** 无独立 evidence，作为历史缺口接受，不回填假证据。
- **v0.12.1–v0.12.4** 不创建 tag、不写 §1.3 行；剩余 M5 义务在 v0.12.8/9/13。

## 复核补记（2026-12-15）

- 上一轮自查已修：roadmap v0.12.6 状态行、ADR-0046 尾段位置、ADR-0050/plan 的「代理 vs paint」口径、`hardening.md` 链接；保留自查记录于 `57dbbf1`。
- 本轮实测/复核发现：本地与 origin 共缺 21 个有据 tag（不止 `v0.12.0`/`v0.11.13–18`）；CI behavior 路由前缀 bug（G21）；20k 首开复核与首测差异；Windows 平台下 behavior/GUI 的不可执行项。对应处置：补打并推送 tag、修 G21、复测基线、登记 B48；未伪造 28 步 release 或 GUI 数值。

## B48 补记（v0.12.9）

- v0.12.9 先在 macOS 基线机（Apple M2 / 27.2.1）以 release 口径执行 `bash scripts/perf-gui.sh --strict`，`ok=strict`；冷启动、内存、3 万字输入 P95 与 `frame_proxy`、head/loadavg/samples 见 [perf-gui.txt](perf-gui.txt)，不复抄。
- 本次系统按键注入（`osascript` → System Events）被本机 TCC 拒绝（1002）；输入 P95 改用 CUA `typeText` 注入（样本数见 `perf-gui.txt`），其余步骤与原脚本一致（同一 release 二进制、同一测试钩子与夹具），透明记录见 [v0.12.9/result.md](../v0.12.9/result.md)。`frame_proxy_p95_ms` 仅 keydown→double-rAF 代理，不是 paint（B40 仍开）。
- B48 由此关闭；B49（脚注定义体 IR 边缘）同批关闭，残余 allowlist 见 [ir-allowlist.md](../../ir-allowlist.md)。
