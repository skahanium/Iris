---
kind: transient
owner: skahanium
review_when: M6-5 收口时（验收通过并写入结论归宿后删除）
---

# M6-5 · 外壳解耦与第二解析器

本文回答：本阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款（见 [spec.md](../spec.md)、[commands.md](../commands.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- C44：`src/editor/tableCellInline.ts` 改消费内核 IR，R7 白名单由 2 条减为 1 条。
- `dialect.ts`、`longformViews.ts`、`blockIds.ts`、`tableGrid.ts`、`tableViews.ts` 按「识别、装饰、组件」内聚拆分。
- 拆分对外导出不变。
- `App.tsx`（3466 行、55 个 `useState`）按面板、文档、视图三域下沉状态。
- R6 值依赖清零（debt C43，自 M6-1 顺延）：6 条白名单的值下沉 `src/shared/`，登记表清空。

## 2. 依赖

- 前置：M6-1（IR 单入口）、M6-4（视觉可解释性工具）。
- 后置：无直接后置。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | — | 不改（对外导出与 IPC 契约不变） |
| commands.md | — | 不改 |
| architecture.md | §3 | 补外壳模块边界一句（识别、装饰、组件三分） |

## 4. 实施步骤（分提交计划）

1. 契约先行：architecture §3 补外壳模块边界。
2. C44 改消费内核 IR，R7 白名单收窄。
3. `dialect.ts` 按识别与装饰拆分。
4. `longformViews.ts` 按识别与组件拆分。
5. `blockIds.ts` 内聚拆分。
6. `tableGrid.ts` 与 `tableViews.ts` 内聚拆分。
7. `App.tsx` 面板域状态下沉。
8. `App.tsx` 文档域与视图域状态下沉。

## 5. 验收清单

- 每步视觉对拍可解释，不可解释即回退该步。
- R7 白名单仅剩 `markdownParser.ts`。
- C1、C2、C3、C43、C44 处置改写；R6 值依赖白名单为空。
- 不重拍基线；差异可解释并记录时例外。
- 本阶段不新增常驻断言。

## 6. 不做

- 不改 IPC 契约、不改设计语言。
- 不按行数硬拆；只按真实边界拆。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：architecture §3 外壳模块边界。
- 债项：debt C1、C2、C3、C43、C44 处置改写。
- 删除本文件时在提交信息声明上述归宿。
