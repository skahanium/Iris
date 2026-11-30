# M1b 入口：属性、搜索与改链（v0.3.0）

> 状态：**未开工**。本文件只定义进入条件、契约门槛与证据政策；S0–Sn 施工计划在评审后再拆。
> 前置：M1a v0.2.3 收口（[M1a acceptance](../m1a/acceptance.md)）；分支从 `main` 新建 `v0.3.0`。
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

- 设计屏 5（属性面板）是目标态；实现前确认字段密度、类型选择、空值/非法值/窄屏降级。
- 开放问题：属性写回 frontmatter 的格式稳定性（保留用户注释/顺序）；rename 冲突与大小写/NFC/NFD；FTS 索引损坏后的重建；`links.rewrite` 的预览与撤销粒度。
- 不在本阶段做完整视觉重设计；样式走「砚」token，不引入组件库默认皮肤。

## 5. 步骤表（占位）

| 步骤 | 目标 | 验收 |
|---|---|---|
| S0 | 契约与语料：frontmatter、属性、rename 语料 | spec/commands 登记；双端语料 |
| S1 | 属性读取与类型注册表 | E2 + 只读 IPC |
| S2 | `property.set` 与写回 | E1 磁盘 + 冲突/非法值 |
| S3 | FTS5 与搜索面板 | 2k/20k 预算；E1 |
| S4 | rename/move + `links.rewrite` | 20 次改名零断链；E1 |
| S5 | 属性面板与收口 | E1 + 验收矩阵 |

具体施工文档在计划评审后创建；不在入口文件里预写六份长文。

## 6. 证据政策

沿用 M1a：E1 真实应用 + 真实 vault + 磁盘/审计；E2 内核/会话；E3 bench/模拟；S 环境性 SKIP。每个 DoD 必须有 E1 或明确降级理由；release 与 dogfood 不冒充。

## 7. 退出条件

上表 S0–S5 验收通过；`v0.3.0` 合入 `main` 并打 annotated tag；更新 roadmap/README 的 M1b 状态；M1c/M2 入口从本文件接续。
