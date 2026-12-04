---
type: source
title: An Image is Worth 16x16 Words
authors: [Dosovitskiy, Beyer, Kolesnikov 等]
year: 2021
rating: 4
status: 在读
tags: [注意力, 视觉, Transformer]
related: Vaswani2017.md
---

# An Image is Worth 16x16 Words（ViT）

把图像切分为 patch 序列后直接用 Transformer 编码，在大规模预训练下达到或超过卷积网络。

## 要点

- patch 化 + 线性嵌入 + 位置编码，结构与文本 Transformer 同构。
- 数据规模不足时弱于卷积先验强的模型；大规模预训练是关键。
- 催生视觉 Transformer 与多模态融合的一波工作。

## 与综述的关系

综述 5.1 节依据。
