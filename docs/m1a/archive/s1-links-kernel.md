# S1 · 链接内核

> **归档说明（v0.2.1）**：本文是 M1a 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M1a · 依赖：S0 · 规模：M（2–3 天） · 状态：完成（2026-11-28）
>
> 契约依据：[spec §2.4 / §2.9 / §3.4](../../spec.md)、[architecture §2](../../architecture.md)、[commands](../../commands.md)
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

实现：`parser.rs` 在块遍历之外单独遍历一次 AST 收集 `Link` 节点（段落/标题/列表/引用内的 inline 内容），`collect_text()` 取纯文本，源切片取 `raw`；按 `start_byte` 落入的块归为 `block_index`。代码块/行内代码不产生 `Link` 节点，天然排除。`Paragraph` 仅含一条链接且整段为 `raw` 或 `raw + {.embed}` 时标 `embed=true`。

### 4.2 内核：路径与 resolver

- 按源文档目录拼接相对路径；NFC 比较；
- 拒绝绝对路径、`..` 逃逸、vault 外 symlink；
- 目标文档不存在 → `dangling`；目标 ID 不存在/非 effective → `dangling`；
- 目标块快照固定为创建时前 40 个 Unicode 标量，后续目标编辑不刷新。

实现：新增 `resolver.rs`（纯字符串/路径，不查索引）。`resolve_target` 产出 `{target_doc_nfc, target_block, kind}`：外部 URL/协议相对 URL/非 `.md` 附件/同文档非块引用 → 忽略；绝对路径、盘符、反斜杠、`..` 逃出 vault → `INVALID_PATH`；相对路径按源文档目录解析并按 NFC 归一。`snapshot_prefix(text, 40)` 用字素簇截断，组合序列跨第 40 个标量时完整保留（可能略超 40，不拆分）。S1 的 links 行 `snapshot` 直接保存磁盘链接文字（创建时写入的快照）；该 helper 供 S2 创建链接时使用。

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

实现：`documents` 增加 `path_nfc`（NFC 匹配列）；`links` 增加 `target_doc_nfc` 与 `target_doc`（后者优先磁盘原路径，目标缺失时为 NFC 路径），`source_block` 存 `blocks.id`，查询时 join 出块地址与 `source_text`。schema v3；旧库按版本不匹配删库重建。`index_file` 在单文件事务内删旧 links、写新 links，并只重算：本文件来源、指向本文件的目标、受影响 ID 的引用；`rebuild/reconcile` 收尾做一次全库终态校正。`rebuild` 不触碰 vault 文件。

### 4.4 事件

- 新增 `links.changed { relPath }`（逻辑名；Tauri 传输仍走 `iris:kernel`）；
- 目标文档/块变化、链接源变化、目录移动/need_rescan 后发出；
- 事件只作失效信号，订阅者回查 links/反链，不携带完整数据。

实现：`KernelEvent::LinksChanged { rel_path }`；`index_file`/`remove_file` 返回需失效的文档集合（来源、受影响目标、被删文档），Session 自写与 watcher 外部事件分别发出；目录移动/need_rescan 的全量对账与显式 `index.rebuild` 发出空 `relPath` 的全局失效，订阅者回查。Phase A 补齐 `index_file` 在删除旧 links 前收集 `target_doc`，来源删除链接时旧目标也会收到失效事件。

## 5. 接口与数据

- 只读查询：`links_for_source(doc)`、`backlinks_for(doc, blockId?)`（S3 消费）；
- 数据结构：`LinkRecord { source_doc, source_block（块地址）, source_text, target_doc, target_block, kind, raw, snapshot, status }`；`source_text` 供 S3 上下文摘录；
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

**结果（2026-11-28）**：Rust 1–8 与手动项全部有自动化或 E1 证据。parser 链接语料、resolver 路径/快照、index 五类/悬空/NFC/symlink/rename/rebuild、session/watcher 事件均有单测；`scripts/accept-s1.sh` 在真实应用完成启动查询、外部删块 ID/删目标文档、删除 `.iris` 重建与 SHA256 校验。

## 7. 验收与演示

**DoD**：

1. 五类链接 fixture 全部入库；
2. 路径逃逸拒绝；
3. 外部目标修改后 1 秒内状态更新；
4. 两次 rebuild 行集一致且文件 hash 不变；
5. 坏链接不影响其他文档；
6. 2k 文档带链接的首索引耗时记录。

