---
type: source
title: Neural Machine Translation by Jointly Learning to Align and Translate
authors: [Bahdanau, Cho, Bengio]
year: 2015
rating: 5
status: 已读
tags: [注意力, 机器翻译, 对齐]
related: Luong2015.md
---

# Neural Machine Translation by Jointly Learning to Align and Translate

首次在神经机器翻译中引入软对齐注意力，使解码器在生成每个词时自适应地关注源序列的不同位置，缓解定长向量瓶颈。

注意力权重由前馈网络（加性）打分得到，再经归一化成为对源位置的凸组合。 ^k7f2a

## 要点

- 加性注意力（Bahdanau 注意力）：$score(s_{t-1},h_i)=v^{T}\tanh(W_1 s_{t-1}+W_2 h_i)$。
- 对齐与翻译联合学习，无需外部对齐标注。
- 长句翻译质量提升明显，是注意力机制进入主流序列建模的起点。

## 与综述的关系

综述 2.2 节的核心依据；被综述正文以块引用方式引用。
