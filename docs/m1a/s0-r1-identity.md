# S0 · R1 身份收口

> 所属：M1a · 依赖：M0 S0–S5 · 规模：S（1–2 天） · 状态：进行中（2026-11-28；R1 初版已实现，收口未完成）
>
> 契约依据：[spec §2.3 / §3.1](../spec.md)、[commands](../commands.md)、[architecture §2 / §9](../architecture.md)
> 设计依据：[2 · 编辑器](../design/mockups/2-editor.html)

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

### 4.2 内核：块查询

- 新增只读查询（按现有 IPC 风格）：
  - `block_get(doc, address)`；
  - `block_get_by_id(id)`；
  - 返回 `{doc, address, block_id, kind, start/end byte/utf16, text}`；
- 查询只读索引；索引不可用时明确 `INDEX_UNAVAILABLE`；
- 不把块查询注册为命令（只读接口直连）。

### 4.3 编辑器：全量仲裁

- `reconcileAfterEdit` 目前只有纯函数与 Enter/Backspace keymap；本步必须覆盖：
  - 粘贴含换行的文本；
  - 删除换行；
  - 撤销/重做；
  - 多行替换；
- 优先用 CM6 `transactionFilter` 或受控 update 事务；不得用“全量替换 + 光标跳尾”的实现；
- 必须保留撤销栈语义；程序化换文不触发仲裁；
- 光标不能进入 ID；源码模式显示 `^id` 原文。

### 4.4 编辑器：源码模式

- 实现 `editor.toggleSource`；源码模式只改变装饰，不改文档；
- 徽记在源码模式显示原文，普通模式显示等宽描边徽记；
- 切换不产生保存事件。

### 4.5 测试

- Rust：parser inline/trailer、重复/非法、ordinal 重排、freeze 幂等、ID 查询；
- 前端：纯函数 + 真实 CM6 事务测试（Enter/Backspace/粘贴/删除/撤销/多行）；
- 语料：`tests/corpus/block-ids.md` 与 shared corpus；
- 手动：真实应用打开含 ID 文档，切换源码模式，拆分/合并后保存重开。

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

## 7. 验收与演示

**DoD**：

1. R1 无头事务语料全绿；
2. 拆分保留前块 ID；合并保留前块 ID、删除后块 ID；
3. 冻结幂等且全库唯一；重复/非法 ID 永不 effective；
4. 光标不能进入 ID；源码模式可见；
5. 除显式 `block.freeze` 外不改写文件；
6. `block_get` 查询与索引一致。

**演示**：打开含 ID 文档 → 源码模式看到 `^id` → 拆分/合并 → 保存重开 → ID 位置符合规则。

**证据**：Rust/CM6 测试；`docs/m1a/evidence/m1a-s0-r1.jsonl`；设计屏 2 截图。

## 8. 风险与回退

- **R1 仲裁不成立**：若全量文本变化无法可靠仲裁，按 [architecture §9](../architecture.md) 回退“段落级 ID 全域”；在本文档记录日期、影响面与迁移策略，不进入 S1。
- **CM6 事务改写**：禁止全量替换；若 `transactionFilter` 不可行，改用受控 keymap + 明确的输入路径，并在文档列出未覆盖路径。
- **语料漂移**：Rust parser 与 CM6 共用 `tests/corpus/`，任何语义变化先改语料。
- **重复 ID**：只降级 effective ID，不改写文件；用户需自行修复文本。

## 9. 交付物

- `crates/iris-core/src/parser.rs`、`index.rs`、`session.rs`、`commands.rs`（仅收口所需）
- `src/editor/blockIds.ts`、`DocEditor.tsx`
- `tests/corpus/` 新事务语料
- `docs/m1a/evidence/m1a-s0-r1.jsonl`
- 设计屏 2 的普通/源码模式截图

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计屏 | `docs/design/mockups/2-editor.html`（徽记、页边槽） |
| 普通模式 | `docs/m1a/evidence/` 截图（实现后补） |
| 源码模式 | 同上 |
| marker | `m1a-s0-r1.jsonl` |
| 性能 | 30k 保存 p50/p95；不设旧值回归比较 |
