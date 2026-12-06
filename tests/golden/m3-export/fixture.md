---
type: report
title: 导出黄金样例 fixture
authors: [柯砚]
date: 2026-12-05
year: 2026
status: 草稿
tags: [黄金样例, 导出]
---

# 导出黄金样例 fixture

## 摘要 {-#sec:abstract}

本文档是 M3 导出黄金样例的**基准文档**（feature-complete fixture）：逐项覆盖 spec §2.7 的方言条目与 §2.8 的过滤器语义，供 docx / typst 源 / PDF 三件套对拍（口径见本目录 README）。内容刻意紧凑——3 万字性能基准文档由 S2 bench 从本 fixture 扩展生成，不入库。

## 计数与引用 {#sec:counting}

图、表、章三线独立计数，编号由解析层给出、不落盘。本节引用自身：见 [@sec:counting]（自动编号）；引用未编号标题：见 [@sec:abstract]（渲染标题文字）。

![缩放点积注意力的计算流程](assets/fig-attention-flow.png){#fig:flow}

题注文本取 alt。交叉引用三种：如 [@fig:flow] 所示、见 [@tbl:mha]、[@sec:counting]；悬空一例 [@fig:missing] 不生成死链。

Table: 三类注意力设计对比 {#tbl:mha}

| 设计 | 每头 K/V | 复杂度 |
|---|---|---|
| MHA | 各头独立 | $O(n^2 d)$ |
| MQA | 全部共享 | $O(n^2 d)$ |
| GQA | 组内共享 | $O(n^2 d)$ |

## Callout 与脚注 {#sec:callout-footnote}

> [!warning] 合并不丢
> 表格升格/降格不得丢失合并单元格。

> [!danger] 未知类型
> 退化为引用块并标注，内容保留。

> [!tip] 嵌套改写
> callout 内含交叉引用：如 [@fig:flow] 所示。

正文带脚注[^b]与重复引用[^a]，再引[^b]。编号按首次引用顺序：1=乙、2=甲[^a]。

## 公式与绘图 {#sec:math-mermaid}

行内公式 $\sqrt{d_k}$ 与块级公式：

$$
\mathrm{Attention}(Q,K,V)=\mathrm{softmax}\left(\frac{QK^{T}}{\sqrt{d_k}}\right)V
$$

```mermaid
flowchart LR
  A[输入] --> B[输出]
```

mermaid 围栏在导出时由外壳预渲染 SVG 经 `assets` 通道提交；缺失资源时导出显式失败，不落空图。

## 表格合并与块引用 {#sec:merge-block}

Table: 合并单元格的注意力设计（升格形态） {#tbl:merge}

<table>
  <tr><th colspan="2">合并表头（升格形态）</th></tr>
  <tr><td rowspan="2">纵向合并</td><td>MHA</td></tr>
  <tr><td>O(n^2 d)</td></tr>
  <tr><td colspan="2">横跨行保持合并</td></tr>
</table>

合并表的表题注与交叉引用必须与 GFM 表同口径：见 [@tbl:merge]。

被引用块的 ID 在导出时转锚点，未引用的剥离。 ^k7f2a

参见[块引用](#^k7f2a)。

[跨文档嵌入](notes/mha.md){.embed}

[^a]: 甲——首次引用在正文后部，编号仍按首次出现顺序。
[^b]: 乙——重复引用同号，PDF 页底不重复内容。
