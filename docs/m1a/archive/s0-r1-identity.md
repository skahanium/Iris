# S0 · R1 身份收口

> **归档说明（v0.2.1）**：本文是 M1a 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M1a · 依赖：M0 S0–S5 · 规模：S（1–2 天） · 状态：完成（2026-11-28；R1 全量仲裁成立，未启用回退）
>
> 契约依据：[spec §2.3 / §3.1](../../spec.md)、[commands](../../commands.md)、[architecture §2 / §9](../../architecture.md)
> 设计依据：[2 · 编辑器](../../design/mockups/2-editor.html)

## 1. 目标

把已有的 R1 初版收成一个可无头验证的块身份层：任何文本变化都不能让 ID 丢失、错位或重复；用户能按地址/ID 查询块；源码模式能看到完整标记。S0 结束时，链接、反链和 UI 还没有开始，但后续步骤可以安全依赖块身份。

## 2. 范围

### 做

- 复核并补全 parser 的行尾 ID / trailer ID、UTF-16 偏移、trailer 移除与 ordinal 重排；
- 让 ID 仲裁覆盖全部文本变化，而不只 Enter/Backspace：粘贴换行、删除换行、撤销、多行替换；
- 提供按 `(doc,address)` 与 block ID 的只读查询；
- 重复/非法 ID 永不成为 effective ID；冲突解除后恢复；
- 实现 `editor.toggleSource`，源码模式可检查 ID 原文；
- 补 R1 无头事务语料与真实 CM6 集成测试；
- 记录 R1 失败时的回退决策。

### 不做

- links 表、链接解析、反链（S1/S3）；
- 块选择 UI、链接插入、嵌入（S2/S4）；
- 属性、FTS、rename/move（M1b）；
- 视图（M2）、导出（M3）。

## 3. 前置条件

- M0 S0–S5 的 DoD 通过，`main` 仍在 `0a876d8`；
- 当前工作在 `v0.2.0`，版本三处已同步为 0.2.0；
- 设计屏 2 已评审；徽记形态若未定，先按设计基线等宽描边小框实现；
- `docs/design/README.md` 的“块徽记/源码模式”作为本步视觉依据。

## 4. 施工步骤

### 4.1 内核：现状复核

- 确认 `BlockIdSpan` 的字节/UTF-16 双偏移、inline 与 trailer 规则；
- 确认 trailer 行被移出 `blocks` 后 ordinal 重排；
- 确认 `index` schema v2 的 `block_id / id_candidate / id_*` 列；
- 确认重复候选的“effective 降级 + 冲突解除恢复”；
- 记录任何与 spec §2.3 不一致之处，先修 spec 再修代码。

**复核结论（2026-11-28）**：

- 行尾 ID 的前置分隔统一为 ASCII 空格/制表符；软换行后的 `^id` 不再是 ID，与编辑器 `ID_RE` 同口径。`&#94;` 实体不触发 ID。
- Setext 标题的 ID 落在下划线前的内容末行（`标题 ^id\n=====`）；ATX 仍在整行末尾。freeze 与 parser 已按此实现。
- 非文本块的 trailer 采用 canonical 形态：块内容、一个空行、独立的 `^id` 行；解析器也接受单个换行分隔。trailer 必须从行首开始、不得缩进。parser 按**源坐标**匹配 trailer，因为 comrak 会把脚注定义节点挪到文档末尾；`^id` 不再并入正文/索引 text。
- 索引 schema v2 的 `block_id / id_candidate / id_*` 列满足唯一性裁决：重复候选全库降级，冲突解除后恢复；parser 只负责结构，不做唯一性判断。
- 编辑器块边界使用与 CM6 相同的 Lezer Markdown 解析器（Paragraph / ATX / Setext），不再用行级启发式；单换行是软换行，仍属同一块。此前的 Enter/Backspace keymap 因此升级为块级仲裁（见 §4.3）。
- 以上 Setext ID 落点与 Enter/Backspace 块分隔规则已登记 **spec v0.14**（2026-11-28）§2.3 / §3.1，变更见 spec §6；施工方案不再单独承载契约。

