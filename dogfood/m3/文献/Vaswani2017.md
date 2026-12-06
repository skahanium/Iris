---
type: source
title: Attention Is All You Need
authors: [Vaswani, Shazeer, Parmar, Uszkoreit]
year: 2017
rating: 5
status: 已读
tags: [注意力, Transformer, 自注意力]
related: Bahdanau2015.md
---

# Attention Is All You Need

Transformer 的奠基工作。提出完全基于注意力的编码器-解码器结构，去掉循环与卷积，依靠缩放点积注意力与多头注意力建模长程依赖。

## 要点

- 缩放点积注意力：$\mathrm{softmax}(QK^{T}/\sqrt{d_k})V$，除以 $\sqrt{d_k}$ 抑制点积方差。
- 多头注意力：把投影到多个子空间的注意力拼接，增强不同表示子空间的表达。
- 位置编码：正弦/余弦位置编码注入序列顺序信息。
- 并行训练效率显著优于 RNN 编码器-解码器，WMT 英德翻译取得当时最好结果。

## 与综述的关系

综述第 3 节的主干材料；缩放点积与多头注意力两式均出自此文。
