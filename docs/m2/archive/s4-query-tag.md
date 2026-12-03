# M2 S4 · 查询补全与 `tag:` 过滤

> **归档说明（v0.4.0）**：本文是 M2 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M2 · 依赖：S2 · 规模：M（3–4 天） · 状态：**完成（2026-12-03）**；DSL v0.5 全量、`tag:` 过滤、金样 11/11 对拍、E3 记录
> 总纲：[plan.md](../plan.md) · 契约：[spec §2.6/§3.2](../../spec.md) · 语料：10 查询 golden

## 1. 目标

把 DSL 补全到 v0.5 全量（`not`/括号、`contains/starts_with/is_empty/is_not_empty/in`），交付 `tag:` 文件树过滤，并用 golden 复现 10 个代表性查询（含反向链接关联表达）。

## 2. 做与不做

### 做

- DSL 全量算子与优先级（`not` > `and` > `or`、括号）；`group` 子句解析（S5 看板用，本步只解析不渲染）。
- 值形态补全：字符串/数字/ISO 日期/布尔/列表 `in`；`contains` 语义（text 子串、multi_select/note_refs 成员）。
- `tag:` 文件树过滤（口径 S0 冻结：与 `tags` multi_select 字段绑定）。
- 10 查询 golden 全量复现；2k/20k 视图查询/`tag:` 过滤 E3 观测（S0 未给数值预算，S6 复核）。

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
| 性能 | 2k/20k 视图查询、`tag:` 过滤**记录 E3 观测**（S0 未给数值预算，S6 复核） |
| 门禁 | fmt/clippy/test、typecheck/lint、check-version/boundaries |

## 6. 风险与退出

- **风险**：反链关联表达与 DSL 不匹配；`tag:` 口径争议。
- **缓解**：ADR-0012 前置裁定；`tag:` 口径 S0 冻结，实现只兑现。
- **退出**：10 查询全过；S5 可接 `group` 渲染与编辑，不动行集语义。

## 7. 实施记录（2026-12-03 · spec v0.30）

**代码**

- `crates/iris-core/src/view.rs`：DSL v0.5 递归下降（`or` → `and` → `not` → 括号/比较，优先级 `not`>`and`>`or`）；算子全量（`contains/starts_with/is_empty/is_not_empty/in` + 比较符）；列表字面量 `["a","b"]`；`contains` 双语义（text 子串 / multi_select·note_refs 成员）；`in` 标量等于列表任一项、数组任一元素命中；`is_empty` 对缺失/`""`/`[]` 为真（`null` ≠ `""`）；三值逻辑补 `or`/`not`（Kleene）。
- `crates/iris-core/src/index.rs`：`tags_by_path()`（path → `tags` multi_select 成员）。
- `crates/iris-core/src/vault.rs`：`FileEntry.tags` 字段（附件/无 frontmatter 为空）。
- `crates/iris-core/src/session.rs`：`file_list` 装配 `tags`（索引不可用时为空）；`group` 字段类型校验（select/multi_select，不符记 warning 不清行集）。
- `src/shell/tree.ts`：`parseSearchQuery`（`all:`/`tag:`/文件名词拆分）；`filesInFolder` 应用 `tag:` 精确成员过滤（区分大小写、多 tag AND、空值忽略）。
- `src/shell/FileTree.tsx`：搜索框 placeholder 与 marker 携带 `tags`。

**测试与证据**

