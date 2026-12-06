# M3 S1 · 方言内核与链接收口

> **归档说明（v0.5.0）**：本文是 M3 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M3 · 依赖：S0 · 规模：M（5–8 天） · 状态：**完成（2026-12-04）**；解析/语料/只读/note_ref 入链全绿（实施记录见 §7）
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md)（v0.33） · 架构：[architecture.md](../../architecture.md) §7.2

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

## 7. 实施记录（2026-12-04）

**契约澄清先行（spec v0.33）**：S0 的 v0.32 有一处内部矛盾（「仅带 `{#sec:id}` 的对象进入计数」与 §2.7 既有「默认对 H1–H3 自动编号」冲突），按「先补契约再写实现」修正：章 = H1–H3 默认全部计数、`{#sec:id}` 仅为锚点；图/表计数前提写死；标题行尾 canonical `标题 {#sec:id} ^id`（属性块与块 ID 顺序互换容忍）；章编号省略前导零分量（自 H2 起笔首节为 1）。

**4.1 五扩展解析（parser.rs 内新增方言层，未新增内核模块）**

- `DialectDoc`（headings/figures/tables/callouts/footnotes/footnote_refs/crossrefs）挂 `ParsedDoc.dialect`；`Block.text` 原文不变量未动，现有 283+ 测试全绿。
- 计数：章（H1–H3 分层 1/1.1/1.1.1，`{-}` 不占序）、图（带 `{#fig:id}` 图片）、表（`Table: … {#tbl:id}` 行）；交叉引用解析（`[@fig/tbl/sec:id]`，悬空/`{-}` 目标口径）；callout 六类型判定；脚注编号按首次引用顺序、重复同号。
- 边界修复两处：① comrak 整段丢弃未引用脚注定义 → 按源文本行补扫（`footnote_def_labels`）；② 未引用定义并入前一定义的惰性续行 → 逐行扫 label。
- 行尾属性块对 ID 判定透明：`attach_block_ids` 全文本块先剥属性块；编辑器 `blockIds.ts::findTerminalId` 同规则（顺序互换两侧一致，R1 仲裁把 ID 规范化到属性块之后）。

**4.2 一致性语料（铁律 6）**

- `tests/corpus/m3-dialect-structure.json`：8 例语义结构对拍（编号/锚点/callout/脚注/交叉引用，不含字节坐标）；Rust `m3_corpus` 6/6（含 S0 四形态语料）与 TS `src/editor/dialect.ts` 镜像同 JSON 对拍；TS 为纯函数模块，S3/S4 装饰层直接消费。
- R1 事务语料 `block-id-transactions.json` 补 4 例（标题属性×块 ID 双向、图题注行、callout 行）；39 例双侧全绿（Rust corpus 3/3 + TS blockIds 24/24）。
- 边界声明：TS 行级镜像只覆盖 ATX 标题（语料同此边界）；Setext 归 Rust 支持面。

**4.3 dialect 只读模式**

- `SUPPORTED_DIALECT = 1`（session.rs）；`open_vault` 读 `iris.yaml`：`dialect >` 支持 → 只读 + `VaultInfo` 告警（`ScanWarningKind::Dialect`）；`<` 支持 → 提示迁移不改写。
- `ensure_writable` 收口 10 个 vault 写入口（save/create/folder/rename/move/rewrite_links/freeze/set_property/view_create/view_add_row）；`.iris` 本地状态（view.state）与索引不受限。新错误码 `READ_ONLY` 入 `error.rs`。
- E2：`tests/dialect_readonly.rs` 4/4（高 dialect 只读 + 文件零写入、低 dialect 可写、无键正常、常量/错误码）。

**4.4 note_ref 入链（改链 + 反链）**

- 改链：`rewrite_document` 增 registry 参数，frontmatter `note_ref`（标量）/`note_refs`（列表逐项）按 NFC 匹配改写值 span（canonical 写回，形态与 `apply_property` 一致）；`MoveOutgoing` 不重定基；未声明键/未知类型不动。改链候选磁盘扫描补 `frontmatter_references`。
- 反链：`LinkKind::NoteRef` 新变体（`note_ref`）；`note_ref_links`/`note_ref_sources` 并入三处取数——`backlinks_for`（文档级记录，`source_block` 空串，宿主降级打开文档）、视图 `backlinks`/`backlinks_count` 虚字段、`source_docs_linking_to`。
- E2：`tests/note_ref_links.rs` 3/3（rename 标量+列表+正文同改且非 note_ref 键不动、move 不重定基但出链 rebase、反链含属性来源与正文来源）。