### 4.2 内核：块查询

- 新增只读查询（按现有 IPC 风格）：
  - `block_get(doc, address)`；
  - `block_get_by_id(id)`；
  - 返回 `{doc, address, block_id, kind, start/end byte/utf16, text}`；
- 查询只读索引；索引不可用时明确 `INDEX_UNAVAILABLE`；
- 不把块查询注册为命令（只读接口直连）。

实现：`index::BlockRecord` + `Indexer::block_get / block_get_by_id`（只查 `block_id` effective 列，候选永不命中）；`Session::block_get` 校验地址与 ID 形态；IPC 为 `block_get(doc, address)` 与 `block_get_by_id(id)`，前端封装在 `src/ipc/commands.ts`。`block_get_by_id` 容忍调用方带 `^` 前缀，存储形态仍是 5 位。

### 4.3 编辑器：全量仲裁

- `reconcileAfterEdit` 目前只有纯函数与 Enter/Backspace keymap；本步必须覆盖：
  - 粘贴含换行的文本；
  - 删除换行；
  - 撤销/重做；
  - 多行替换；
- 优先用 CM6 `transactionFilter` 或受控 update 事务；不得用“全量替换 + 光标跳尾”的实现；
- 必须保留撤销栈语义；程序化换文不触发仲裁；
- 光标不能进入 ID；源码模式显示 `^id` 原文。

实现：`idArbiter = EditorState.transactionFilter`。每次文档变化：

1. 用 Lezer 解析 before/after 的文本块（段落、ATX/Setext 标题；排除脚注定义与表格/代码/HTML 内部）；
2. 行级 diff（前缀/后缀 + 有上限的 LCS；超限按区域内行号配对，平手时优先匹配靠前的旧行）建立旧块 → 新块的血缘；
3. 旧块 ID 只在 token 仍存活时继承：拆分归第一段，合并保留最早的旧块 ID，粘贴带入的 ID 保留；
4. 新块按文档顺序去重：原有块/有血缘的块先占位，粘贴副本删除后出现的那个；
5. 把修正表达为**按行拆分的多个 change**（不是整段替换），与原始 `tr.changes` 合成一次提交；保留 `time / userEvent / addToHistory / remote / isolateHistory` 与 effects；
6. 光标按修正 change 映射；合并时用前块正文作 caret hint；落在 ID 之后/内部时夹回正文末尾。

受控键位：普通段落/ATX 标题的 Enter 写入块分隔（`\n\n`，并吃掉拆分点两侧空白）；块首 Backspace 删除块分隔、合并两段。列表/引用/代码委托 `@codemirror/lang-markdown` 的 `insertNewlineContinueMarkup` / `deleteMarkupBackward`。程序化换文（外部载入）带 `programmaticEdit` 注解且 `addToHistory=false`，跳过仲裁；IME 组合态暂不重写（S6 收口）。

### 4.4 编辑器：源码模式

- 实现 `editor.toggleSource`；源码模式只改变装饰，不改文档；
- 徽记在源码模式显示原文，普通模式显示等宽描边徽记；
- 切换不产生保存事件。

实现：内核命令返回宿主意图 `{action:"toggleSource"}`；`App.tsx` 切换 `sourceMode` state，经 `Compartment` 重配 `sourceMode` facet。普通模式把 ID 替换为 `BlockIdBadge`，源码模式用 `cm-block-id-source` 标记原文；两者都保留 `atomicRanges`。切换不触碰文档，`onChange` 不触发。当前 Markdown 语法标记本就未被隐藏（语法显隐属后续打磨），因此源码模式“完整标记可见”成立。

### 4.5 测试

