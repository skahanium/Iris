# S3 · 监听与索引

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 所属：M0 · 依赖：S2 · 规模：2–3 天 · 状态：**M0 macOS 完成**（2026-11-27；S3-1..S3-6 真实应用验收通过；含事件传输 P0 修复）
>
> 契约依据：[spec §2.1 / §2.3 / I1–I2](../spec.md)、[architecture §2](../architecture.md)

## 1. 目标

让磁盘上的变化与索引保持一致：解析 Markdown 为块、记录瞬时地址、增量更新、随时可全量重建。S3 结束时，"文件是唯一真相，索引是缓存"从文档变成可验证的事实。

## 2. 范围

### 做

- SQLite 索引（documents + blocks）
- comrak 解析、块地址、UTF-8 / UTF-16 双偏移
- 文件监听、防抖、自写过滤、增量更新
- 全量重建与损坏恢复
- 索引状态事件与状态栏进度
- 外部修改提示（当前打开文档）

### 不做

- 块 ID 冻结（M1）
- 链接解析、反链（M1）
- 全文检索（M1）
- 属性索引（M1）
- 视图查询（M2）

## 3. 前置条件

- S2 的写入闸门与 `doc_read`
- `.iris/` 目录约定（spec §2.1）

## 4. 施工步骤

### 4.1 索引 Schema

`crates/iris-core/src/index.rs`，数据库 `.iris/index.sqlite3`：

```sql
PRAGMA journal_mode = WAL;

CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
-- schema_version, vault_root

CREATE TABLE documents (
  id            INTEGER PRIMARY KEY,
  path          TEXT NOT NULL UNIQUE,   -- vault 相对路径（原始）
  title         TEXT NOT NULL,          -- 去扩展名，NFC
  size          INTEGER NOT NULL,
  mtime_ms      INTEGER NOT NULL,
  hash          TEXT NOT NULL,
  indexed_at_ms INTEGER NOT NULL,
  parse_status  TEXT NOT NULL DEFAULT 'ok',  -- ok | error
  parse_error   TEXT
);

CREATE TABLE blocks (
  id            INTEGER PRIMARY KEY,
  doc_id        INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  heading_index INTEGER NOT NULL,       -- 文档内第几个标题（1 起；标题前为 0）
  ordinal       INTEGER NOT NULL,       -- 该标题段内第几块（1 起）
  kind          TEXT NOT NULL,          -- heading/paragraph/quote_paragraph/list_item/code/math/table/html/footnote
  level         INTEGER,                -- heading 专用
  start_byte    INTEGER NOT NULL,
  end_byte      INTEGER NOT NULL,
  start_utf16   INTEGER NOT NULL,
  end_utf16     INTEGER NOT NULL,
  text          TEXT NOT NULL
);

CREATE INDEX idx_blocks_doc ON blocks(doc_id, heading_index, ordinal);
```

- 瞬时地址 = `#<heading_index>/¶<ordinal>`，仅索引内部使用，不落盘。
- `schema_version` 不匹配：删库重建（索引可丢弃）。
- 打开失败或损坏：删文件重建，记录一次警告。

### 4.2 解析器

`crates/iris-core/src/parser.rs`：

1. 识别并跳过开头 YAML frontmatter，记录 `body_offset`；frontmatter 内容 S3 不索引（M1 处理属性）。
2. comrak 解析（GFM 扩展、sourcepos）。
3. 深度优先遍历，产出块：
   - heading、paragraph、code、table、html、footnote_definition
   - 引用：每个引用段落一块（`quote_paragraph`），多段引用产生多块
   - 列表：列表项按内容段成块；父项被嵌套列表分隔时，嵌套列表前后各成一段；嵌套列表项各自成块；不重复产出子段落
   - 公式：段落整体为 `$$…$$` 时记 `math`（M0 子集；行内公式仍属 paragraph）
   - 跳过 thematic_break
4. 偏移换算：
   - 由 `sourcepos`（行 / 列）建立行首字节表，换算为字节区间；
   - 再遍历区间内字符，换算 UTF-16（BMP 1 码元、星平面 2 码元）；
   - `start/end` 均以原文（含 frontmatter）为坐标系，便于编辑器定位。
5. `heading_index` 与 `ordinal` 按文档顺序维护；标题自身属于新段，`ordinal = 1`。

不变量：

- 所有区间满足 `start <= end`；
- 区间不重叠（列表项分段覆盖；嵌套列表项独立成块）；
- `text` 与原文切片一致（`source[start_byte..end_byte]`）。

### 4.3 索引器

`Indexer`：

- `open(vault_root)`：建 `.iris/`、开库、校验 schema、清理过期临时文件。
- `index_file(rel_path)`：单文件事务——upsert document、删旧 blocks、插新 blocks。
- `remove_file(rel_path)`：删 document（级联 blocks）。
- `rebuild()`：清空两表，扫描全部 `.md`，逐文件索引；每 50 个发一次进度。
- `status()`：`{ state, done, total, docs, blocks }`。
- 全量重建不得写入 vault（I2 测试）。

