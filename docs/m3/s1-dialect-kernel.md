# M3 S1 · 方言内核与链接收口

> 所属：M3 · 依赖：S0 · 规模：M（5–8 天） · 状态：**未开工**
> 总纲：[plan.md](plan.md) · 契约：[spec.md](../spec.md)（v0.32） · 架构：[architecture.md](../architecture.md) §7.2

## 1. 目标

把五种方言扩展（图/表题注、章节编号、交叉引用、callout、脚注）落到解析与索引层，保证 CommonMark 退化形态与块身份规则不受冲击；同时收口两笔 M2 移交的欠账：`dialect` 只读模式与 frontmatter `note_ref` 随 rename 改链。

## 2. 做与不做

### 做

- parser/index：五扩展识别与块边界；块 ID trailer、拆分/合并规则不受影响。
- 一致性语料（铁律 6）：Rust 与 CM6 共享用例补齐五扩展；三形态逐项测试（I6）。
- dialect 只读模式：`SUPPORTED_DIALECT`、只读打开、`ensure_writable`、`VaultInfo` 告警。
- note_ref/note_refs 视为入链：随 rename/move 改链（复用 properties 单键 span 写回），并计入反链（面板与 `backlinks`/`backlinks_count`）。

### 不做

- 不做渲染（S3/S4）与导出（S2）；不碰 UI。
- 不扩脚注冻结面（自定义编号、多流、尾注切换）；不发明新语法。
- 不改链接语法与块身份模型（spec §2.3/§2.4 冻结面）。

## 3. 前置条件

- S0 验收通过：spec v0.32 已冻结五扩展细则与 note_ref 入链契约；方言三形态 golden 已入库。
- `v0.5.0` 分支版本 0.5.0；`tests/corpus/` 一致性语料机制沿 M1a/M1b 既有形态。

## 4. 施工步骤

### 4.1 五扩展解析

- **题注**：`![题注](img){#fig:id}` 与 `Table: 题注 {#tbl:id}` 识别为附着于图/表块的题注节点；ID 落点遵循 §2.3（trailer 或行尾按块类型）。
- **章节编号**：`## 标题 {#sec:id}` / `{-}` 解析；编号（1 / 1.1 / 1.1.1）在解析层按文档顺序计算，图/表/章三线独立计数；编号结果进索引，供渲染与导出共享。
- **交叉引用**：`[@fig:id]` / `[@tbl:id]` / `[@sec:id]` 为内联引用节点；解析时解析目标（缺失按悬空口径，不报错丢内容）。
- **callout**：`> [!note] 标题` 引用块变体识别（类型清单按 S0 冻结）；未知类型退化为普通引用块并标记。
- **脚注**：`[^1]` 引用与脚注定义（§2.3 已列块类型）配对；自动编号；定义可位于文末。
- 全部扩展遵守块 ID trailer 规则与拆分/合并语义；退化形态（CommonMark）不需额外改写——原语法即退化形态。

### 4.2 一致性语料与三形态测试

- `tests/corpus/` 新增五扩展 + 表格合并的共享用例（输入 → 期望块/链接/属性 JSON）；Rust 与 CM6 对拍（铁律 6）。
- I6 三形态逐项测试登记：退化（原文可读）、渲染（S3/S4 消费同语料）、导出（S2 黄金样例消费同语料）。
- R1 事务语料（`block-id-transactions.json`）补五扩展场景（题注/脚注与块 ID 的拆分/合并），防身份漂移。

### 4.3 dialect 只读模式

- `Session` 持 `SUPPORTED_DIALECT`；`open_vault` 时 `dialect >` 支持则置只读、`VaultInfo` 携带告警（架构缺口表既定形态）。
- 全部写命令入口统一 `ensure_writable`（含 `doc.save` / `property.set` / `links.rewrite` / `block.freeze` / `view.create` 等）；只读态下返回显式错误，不静默丢弃。
- `dialect <` 支持：提示迁移，不自动改写（spec §2.7）。

### 4.4 note_ref 视为入链（改链 + 反链）

- `rename` 模块在改链阶段识别 frontmatter `note_ref`（标量）与 `note_refs`（列表）值；按解析目标（NFC）匹配旧路径才改；复用 `properties` 单键 span 写回，注释/顺序/未知键保留不变。
- 与正文改链同一返回口径（`partial` / `rewritten` / `failed`）；幂等可重试；活动文档按 spec §3.1 重挂缓冲。
- 反链口径（spec v0.32）：`note_ref`/`note_refs` 计入反链——面板与 `backlinks`/`backlinks_count` 字段把它们与正文链接同列（来源 = 持有该属性的笔记）；缺失目标按悬空展示。
- 测试：同目录/跨目录、部分失败、与正文改链混合、`note_refs` 列表部分命中；反链计数含属性来源。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| 解析 | 五扩展识别正确；块 ID/拆分/合并语料全绿（含 R1 事务用例） |
| 一致性 | Rust/CM6 共享语料对拍全绿；I6 三形态逐项有归属 |
| dialect | 只读模式 E2：高 dialect 只读打开、写命令拒绝、低 dialect 提示迁移 |
| note_ref | rename/move 后 frontmatter 引用存活；部分失败显式、可重试；反链含属性来源 |
| 门禁 | fmt/clippy/test、typecheck/lint/test、check-version/boundaries |

## 6. 风险与退出

- **风险**：题注/脚注与块 ID trailer 抢位导致身份错乱；note_ref span 写回遇到 unsupported YAML 结构。
- **缓解**：trailer 规则不变（spec §2.3），语料补事务用例；unsupported 结构沿 `INVALID_FRONTMATTER` 口径拒绝，不猜用户 YAML。
- **退出**：验收全过；S2 过滤器与 S3/S4 渲染可只消费解析结果与语料开工。
