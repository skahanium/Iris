# v0.12.14 验收结论（M5.5 B6a 呈现正确性）

> 状态：**进行中**（本文件在门禁与视觉重拍完成后更新为最终结论）。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 起因

M5.5 B6「呈现与视图收口」原计划在 v0.12.14 一次交付。复核 [plan.md](../../plan.md) 后按
hardening §6 的时间盒拆成两批：**B6a 呈现正确性（v0.12.14）** 与 **B6b 视图接入与块身份
（v0.12.15）**，B7 顺延 v0.12.16。用户裁决链接「可点」的口径为**内部目标跳转、外部 URL 不打开**。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| A50 | 自动链接按链接呈现（`role=link` + `tabindex` + 悬停卡）；⌘/Ctrl+点击与聚焦回车跳内部目标，外部 URL 不动作 | `linkDisplay.test.ts`「A50」9 条、`linkHover.test.ts` 1 条、`App.test.tsx` 2 条 |
| A51 | 引用式链接 / 图片按 IR 构造门控：解析不出 → 原文呈现；未解析引用式图片 → alt + 显式提示 | `linkDisplay.test.ts`「A51」5 条 |
| A52 | 表后 `---` = 分割线、`===` 并入表（GFM/comrak 口径）；三条语料双侧 IR 对拍 | `a52TableUnderline.test.ts` 9 条；`irCorpus` 71 例 |
| C29 | 表格列对齐解析 / 写回 / 渲染 + 升格拒绝 + 列数由表头决定 | `tableGrid.test.ts` +6、`tableViews.test.ts` +3 |
| 围栏渲染器 | 注册表（`mermaid` 前缀 / `iris` 全等）+ `iris` 查询块编辑器摘要呈现 + markerHide 让位 | `fenceRenderers.test.ts` 4 条、`irisBlockDecor.test.ts` 6 条 |
| A54 | 外部 13 类 GFM oracle 延后（[ADR-0051](../../../decisions.md)） | 债务 A54 四元组 |
| 新债 | A71（外部 URL 打开）、A73（mermaid 口径三处分叉） | `docs/debt.md` |

## 门禁

（待填：commit / behavior / release 三层门禁输出与 `gates*.txt`。）

## 视觉

（待填：受影响状态重拍清单与 before/after。）

## 性能

（待填：`perf-gui.sh --strict` 结果；`b2InputCount` 不回归。）
