# v0.12.18 验收结论（M5.5 · B7a 门禁可靠性与完备性）

> 状态：实现完成；**cargo 侧门禁与视觉回归未在本机执行**（环境限制，见「门禁」）。
> 结论只引用证据文件与可复核事实（[docs/README 维护规则 1/9](../../../README.md)）。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| C42 视觉 runner CDP 超时 | `Cdp.send` 每条调用带统一超时（默认 30s，`VR_CDP_TIMEOUT_MS` 可调；超时 reject 并从 `pending` 移除，迟到响应被忽略）；连接建立同样有死线；`captureState` 在 attach 失败时回收 target、关闭失败不掩盖原始错误；捕获失败仍按 ERROR 记入汇总并走既有「重试一次」；汇总后强制 `process.exit` | `scripts/visual-regression.mjs`；本机 `node scripts/visual-regression.mjs --only 03-editor` 走 SKIP（exit 77），验证模块加载与强制退出路径 |
| G23 / A76 时间敏感断言 | `blockIds.test.ts` 改**确定性计数断言**（一次仲裁 `gfmParser.parse` 调用数 = 2，不随块数增长）；原墙钟断言移出默认门禁（`IRIS_PERF_TESTS=1` 才跑）；`App.test.tsx` 两处 `waitFor` 死线 1s → 5s（判据不变） | 全量 `pnpm test`：**972 passed / 4 skipped**（88 个文件） |
| G19 · R4 | 正则补 `api/core` / `api/event` 并覆盖动态 import；白名单登记 `ipc/commands.ts` / `ipc/testHooks.ts` / `ipc/events.ts`；`longformViews.ts` 的 `convertFileSrc` 改经 `ipc/commands.ts` 的 `toAssetSrc`（editor 层不再直连平台 API） | `src/ipc/__tests__/commands.test.ts` 新增 2 条 `toAssetSrc` 用例；`check-boundaries` 自检新增 4 条 R4 夹具 |
| G19 · R6 | 登记表分**值依赖**（`R6_ALLOW_VALUE`，只减不增）与**类型依赖**（`R6_ALLOW_TYPE`）两栏；判据从「双引号相对路径的 `from`」扩到单引号、动态 `import("…")`、re-export | `check-boundaries` 自检新增 6 条 R6 夹具；真实仓库通过 |
| G19 · R7 | 增**导入点 + 标识符**断言：生产代码只有 `editor/ir.ts` 可从 `markdownParser` 导入，`gfmParser` 标识符不得出现在其它生产文件（注释行豁免）；`blockScan.ts` 改为从 `ir.ts` type-only 导入 `ParseTree` | `check-boundaries` 自检新增 4 条 R7 夹具；真实仓库通过 |
| G20 三项对拍 | `check-doc-sync` 规则 28a / 28b / 28c（挂进既有步骤，28 步不变） | 真实仓库：27 handler ↔ 27 条文档登记、8 事件 ↔ 事件表、7 个前端订阅 ⊆ 事件表、36 条注册 ↔ 36 个 execute 臂；自检 8 条夹具 |
| C4 / C43 | R6 值依赖逐条判定：不清零（需搬模块），登记 C43（延后 + 四元组） | `docs/debt.md` C4 / C43 |

## 门禁（如实记录）

- 本机两套 bash 环境各有缺口：**WSL bash** 有 `python3` 但没有 node / pnpm；**Git Bash** 有 node / pnpm 但 `python3` 落到 Microsoft Store 占位符。因此 `gates.sh --tier commit` 无法在单一环境跑完。原始输出见 [gates-commit.txt](gates-commit.txt)（Git Bash 运行）：
  - PASS：`cargo fmt` · `pnpm install` · `check-version`（+自检）· `pnpm typecheck` · `pnpm lint` · 证据写入守卫（+自检）· `check-boundaries`（+自检）· `git diff --check`。
  - 该环境下 FAIL：`check-doc-links` / `check-doc-sync` / 设计一致性——**全部因缺 `python3`**（`Python was not found`），不是规则命中。
- 上述三条 python 依赖步骤在 **WSL bash** 下实跑全绿：`check-doc-sync`（规则 26 / 27 核对 65 行 / 28 / 28a / 28b / 28c）、`check-doc-links`、`check-design-consistency`、`check-evidence-writes`。
- **cargo clippy 未能运行**：`~/.cargo/config.toml` 把 crates-io 替换为 ustc 镜像，本机连接超时（`failed to get blake3 … mirrors.ustc.edu.cn`）。本批不改任何 Rust 代码与依赖清单；behavior 层（cargo test / Tauri 构建 / 黄金对拍 / 崩溃烟测 / 基准）同理未跑。
- 视觉回归未跑（本机无 darwin 基线，runner 按设计 exit 77）；CDP 超时的端到端夹具未做（零新增依赖约束下不引入 ws 服务端），实际挂起场景留基线机验证。

## 已知残余

- C43：R6 值依赖 6 条未清零（延后，四元组见 [debt.md](../../../debt.md)）。
- G20 的参数键对拍未做（按收益取舍）。
- 墙钟性能断言改为按需运行（`IRIS_PERF_TESTS=1`），默认门禁不再覆盖该项。
- cargo 侧门禁（clippy / behavior 层）与视觉回归待基线机或 CI 执行。
