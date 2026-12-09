# M3 入口：长文与导出（v0.5.0）

> **归档说明**：本文件是 M3 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**S0–S7 完成（2026-12-06，spec v0.42），M3（macOS）技术验收通过**；DoD 真实报告导出 docx + PDF 无需手工修补。分步计划、决策与验收口径见 [plan.md](plan.md)；本文件只保留入口、范围与契约门槛。S0–S6 各见归档施工文档（实施记录与验收证据）（[s0](archive/s0-scope-contract.md) / [s1](archive/s1-dialect-kernel.md) / [s2](archive/s2-export-pipeline.md) / [s3](archive/s3-katex-mermaid.md) / [s3.5](archive/s3-5-visual-defects.md) / [s4](archive/s4-longform-render.md) / [s5](archive/s5-table-component.md) / [s6](archive/s6-export-ui.md)）；S7 收口记录见 [s7-closeout.md](s7-closeout.md)。验收矩阵见 [acceptance.md](acceptance.md)，性能/残余见 [results.md](results.md)。**v0.5.1 为 M3 收口补丁**（施工文档已归档 [archive/v0.5.1-closure.md](archive/v0.5.1-closure.md)），**v0.5.2 为收口补丁二**（门禁死代码 / spec 缺条款 / 证据入库 / 文档漂移 / 主按钮统一）。
> 前置：M2 v0.4.2 收口（[M2 acceptance](../m2/acceptance.md)）；M3 主体版本 v0.5.0 已合入 `main` 并打 annotated tag、同名分支已删除；v0.5.1 同样已合入并删分支；本收口补丁二分支 `v0.5.2`，版本 0.5.2。
> 契约：[spec.md](../spec.md)（v0.42）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M3](../roadmap.md)

## 1. 范围

- **前置（S0）**：用真实材料写一篇长文（dogfood），按「数据丢失 / 慢 / 导出坏 / 写不下去」收敛痛点清单，据真实需求锁定本阶段范围。
- **方言**：题注、章节编号、交叉引用、callout、脚注（三形态齐备）；公式 KaTeX、绘图 Mermaid 补渲染。
- **导出**：docx（Pandoc）+ PDF（Pandoc→Typst→typst crate）与过滤器；版本锁定 + 黄金样例（docx / typst 源 / PDF）。
- **外壳**：表格组件（含合并往返）、题注与脚注渲染、Mermaid 导出 SVG 预渲染、导出命令与进度。
- **DoD**：一篇带图表公式的真实报告从 Iris 导出 docx 与 PDF，无需手工修补。

## 2. 非目标

插件运行时（1.x）；引用管理（BibTeX / GB/T 7714）；include/多文件组装；无头/CLI 导出与 LaTeX 导出；PDF/A、PDF/UA；视图行集静态导出；字体/强调色/段首缩进设置与动效收口（M4）；连续一周真实个人 dogfood（M4）；Windows 实测（v1.1）。

## 3. 编码前契约门槛（S0）

1. **spec**：§2.7 五扩展细化（callout 类型清单、图/表/章计数规则、表格升格/降格）；§2.8 过滤器清单、mermaid SVG 资源通道、视图导出退化口径；§2.4 补「frontmatter note_ref 视为入链」；变更登记 v0.32。
2. **commands**：`export.docx` / `export.pdf` / `export.typst` 与 `export.progress` / `export.done` 先冻结再实现（铁律 9）；mermaid 资源通道形态定案。
3. **ADR**：导出过滤器机制；表格组件（R3）保底触发口径；视图/看板导出呈现；注册表编辑 UI 评估结论（ADR-0013 重估点）。
4. **语料**：方言三形态 golden 先于实现；导出黄金样例 fixture（3 万字 + 图/表/公式/脚注/callout）。
5. **设计**：屏 9/10（长文组件、导出浮层）——mockups 仅 1–8，长文组件与导出无设计稿，S0 补评审；S3–S6 只消费评审结论。

## 4. 设计屏与开放问题

- 页边槽承载脚注（spec §3.5）；窄屏退化为文末脚注。
- 表格组件视觉沿屏 2 编辑器基线与「砚」token，不另立视觉语言；不引入组件库皮肤。
- 开放问题在 S0 裁定并回写 [plan.md](plan.md) §2；实现中若推翻，先改 plan/decision 再写代码。

## 5. 步骤入口

总纲见 [plan.md](plan.md)；每步有独立施工文档（目标/做与不做/前置条件/施工步骤/验收/风险与退出），完成后归档 `archive/`。

| 步骤 | 施工文档 | 一句话 |
|---|---|---|
| S0 | [archive/s0-scope-contract.md](archive/s0-scope-contract.md) | 真实长文 dogfood 范围收敛 + 契约/语料/ADR/设计评审 |
| S1 | [archive/s1-dialect-kernel.md](archive/s1-dialect-kernel.md) | 方言内核（五扩展）+ dialect 只读 + note_ref 改链收口 |
| S2 | [archive/s2-export-pipeline.md](archive/s2-export-pipeline.md) | 导出管线内核：版本 pin、过滤器、`export.*`、黄金样例骨架 |
| S3 | [archive/s3-katex-mermaid.md](archive/s3-katex-mermaid.md) | 公式 KaTeX、Mermaid 渲染与 SVG 预渲染通道 |
| S3.5 | [archive/s3-5-visual-defects.md](archive/s3-5-visual-defects.md) | 视觉缺陷修复（不改契约）：契约合规 + 明确 bug + 视觉回归基建 |
| S4 | [archive/s4-longform-render.md](archive/s4-longform-render.md) | 题注、callout、脚注与交叉引用渲染 |
| S5 | [archive/s5-table-component.md](archive/s5-table-component.md) | 表格组件（R3 spike → 合并往返或保底） |
| S6 | [archive/s6-export-ui.md](archive/s6-export-ui.md) | 导出命令 UI、黄金样例全量、全链路彩排 |
| S7 | [s7-closeout.md](s7-closeout.md) | DoD 真实报告、验收与 tag v0.5.0（**完成**） |

## 6. 证据政策

沿用 M2：E1 真实应用 + 真实 vault + 磁盘/审计；E2 内核/会话；E3 bench/模拟；S 环境性 SKIP。DoD 必须真实材料（非 curated），降级须显式记录；证据目录 `docs/m3/evidence/v0.5.0/`，不覆盖 M2 证据。

## 7. 退出条件

[plan.md](plan.md) 的 S0–S7 验收通过；`v0.5.0` 合入 `main` 并打 annotated tag（合入后删除同名分支）；更新 roadmap/README 的 M3 状态；M4 入口从本文件接续。