**门禁**：fmt/clippy（-D warnings）/cargo test 全绿；pnpm typecheck/lint/build/test（345 passed）全绿；check-version 0.5.0 / boundaries / doc-links / doc-sync 全绿。

**自检修复（2026-12-04 二轮）**：探针暴露 6 处两侧镜像边界并修复锁死（`m3-dialect-structure.json` 14 例，双侧对拍全等）：① 标题以 `#` 开头时 TS 误剥标题字符（不再二次剥 `#` 前缀）；② 空标题 `## {#sec:x}` 的属性块 TS 拒收（位置 0 边界对齐）；③ callout `>` 后多空格 TS 漏识别（`\s*` 对齐）；④ **脚注定义内的引用被计号**（spec 不做脚注套脚注——两侧改为定义内引用不计号，定义行上的图题注/交叉引用照常）；⑤ **围栏代码里的 `[^label]:` 假定义误识别**（Rust 行扫补围栏感知）；⑥ 重复 `fig/tbl/sec` id 解析首/末不一致（统一取首个）。另 `note_ref_links` 输出去重（列表重复项不再产生重复反链）。全量回归：cargo test 全绿、前端 351 passed、fmt/clippy/lint（新文件零告警）全绿。

**自检修复（2026-12-05，spec v0.35）**：

- **两侧镜像 11 条分叉全部修复**（评审发现 + 探针补漏）：标题行内方言被 `continue` 跳过、标题/callout 标题/图 alt 丢行内代码、缩进 ATX（≤3 空格）漏识别、缩进代码块未掩码（假图题注会让后续图号整体错位）、脚注定义粒度（块 vs 行）、重复 `tbl_id` 编号、callout 识别范围、表题注「下一块是否真表格」、图题注属性容忍与 alt 解码、Setext 静默给错号、围栏定界串与 BOM 等。口径收窄：**引用块 / 列表项内的标题不计数、不给 `{#sec:id}` 锚点**（spec §2.7 已同步）；三线按源文本顺序、重复 ID 不去重编号（交叉引用取首个）。
- 语料 `m3-dialect-structure.json` **14 → 64 例**（每条带中文 comment，Rust 侧强制），`m3_corpus.rs` 与 TS 侧下限断言改为精确值（语料缩水即红）。
- **note_refs 逐项改写**：canonical 化失败（列表含非法项）时退化为逐项定点替换，不再整列表静默丢弃；候选文档仍无法改写时**显式记 `failed`**（`relocate_doc` / `links.rewrite` 两处），满足 spec §2.4「部分失败显式、可重试」。
- **反链性能与悬空出口**：`properties` 无 `type` 索引且值为 JSON → 新增派生表 `note_ref_links`（NFC 目标列 + 目标/文档索引），`SCHEMA_VERSION` 7 → 8（旧库自动重建）；`view_perf.rs` 补 `backlinks` 冷启动 + p50/p95 用例（2k p95 2.80ms / 20k 35.5ms）；`links_for_source` 追加 note_ref 出链并按目标存在性置 `ok`/`dangling`（契约增量已登记 commands.md）。
- 已知残余（记 architecture §7.2）：HTML 块内行内方言、多反引号行内代码、图片 src 含未转义 `)`、引用块内嵌套列表续行、引用块内 Setext、BOM 输入未锁语料；`links.changed` 不覆盖 note_ref 状态翻转。

**自检修复二轮（2026-12-05，spec v0.36）**：

- **dialect fail-closed**：`iris.yaml` 存在 `dialect` 键但无法解析为整数（坏 YAML / 非整数 / 带引号）时按未知方言**只读 + 告警**（此前 fail-open 为可写且无告警）；无 `dialect` 键或仅类型区损坏不触发只读。`tests/dialect_readonly.rs` 7 例。
- **note_ref 状态变更通知**：目标创建 / 删除 / 改链导致 note_ref 状态翻转时，来源与目标文档都会收到 `links.changed`（note_ref 不在 `links` 表，由派生表显式补集）；`note_ref_links.rs` 8 例。
