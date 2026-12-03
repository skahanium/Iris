# M2 S2 · 视图内核：解析与最小查询

> **归档说明（v0.4.0）**：本文是 M2 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M2 · 依赖：S0 · 规模：M（3–4 天） · 状态：**实现完成（2026-12-02）；E2 全绿，E3 已记录**
> 总纲：[plan.md](../plan.md) · 契约：[spec §2.6](../../spec.md) · 命令：[commands.md](../../commands.md)

## 1. 目标

把 `type: view` 笔记变成可查询的视图定义：解析 `iris` 块的 DSL 最小集，基于索引（properties/documents）取行、过滤、排序；只读 IPC 可用。本步只做内核，不碰表格 UI。

## 2. 做与不做

### 做

- 视图笔记解析：frontmatter（`type/name/layout/folder`）+ 正文 `iris` 块（DSL 最小子集：`where`（`= != > < >= <=`、`and`）、`sort`、`columns`、`limit`）。
- 查询内核：字段 = frontmatter 键 + `title/path/created/modified` 虚字段；缺失字段取空值、比较区分大小写、类型不符标错不丢弃。
- 只读 IPC：视图清单 + 单视图查询（行/列/错误结构化返回）。
- E2 + 10 查询 golden 的最小集对拍（S2 复现约半数）。

### 不做

- 不做 `not`/括号/`contains/in` 等全量算子（S4）；不做 `group`（S5 看板）。
- 不做表格 UI（S3）、编辑/行创建（S5）、`tag:`（S4）。
- 不改 `property.set`（复用不改写）。

## 3. 前置条件

- S0 的 spec §2.6 分层、commands 只读 IPC、10 查询 golden 已冻结。
- M1b 的 properties 索引（schema v4）与 documents 虚字段数据源可用。
- 当前分支 `v0.4.0`，版本 0.4.0。

## 4. 施工步骤

### 4.1 视图解析

- 识别 `type: view` 笔记；解析 `iris` 代码块（正文多个 `iris` 块的合并/报错语义 S0 定）。
- frontmatter 字段：`name`（普通属性）、`layout: table|board`、`folder`（行创建落点，S5 用）。
- DSL 最小集：`where` 子句（比较 + `and`）、`sort: field asc|desc[, …]`、`columns: [...]`、`limit`。
- 坏语法：定位行号、就地错误结构（供视图顶部展示），不抛崩、不丢整篇笔记。

### 4.2 查询内核

- 行集：带 frontmatter 的非 `view` 笔记（spec §2.6；纯正文笔记不入行集，允许正文为空）。
- 字段取值：frontmatter 键（S1 归一化值）；`title`（文件名去扩展名）、`path`（vault 相对路径）、`created/modified`（文件系统时间，不读 frontmatter）、`backlinks`（来源路径列表，links 索引）、`backlinks_count`（数量）——ADR-0012。
- 过滤/排序语义（spec §2.6）：缺失字段取空值；比较区分大小写；类型不符的条目标错保留；多字段排序按顺序比较。
- 输出形状固定（S0 冻结）：`{name, layout, columns, rows, errors, truncated?}`；行内字段值 + 行路径（供跳转）。

### 4.3 只读 IPC

- `views_list()`：`type: view` 文档清单（路径/name/layout）。
- `view_query(path)`：单视图查询结果；视图不存在 `NOT_FOUND`；索引不可用 `INDEX_UNAVAILABLE`；查询语法错误返回结构化错误（非 IPC 失败）。
- TS 绑定 + `commands.ts` 封装（UI 用 IPC、插件用命令）。

### 4.4 测试

- 解析：好语法/坏语法 fixtures 对拍（含多个 `iris` 块、无 `iris` 块、非 view 文档）。
- 查询：10 查询 golden 中最小集逐条对拍（行序/行数/字段值）。
- 虚字段、空值、大小写、类型不符标错、limit/多字段 sort。
- 重建/增量索引后视图查询一致；vault 零写入。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E2 | 最小集解析/查询与 golden 对拍；坏语法就地报错 |
| 字段 | 虚字段/空值/大小写/类型不符语义与 spec §2.6 一致 |
| IPC | `views_list`/`view_query` 有 Rust/TS 绑定与错误码 |
| 性能 | 2k/20k 视图查询记录并对照 S0 定的 E3 预算 |
| 门禁 | fmt/clippy/test、typecheck、check-version/boundaries |

## 6. 风险与退出

