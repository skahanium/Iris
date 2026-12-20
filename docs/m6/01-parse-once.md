---
kind: transient
owner: skahanium
review_when: M6-1 收口时（验收通过并写入结论归宿后删除）
---

# M6-1 · 解析次数与生产环

本文回答：本阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- `ParsedDoc.syntax` 要么被消费、要么不构建：索引、rename、session 路径不再白算 IR（debt C39）。
- `parser → syntax::build → properties` 改单向，`build::parse_document` 是唯一入口。
- `crates/iris-core/src/index.rs`（4914 行）按 schema、增量写入、全量重建、行集装配、对账内聚拆分。
- 拆分对外 API 不变。
- R6 值依赖白名单 6 条清零：值下沉 `src/shared/`（debt C43）。

## 2. 依赖

- 前置：M6-0（立项与登记）。
- 后置：M6-2（锁边界）、M6-3（GFM 符合度）、M6-4（视觉工具）、M6-5（外壳解耦）、M6-6（插件接缝）、M6-9（性能测量）都以本阶段为前置。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | §4 | 补「一次 open、save、export 对同一文档解析次数不超过 1」条款与反例 |
| architecture.md | §4 | 补四条管线唯一入口与显式阶段 |
| spec-history.md | — | 登记 v0.51 |

## 4. 实施步骤（分提交计划）

1. 契约先行：改 spec §4 与 architecture §4，登记 spec-history。
2. 解析次数计数：加一次性计数手段，跑通读、写、导出三条路径并记录现状。
3. 消除白算 IR：索引、rename、session 路径不再构建未消费的 `syntax`。
4. 生产环改单向：`build::parse_document` 单一入口，去掉反向依赖。
5. `index.rs` 内聚拆分，对外 API 不变。
6. R6 值依赖清零：值下沉 `src/shared/`，更新登记表。

## 5. 验收清单

- 双侧语料对拍全绿；黄金样例（docx 与 typst 源）全绿。
- 新增常驻断言 1 条：解析次数不超过 1。计入全 M6 不超过 5 条的预算；理由是语义唯一属哲学级判据，回归后难以从症状发现。
- 人工核对：`grep -rn "syntax::build\|properties::" crates/iris-core/src` 无反向依赖。不新增 boundaries 规则。
- `xtask perf`（2k）不回归；R6 值依赖白名单为空。

## 6. 不做

- 不新增 boundaries 规则（现有 R1–R10，R8 已被「测试钩子单一出口」占用）。
- 不新增 xtask 子命令、CI job、常驻测试（除上面 1 条）。
- 不动 IPC 契约与磁盘契约。

## 7. 结论归宿（收口时填写）

- 契约：spec §4、architecture §4、spec-history v0.51。
- 债项：debt C39 与 C43 处置改写。
- 删除本文件时在提交信息声明上述归宿。
