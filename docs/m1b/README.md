# M1b 入口：属性、搜索与改链（v0.3.0）

> **归档说明**：本文件是 M1b 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**S0–S6 完成，M1b（macOS）技术验收通过；DoD 真实文献为 PARTIAL/curated**。分步计划、决策与验收口径见 [plan.md](plan.md)；本文件只保留入口、范围与契约门槛。
> 前置：M1a v0.2.6 收口（[M1a acceptance](../m1a/acceptance.md)）；分支已从 `main` 新建 `v0.3.0`，版本 0.3.0。
> 契约：[spec.md](../spec.md) · [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M1b](../roadmap.md)

## 1. 范围

- **内核**：frontmatter 解析与类型注册表；属性读写与校验；`property.set`；FTS5 全文检索；rename/move + 全库 `links.rewrite`。
- **外壳**：属性面板（设计屏 5）；⌘⇧F 搜索面板；重命名/移动命令；附件清单仍只读，不参与正文索引。
- **DoD**：文献库 ≥100 条真实文献带属性；同一文件重命名 20 次无断链；`property.set` 与命令目录一致。

## 2. 非目标

视图 DSL/看板（M2）、设置面板（M2）、导出（M3）、附件预览/外部打开（M3 前评估）、插件运行时（1.x）。M1a 的只读文件浏览器与反链面板不重写。

## 3. 编码前契约门槛

1. **spec**：先落 §2.4/§2.5 的属性与 frontmatter 边界、§4.1 的 FTS 预算、rename/move 的链接改写语义；变更记录登记。
2. **commands**：`property.set`、`links.rewrite`、`doc.rename`、`doc.move`、`search.fullText` 先登记再实现；公共/内部命令分栏。
3. **ADR**：类型注册表的身份与迁移策略、FTS5 与文件真相的一致性策略；若推翻既有决策，写 decisions。
4. **三形态**：属性语法若新增扩展，必须同时给 CommonMark 退化、编辑器渲染、Typst/docx 导出映射（导出落地在 M3，但契约先定）。

## 4. 设计屏与开放问题

- 设计屏 5（属性面板）是目标态；字段密度、类型控件、空值/非法值/窄屏降级在 S0 评审，S3 实现。
- 原开放问题（frontmatter 注释/顺序、rename 大小写/NFC、FTS 重建、改链失败粒度）已在 [plan.md](plan.md) §2 形成决定；实现中若推翻，先改 plan/decision 再写代码。
- 不在本阶段做完整视觉重设计；样式走「砚」token，不引入组件库默认皮肤。

## 5. 步骤入口

总纲见 [plan.md](plan.md)；每步有独立施工文档，完成后归档到 `docs/m1b/archive/`。

| 步骤 | 施工文档 | 一句话 |
|---|---|---|
| S0 | [s0-contract.md](archive/s0-contract.md) | 契约、命令、ADR、语料、设计屏 5 |
| S1 | [s1-properties-read.md](archive/s1-properties-read.md) | frontmatter/类型注册表/属性只读索引 |
| S2 | [s2-property-write.md](archive/s2-property-write.md) | `property.set` 单键安全写回 |
| S3 | [s3-properties-panel.md](archive/s3-properties-panel.md) | 属性面板（屏 5） |
| S4 | [s4-search-fts.md](archive/s4-search-fts.md) | FTS5 与 ⌘⇧F 搜索 |
| S5 | [s5-rename-rewrite.md](archive/s5-rename-rewrite.md) | rename/move 与全库改链 |
| S6 | [s6-closeout.md](archive/s6-closeout.md) | DoD、E1/性能、验收、tag |

## 6. 证据政策

沿用 M1a：E1 真实应用 + 真实 vault + 磁盘/审计；E2 内核/会话；E3 bench/模拟；S 环境性 SKIP。每个 DoD 必须有 E1 或明确降级理由；release 与 dogfood 不冒充。验收见 [acceptance.md](acceptance.md)，结果见 [results.md](results.md)，证据见 [evidence/README.md](evidence/README.md)。

## 7. 退出条件

[plan.md](plan.md) 的 S0–S6 验收通过；`v0.3.0` 合入 `main` 并打 annotated tag；更新 roadmap/README 的 M1b 状态；M1c/M2 入口从本文件接续。