- **风险**：DSL 最小集边界不清（S4 扩展时返工）；查询全表扫描慢。
- **缓解**：最小集按 golden 10 查询反推；查询走索引字段（properties/documents），E3 预算先行。
- **退出**：只读查询稳定，S3 可渲染、S4 可扩算子而不动行集语义。

## 7. 实施记录（2026-12-02）

**代码**

- `crates/iris-core/src/view.rs`：`iris` 块抽取（恰好一个）、frontmatter 解析（`name/layout/folder`）、最小集解析（`where` 比较 + `and`、`sort`、`columns`、`limit`、`group`）；三值求值（假丢弃、未知保留并标错）、多字段排序 + `path` 兜底、`limit` 截断；`is_view_note` 供 `NOT_FOUND` 判定；错误带行号。
- `crates/iris-core/src/index.rs`：schema v6 增 `documents.created_ms/has_frontmatter`；`views_list()`（`type: view` 清单）与 `view_rows()`（带 frontmatter 的非 view 行集：frontmatter 键 + `title/path/created/modified/backlinks/backlinks_count`）。`title` 按 spec v0.27 由 frontmatter 优先、缺省回退文件名；`path/created/modified/backlinks*` 为保留虚字段。
- `crates/iris-core/src/session.rs`：`views_list`/`view_query` 只读入口；视图不存在或非 `type: view` → `NOT_FOUND`；语法错误 → `errors` + 空行集（非 IPC 失败）；`truncated` 在错误时清零。
- `src-tauri/src/ipc.rs` + `main.rs` + `src/ipc/commands.ts`：只读 IPC 命令与 TS 封装；`src/ipc/bindings/` 生成 `Layout/RowOut/ViewQueryResult/ViewListItem`。

**测试与证据**

- E2：`cargo test --workspace` 全绿（含 `view_query` 7 项：金样最小集、坏语法、清单/虚字段、非视图/缺失、多块+未知布局、增量一致性、重建零写入）；`view.rs` 单测覆盖大小写、空值、类型不符、投影、稳定排序/截断、解析边界。
- E3：`scripts/perf-views.sh --full` → `docs/m2/evidence/v0.4.0/m2-views-perf.txt`。release 观测：2k `p50=5.97ms/p95=6.21ms`，20k `p50=69.13ms/p95=70.53ms`（`limit: 200`；索引构建另计）。S0 未给数值预算，S6 复核；测试内仅有防退化宽松上界。
- 门禁：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`pnpm typecheck/lint/test/build`、`check-version.sh 0.4.0`、`check-boundaries.sh` 全过。

## 8. 自检修复（2026-12-03 · spec v0.29）

- **字段名 Unicode 化**：`parse_field` 放宽为 Unicode 字母/数字/`_`/`.`（CJK 键可用），与属性键 `validate_property_key` 同宽；比较算子改为引号外最左最长扫描，允许 `评分>=4`、`title="x"` 紧邻（spec v0.29）。金样增补 `q11-cjk-field`。
- **缺失字段 ≠ 空串**：冻结 `null` 与 `""` 不相等（`= ""` 对缺失为假）；单测覆盖。
- **警告/错误分级**：`parse_view_note` 拆分 `errors`/`warnings`；未知 `layout` 回退 `table` 改记 **warnings，不清行集**（原实现与「按 table 处理」文案矛盾，已修）；`ViewQueryResult` 增补 `warnings` 字段（commands/spec 同步）。
- **错误行号改全文绝对**：`parse_query(iris, line_base)`，行号 = `line_base + 行序`，`extract_iris_block` 返回块内容起始行。
- **句首 `not` 守卫**：词边界关键字检测（`find_keyword_outside_quotes`），`where: not x = 1` 报「归 S4」而非「非法字段名」。
- **金样对拍补字段值**：`m2-queries.json` 各条增 `expect_fields`，`minimal_query_golden_executes` 断言行序/行数/**字段值**（补 s2 §4.4 承诺缺口）；`is_minimal` 改为「最小集解析器可完整收下」，不再用子串启发式。
- **expected.json 执行对拍**：`m2_corpus.rs::view_expected_parse_executes` 用 `parse_view_note` 真执行对拍 name/layout/folder/group/columns/sort/错误形态（补「金样执行对拍」缺口）。
- **语义测试增补**：CJK 字段、算子紧邻、行号 line_base、缺失字段 vs 空串、句首 not、未知布局警告。