- Rust：parser inline/trailer、Setext、重复/非法、ordinal 重排、freeze 幂等、ID 查询；
- 前端：纯函数 + 真实 CM6 事务测试（Enter/Backspace/粘贴/删除/撤销/多行）；
- 语料：`tests/corpus/block-ids.md` 与 `tests/corpus/block-id-transactions.json`（30 个事务用例，Rust 与 TS 共用）；
- 手动：真实应用打开含 ID 文档，切换源码模式，拆分/合并后保存重开（`scripts/accept-s0.sh`，E1）。

## 5. 接口与数据

- 只读：`block_get(doc, address)`、`block_get_by_id(id)`；
- 命令：`editor.toggleSource`（公共，M1a）；
- 现有 `block.freeze` 仍为内部命令；本步不接 UI，宿主面板继续过滤；
- schema：**v2，不新增表**；`blocks` 的 ID 列保持现状；
- 事件：本步不新增；块变化仍由 `doc.changed` 失效，订阅者回查。

## 6. 测试清单

### Rust

1. inline 标题/段落/列表/引用 ID 与偏移；
2. 围栏代码/表格/HTML/脚注 trailer；
3. trailer 移除后 ordinal 连续；
4. 非法、无空格、重复 ID 不成为 effective ID；
5. freeze 幂等；文本块 `/^id`、非文本块 trailer；
6. `block_get` 按地址与 ID 返回一致；
7. schema v2 损坏/不匹配可重建。

### 前端

1. 徽记隐藏 ID、原子区间阻止光标进入；
2. Enter 拆分前块保留 ID；
3. Backspace 合并保留前块、删除后块；
4. 粘贴换行、删除换行、撤销、多行替换后 ID 规则；
5. 源码模式切换不写入。

### 手动

- 打开带 ID 文档 → 切换源码 → 拆分 → 合并 → 保存 → 重开；
- 外部删除 ID → 索引不再把它当有效 ID，不自动补写。

**结果（2026-11-28）**：Rust 1–7 与前端 1–5 全部有自动化用例；手动两项由 `scripts/accept-s0.sh`（E1）执行——切换源码、拆分、合并、保存、重开，重开后 `block_get("#1/¶3")` 返回合并块的 `d4e5f`；外部删 ID 由 `index::external_id_removal_is_not_repaired` 覆盖。

## 7. 验收与演示

**DoD**：

1. R1 无头事务语料全绿；
2. 拆分保留前块 ID；合并保留前块 ID、删除后块 ID；
3. 冻结幂等且全库唯一；重复/非法 ID 永不 effective；
4. 光标不能进入 ID；源码模式可见；
5. 除显式 `block.freeze` 外不改写文件；
6. `block_get` 查询与索引一致。

| DoD | 证据 |
|---|---|
| 1 | `tests/corpus/block-id-transactions.json`（30 例）由 `blockIds.test.ts` 执行、由 `corpus.rs` 校验预期输出可被 Rust parser 解析 |
| 2 | 语料 + `blockIds.test.ts`（Enter/Backspace/撤销/粘贴/跨行删除）+ E1 磁盘校验 `m1a-s0-r1-disk.txt` |
| 3 | `freeze_block_is_idempotent_and_writes_valid_inline_id`、`block_ids_are_indexed_and_duplicates_demoted_then_restored`、`block_get_reports_not_found_and_duplicates_are_never_effective` |
| 4 | `blockIds.test.ts` 的 atomicRanges/源码模式用例；`m1a-s0-normal.png` / `m1a-s0-source.png`（E1） |
| 5 | `external_id_removal_is_not_repaired`、`rebuild_does_not_write_vault_files`；编辑器只经 `doc.save` 落盘，ID 层无额外写入路径 |
| 6 | `block_get_by_address_and_id_agree`、`block_queries_read_index_and_validate_addressing`；E1 `block_get` marker（地址 #1/¶1 与重开后 #1/¶3） |

**演示**：打开含 ID 文档 → 源码模式看到 `^id` → 拆分/合并 → 保存重开 → ID 位置符合规则。

