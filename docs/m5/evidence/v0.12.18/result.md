# v0.12.18 验收结论（M5.5 · B7a 门禁可靠性与完备性）

> 状态：实现完成；**cargo 侧门禁与视觉回归未在本机执行**（环境限制，见「门禁」）。
> 结论只引用证据文件与可复核事实（[docs/README 维护规则 1/9](../../../README.md)）。
> 本文已按上一轮复核修复更新；修复前的 Git Bash 原始输出保留在 [gates-commit.txt](gates-commit.txt)（历史证据不重写）。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| C42 视觉 runner CDP 超时 | `Cdp.send` 每条调用带统一超时（默认 30s，`VR_CDP_TIMEOUT_MS` 可调；非法/缺失值回退 30000；超时 reject 并从 `pending` 移除，迟到响应被忽略），连接建立同样有死线；`captureState` 在 attach 失败时回收 target、关闭失败不掩盖原始错误；捕获失败仍按 ERROR 记入汇总并走既有「重试一次」；汇总前排空 stdout/stderr 后强制 `process.exit`（SKIP 经 `exitCode=77` 走同一退出路径） | `scripts/visual-regression.mjs`、`scripts/visual-regression/cdp.mjs`；`node scripts/test-visual-cdp-timeout.mjs` 7 组断言全过，输出见 [cdp-timeout.txt](cdp-timeout.txt)；本机 `node scripts/visual-regression.mjs --only 03-editor` 走 SKIP（exit 77） |
| G23 / A76 时间敏感断言 | `blockIds.test.ts` 一次仲裁的 `gfmParser.parse` 调用数 = 2（确定性计数，不随块数增长）；测试起始清空 `editorModel` 的 LRU，避免跨用例缓存命中；原墙钟断言移出默认门禁（`IRIS_PERF_TESTS=1` 才跑）；`App.test.tsx` 两处 `waitFor` 改为直接 DOM 断言（命令面板关闭 / 导出浮层打开，不再设 5s 死线） | 全量 `pnpm test`：**972 passed / 4 skipped**（90 个文件：88 passed + 2 skipped）；`pnpm typecheck` 通过；`pnpm lint` 45 warnings / 0 errors |
| G19 · R4 | 登记表从整文件白名单改为「文件 + API 族」（`R4_ALLOW`）；扫描改由 TS 语法树记录驱动，覆盖动态 import，注释/字符串不误报 | `check-boundaries` 自检 R4 共 10 条（复核新增族错配、登记入口多族、注释文本 3 条）；真实仓库通过 |
| G19 · R6 | 登记表分**值依赖**（`R6_ALLOW_VALUE`，只减不增）与**类型依赖**（`R6_ALLOW_TYPE`）两栏；判据扩到单引号、动态 `import("…")`、side-effect、re-export；多行 `import type` 与行内 `type` 说明符按类型登记 | `check-boundaries` 自检 R6 共 12 条（复核新增多行类型、行内 type、注释与字符串 3 条）；真实仓库通过 |
| G19 · R7 | 按**导入点 + 标识符**断言：生产代码只有 `editor/ir.ts` 可从 `markdownParser` 导入，`gfmParser` 标识符不得出现在其它生产文件；注释/字符串/模板插值由语法树区分 | `check-boundaries` 自检 R7 共 19 条（复核新增块注释与字符串、多行导入、模板插值 3 条）；真实仓库通过 |
| G20 三项对拍 | `check-doc-sync` 规则 28a / 28b / 28c（挂进既有步骤，28 步不变） | 真实仓库：27 handler ↔ 27 条文档登记、8 事件 ↔ 事件表、7 个前端订阅 ⊆ 事件表、36 条注册 ↔ 36 个 execute 臂；自检 7 条（3 一致态 + 4 负向） |
| G24 / 规则 28 | 扫描面扩到 17 个活文档（排除 decisions / debt / evidence）；platforms「发布门槛」列必须含「未立项」；禁止措辞的否定式放行扩到 `不得 / 不能 / 不再 / 无需 / 无须 / 禁止 / 不要` | `scripts/check-doc-sync.sh` 自检 9 条（1 一致态 + 6 负向 + 2 否定式正向）；真实仓库通过（规则 28 核对 17 个文档 / 平台门槛） |
| B51 裸 `v1` 范围词 | live 文档改为「当前」/「首个对外发布后」；历史 ADR-0001 / ADR-0002 原文、ADR-0053 背景引文、spec §6 变更记录引述与 design 的「设计基线 v1 / v1 结构稿」保留 | 证据：`docs/spec.md:66,149,225,294`、`docs/architecture.md:254,289,292`、`docs/commands.md:13`、`docs/roadmap.md:263`、`docs/debt.md:260,339`、`docs/design/README.md:123,139`；ADR-0053 决定补「范围限定词同批收口」 |
| 文档订正 | B50 的行号标注为订正前；debt 表头 A 76 / C 43 / ADR 53（表内 49 行，待 B7c 补 0045 / 0046 / 0051 / 0052）；roadmap §1.3 状态改为 v0.12.18 进行中（未合入）；plan B7c 待补范围修正；spec §6 的「基准机」章节改为 §4.2 | `docs/debt.md`、`docs/roadmap.md`、`docs/m5/plan.md`、`docs/spec.md:562` |
| C4 / C43 | R6 值依赖逐条判定：不清零（需搬模块），登记 C43（延后 + 四元组） | `docs/debt.md` C4 / C43 |

