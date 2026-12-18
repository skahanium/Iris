# v0.12.15 / C31 · 块身份对拍（列表项）

> 语料：`tests/corpus/block-id-transactions.json`（52 例，其中 13 例带 `expected_blocks`）。
> 两侧消费者：`crates/iris-core/tests/corpus.rs`（内核 `parse_doc`）与
> `src/editor/__tests__/blockIds.test.ts`（编辑器 `scanBlocks`）——读**同一字段**，
> 逐块比对种类 + 0-based 行区间（闭区间）。

## 交付前的分叉（实测）

| 输入 | 内核块表 | 编辑器块表（v0.12.14） |
|---|---|---|
| `- [ ] 待办 ^c3d4e` | `list_item[0..0]` | **0 块**（`Task` 节点不是 `Paragraph`） |
| `- 第一段\n\n  第二段 ^a1b2c` | `list_item[0..2]`（loose 项一块） | **2 块**（行 0 / 行 2） |
| `- 父项\n  - 子项\n- 第二项` | 3 块 | 3 块（一致） |

## 交付后

编辑器 `blockScan` 按内核 `visit_item` / `push_item_segment` 分段：

- 分段单元恒为 `ListItem`（Lezer 把任务项的 `Task` 套在 `ListItem` 内，`Task` 只是项内内容）；
- **只在嵌套子列表处切段**（父项被子列表切开、尾段不丢）；
- loose 项内的空行**不**切段；
- 项内的段落 / 任务标记 / 引用 / 围栏代码 / 表格 / 标题**全部并入项段**（内核 `is_text_block` 口径，
  预扫登记后跳过，不重复成块）；
- `TextBlock` 增 `kind`（`heading` / `paragraph` / `list_item`，与内核 `BlockKind` api 名同口径）。

13 条列表用例覆盖：单行、有序、任务、嵌套、loose、拆项、**loose 任务项**、**任务项 + 嵌套子列表**、
**项内引用**、**项内围栏代码**、**项内标题**、**子列表后的父项尾段**、**项内表格**。

## 复核中修掉的回归（自查一轮）

第一版把 `Task` 当分段单元、`ListItem` 当容器跳过，6 条语料全绿但**loose 任务项**会丢段：
`- [ ] 第一段\n\n  第二段 ^a1b2c` 里第二段是 `ListItem` 的直接子节点（不在 `Task` 内），
被登记跳过后整段连同行尾 ID 一起丢失。改为「分段单元恒为 `ListItem` + 预扫登记项内全部非子列表块节点」后，
新增 7 条边角用例（内核真值由 `parse_doc` 实测取得）双侧全绿。

## 副作用（正向）

`nested-list-splits-parent` 之前由编辑器仲裁**误删**子项 ID（`- 子项 ^c1c1c` → `- 子项`），
块表对齐后仲裁不再误判，R1 语料 52 例全绿。

## 残余

- 语料 `expected_blocks` 只对拍**块表**（种类 + 行区间），不比对 `start_byte` / `end_byte` 绝对偏移；
  偏移差若不影响行区间与 ID 归属，视为等价。
- 行内 ID 仍由徽记层负责，块表只提供 `idLine` / `id`（与 v0.12.14 同口径）。
