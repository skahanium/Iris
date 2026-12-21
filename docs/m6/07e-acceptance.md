---
kind: transient
owner: skahanium
review_when: M6-7E 收口时（验收通过并写入结论归宿后删除）
---

# M6-7E · 验收与收口

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [architecture.md](../architecture.md)、[debt.md](../debt.md)）。

## 1. 范围

- 2 条常驻断言：超时取消、用户取消（名字与理由在 [README](README.md) §7 留档）。
- 全量验证：`cargo test --workspace`、`xtask perf`（2k）、`gates --tier behavior`、`xtask verify-merge`。
- 契约与债项收尾：architecture §7.1 S11 行与「S11 尚未落地」段、§7.2 缺口行；debt C46 改「已修」。
- 收口：删 07b–07e 并声明归宿；README 进度与计数。

## 2. 依赖

- 前置：M6-7D。
- 后置：M6-8A。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| architecture.md | §7.1 S11 行与「S11 尚未落地」段、§7.2「内核异步 API」行 | 改写为已落地口径；已完成条目移出缺口表 |
| debt.md | C46 | 处置改写为「已修」 |
| docs/m6/README.md | §3 表、§7、§8 | M6-7 各子阶段标已完成；断言名与理由补入 §7；计数回填 |

## 4. 实施步骤（分提交计划）

1. 断言：超时取消、用户取消各 1 条，写入内核测试并在 README §7 记名与理由。
2. 验证：workspace 测试、perf 2k、behavior、verify-merge。
3. 收口：architecture、debt、README 更新；删除 07b–07e，提交信息声明归宿。

上限 2 次提交。

## 5. 验收清单

- 两条断言通过并计入预算（全 M6 ≤5：已用 M6-1 1、M6-6 2、本阶段 2）。
- `xtask perf`（2k）不回归；`gates --tier behavior` 与 `verify-merge` 通过。
- C46 处置为「已修」；architecture §7.1 S11 与 §7.2 同步。
- 07b–07e 已删，README §8 计数为实测值。

## 6. 不做

- 不做全量 async 化。
- 不改公共命令语义。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：architecture §7.1 S11、§7.2；spec §3.2 与 commands 约定（前序子阶段已落）。
- 债项：debt C46。
- 删除本文件时在提交信息声明上述归宿。