### 4.4 监听器

`crates/iris-core/src/watcher.rs`：

- `notify` 递归监听 vault。
- 忽略：`.iris/`、`.git/`、`.` 开头目录、`.DS_Store`。
- 防抖 200ms；按路径合并事件（create / modify / remove）。
- 单工作线程处理队列；单文件事务提交。
- 自写过滤：写入成功后记录 `path → hash`；watcher 事件到达时计算当前文件 hash，与记录相同才丢弃，不同照常入队。外部修改不会被误杀；`doc.save` 同时在写后直接调用 `index_file`，保证不漏更新。
- 外部改名：事件按「目标是否存在」处理——存在则 index，不存在则 remove；不尝试猜测旧名。
- 解析失败：发 `index.error`，documents 行写入 `parse_status='error'` 与 `parse_error`，清空该文档 blocks（M0 策略），不阻塞其他文件。

### 4.5 事件与界面

事件（逻辑名；Tauri 传输层统一为合法事件 `iris:kernel`，载荷 `{ name, payload }`）：

- `index.progress { done, total }`
- `index.ready { docs, blocks }`（首建 / 重建 / 全量对账完成）
- `docs.changed`（目录移动/删除、need_rescan；订阅者回查 `doc_list`）
- `index.error { relPath, message }`（relPath 可为空表示索引降级/全局失败）
- `doc.changed { relPath, change }`（modified / created / deleted）

界面：

- 状态栏：索引状态（就绪 / 索引中 n/m）、文档数、块数。
- 树：`doc.changed` 后刷新（新增 / 删除）；当前文档被外部修改时，干净缓冲自动采纳磁盘内容，有未保存修改则进入冲突三选一（spec §3.1/§3.4）。
- 解析错误：状态栏计数 + 可展开列表。

## 5. 接口与数据

内部命令：`index.rebuild`（已登记 commands.md，内部）→ 触发重建并返回 `status`。

读接口：`index_status()`。

## 6. 测试清单

Rust：

1. 语料 fixtures：标题层级、列表嵌套、多段引用（每段一块）、代码、表格、脚注、`$$` 公式块；块数量与顺序符合期望 JSON。
2. UTF-16 偏移：含中文、emoji、组合字符的段落，偏移与 CM6 语义一致。
3. 重建一致性：同一 vault 两次 rebuild，documents/blocks 行集相同。
4. 重建零写入：rebuild 前后文件哈希一致。
5. 增量：改一个文件只更新该 doc 的 blocks。
6. 监听：临时目录内 create / modify / delete / rename，索引在 1s 内一致。
7. 自写过滤：保存后不产生重复索引事件。
8. 损坏恢复：删除 `schema_version` 或写坏数据库，能重建。
9. 性能：2k 文件首次索引耗时；30k 字单文档解析耗时（记录）。
10. 解析失败：documents 行 `parse_status='error'`，blocks 清空，其他文件不受影响。

前端：

- 状态栏进度与错误计数（Vitest）。

手动：

- 用 VS Code 改一篇已打开文档：干净缓冲自动重载；脏缓冲弹冲突三选一。
- 外部新建 / 删除文件 → 树刷新。
- 删除 `.iris/` 后重开 → 自动重建，文件不变。

## 7. 验收与演示

**DoD**：

1. 外部修改/新建/删除在 1s 内反映到索引与树；
2. 删除 `.iris/` 重建后，文件哈希零变化；
3. 2k 文件首次索引完成并记录耗时；冷启动读取现有索引 < 1s 到可输入；
4. 含 emoji 与中文的段落，UTF-16 偏移与编辑器一致（fixture 断言）；
5. 单个文件解析失败不影响其他文件。

**演示**：打开 vault → 状态栏索引完成 → 外部新建一篇 → 树出现 → 外部修改当前文档（干净自动重载/脏冲突）→ 删除 `.iris/` → 重开自动重建。

## 8. 风险与回退

- **comrak 与 CM6 语义漂移**：S3 建立 `tests/corpus/` 与期望 JSON；M1 起编辑器侧共用同一语料（AGENTS 规则 6）。
- **UTF-16 换算错误**：以 emoji/组合字符 fixture 锁死；偏移错会导致 M1 装饰错位，必须先过测试。
- **监听风暴**：合并 + 200ms 防抖；大批量导入时允许"索引中"持续。
- **外部改名识别**：不猜旧名，按存在性 reconcile；重命名场景由 M1 的 Iris 内命令处理。
- **SQLite 损坏**：索引可丢弃，删库重建；不触碰 vault。

## 9. 交付物

- `crates/iris-core/src/{index,parser,watcher}.rs`
- `.iris/index.sqlite3` schema 与重建命令
- 状态栏索引 UI、外部修改提示
- `tests/corpus/` 首批 fixtures 与期望 JSON
- 性能记录（2k 索引、30k 解析）
