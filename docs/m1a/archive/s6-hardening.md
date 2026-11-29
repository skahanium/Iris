# S6 · 硬化与摘录验收

> **归档说明（v0.2.1）**：本文是 M1a 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M1a · 依赖：S5 · 规模：M（3–5 天） · 状态：完成（2026-11-29）
>
> 契约依据：[spec §4 / §3.4](../../spec.md)、[roadmap M1a](../../roadmap.md)、[platforms](../../platforms.md)
> 设计依据：[1 / 2 / 4 屏](../../design/README.md)；屏 3 仅做 M0 回归；屏 5/6 不归 M1a

## 1. 目标

S6 把 S0–S5 收成一个可日常使用的 M1a：真实文献块引用到自己笔记，反链两端可见；≥20 条真实链接/反链；错误、IME、性能、审计都有证据；通过后才允许合并 `main` 并打 `v0.2.0` tag。

## 2. 范围

### 做

- 真实摘录工作流（dogfood vault，不用 fixture 冒充）；
- ≥20 条真实链接/反链往返；
- 错误矩阵：悬空、缺失附件、解析失败、索引不可用、只读、非法路径；
- IME 回归（组合态不误触、拆分/合并）；
- 性能记录：2k 冷启动、30k 保存、链接/反链/freeze/文件清单响应；
- 审计/崩溃回归（复用 M0 E1 脚本）；
- `docs/m1a/acceptance.md`、`docs/m1a/results.md`、`docs/m1a/evidence/`；
- 只修阻塞问题；摩擦项写入 M1b 输入。

### 不做

- M1b 的 rename/move/改链、属性、FTS；
- M2 视图、M3 导出、M4 打磨；
- Windows 真机（v1.1）。

## 3. 前置条件

- S0–S5 的 DoD 全部通过；
- 设计屏 1/2/4 的实现截图已存在；屏 3 只做 M0 回归，不作为 M1a 交付；
- `v0.2.0` 分支无未提交代码；
- M0 的 E1/崩溃/审计脚本可复用。

## 4. 施工步骤

### 4.1 真实摘录

- 在 dogfood vault 中选一篇真实文献，冻结 20 个块，插入自己的笔记；
- 每篇引用保留快照；目标编辑不刷新快照；
- 反链面板两端可见，点击可定位。

### 4.2 错误与失效

- 目标删除/改名、块 ID 删除、附件缺失、解析失败、索引不可用、只读 vault；
- 每个场景给出用户可见状态与恢复路径；不静默丢内容。

### 4.3 IME 与编辑

- 中文输入法组合态：`[[` 补全、Enter/Backspace、Esc；
- 拆分/合并后 ID 规则不回退；
- 30k 文档输入/滚动不崩。

### 4.4 性能与证据

- 2k 冷启动 <1s 到可输入（硬门槛）；
- 30k 保存 p50/p95 记录；
- 新操作（freeze/link insert/backlinks/file list）记录 p50/p95，不与旧值比较；
- 索引体积仍 < 文本 ×3；
- 证据统一 JSONL/截图/bench；E1/E2/E3/S 口径按 README。

### 4.5 收口

- 生成 `acceptance.md`（矩阵：S0-1…S6-n → 证据）与 `results.md`；
- 运行完整门禁；
- 通过后合并 `main`，打 annotated tag `v0.2.0`；
- 不通过则记录阻塞项，不合并、不打 tag。

## 5. 验收与演示

**DoD**：

1. roadmap M1a 三条 DoD 全部满足；
2. ≥20 条真实链接/反链来自 dogfood vault；
3. 无反链/链接导致的数据丢失或半截写入；
4. 错误矩阵全部有用户可见状态；
5. 性能硬门槛全绿；新操作数值有记录；
6. 验收矩阵每行有证据；
7. `git diff --name-only main..v0.2.0 -- src crates/*/src` 只含已验收功能，不含临时钩子。

**演示**：打开 dogfood 文献库 → 冻结/引用 20 个块 → 打开自己的笔记 → 反链两端可见 → 外部删除目标 → 快照 + 悬空 → 重建索引后仍可查。

