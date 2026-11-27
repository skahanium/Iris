# S1 · 链接内核

> 所属：M1a · 依赖：S0 · 规模：M（2–3 天） · 状态：未开始
>
> 契约依据：[spec §2.4 / §2.9 / §3.4](../spec.md)、[architecture §2](../architecture.md)、[commands](../commands.md)
> 设计依据：无 UI；为 S2/S3 提供数据

## 1. 目标

S1 结束时，文档链接、块引用、同文档引用、嵌入和悬空引用都能从索引查询；反链所需的数据完整，但还没有插入 UI、链接点击或面板。

## 2. 范围

### 做

- 解析标准 Markdown 链接、块引用 `doc.md#^id`、同文档 `#^id`、独占段落嵌入；
- 链接文字保存目标块前 40 个 Unicode 标量快照，不拆组合序列；
- 相对路径按源文档目录解析；NFC；防 `..`/绝对路径/符号链接逃逸；
- **schema v3**：新增 links 表；
- 目标文档/块存在性判定；悬空 `status=dangling`；
- `links.changed` 事件；rebuild/reconcile 覆盖 links；
- 测试与 fixture；不做 UI。

### 不做

- `[[` 补全、链接插入、点击跳转、反链面板（S2/S3）；
- embed 的编辑器渲染（S4）；
- rename/move/改链（M1b）；
- 属性中的 `note_ref/note_refs`（M1b）。

## 3. 前置条件

- S0 DoD 通过：块 ID 查询与 effective ID 可靠；
- schema v2 可删库重建；
- spec §2.4 的链接语法与快照规则已冻结；
- 设计屏 4 的“来源 + 上下文快照”结构作为数据需求参考。

## 4. 施工步骤

### 4.1 内核：链接提取

- parser 在块内识别链接节点，不把代码块/行内代码里的 `[...](...)` 当链接；
- 提取 `target`、显示文本、原始切片、所在块；
- 块引用目标解析为 `doc.md#^id`；同文档为 `#^id`；
- 独占一段的单一链接识别为嵌入（含 `{.embed}` 后缀规则）；
- 不改变 `Block.text` 与现有块区间。

### 4.2 内核：路径与 resolver

- 按源文档目录拼接相对路径；NFC 比较；
- 拒绝绝对路径、`..` 逃逸、vault 外 symlink；
- 目标文档不存在 → `dangling`；目标 ID 不存在/非 effective → `dangling`；
- 目标块快照固定为创建时前 40 个 Unicode 标量，后续目标编辑不刷新。

### 4.3 索引：links 表

建议 schema：

```sql
CREATE TABLE links (
  id            INTEGER PRIMARY KEY,
  source_doc    TEXT NOT NULL,
  source_block  INTEGER NOT NULL,
  target_doc    TEXT,
  target_block  TEXT,
  kind          TEXT NOT NULL,  -- doc | block | embed
  raw           TEXT NOT NULL,
  snapshot      TEXT NOT NULL,
  status        TEXT NOT NULL   -- ok | dangling
);
CREATE INDEX idx_links_source ON links(source_doc, source_block);
CREATE INDEX idx_links_target ON links(target_doc, target_block);
```

- 索引 schema 升到 **v3**；策略是删库重建，不做迁移；
- `index_file` 在单文件事务中删旧 links、写新 links；
- `rebuild/reconcile` 必须重建 links 并保持文件 hash 不变；
- 反链是 target 上的反向查询，不在 S1 做 UI。

### 4.4 事件

- 新增 `links.changed { relPath }`（逻辑名；Tauri 传输仍走 `iris:kernel`）；
- 目标文档/块变化、链接源变化、目录移动/need_rescan 后发出；
- 事件只作失效信号，订阅者回查 links/反链，不携带完整数据。

## 5. 接口与数据

- 只读查询：`links_for_source(doc)`、`backlinks_for(doc, blockId?)`（S3 消费）；
- 数据结构：`LinkRecord { source_doc, source_block, target_doc, target_block, kind, raw, snapshot, status }`；
- 事件：`links.changed`；
- 错误：路径逃逸 `INVALID_PATH`；目标缺失不算写入错误，记 `dangling`；
- 索引不可用仍允许 vault 打开，links 查询返回 `INDEX_UNAVAILABLE`。

## 6. 测试清单

### Rust

1. 文档链接、块引用、同文档引用、嵌入五类 fixture 入库；
2. 代码围栏/行内代码中的链接不提取；
3. 相对路径、NFC、`..`、绝对路径、symlink 逃逸；
4. 目标文件删除/改名、目标 ID 删除 → dangling；
5. 快照 40 标量、组合字符不拆；
6. rebuild 两次 links 行集一致，文件 hash 不变；
7. 外部修改目标后 1 秒内 links 状态更新；
8. 单个坏链接不影响其他文件索引。

### 前端

- 本步不做 UI；只加必要的类型/只读 IPC 测试。

### 手动

- 构造带四类链接的 vault → 查询 links dump → 外部改目标 → 状态更新 → 删除 `.iris` 重建后一致。

## 7. 验收与演示

**DoD**：

1. 五类链接 fixture 全部入库；
2. 路径逃逸拒绝；
3. 外部目标修改后 1 秒内状态更新；
4. 两次 rebuild 行集一致且文件 hash 不变；
5. 坏链接不影响其他文档；
6. 2k 文档带链接的首索引耗时记录。

**演示**：打开 `docs/m1a/evidence` fixture → 查看 links dump → 删除目标 → 悬空状态出现 → 重建索引后仍一致。

**证据**：`docs/m1a/evidence/m1a-s1-links.jsonl`、Rust golden、rebuild hash、`links.changed` marker。

## 8. 风险与回退

- **parser/CM6 语义漂移**：共用 `tests/corpus/`，链接提取只在 parser 定义一次。
- **相对路径歧义**：始终以源文档目录为基准；失败记录 dangling，不猜目标。
- **外部 rename**：不猜旧名；S1 只把旧链接判为 dangling；改名改链属 M1b。
- **重复 block ID**：effective ID 已由 S0 统一；links 只使用 effective ID。
- **性能**：links 写入在单文件事务内；2k 索引预算记录，超预算不得进入 S2。

## 9. 交付物

- `crates/iris-core/src/parser.rs`（链接节点提取）
- `crates/iris-core/src/index.rs`（schema v3、links 表、rebuild/reconcile）
- `crates/iris-core/src/session.rs` / `commands.rs`（只读查询）
- `crates/iris-core/tests/` 链接 fixture 与 golden
- `src/ipc/` 只读类型/包装
- `docs/m1a/evidence/m1a-s1-links.jsonl`

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计数据需求 | `docs/design/mockups/4-backlinks.html`（来源、上下文、悬空） |
| 语料 | `tests/corpus/` 新增 links 用例 |
| marker | `m1a-s1-links.jsonl` |
| 性能 | 2k 带链接索引耗时；记录 p50/p95，不与旧值比较 |
| 契约 | spec §2.4 快照/路径；schema v3 已在本步登记 |
