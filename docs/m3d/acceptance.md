# M3d 验收档案（v0.8.0）

> 日期：2026-12-08 · 结论：**进行中**——本表是 M3d 唯一 pass/fail/证据矩阵，性能与残余只在 [results.md](results.md)。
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
| S2-1 | 偏好：`Appearance.headingNumbering`（默认 `false`）+ 归一/读写/错误回退 | 待跑 | `src/shell/appearance.ts`、`src/shell/__tests__/appearance.test.ts` |
| S2-2 | 设置面板第五项（`data-settings-control="heading-numbering"` + marker） | 待跑 | `src/shell/SettingsPanel.tsx`、`src/shell/__tests__/SettingsPanel.test.tsx` |
| S2-3 | 编辑器：`headingNumbering` facet + DocEditor 注入/重配 + `longformViews` 不插编号、sec 交叉引用走标题文字 | 待跑 | `src/editor/longformViews.ts`、`src/editor/DocEditor.tsx`、`src/editor/__tests__/longformViews.test.ts` |
| S2-4 | 解析层不动（94 例结构语料零改动） | 待跑 | `crates/iris-core/src/parser.rs`、`tests/corpus/m3-dialect-structure.json` |
| S2-5 | 导出：`FilterCtx.numbering` / `ExportJob` / `session.export_doc` / 命令描述符与分派 / 前端 `exportDoc` | 待跑 | `crates/iris-core/src/export/filter.rs`、`export/mod.rs`、`session.rs`、`commands.rs`、`src/ipc/commands.ts` |

## 3. 测试 / 语料 / 黄金样例 / 验收

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S3-1 | 前端单测（关闭态编号与交叉引用、偏好金样、设置面板五项） | 待跑 | `pnpm test` |
| S3-2 | 内核单测（`export_filter` 的 `numbering=false` 用例；`m3_corpus` 94 例不变） | 待跑 | `cargo test --workspace --locked` |
| S3-3 | 导出黄金样例按新默认重生成 + **人工复核**（diff 只少了章节编号） | 待跑 | `tests/golden/m3-export/` |
| S4-1 | 验收脚本：`accept-m2-settings`（两个）第五项、`accept-m3-s4` / `s7` 判据按偏好 | 待跑 | `scripts/accept-*.sh` |
| S4-2 | 视觉基线：57 张重拍 + `--threshold 0` 零容差复验 + 新增「开启编号」对照状态 | 待跑 | `docs/design/visual-baseline/` |
| S4-3 | E1 三脚本 + perf 证据 | 待跑 | `docs/m3/evidence/v0.8.0/` |
| S5 | `scripts/gates.sh` 两轮（零 SKIP） | 待跑 | `docs/m3/evidence/v0.8.0/gates.txt` |