- Rust 单测：v0.5 算子/优先级/括号、`contains`/`starts_with`/`is_empty`/`in` 求值、`or`/`not` 三值、列表解析与坏语法。
- 金样执行：`query_golden_executes` **11/11**（DoD 十条 + q11 CJK）行序/行数/字段值全对拍，含 q7 反链 `contains`、q8 `tags contains`、q9 `status in`。
- 前端：`tree.test.ts` `tag:` 专区（parseSearchQuery 拆分、精确成员/大小写、多 tag AND、与文件名/`all:` 共存）。
- E3（release，`docs/m2/evidence/v0.4.0/m2-views-perf.txt`）：
  - 视图查询 2k `p50=5.50ms/p95=5.63ms`；20k `p50=65.91ms/p95=66.80ms`（`limit: 200`）。
  - DSL 全量（contains/in/or/not/括号）2k `p50=5.44ms/p95=5.51ms`。
  - `tag:` 装配（file_list+tags）2k `p50=13.86ms/p95=14.51ms`；UI 侧过滤为已加载清单上的 O(n) 精确匹配。
- 门禁：fmt/clippy/test、typecheck/lint/test/build、check-version/boundaries 全过。

**口径备忘**

- `tag:` 精确成员、区分大小写（spec §3.2）；文件名过滤仍大小写不敏感。
- `created/modified` 为 UTC `YYYY-MM-DD` 字符串，按字节序比较即日期序（已知跨时区边界口径，M2 不引时区库）。
- `group` 类型校验为**警告**（注册表按类型分别声明；跨类型不一致不阻断查询），看板渲染（S5）再断言可分组性。

## 8. 自检修复（2026-12-03）

对照 s4 验收表自查 + 独立复查，修复三处并补强：

- **`split_keyword` 字符下标错位**（缺陷）：推进量按字节长度算，全角空格（U+3000）等多字节空白会跳错词（`a = 1 and　b = 2`）。改为按字符数推进；补边界测试（全角空格分隔 and/or、双重否定、`not(` 紧邻括号、括号不配对、数字列表、列表项内逗号、空列表、`xis_empty` 不误判、日期比较、contains 缺失字段）。
- **`-tag:x` 被误当成正向标签过滤**（缺陷）：仅正向 `tag:` 提取；`-tag:x` 按取反文件名词处理（spec 只定义正向 `tag:`）。commands/spec 口径同步。
- **金样自洽校验防漏**：`split_conjuncts` 遇 `or`/`not`/括号显式失败（迷你求值器未覆盖），避免未来金样悄悄跳过期望行核对。
- **E1 抽样补齐**：`scripts/accept-m2-s4.sh`（真实应用进程 + 真实 IPC/索引，`IRIS_TEST_QUERY_DRIVE` 钩子）——`tags contains "注意力"` 视图查询 rows=lit-000/lit-001、`tag:注意力` 过滤 matched=lit-000/lit-001、vault sha256 不变。证据 `docs/m2/evidence/v0.4.0/m2-s4-e1-sample.txt`、`m2-s4-markers.jsonl`（降级 E1：无键鼠/截图，与 S1 headless 同口径）。
- **独立审查修复（同日）**：
  - **`in` 类型不符丢行**（语义错误）：`in_tri` 对列表无类型相容候选原返回假（丢行），改为 Unknown 保留标错（与 `=`/`>=` 类型不符口径一致，spec §2.6）。
  - **递归深度上限**：`not`/括号嵌套 >64 结构化报错「谓词嵌套过深」，杜绝 crafted 视图笔记栈溢出崩溃。
  - **后缀劫持**：`f = is_empty`/`f contains is_empty` 正确解析为字面量/中缀算子，不再被后缀 `is_empty` 截获（判定顺序改为中缀 → 比较符 → 后缀）。
  - **列表右值口径**：`contains`/`starts_with`/比较算子拒绝列表；禁止嵌套列表 `[[1]]`。
  - **金样补强**：q7 `expect_fields` 增 `backlinks` 成员值（原只断言 count）；补 or/not/括号端到端执行对拍（金样自洽校验仅覆盖 and 链）。
  - **spec 口径写死**：列表字面量仅用于 `in`；缺失字段有序比较为假并丢弃；`in` 无类型相容候选标错不丢行；嵌套深度上限 64。
  - **E3 措辞对齐**：S0 未给数值预算，s4/plan 统一为「记录观测，S6 复核」，消除「对照预算」的空转表述。
