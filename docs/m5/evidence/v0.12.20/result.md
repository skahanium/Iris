# v0.12.20 验收结论（M5.5 · B7c 债务收口、阶段验收与文档收口）

> 状态：B7c 已收口（分支 `branch-v0.12.20`，未合入 `main`、未打 tag、未 push）。
> **cargo 侧门禁与视觉回归未在本机执行**（环境限制，见「门禁」）；行为层 cargo 测试同理未跑。
> 结论只引用证据文件与可复核事实（[docs/README 维护规则 1/9](../../../README.md)）。
> 本文件位于即将按维护规则 8 删除的 `docs/m5/`；删除后内容保存在 `branch-v0.12.20` 的 git 提交历史中。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| B29 文档去重 | 视觉基线张数唯一声明改到 `docs/design/README.md`「视觉回归」节（当前 154 张，以磁盘为准）；release 步数唯一活声明在 `AGENTS.md`（28 步，以 `scripts/gates.sh --self-test` 为准）；`docs/spec.md` §4.1、`docs/roadmap.md` §M5、design 历史段落改为指针/历史化；历史 ADR、spec §6、roadmap 历史版本行按规则 8 不重写 | `AGENTS.md`、`docs/spec.md`、`docs/roadmap.md`、`docs/design/README.md`、`docs/platforms.md`、`docs/architecture.md`、`docs/debt.md` B29 |
| B38 规则 4/8 值盲区 | 规则 26 新增 spec §3.5 ↔ tokens.css 值级对拍：`--text-secondary` ≥4.5:1、`--muted` ≥3:1、`--border-control` ≥3:1、`--focus-outline`、`--dur-*`、界面尺度等，浅/深双主题 | `scripts/check-design-consistency.sh`；自检新增 28 条负向夹具（`expect_fail` 75 / `expect_pass` 16）；真实仓库 32 项已核对 |
| B44 / G5 真正的 §3.5 解析对拍 | 规则 26 不再读脚本硬编码基线，改为解析 `docs/spec.md` 的 `### 3.5` 小节；小节缺失/为空 fail-closed；`38` 与 `120–230` 已入断言 | `scripts/check-design-consistency.sh`（规则 26 自检含 spec 值漂移、token 漂移、门槛漂移） |
| G6 `.iris/` 写入面白名单 | `check-boundaries.sh` 新增 R9：生产代码中的 `.iris` 路径写入入口只允许 `index.rs` / `view_state.rs` / `write.rs` 三个登记入口；真实仓库 6 处命中全部在白名单；注释、字符串、内联测试不误报 | `scripts/check-boundaries.sh`；自检新增 R9 5 条 |
| C16 `COLUMN_MIN/MAX` 对拍 | R10 解析 TS `ViewPane.tsx` 与 Rust `view_state.rs` 的常量并断言两侧相等且 `MIN < MAX`；真实仓库 `TS=60/800 = Rust=60/800` | `scripts/check-boundaries.sh`；自检新增 R10 5 条 |
| C26 边界检查扫描面 | R3 补 `sendBeacon`、`EventSource`、WebRTC 相关符号（`RTCPeerConnection` / `RTCDataChannel` / `getUserMedia` 等）；R5 扩到 `src-tauri/**/*.rs`、`Cargo.toml`、`tauri*.json`、capabilities 与 `.github/**`；10 个配置 URL 命中均为本地/schema 白名单 | `scripts/check-boundaries.sh`；自检新增 R3 5 条、R5 9 条；自检 86 条通过 |
| A/B/G 逐条判定 | B29/B38/B44/G5/G6/C16/C26 已修；其余逐条转接受/延后并写四元组（A39–A41、A54、A71、A73、A74、A75、B36、B37、B39、B42、B43、B45、B50、G0、G10、G12、G13）；G13 如实标 PARTIAL/接受；C 类保留触发 | `docs/debt.md` |
| ADR 重估表补行 | 补 0045 / 0046 / 0051 / 0052；表头同步为 53 个 ADR、表内 53 行；表头待补清单清空 | `docs/debt.md` ADR 重估触发表 |
| spec §3.5 订正 | `--shell` 由 `#ece8e0` 订正为 tokens 实测 `#e8e4dc`；外壳↔正文面差 `1.27:1` 订正为 `1.25:1`；§6 登记，历史行不改 | `docs/spec.md` §3.5、§6；`src/design/tokens.css` 注释同步；规则 14 实测通过 |
| M5.5 收口 / 删除档案 | 按维护规则 8 删除 `docs/m5/`；`CURRENT_MILESTONE_DIR=""`；`evidence_version_dir` 去掉 `docs/m3` 回退；无里程碑时 release 门禁不写证据；`check-doc-sync` 对残留 `docs/m*` fail-closed | `scripts/check-doc-sync.sh`、`scripts/lib/evidence-out.sh`、`scripts/gates.sh`、`docs/README.md`、根 `README.md`、`docs/roadmap.md` |

## 门禁

本文件生成时已用「临时移走 `docs/m5/`」模拟最终树（`CURRENT_MILESTONE_DIR=""`）运行：

- `bash scripts/check-doc-sync.sh`：**通过**（spec v0.50；规则 27 65 行；规则 28 12 个文档；28a 27 handler；28b 8 事件 / 7 订阅；28c 36 注册 / 36 臂）；`--self-test` 通过（含「无 docs/m* 放行」与「残留 docs/m* 被拦」两条无里程碑用例）。
- `bash scripts/check-doc-links.sh`：通过；`check-version.sh`：`0.12.20` 五处同步；`check-evidence-writes.sh`：通过。
- `bash scripts/gates.sh --self-test`：通过；`check-boundaries.sh --self-test`（86 条）与真实仓库：通过；`check-design-consistency.sh` 真实仓库：通过，规则 26 对拍 32 项。
- `pnpm test`：**982 passed / 4 skipped**（90 个文件：88 passed + 2 skipped）。
- `pnpm typecheck`：通过；`pnpm lint`：45 warnings / 0 errors。
- **fail-closed 验证**：恢复 `docs/m5/` 后 `check-doc-sync.sh` 以 exit 1 报「残留阶段目录 docs/m5」；`evidence_version_dir` 在无当前里程碑时以 exit 2 拒绝推导证据目录。
- **cargo clippy 未能运行**：`~/.cargo/config.toml` 的 ustc 镜像 `blake3` 下载超时（exit 101）；行为层（cargo test / Tauri 构建 / 黄金对拍 / 崩溃烟测 / 基准）同理未跑，不是本批代码失败。本批不改 Rust 行为代码或依赖清单。
- **视觉回归未跑**：本机无可用浏览器/基线环境；未伪造截图或全绿结论。设计门禁（规则 26 值级断言 + 既有规则 1–27）与真实仓库检查支撑静态部分，像素验收留基线机。
- 最终干净树 `bash scripts/gates.sh --tier commit` 的完整原始输出记录在收口提交信息与最终报告；cargo clippy 预期仍受本机镜像影响。

## 已知残余

- 延后/接受项见 [debt.md](../../../debt.md)：A39–A41、A54、A71、A73、A74、A75、B36、B37、B39、B42、B43、B45、B50、G0、G10、G12；G13 为 PARTIAL/接受。C 类保留触发（C16/C26 已修）。
- cargo 侧门禁与视觉回归待基线机或 CI 执行。
- 下一阶段未立项：`docs/README.md` 与 `docs/roadmap.md` 已明示；无活跃里程碑期间门禁 fail-closed，不写证据。
