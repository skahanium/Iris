# v0.12.15 / A53 · `view_note_model` 视图笔记模型

> 只引用代码与测试，不手抄性能数字。契约登记见 [commands.md](../../../commands.md)「`view_note_model`」，
> 决策来源 [decisions.md](../../../decisions.md) ADR-0043 决定 7。

## 交付前的样子（缺陷）

- 外壳 `src/shell/viewNote.ts` 自行扫描视图笔记：只认 ```` ```iris ````、**多块取第一块**、不剥非 `iris` 围栏、
  另有一套 `parseQuerySort` 字段名语法；内核 `crates/iris-core/src/syntax/iris.rs` 另有一套扫描。
- 两套实现对「多块 / 未闭合 / `~~~` 围栏 / 散 info」的判定可以分叉，且没有任何对拍（债务 A53）。
- `ViewPane` 的说明文字与摘要来自 `text` prop（App 的 `editorText` 编辑器缓冲）——缓冲成了第二真相。

## 交付后的样子

- 内核 `view::view_note_model(text) -> ViewNoteModel`：`parse_view_note` + `syntax::iris::scan` 同一份实现，
  另给 `iris` 块源码与 **1-based 绝对行号**（开栏行 / 闭栏行）、`explanation`、`sort`。
- 只读 IPC `view_note_model`（commands.md 先登记后实现）：`session::read_view_note` 与 `view_query_with`
  **共用**路径校验、读盘错误映射、非视图 `NOT_FOUND`、疑似视图放行与同一句 `errors` 文案——两个只读投影
  不允许分叉（`crates/iris-core/tests/view_query.rs::note_model_suspected_view_matches_view_query` 锁死）。
- 外壳删 `parseViewNote` / `parseQuerySort` / `stripFrontmatter` / `ParsedViewNote`；`viewNote.ts` 只剩展示层
  本地排序（`compareFieldValues` / `sortRows`）。`ViewPane` 删 `text` prop，与 `viewQuery` 同一 effect
  `Promise.all` 取模型（同一批次 setState，无「缺块」闪现）。

## 语义（与旧外壳的差异，均为向内核对齐）

| 场景 | 旧外壳 | 现在（内核为准） |
|---|---|---|
| 多个 `iris` 块 | 取第一块 | `iris = null` + `errors`（「存在多个 iris 查询块」），摘要区显示「iris 查询块有误」 |
| 未闭合 | 取到 EOF 的内容 | `iris = null` + `errors`（「iris 查询块未闭合」） |
| `~~~iris` 围栏 / 散 info | 只认 ```` ```iris ```` | 与 `scan` 同口径（`~~~` 合法、info trim 后为 `iris`） |
| 空块 | 摘要为空 → 显示「缺少 iris 查询块」 | 空块合法：摘要显示「（空查询）」，源码为空 |
| 说明文字 | 去 frontmatter、去块、去开头 H1 | 同口径，但块按 `scan` 的字节区间**精确**切除（含围栏行）；其它围栏是正文，不剥 |
| `sort` | 外壳 `parseQuerySort`（ASCII 字段名） | 内核 `Query.sort`（`errors` 非空时为空数组，不暴露半截） |
| 返回表格后的说明 | 读编辑器缓冲 | 读盘（`returnToView` 先 `ensureSaved` 再切回）——铁律 1 |

## 测试

- 内核 `view.rs`：6 条（块/行号/说明/sort、`~~~` 与 H1 口径、多块、缺块与空块、其它围栏、查询语法错误清 sort）。
- 准入同源：`view_query.rs::note_model_suspected_view_matches_view_query`（疑似视图放行 + `errors` 逐字相等 +
  普通笔记 `NOT_FOUND`）。
- 外壳 `ViewPane.test.tsx`：mock 改 `viewNoteModel`，新增 3 条（多块有误、缺块、fileSort 来自模型）。
- `App.test.tsx`：fake `SaveCoordinator.requestSave` 改为走真实 `doc.save`（此前不落盘），
  「返回表格」用例改为断言「保存先于重读、说明来自读盘的模型」。