**证据**：Rust/CM6 测试；`docs/m1a/evidence/m1a-s0-r1.jsonl`；设计屏 2 截图。

## 8. 风险与回退

- **R1 结论（2026-11-28）**：全量文本变化仲裁成立，**不启用** [architecture §9](../../architecture.md) 的“段落级 ID 全域”回退；S1 可直接依赖块身份。判定依据：30 例无头事务语料、真实 CM6 事务测试（Enter/Backspace/撤销/重做/粘贴/跨行删除）、E1 拆分/合并/重开磁盘校验。
- **块分隔的交互决定**：Markdown 的单个换行是软换行，不构成块边界。为保证“Enter 拆分”与 spec §2.3 一致，普通段落/ATX 标题的 Enter 写入空行分隔，块首 Backspace 删除分隔；列表/引用/代码交给 Markdown 命令。该规则已登记 spec v0.14 §3.1，只影响编辑手感，不改变数据模型。
- **已知边界**：
  - 引用段落内的 Enter 仍是软换行（要拆成两个引用段需空引用行）；S6 的 IME/结构硬化再评估是否接管。
  - 非文本块（代码/表格/HTML/脚注/公式）的 trailer ID 在普通模式仍以原文显示；trailer 徽记不在 S0/S2 已实现范围，和语法显隐一起归 M4 编辑器打磨（S6 不做）。
  - Lezer 与 comrak 对 loose list item 的段落切分不完全一致（编辑器按段落节点，Rust 按整项分段）；列表项内多段落的行内 ID 在块 UI 接线前不承诺。
  - 普通模式的 Markdown 语法标记显隐（`#`、`**`、链接语法等）仍是 M0 现状，S0 未扩大范围；因此源码模式与普通模式在非 ID 标记上当前相同。该差异不影响 ID 契约，归后续编辑器打磨（M4）。
- **CM6 事务改写**：未使用全量替换；`transactionFilter` 返回按行拆分的合成 change，并搬运核心 annotations/effects。若未来出现无法保留的自定义注解，在扩展侧登记。
- **语料漂移**：Rust parser 与 CM6 共用 `tests/corpus/`，任何语义变化先改语料。
- **重复 ID**：只降级 effective ID，不改写文件；用户需自行修复文本。

## 9. 交付物

- `crates/iris-core/src/parser.rs`、`index.rs`、`session.rs`、`commands.rs`（仅收口所需）
- `src/editor/blockIds.ts`、`DocEditor.tsx`、`src/App.tsx`
- `src-tauri/src/ipc.rs`、`main.rs`（`block_get` / `block_get_by_id`）
- `tests/corpus/block-id-transactions.json` 新事务语料 + `crates/iris-core/tests/corpus.rs` 共享校验
- `docs/m1a/evidence/m1a-s0-r1.jsonl`、`m1a-s0-r1-disk.txt`、`m1a-s0-r1-perf.txt`
- 设计屏 2 的普通/源码模式截图（`m1a-s0-normal.png` / `m1a-s0-source.png`）
- `scripts/accept-s0.sh`（可复跑的真实应用验收）

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计屏 | `docs/design/mockups/2-editor.html`（徽记、页边槽） |
| 普通模式 | `docs/m1a/evidence/m1a-s0-normal.png`（E1，真实应用） |
| 源码模式 | `docs/m1a/evidence/m1a-s0-source.png`（E1，真实应用） |
| marker | `docs/m1a/evidence/m1a-s0-r1.jsonl`（两次启动：编辑 + 重开） |
| 磁盘校验 | `docs/m1a/evidence/m1a-s0-r1-disk.txt`（拆分/合并后的 od，重开后 #1/¶3 = d4e5f） |
| 性能 | `docs/m1a/evidence/m1a-s0-r1-perf.txt`：30k 保存 p50 10.1ms / p95 14.1ms；GUI 击键 P95 18ms |
