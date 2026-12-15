# v0.12.7 验收结论（M5.5 B0 · 盘账与基线）

> 结论只引用证据文件，不手抄数字（[docs/README 维护规则 1/9](../../../README.md)）。
> 本版是 **B0 盘账与基线**：只改文档、ADR、债务台账与测量装置，不改变应用行为；`branch-v0.12.7` 尚未合入/打 tag。

## 结论

- **文档/契约**：新增 ADR-0047/0048/0049/0050；v0.12.1–4 退役重编；spec I11/I12/§2.7.2 版本指针订正；roadmap/M5 入口/plan/hardening/debt/architecture/design 对齐。
- **测量装置**：`view_perf` 增加 `open_20k_and_verify_baseline`（20k 首开/verify）；`DocEditor`/`App`/`perf-gui.sh` 增加 `keydown→double-rAF` 帧预算**代理**（`perf_frame`，仅 `IRIS_TEST_PERF=1`；不是 paint，不参与 `--strict`）。
- **B0 基线**（本机实测）：20k 小文档语料（20,001 篇）`open_20k=23.35s`、`verify_20k=1.80s`；这是 20k 首开/verify 的首个基线，**不是** 20k/500MB rebuild 口径。命令与平台见下。
- **未完成/阻塞**：
  - 本机为 Windows，无可用 bash（WSL 无发行版），`scripts/check-*`/`gates.sh`/`perf-gui.sh` 无法实跑；已在目标机复跑前不宣称 28 步全绿。
  - 本地 clone 只含部分 tag（缺 `v0.12.0`、`v0.11.13–18`），`git ls-remote` 在离线环境失败；tag 事实待基线机/远端核实（B47 部分修）。
  - GUI 冷启动/内存/输入 P95 与真实 keydown→paint 未在本机重测；B40 保持开启；`perf_frame` 只是代理。
  - v0.12.6 无独立 evidence，作为历史缺口接受，不回填假证据。

## 本版交付

- **ADR**：[ADR-0047](../../../decisions.md)（M5.5/版本退役/文档/债策略）、ADR-0048（IR 单入口 + R7 换代）、ADR-0049（长任务锁边界）、ADR-0050（GPU 边界）。
- **契约**：[spec.md](../../../spec.md) I11/I12/§2.7.2 与 §6；命令/数据模型/视图/导出零变化。
- **文档**：[m5/README.md](../../README.md)、[m5/plan.md](../../plan.md)、[m5/hardening.md](../../hardening.md)、[roadmap](../../../roadmap.md) §M5/§M5.5/§1.3、[docs/README](../../../README.md)、根 [README.md](../../../../README.md)、[debt.md](../../../debt.md) 盘账与新 ID、[architecture.md](../../../architecture.md) 计数/边界、[design/README.md](../../../design/README.md) 基线计数。
- **门禁**：[check-doc-sync.sh](../../../../scripts/check-doc-sync.sh) 把 `hardening.md` 纳入 spec/stale/contract 检查面；`CURRENT_MILESTONE_DIR`、证据路径、28 步不变。
- **代码（仅测量，不改行为）**：`src/editor/DocEditor.tsx`、`src/App.tsx`（`onPerfFrame` 仅测试钩子）、`scripts/perf-gui.sh`（`frame_proxy_p95_ms`）、`crates/iris-core/tests/view_perf.rs`（`open_20k_and_verify_baseline`）、`scripts/perf-views.sh --full` 接线。

## 验证记录

本机（2026-12-15，Windows x86_64）：

- `pnpm typecheck`：通过（无输出）。
- `pnpm test`：75 个测试文件、862 passed / 1 skipped（全绿；含 App/DocEditor/编辑器语料）。
- `pnpm build`：通过（Vite 8；仅既有 >500KB chunk 警告，无构建错误）。
- `cargo fmt --check`：通过（无输出）。
- `cargo clippy -p iris-core --tests --locked -- -D warnings`：通过（无 warning）。
- `cargo test -p iris-core --test view_perf --no-run --locked`：编译通过。
- `cargo test --release -p iris-core --test view_perf open_20k_and_verify_baseline -- --ignored --nocapture --test-threads=1`：通过；输出 `open_20k=23.3461001s verify_20k=1.8035273s docs=20001 blocks=20001 verified_docs=20001`。
- Markdown 链接检查（Python 等价 `check-doc-links` 口径）：0 断链；当前 spec 版本 v0.50 出现在 README/docs/README/m5 README/plan/hardening。
- 未运行：`bash scripts/check-doc-sync.sh`、`check-boundaries.sh`、`gates.sh`（本机无 bash）；`perf-gui.sh`（需 macOS 显示会话）；真实 keydown→paint trace（需 WebView2 CDP / WKWebView Timelines）。
- 版本五处：Cargo.toml / package.json / src-tauri/tauri.conf.json / AGENTS.md / Cargo.lock 均为 0.12.7（`check-version.sh` 待目标机复跑）。

## 说明与残余

- v0.12.1–v0.12.4 不创建 tag、不写 §1.3 行；剩余 M5 义务在 v0.12.8/9/13。
- tag 事实（`v0.12.0`、`v0.11.13–18`）未决：待基线机 `git ls-remote --tags origin` 核实；若远端确无，按 ADR-0047 补 tag 或订正 roadmap，不并存矛盾。
- 本版无产品行为变化；`perf_frame` 只在 `IRIS_TEST_PERF=1` 的测试构建中发射，默认 release 零钩子。

## 自查修订（2026-12-15）

- `roadmap` 的 `v0.12.6` 行在首轮替换后仍残留「进行中」→ 已改为「已合入，tag 保留」（否则规则 27 命中）；`v0.12.0`/旧 tag 缺失作为未决项保留，不伪改。
- ADR-0046 的「后果/重估触发」曾被 ADR-0047 插入打断、落到 ADR-0050 之后 → 已归位；ADR-0001–0050 连续、无重复。
- ADR-0050 与 plan B0 曾把 P0 写成「测量」→ 已明确区分「double-rAF 代理」与「真实 paint 待 CDP/Timelines」；B40 保持开启。
- `hardening.md` 的 `v0.12.5 gates` 链接路径修正；Markdown 链接检查为 0 断链。
- 仍开放：tag 事实、bash 门禁实跑、GUI/真实 paint 测量；均已在上文与 [debt.md](../../../debt.md) B47 记录，不在本机伪造通过。