| DoD | 证据 |
|---|---|
| 1 | `indexes_five_link_kinds_and_queries_both_directions`；E1 启动 marker：5 条链接 / 4 条 b.md 反链 |
| 2 | `resolver::absolute_and_escaping_paths_are_rejected`、`external_and_attachment_links_are_ignored_and_bad_link_isolated` |
| 3 | `watcher::external_target_change_updates_links_within_one_second`（<1s）；E1 实测 241/237ms |
| 4 | `rebuild_links_are_stable_and_do_not_touch_files`；E1 删除 `.iris` 重建前后 a.md SHA256 一致 |
| 5 | `external_and_attachment_links_are_ignored_and_bad_link_isolated` |
| 6 | `m1a-s1-links-perf.txt`：2k 带链接首索引 555ms；查询 p95 ~12µs |

**演示**：打开 `docs/m1a/evidence` fixture → 查看 links dump → 删除目标 → 悬空状态出现 → 重建索引后仍一致。

**证据**：`docs/m1a/evidence/m1a-s1-links.jsonl`、Rust golden、rebuild hash、`links.changed` marker。

## 8. 风险与回退

- **R1 结论**：S0 的 effective ID 可靠，links 只使用 `block_id`（effective）判断块目标；重复/非法 ID 不会产生 ok 的块引用。
- **parser/CM6 语义漂移**：链接提取只在 Rust parser 定义一次；S1 不做 UI，CM6 侧不重复实现链接语义。
- **相对路径歧义**：始终以源文档目录为基准；失败记录 dangling，不猜目标。
- **外部 rename**：不猜旧名；S1 只把旧链接判为 dangling；改名改链属 M1b。
- **NFC/NFD**：documents 保存 `path_nfc`，links 用 `target_doc_nfc` 匹配，查询/反链接受任意形式的 doc 路径并归一。
- **已知边界**：
  - 链接目标按磁盘字面路径解析，不处理 percent-encoding；含空格的路径需按 Markdown 规则书写。
  - `doc.md#section` 记为文档链接（忽略标题锚点）；同文档 `#section` 不是笔记链接，忽略。
  - 外部 URL、图片/附件链接不进入 links 表。
  - links 行不保存链接在源块内的字符偏移；S3 跳转到来源块即可，精确到链接由 S2/S3 再解析。
- **性能**：links 在单文件事务内写入；2k 带 2000 条链接首索引 555ms、查询 p95 ~12µs，均在预算内。

## 9. 交付物

- `crates/iris-core/src/parser.rs`（链接节点提取、嵌入识别）
- `crates/iris-core/src/resolver.rs`（路径/NFC/目标解析、40 标量快照）
- `crates/iris-core/src/index.rs`（schema v3、links 表、状态维护、查询）
- `crates/iris-core/src/session.rs` / `src-tauri/src/ipc.rs`（只读查询与 IPC）
- `crates/iris-core/src/event.rs` / `watcher.rs`（`links.changed`）
- `src/ipc/commands.ts`、`src/ipc/bindings/Link*.ts`
- `crates/iris-core/tests/links.rs` + `tests/fixtures/links/` golden
- `docs/m1a/evidence/m1a-s1-links.jsonl`、`m1a-s1-links-disk.txt`、`m1a-s1-links-perf.txt`
- `scripts/accept-s1.sh`（可复跑 E1）

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计数据需求 | `docs/design/mockups/4-backlinks.html`（来源、上下文、悬空） |
| 语料 | `crates/iris-core/tests/links.rs` + `tests/fixtures/links/expected.json` golden（五类链接/反链）；parser/index/resolver 单测；`scripts/accept-s1.sh` 真实应用 fixture |
| marker | `docs/m1a/evidence/m1a-s1-links.jsonl`（启动链接/反链、外部改目标、删除目标、重建） |
| 磁盘校验 | `docs/m1a/evidence/m1a-s1-links-disk.txt`（SHA256、重建、悬空断言） |
| 性能 | `docs/m1a/evidence/m1a-s1-links-perf.txt`：2k 带链接首索引 555ms；查询 p50/p95 |
| 契约 | spec §2.4 快照/路径；schema v3 只改索引层 |
