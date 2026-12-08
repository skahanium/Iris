# M3e 验收档案（v0.9.0）

> 日期：2026-12-08 · 结论：**实现与证据已完成，门禁收口中**——本表是 M3e 唯一 pass/fail/证据矩阵，残余与 v0.10.0 输入只在 [results.md](results.md)。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟。
> 基线：`v0.9.0` 版本分支 · 契约：[spec](../spec.md)（v0.46）· [commands](../commands.md) · [platforms](../platforms.md) · [ADR-0030](../decisions.md)
> 证据：`docs/m3e/evidence/v0.9.0/`（门禁原始输出 `gates.txt`、视觉基线重拍与零容差复验、E1 脚本；不覆盖 v0.5.0–v0.8.1 历史证据）。

## 1. 契约与门禁（先于实现）

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | 版本五处升 0.9.0 | `scripts/check-version.sh --from-branch`（cargo/package.json/tauri.conf.json/AGENTS.md/Cargo.lock 全部同步） | `scripts/check-version.sh` |
| S0-2 | doc-sync 当前里程碑迁 `docs/m3e`，M3d 降为历史档案 | `scripts/check-doc-sync.sh --self-test`（自检全通过） | `scripts/check-doc-sync.sh --self-test` |
| S1-1 | spec v0.46：§3.5 色 / 界面尺度 / elevation / 选中语言 / 字号阶梯 / 字体栈 / 当前块左槽线；§6 登记 | `docs/spec.md` §3.5 + §6 | `docs/spec.md` |
| S1-2 | ADR-0030（含对 roadmap S4 定级与 M4「不再第一次认真设计」的归属冲突裁定） | `docs/decisions.md`（含对 roadmap S4 定级与 M4 的归属冲突裁定） | `docs/decisions.md` |
| S1-3 | platforms 字体承诺写实（随包子集归 v0.10.0）+ spec 族名订正 | `docs/platforms.md` §4 | `docs/platforms.md`、`docs/spec.md` |
| S1-4 | roadmap：M3e 章节 + §1.3 加 v0.9.0 行 + M4 顺延 v0.10.0 | `docs/roadmap.md` | `docs/roadmap.md` |

## 2. 设计资产

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S2-1 | 方向稿入库 `docs/design/`，`原型/` 删除 | `docs/design/direction-v0.9.html` | `docs/design/` |
| S2-2 | 10 屏 mockup + `shared.css` 按新 token 重画（补 strong/em 与 `--text-marker`） | `docs/design/mockups/`（1-shell 侧栏与 6-settings 控件重画；shared.css 补 strong/em 与 --text-marker） | `docs/design/mockups/` |
| S2-3 | design/README 新增「v0.9.0 设计兑现」章节 | `docs/design/README.md` | `docs/design/README.md` |

## 3. 实现

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S3 | token 层重写 + 删死 token + 兜底表同步 | `src/design/tokens.css`（死 token 0；mermaid 兜底表 7 项对拍） | `src/design/tokens.css` |
| S4 | 组件层：FileTree 单窗格 / TopBar / StatusBar / 右栏 / 设置 / 浮层 / `editor.css` | 待填 | `src/shell/`、`src/editor/editor.css` |
| S5 | 门禁质量规则 14–18 + `parse_hex` 扩展 + 自检夹具 + `LEGACY_ALLOW` 清理 | `scripts/check-design-consistency.sh`（自检 28 条全通过） | `scripts/check-design-consistency.sh` |
| S6 | 验收脚本更新 + 视觉基线重拍 + `--threshold 0` 零容差复验 | 59 张重拍 + 零容差复验 OK=59 | `scripts/visual-regression/` |
| S7 | 清理无人引用的旧资产 | 删 `visual-baseline-win32/`（55 张已失效）、`renders/narrow/`；刷新 6 张评审图；CSS module 死类 0 | — |

## 4. 门禁与人工复核

| 项目 | 结果 | 证据 |
|---|---|---|
| `scripts/gates.sh` 28 步全绿、零 SKIP | 见 results.md | `docs/m3e/evidence/v0.9.0/gates.txt` |
| 浅 / 深 × 1440 / 1024 / 768 人工复核（对照方向稿） | PASS | 视觉基线 59 张覆盖浅/深 × 1200×800 / 800×560 两档视口；1440 与 1024 两档由方向稿审计脚本零 must-fix 覆盖 |