## 门禁

- 上一轮在 Git Bash 的 commit 层原始输出见 [gates-commit.txt](gates-commit.txt)（修复前）：`head=f3c0e79`、`dirty=yes`；`cargo fmt` / `pnpm install` / `check-version` / `pnpm typecheck` / `pnpm lint` / `check-evidence-writes` / `check-boundaries` / `git diff --check` PASS；cargo clippy 因 ustc 镜像超时 FAIL；`check-doc-links` / `check-doc-sync` / 设计一致性因该环境缺少 `python3` FAIL。该文件作为历史原始输出保留。
- 修复后在**干净树**、Git Bash + bundled Python 下重跑 `gates.sh --tier commit`，原始输出见 [gates-commit-clean.txt](gates-commit-clean.txt)：`head=0e26e8b`、`dirty=no`；18 步中 17 步 PASS，唯一 FAIL 仍是 `cargo clippy`（ustc 镜像 `blake3` 下载超时，exit 101）。`check-doc-links` / `check-doc-sync` / 设计一致性 / 证据守卫本次均在同一环境 PASS。
- 本轮修复后的验证：
  - `bash scripts/check-boundaries.sh --self-test`：通过（Git Bash；62 条「自检通过」）；`bash scripts/check-boundaries.sh`：真实仓库通过。
  - `bash scripts/check-doc-sync.sh --self-test`：通过；`bash scripts/check-doc-sync.sh`：真实仓库通过（规则 28 核对 17 个文档 / 平台门槛；28a 27 handler、28b 8 事件、28c 36 注册）。
  - `bash scripts/check-doc-links.sh`、`bash scripts/check-design-consistency.sh`、`bash scripts/check-evidence-writes.sh`：均通过。
  - `pnpm typecheck`：通过；`pnpm lint`：45 warnings / 0 errors；`pnpm test`：972 passed / 4 skipped（90 个文件：88 passed + 2 skipped）。
  - `node scripts/test-visual-cdp-timeout.mjs`：7 组断言全过（见 [cdp-timeout.txt](cdp-timeout.txt)）；`node scripts/visual-regression.mjs --only 03-editor`：按设计 SKIP（exit 77）。
- **cargo clippy 未能运行**：`~/.cargo/config.toml` 把 crates-io 替换为 ustc 镜像，本机连接超时（`failed to get blake3 … mirrors.ustc.edu.cn`）。本批不改任何 Rust 代码与依赖清单；behavior 层（cargo test / Tauri 构建 / 黄金对拍 / 崩溃烟测 / 基准）同理未跑。
- 视觉回归未跑（本机无 darwin 基线，runner 按设计 exit 77）；C42 的超时行为由 `test-visual-cdp-timeout.mjs` 的假 WebSocket 夹具覆盖，真实挂起场景仍留基线机验证。

## 已知残余

- C43：R6 值依赖 6 条未清零（延后，四元组见 [debt.md](../../../debt.md)）。
- G20 的参数键对拍未做（按收益取舍）。
- 墙钟性能断言改为按需运行（`IRIS_PERF_TESTS=1`），默认门禁不再覆盖该项。
- cargo 侧门禁（clippy / behavior 层）与视觉回归待基线机或 CI 执行。
