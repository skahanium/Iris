# M3 S7 人工抽检记录（DoD 定稿报告 + 黄金样例终检）

> 2026-12-06 · 对应 `accept-m3-s7.sh` 的 E1 证据与 `tests/golden/m3-export/expected/` 三件套。
> 抽检口径（s7 §4.1）：图表、公式、脚注、callout、交叉引用、合并表格逐项；判据是**导出物可直接交付，任何修补动作都算 FAIL**。

## 1. 材料与产物

| 项 | 内容 |
|---|---|
| 报告 | `dogfood/m3/report-final.md`（真实材料定稿，`status: 定稿`） |
| docx | [m3-s7-report-final.docx](m3-s7-report-final.docx)（50,440 B） |
| PDF | [m3-s7-report-final.pdf](m3-s7-report-final.pdf)（168,615 B，3 页） |
| 编辑器截图 | [m3-s7-rendered.png](m3-s7-rendered.png)（真实应用；图 1 插图加载成功 + 题注 + callout 卡片 + 交叉引用「图 1」；状态栏 0 解析错误） |
| 渲染计数 | `accept-m3-s7.sh` 段 0：callout 1 / figure 1 / table_caption 2 / heading_number 4 / crossref 3 / footnote_marker 1 / table_widget 3 / math_inline 3 / math_block 1 / mermaid_svg 1 / errors 0 |
| 黄金样例 | [m3-s7-golden.txt](m3-s7-golden.txt)（三件套对拍 + 文本层 diff） |

## 2. PDF 逐页目检（120 dpi 渲染 + 300 dpi 局部放大）

