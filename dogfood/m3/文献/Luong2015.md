---
type: source
title: Effective Approaches to Attention-based Neural Machine Translation
authors: [Luong, Pham, Manning]
year: 2015
rating: 4
status: 已读
tags: [注意力, 机器翻译]
related: Bahdanau2015.md
---

# Effective Approaches to Attention-based Neural Machine Translation

提出乘性（点积）注意力与局部注意力，系统比较全局/局部两种关注范围，训练与推理更简洁高效。

## 要点

- 乘性打分：$score(s_t,h_i)=s_t^{T} W h_i$，或简化为点积。
- 局部注意力：预测对齐位置后在窗口内加权，兼顾全局注意力的灵活性与硬对齐的效率。
- 与 Bahdanau 加性注意力形成两种经典打分族。

## 与综述的关系

综述 2.3 节依据。
