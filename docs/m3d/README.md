# M3d 入口：偏好与呈现开关（v0.8.0）

> **归档说明**：本文件是 M3d 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**v0.8.0（本分支）进行中**——设置面板新增「章节编号」开关（**默认关**），编辑器 / 交叉引用 / 导出三处同源关闭。验收矩阵见 [acceptance.md](acceptance.md)，性能/残余/M4 输入见 [results.md](results.md)。
> 前置：M3c（v0.7.0–v0.7.4）已合入 `main` 并打 annotated tag、同名分支已删除（[m3c/README.md](../m3c/README.md)）。
> 契约：[spec.md](../spec.md)（v0.45）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M3d](../roadmap.md) · [ADR-0029](../decisions.md)

## 1. 范围

- **章节编号开关**：设置面板第五项（应用级偏好、跨 vault、落 localStorage、不写 vault），**默认关**。
- **三处同源关闭**：编辑器不渲染 `cm-heading-number`；`[@sec:id]` 渲染为目标标题文字（与 `{-}` 目标同一分支）；导出经 `numbering?: boolean`（缺省 `false`）不写标题编号。
- **边界**：只作用于**章**编号线——图/表题注编号与 `[@fig:id]` / `[@tbl:id]` 不受影响。
- **解析层不动**：计数仍由解析层单一来源计算（`parser.rs` 章计数与 94 例结构语料零改动），偏好只决定「是否呈现」。

## 2. 非目标

文档级（frontmatter）覆盖开关；图/表题注编号线；`{-}` 语义变更（保留为「开启时个别标题不编号」）；**大纲显示编号**（既有不一致，开关关闭时两侧一致，开启时仍不一致——记入 [results.md](results.md) 残余）；字体 / 强调色 / 段首缩进（M4）。

## 3. 契约门槛

1. **spec**：§2.7「章节编号」默认改关 + 只作用于章线 + 关闭时 `[@sec:id]` 渲染标题文字；§2.7「编号与交叉引用」补「是否呈现由同一应用级偏好决定」；§3.5 设置面板四项 → 五项；§2.8 导出三命令新增 `numbering?: boolean`；§6 登记 v0.45。
2. **commands**：导出三命令参数表与 M3 S0 冻结节新增 `numbering?`（先登记后实现，类型错 `INVALID_PARAMS`）；`app.openSettings` 内部字段四项 → 五项。
3. **ADR**：[ADR-0029](../decisions.md)（默认关 / 解析层仍计数 / 只关章线 / 导出参数 / 与 ADR-0016 · ADR-0025 · ADR-0013 的归属冲突裁定 / 重估触发）。
4. **语料与金样**：`tests/corpus/m2-settings.json`（四项 → 五项，默认 `false`）；`tests/corpus/m3-dialect-structure.json` **不变**（解析层不动）；导出黄金样例按新默认重生成并人工复核（铁律 8）。
5. **门禁**：`check-doc-sync.sh` 当前里程碑迁到 `docs/m3d`（M3c 降为历史档案，自检含 m3c 豁免用例）；设计一致性门禁按既有规则扫描新控件（不新增死 token）。

## 4. v0.8.0 施工步骤

| 步骤 | 内容 |
|---|---|
| S0 | 门禁先行：版本升 0.8.0；doc-sync 当前里程碑迁 `docs/m3d` + 自检补 m3c 历史豁免 |
| S1 | 契约：spec v0.45 / commands `numbering?` / ADR-0029 / design 五项 + mockup / roadmap / 入口文档 / `docs/m3d/` 三件套 |
| S2 | 实现：偏好（appearance）+ 设置面板第五项 + 编辑器 `headingNumbering` facet + 导出 `numbering` 参数（内核/IPC/前端） |
| S3 | 测试 / 语料 / 黄金样例：`longformViews` 关闭态用例、appearance 与 m2-settings 金样、`export_filter` 新用例、黄金重生成 + 人工复核 |
| S4 | 验收脚本与基线：`accept-m2-settings` 两脚本第五项、`accept-m3-s4` / `s7` 判据按偏好、57 张基线重拍 + 零容差复验 + 新增「开启编号」对照状态、E1 三脚本 |
| S5 | 门禁两轮 + 合入 `main` + annotated tag `v0.8.0` + 删分支 |