| 页 | 检查项 | 结果 |
|---|---|---|
| 1 | 标题块（标题/作者/日期）、摘要、编号节 1/2/2.1/2.2、块公式 $\mathrm{Attention}(Q,K,V)=\mathrm{softmax}(QK^T/\sqrt{d_k})V$、行内公式 $Q,K,V$ / $d_k$ / $\sqrt{d_k}$ | ✓ 标题块与编号正确；公式居中、字形与上下标完整；无源码残留 |
| 1 | 交叉引用：引言「瓶颈 3 节」、方法「图 1」 | ✓ 显示编号文本（非 `[@…]` 源码） |
| 2 | 图 1：插图（查询/键/值 → MatMul → 缩放 → Softmax → 输出）+ 题注「图 1 · 缩放点积注意力的计算流程」；图内无重复烘焙题注 | ✓ 插图与题注各一次；图内标题为示意图自身标题，不与编号题注重影 |
| 2 | callout「实验设置」：类型标签 + 标题 + 正文，位于图后 | ✓ 内容完整；Typst 侧按契约映射为区块（非卡片皮肤），与导出契约一致 |
| 2 | mermaid：五节点「长文档输入 → 分块与锚定 → 注意力编码 → 检索与归因 → 导出与归档」，中文标签、箭头、节点框 | ✓ 五节点齐全、标签居中可读、无 foreignObject/空图；标签字号随整图缩放偏小（已记 results 残余） |
| 2 | 表 1：GFM 表 + 题注「表 1 · 主流注意力变体的复杂度与长文适用性」；表内公式 $O(n^2d)$ / $O(n\sqrt{n}d)$ 等 | ✓ 表格与题注在位；公式由 Typst math 排版 |
| 2 | 脚注：正文上标 + 页底「实验使用 1×A100 80G；64k 档梯度检查点会使步时间约增加 40%」 | ✓ 页底脚注一条，编号与正文一致 |
| 2 | 跨文档块嵌入：Bahdanau 笔记 `^k7f2a` 段落内联，无路径/源码残留 | ✓ 内容内联，出处语义由上下文承担 |
| 3 | 表 2：HTML 合并表——表头「模型配置」「长文切分」各 colspan=2；「8 层」rowspan=2；题注「表 2 · 实验配置（合并单元格）」 | ✓ 合并结构在 PDF 中保持；`[@tbl:config]` 引用「表 2」可解析 |
| 3 | 表 3：结果表 + 题注「表 3 · 64k 档端到端延迟与摘要质量（相对标准多头）」；引用「表 3」 | ✓ 表格/题注/引用齐全 |
| 3 | 同文档块引用「工程结论」→ `#^c0ncl` 段 | ✓ 显示链接文字，无 `#^` 源码 |
| 3 | 结论节编号 6、结论正文 | ✓ 编号与内容完整 |
| 全文 | 无 `Table:` / `{#…}` / `[@…]` / ```mermaid / `$…$` 等源码残留（脚本断言） | ✓ |

**PDF 结论：通过。** 页数 3，图表公式脚注 callout 交叉引用合并表格逐项在位；未发现需要手工修补的排版/内容问题。

## 3. docx 检查（文本层 + 结构）

- 文本层（`word/document.xml` + `word/footnotes.xml` 去标签）：含标题块、摘要、图 1、表 1/2/3、实验配置、64k 档端到端延迟、跨文档嵌入段落、脚注「1×A100 80G」；交叉引用显示文本「3 节」「图 1」「表 1」「表 2」「表 3」「工程结论」在位。
- 结构：`w:gridSpan`（表头 colspan）、`w:vMerge`（rowspan，含续格）、`FootnoteReference`、≥5 个 `w:fldSimple` REF 域。脚本断言通过。
- 说明：本机无 Word/LibreOffice；Quick Look 缩略图不渲染 OMML 与 REF 域结果（会显示公式与编号缺失），**不作为 docx 保真判据**；docx 的公式/编号由 OMML 与 REF 域结构 + 文本层确认。正式交付请在 Word 中复核一次（不影响本次「无手工修补」判据：结构与文本层完整，Word 语义正确）。

**docx 结论：通过。**

## 4. 无手工修补判据

- 导出后未对 docx/PDF 做任何编辑、重排、替换图片、补字或改交叉引用；产物直接进入抽检。
- 导出前发现并修复的缺陷（不属于手工修补）：
  1. 合并表题注在 Typst 侧丢 label（PDF 编译失败）——过滤器改为 `#figure(..., kind: table)` + `<tbl:id>`；黄金 fixture 补题注。
  2. mermaid 标签偏移/偏淡——`sanitizeMermaidSvgForExport` 按 `foreignObject` 尺寸居中 + 显式墨色/无描边。
  3. 编辑器插图不显示（asset 协议未启用）——`protocol-asset` + `asset_url` 按附件目录动态放行 scope（ADR-0022）；正式截图确认图 1 插图加载成功（非占位框）。
  4. 配图内烘焙题注与导出题注重影——`gen-figures.py` 不再烘焙题注，重生成图。
  5. `文献/Tay2022.md` YAML 冒号未引号——修正后状态栏 0 解析错误。
- 试跑/正式证据中 PDF 文本层断言通过、vault 前后 sha256 一致（导出零写入）。

## 5. 黄金样例终检（人工抽检项）

- `tests/golden/m3-export/expected/` 三件套：typst 源逐行 diff、docx 文本层（含 footnotes）diff、现场 PDF vs 入库 PDF 文本层 diff（同一 pypdf 现场抽取）全部零 diff。
- S7 新增覆盖：`Table: 合并单元格的注意力设计（升格形态） {#tbl:merge}` 紧邻 HTML 合并表 + 交叉引用 `[@tbl:merge]`——锁住本次修复的 Typst label 分支；fixture 配图已去烘焙题注。
- 人工复核：`fixture.pdf` 中合并表题注/引用/合并结构在位；mermaid 夹具「输入 → 输出」标签居中；脚注页底不重复；callout 已知/未知类型符合契约。

## 6. 残余（与本抽检相关）

- mermaid PDF 标签字号随整图缩放偏小（可读；如需放大走 mermaid fontSize/图宽策略，M4+）。
- docx 的 Word 内复核未在本机执行（无 Word/LibreOffice）；结构断言覆盖 OMML/REF/合并/脚注。
- 深色主题导出 mermaid 的对比度未验证（M4 深色收口）。
- 表格单元格内公式在编辑器中显示源码（S5 明确不做公式单元格）；导出正确。