**证据**：`docs/m1a/evidence/m1a-s6-*.jsonl`、acceptance 矩阵、results、E1 脚本输出、截图。

## 6. 风险与回退

- **真实引用不足 20 条**：不得用 fixture 充数；继续 dogfood 或缩小 M1a 声明。
- **性能回退**：先定位链接/反链/文件清单查询，再决定是否阻断裂口；硬门槛不可放宽。
- **设计偏差**：以设计基线 1/2/4 屏为准；屏 3 仅回归；屏 5/6 不纳入 M1a。
- **范围蔓延**：M1b 功能只记录，不顺手做。
- **R1 仲裁失败**：回到 S0 的回退决策，不合并。

## 6.1 DoD 核验（2026-11-29）

| DoD | 证据 |
|---|---|
| 1 roadmap M1a 三条 DoD 满足 | [acceptance.md](../acceptance.md) §1 全表；摘录工作流、≥20 条真实链接/反链、R1 语料全绿 |
| 2 ≥20 条真实链接/反链来自 dogfood | `dogfood/m1a` 摘录库 29→30 条（`m1a-s6-dogfood.jsonl`） |
| 3 无数据丢失/半截写入 | crash-write 50/50、crash-app-e1 5/5、ENOSPC 显式通过、全部 E1 零写入校验 |
| 4 错误矩阵有可见状态 | `accept-s6-errors.sh` 八场景（悬空/缺失附件/解析失败/索引不可用/只读/非法名/目标改名/路径逃逸）截图 `m1a-s6-err-*.png` |
| 5 性能硬门槛全绿 | 冷启动 985ms（<1s）、30k 保存 p95 14.2ms、`.iris` 0.92×、内存 130MB；规模硬门槛 2 万篇/484MB 实测（索引 0.69×、查询微秒级）（[results.md](../results.md) §1） |
| 6 验收矩阵每行有证据 | acceptance.md §1 证据列 44 行可追溯 |
| 7 无临时钩子 | diff 审计 61 文件；测试钩子 debug-only；唯一 console 在 IRIS_PERF 测试内 |

## 7. 交付物

- `docs/m1a/acceptance.md`：验收矩阵 + 证据索引 + 结论；
- `docs/m1a/results.md`：性能、错误矩阵、已知问题、M1b 输入；
- `docs/m1a/evidence/`：marker、bench、截图；
- 真实 dogfood 摘录记录；
- 合并后的 `main` 与 annotated tag `v0.2.0`。

## 8. 实施记录（2026-11-29）

- **dogfood 摘录库** `dogfood/m1a/`：5 篇真实文献笔记（Attention/BERT/ResNet/LoRA/RAG）+ 综述摘录，29 条块/嵌入/文档链接，手写合法唯一 ID（spec §2.3 用户手写口径）；入库作为持续 dogfood 基地。E1 复制副本演练：冻结 → `[[` 补全插入 → 反链/快照/定位全流程（`accept-s6-dogfood.sh`，含保存等待环与撤销清理式重试）。
- **错误矩阵** `accept-s6-errors.sh`：八场景独立 vault、可见状态截图、恢复路径清单（results.md §3）。
- **IME** `accept-s6-ime.sh`：Ctrl+Space 切中文输入法（沿用 M0 S4-3 手法），组合态 Esc/Enter/Backspace 与拆分/合并 ID 规则四组断言；候选窗实拍为证。
- **性能**：bench 补 freeze/file_list/outline 段与索引体积比（`benches/m0.rs`）；GUI 冷启动/内存/击键由 `perf-gui.sh` 采。release 无测试钩子（Phase D 硬化）→ 冷启动以 debug 实测 985ms（仍在硬门槛内），release 引 M0 620ms 基线，口径已在档案标注。
- **崩溃/审计**：`crash-app-e1.sh` ×5、`crash-write.sh` ×50、`disk-full-check.sh --require-disk-full` 复跑全过。
- **DoD 7**：`git diff main..v0.2.0` 审计无临时钩子。

## 9. 已知问题与 M1b 输入

见 [results.md](../results.md) §6：错误文案重复前缀（M1b 修）、徽记跨文档复制形态（M1b 评估）等 6 项。
