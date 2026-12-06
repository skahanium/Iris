# M3 S6 人工抽检记录（黄金样例三件套 + 全链路彩排）

> 2026-12-06 · 对应 `accept-m3-s6.sh` 证据与 `tests/golden/m3-export/expected/` 三件套。
> 抽检口径（s6 §4.3）：图表、公式、脚注、callout、合并表格、交叉引用逐项。

## 1. 黄金样例（fixture.docx / fixture.typst / fixture.pdf）

| 项 | PDF（逐页目检） | docx（文本层 + 媒体） | typst 源（逐行 diff） |
|---|---|---|---|
| 图表 | 图 1 嵌入 + 题注「图 1 · 缩放点积注意力的计算流程」✓ | word/media 含 PNG ✓ | image 引用在位 ✓ |
| 公式 | 行内 √d_k + 块级 Attention(Q,K,V)=softmax(...) ✓ | 文本层含公式文本 ✓ | $...$ / $$...$$ 在位 ✓ |
| 脚注 | 页底脚注：重复引用同号（1=乙）、内容不重复 ✓ | 脚注文本在位 ✓ | 标记形态与 v0.34 口径一致 ✓ |
| callout | 已知类型卡片退化为引用块 + 未知类型 [!danger] 标注保留 ✓ | 文本层在位 ✓ | fenced div 变换在位 ✓ |
| 合并表格 | 合并表头（升格形态）行/纵向合并/横跨行保持合并 ✓ | gridSpan/vMerge 结构（Rust 断言） ✓ | table.cell(colspan/rowspan) ✓ |
| 交叉引用 | 图 1 / 表 1 / 1.1 节渲染为显示编号文本；悬空 missing（目标已删除）✓ | 文本层同 ✓ | #link(<label>)[...] 在位 ✓ |
| 标题块 | 「导出黄金样例 fixture」+「柯砚 · 2026-12-05」（date 元数据分支） ✓ | Pandoc Title/Author 段 ✓ | #set document(...) 正确形态 ✓ |

**结论：七项全部通过。**（此前 S2 基线的 PDF 正文因字体缺陷不绘字，本轮已修复后重生成，见 §3。）

## 2. 全链路彩排（report-draft.md → docx + 投稿版 PDF）

材料：`dogfood/m3/report-draft.md`（真实报告半成稿：标题块/摘要/编号节/图/表/callout/
脚注/交叉引用/mermaid/行内与块公式）。产物：`m3-s6-report-draft.{docx,pdf}`。

- docx：文本层含 摘要/注意力变体/图 1/表 1/实验设置/结论与下一步；媒体含
  PNG 图 + 纯 text 标签的 mermaid SVG（无 foreignObject）✓
- PDF（逐页目检）：标题块、编号标题（1/2/2.1/3/4）、表 1 中文+数学、图 1 题注、
  mermaid 五节点全带中文标签、实验设置 callout、页底脚注 ✓
- 零写入：dogfood 库前后 sha256 一致 ✓

**演示脚本（roadmap §M3）达成**：写一节含表格图表的论文 → 导出投稿版 PDF ✓

## 3. 彩排暴露并已修复的保真缺口（按「数据丢失 / 慢 / 导出坏」分类）

| 级别 | 问题 | 修复 |
|---|---|---|
| 导出坏 | v0.36 标题块 date 发出 `#datetime(...)`（#set 参数列表是 code 模式），带 date 的 PDF 编译必炸 | 改发 `datetime(...)`；金样 fixture 补 date 字段锁分支 |
| 数据丢失 | mermaid 11 标签是零尺寸 foreignObject：Typst 告警拒收（失败），且内容不绘制 | 导出侧 SVG 改写 foreignObject→纯 `<text>/<tspan>`（`sanitizeMermaidSvgForExport`） |
| 数据丢失 | CFF CID 的 NotoSansCJKsc OTF 被 typst-pdf 转成**空轮廓 Type3**——PDF 正文（中文与拉丁）整体不可见，且无告警（金样文本层对拍照常通过，掩盖了它） | 字体换为 glyf 轮廓的 NotoSansSC-VF（wght 轴，Regular/Bold）；金样 PDF 基线重生成并逐页目检 |
| 导出坏（分类口径） | 只读目标注入：docx 经 Pandoc 写失败表现为 EXPORT_FAILED（stderr 领头是 rsvg 转换良性告警） | 无需修——commands.md 既定口径「docx 路径经 Pandoc 失败时可能表现为 EXPORT_FAILED」；失败态照常给出可执行指引 |

## 4. 遗留问题（显式记录）

- mermaid→docx：Pandoc 无 rsvg-convert 时对 SVG 报良性 WARNING 后仍直嵌 SVG（实测
  产物含图）；该告警在失败注入时会领头出现在指引文本里，可读性一般（分类正确）。
- pypdf 抽取 CJK 带字间空格：文本层比对需归一空白（accept-m3-s6.sh 已处理；
  金样对拍两侧同工具不受影响）。
- VF 字体 BaseFont 名为 NotoSansSC-Thin（命名表怪癖），实际渲染粗细正常
  （Regular/Bold 目检有别）。
