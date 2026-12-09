# M3d 验收档案（v0.8.0）

> **归档说明**：本文件是 M3d 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 日期：2026-12-08 · 结论：**实现与证据已完成，门禁收口中**——本表是 M3d 唯一 pass/fail/证据矩阵，性能与残余只在 [results.md](results.md)。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟。
> 基线：`v0.8.0` 版本分支 · 契约：[spec](../spec.md)（v0.45）· [commands](../commands.md) · [platforms](../platforms.md) · [ADR-0029](../decisions.md)
> 证据：`docs/m3/evidence/v0.8.0/`（门禁原始输出 `gates.txt`、E1 三脚本与 perf 证据；不覆盖 v0.5.0–v0.7.4 历史证据）。

## 1. 契约与门禁（先于实现）

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | 版本五处升 0.8.0 | PASS | `scripts/check-version.sh` |
| S0-2 | doc-sync 当前里程碑迁 `docs/m3d`，M3c 降为历史档案 | PASS（自检 24 条，含 3 条 m3c 历史豁免） | `scripts/check-doc-sync.sh --self-test` |
| S1-1 | spec v0.45：§2.7 默认改关 + 只作用于章线 + 关闭时 `[@sec:id]` 渲染标题文字；§3.5 四项 → 五项；§2.8 `numbering?`；§6 登记 | PASS | `docs/spec.md` |
| S1-2 | commands：导出三命令 `numbering?`（先登记后实现）+ `app.openSettings` 五项 | PASS | `docs/commands.md` |
| S1-3 | ADR-0029（默认关 / 解析层仍计数 / 只关章线 / 导出参数 / 归属冲突 / 重估触发） | PASS | `docs/decisions.md` |
| S1-4 | 设计口径：屏 6 五项 + 开关控件语言 + 状态矩阵 + mockup | PASS | `docs/design/README.md`、`docs/design/mockups/6-settings.html` |

## 2. 实现

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S2-1 | 偏好：`Appearance.headingNumbering`（默认 `false`）+ 归一/读写/错误回退 | PASS（缺字段/非布尔回退 false 有用例） | `src/shell/appearance.ts`、`src/shell/__tests__/appearance.test.ts` |
| S2-2 | 设置面板第五项（`data-settings-control="heading-numbering"` + marker） | PASS（E1 真实点击切换 + 重启持久化） | `src/shell/SettingsPanel.tsx`、`src/shell/__tests__/SettingsPanel.test.tsx` |
| S2-3 | 编辑器：`headingNumbering` facet + DocEditor 注入/重配 + `longformViews` 不插编号、sec 交叉引用走标题文字 | PASS（关闭/开启/解析层不受影响三用例） | `src/editor/longformViews.ts`、`src/editor/DocEditor.tsx`、`src/editor/__tests__/longformViews.test.ts` |
| S2-4 | 解析层不动（94 例结构语料零改动） | PASS（`m3_corpus` / `dialect.test.ts` 全绿） | `crates/iris-core/src/parser.rs`、`tests/corpus/m3-dialect-structure.json` |
| S2-5 | 导出：`FilterCtx.numbering` / `ExportInputs` / `session.export_doc` / 命令描述符与分派 / 前端 `exportDoc` | PASS（`export_filter` 关闭态用例 + 黄金对拍通过） | `crates/iris-core/src/export/filter.rs`、`export/mod.rs`、`session.rs`、`commands.rs`、`src/ipc/commands.ts` |

## 3. 测试 / 语料 / 黄金样例 / 验收

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S3-1 | 前端单测（关闭态编号与交叉引用、偏好金样、设置面板五项） | PASS（60 文件 / 654 通过、1 跳过） | `pnpm test` |
| S3-2 | 内核单测（`export_filter` 的 `numbering=false` 用例；`m3_corpus` 94 例不变） | PASS（`cargo test --workspace` 全绿） | `cargo test --workspace --locked` |
| S3-3 | 导出黄金样例按新默认重生成 + **人工复核**（diff 只少了章节编号） | PASS（typst / docx 文本层 / PDF 文本层三处 diff 均只少了章节编号；图/表编号、公式、脚注、合并表未变） | `tests/golden/m3-export/` |
| S4-1 | 验收脚本：`accept-m2-settings`（窗口版 + headless）第五项、`accept-m3-s4` / `s7` 判据按偏好 | PASS（窗口版与 headless **均已实跑**：v0.8.0 时 headless 因 drive 格式不匹配根本发不出 `settings_driven`，v0.8.1 修复后通过；s4/s7 只改判据分支、本轮未重跑） | `scripts/accept-*.sh` |
| S4-2 | 视觉基线：**59 张**重拍（34 状态 = 44 light + 15 dark）+ `--threshold 0` 零容差复验 **OK=59** + 新增 `34-heading-numbering-on` | PASS | `docs/design/visual-baseline/` |
| S4-3 | E1 三脚本 | PASS（visual-baseline：偏好 off → `heading_number=0`；shell-tabs 通过；m2-settings 第五项切换 + 重启持久化 + 窄屏 10 控件） |
| S6 | v0.8.1 自查修复：`settings_drive` 第 4 段接受 `true|false`（v0.8.0 只认 `on|off`，导致 headless E1 失败、窗口版复位静默失效）；复位结果留痕 `reset_ok` | PASS（headless 与窗口版均实跑通过，`reset_ok=true`） | `docs/m3/evidence/v0.8.1/` | `docs/m3/evidence/v0.8.0/` |
| S5 | `scripts/gates.sh` 两轮（零 SKIP） | **两轮均 PASS**：第一轮 `head=3954bc9`、第二轮（绑定发布树）`head=1a906c6`，均 28 步全 PASS（`failed=0 / skipped=0`） | `docs/m3/evidence/v0.8.0/gates.txt` |
