# M2 S4 · 查询补全与 `tag:` 过滤

> 所属：M2 · 依赖：S2 · 规模：M（3–4 天） · 状态：未开工
> 总纲：[plan.md](plan.md) · 契约：[spec §2.6/§3.2](../spec.md) · 语料：10 查询 golden

## 1. 目标

把 DSL 补全到 v0.5 全量（`not`/括号、`contains/starts_with/is_empty/is_not_empty/in`），交付 `tag:` 文件树过滤，并用 golden 复现 10 个代表性查询（含反向链接关联表达）。

## 2. 做与不做

### 做

- DSL 全量算子与优先级（`not` > `and` > `or`、括号）；`group` 子句解析（S5 看板用，本步只解析不渲染）。
- 值形态补全：字符串/数字/ISO 日期/布尔/列表 `in`；`contains` 语义（text 子串、multi_select/note_refs 成员）。
- `tag:` 文件树过滤（口径 S0 冻结：与 `tags` multi_select 字段绑定）。
- 10 查询 golden 全量复现；2k/20k 视图查询/`tag:` 过滤 E3 预算。

### 不做

- 不做公式/rollup（spec §2.5）；不做正则/全文混合查询（M1b 搜索独立）。
- 不做看板渲染（S5）；不做单元格编辑（S5）。

## 3. 前置条件

- S2 查询内核与最小集 golden 对拍通过。
- S0 冻结的 10 查询 golden（含反链关联表达）与 `tag:` 口径。
- 文件树搜索框（M1a 既有）可扩展 `tag:` 前缀。

## 4. 施工步骤

### 4.1 DSL 全量

- 词法/语法扩展：`not`/括号、`contains/starts_with/is_empty/is_not_empty/in`；列表字面量 `["a","b"]`。
- 语义：`contains`（text 子串；multi_select/note_refs 成员）；`note_ref/note_refs` 值按 vault 相对路径字符串比较；`created/modified` ISO 日期比较。
- `group` 子句解析（select/multi_select 字段校验；看板必填/表格可省——解析层断言）。
- 坏语法错误定位（行号/子句）与 S2 的结构化错误对齐。

### 4.2 `tag:` 过滤

- 文件树搜索框支持 `tag:` 前缀（口径：匹配 `tags` multi_select 成员；是否子串/大小写 S0 定）。
- 与文件名过滤、`all:` 共存的优先级（S0 定）；空结果/错误态。

### 4.3 10 查询复现

- 逐条跑 golden（类型/评分/状态过滤、多字段排序、分组、反向链接关联），金样执行对拍行序/行数。
- 反向链接关联按 ADR-0012 表达实现（扩字段或关联视图）。

### 4.4 测试

- 单测：算子/优先级/值形态/`contains` 语义/日期比较。
- 金样执行：10/10 与 golden 对拍；坏语法反例。
- E3：2k/20k 视图查询、`tag:` 过滤预算（S0 定）；E1 抽样（真实库复现 2–3 条代表性查询）。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| 金样 | 10/10 查询复现（行序/行数/字段）与 golden 一致 |
| DSL | v0.5 全量算子/优先级/值形态与 spec §2.6 一致 |
| `tag:` | 文件树过滤可用、口径一致；与 `all:`/文件名共存正确 |
| 性能 | 2k/20k 视图查询、`tag:` 过滤记录并对照 E3 预算 |
| 门禁 | fmt/clippy/test、typecheck/lint、check-version/boundaries |

## 6. 风险与退出

- **风险**：反链关联表达与 DSL 不匹配；`tag:` 口径争议。
- **缓解**：ADR-0012 前置裁定；`tag:` 口径 S0 冻结，实现只兑现。
- **退出**：10 查询全过；S5 可接 `group` 渲染与编辑，不动行集语义。
