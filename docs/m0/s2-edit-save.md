# S2 · 编辑与写入闸门

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 所属：M0 · 依赖：S1 · 规模：2–3 天 · 状态：已完成（2026-11-26；自动验证通过，证据见 [s2-evidence.md](s2-evidence.md)；人工矩阵 1–10 全部通过）
>
> 契约依据：[spec §2.3 / §3.1 / §3.4 / I7–I9](../spec.md)、[commands](../commands.md)

## 1. 目标

把只读视图变成可编辑文档，并让所有写入经过唯一的原子写入闸门：带 `actor`、带 `expectedHash`、冲突显式失败。S2 结束时，应用可以连续几天写纯文本笔记而不丢数据。

## 2. 范围

### 做

- CM6 可编辑 + 自动保存 + ⌘S
- 原子写入（临时文件 + fsync + rename）
- 写入冲突检测与三选一处理
- 新建文档
- 关闭窗口前冲刷未保存内容
- kill -9 崩溃测试
- 中文输入法基础验收

### 不做

- 块 ID、链接、反链（M1）
- 索引与监听（S3）
- 撤销跨文件操作、单步属性撤销（无属性）
- 多标签、多窗口

## 3. 前置条件

- S1 的 `doc_read` 与 `VaultInfo`
- 设计 token 已可用
- `blake3` 已在 S1 引入

## 4. 施工步骤

### 4.1 内核：写入闸门

新增 `write.rs`：

```text
write_doc(root, rel_path, content, expected_hash: Option<&str>, actor: Actor) -> WriteResult
// Some(h) = 当前内容必须等于 h，否则冲突
// None   = 目标必须不存在（仅供 doc.create）
WriteResult { hash, mtime_ms }
```

算法：

1. `validate_rel_path`，解析后必须位于 vault 内。
2. 读取当前文件算 hash（不存在则为空）。
3. `Some(h)` 与当前不一致 → `WRITE_CONFLICT { currentHash }`；`None` 且文件存在 → `DOC_EXISTS`。
4. 写临时文件 `.iris/tmp/<uuid>`（与 vault 同卷）。
5. `file.sync_all()`；Unix 上尽力 `sync_all` 父目录。
6. `fs::rename(temp, target)`。
7. 返回新 hash 与 mtime；任何失败删除临时文件。

写入策略：

- 编码：UTF-8，无 BOM。
- 行尾：写回 S1 记录的原始行尾（LF / CRLF）；混合行尾归一为 LF；新建文件 LF。
- `actor` 取值：`editor`（编辑保存）、`user`（显式命令，如新建）。
- 崩溃恢复：`open_vault` 时清理 `.iris/tmp/` 中超过 1 小时的文件；不触碰 `.md`。

新建 `doc.create { folder, name, content? }`：

- 校验名称：NFC、非空、不含 `<>:"/\|?*`、非 Windows 保留名、不以 `.` 开头、自动补 `.md`。
- 同目录大小写不敏感重名拒绝；文件已存在拒绝。
- 空内容写入，`actor = user`。

### 4.2 内核：IPC

- `command_execute` 分发 `doc.save { path, content, expectedHash }`、`doc.create { folder, name, content? }`。
- `doc.save` 的 `expectedHash` **必填**；`doc.create` 不接受 `expectedHash`，语义是 must-not-exist。
- 错误码：`WRITE_CONFLICT`（details 带 `currentHash`）、`NOT_FOUND`、`INVALID_NAME`、`DOC_EXISTS`、`INVALID_PATH`、`IO`；由 `CoreError` 在 ipc 层统一映射。
- 读接口继续用 `doc_read`；保存成功后前端用返回的 hash 更新基线。

### 4.3 外壳：编辑器与自动保存

- CM6：可编辑、`markdown()`、默认历史、`⌘S` 保存、`⌘Z/⌘⇧Z`。
- 文档状态：`{ relPath, baselineHash, dirty, saving, conflict }`。
- 自动保存：内容变化后 500ms 触发；失焦立即触发；`⌘S` 立即触发。
- 串行化：同一文档同时最多一个保存在途；保存期间的新变化合并为「再存一次」。
- 保存成功：更新 `baselineHash`，状态 `已保存 HH:mm:ss`。
- 保存失败：保留 dirty，状态显示错误。

### 4.4 外壳：冲突处理

`WRITE_CONFLICT` 时弹三选一：

1. **重新载入**：丢弃缓冲区，`doc_read` 重载。
2. **覆盖**：读取当前文件 hash，再用该 hash 作为 `expectedHash` 写入（把覆盖变成一次合法的条件写入）。
3. **另存副本**：在同目录创建 `<名> (冲突 <时间>).md`，成功后提示路径。

冲突期间编辑器只读，避免继续堆积未保存改动。

### 4.5 外壳：关闭与新建

- `getCurrentWindow().onCloseRequested`：若有 dirty 文档，先保存；失败则弹确认（仍要关闭 / 取消）。
- ⌘N：在当前选中文件夹（无则 vault 根）新建 `未命名.md`，重名自动加序号，创建后聚焦标题区（M0 只聚焦正文）。
- 树在创建后局部刷新（不重扫全库）。

### 4.6 崩溃测试

- `crates/iris-core/examples/write_loop.rs`：循环写入固定内容，每轮 1MB。
- `scripts/crash-write.sh`：启动 example，随机 50–500ms 后 `kill -9`，重复 50 次；每次校验目标文件可解析、内容和上一次成功写入一致、无残留临时文件。
- 手动：应用内连续输入时 `kill -9`，重开后文件可读。

## 5. 接口与数据

```text
doc.save { path, content, expectedHash }   // expectedHash 必填
→ { hash, mtime_ms }
doc.create { folder, name, content? }
→ { rel_path, hash, mtime_ms }
```

错误：

```json
{ "code": "WRITE_CONFLICT", "message": "文件已在外部修改", "details": { "currentHash": "…" } }
```

## 6. 测试清单

Rust：

1. 原子写：写入过程模拟 rename 失败，原文件不变、临时文件被清理。
2. 冲突：expectedHash 不匹配返回 `WRITE_CONFLICT`，不写盘。
3. 强制覆盖路径：显式用当前 hash 写入成功。
4. 名称校验：非法字符、保留名、大小写重名、已存在。
5. 临时文件清理：超过 1 小时的被删，新的保留。
6. 1MB 写入 100 次无损坏。
7. 新建语义：`None` 且目标存在返回 `DOC_EXISTS`，不覆盖。
8. 行尾保持：CRLF 文件保存后仍为 CRLF；新建为 LF；混合归一为 LF。

前端：

- 自动保存防抖与串行化（Vitest，模拟时钟）。
- 冲突对话框三分支。
- 关闭前冲刷。

手动：

- 中文输入法连续输入 10 分钟，组合态撤销正常。
- 外部编辑器改文件 → 应用内保存 → 冲突对话框 → 三个分支各走一次。
- `kill -9` 应用后重开，文件完整。

## 7. 验收与演示

**DoD**：

1. 编辑中文、退出、重开，内容不丢；
2. 50 次 kill -9 注入，无半截文件、无残留临时文件；
3. 冲突三分支全部可用；
4. 新建文档名称校验符合 spec §2.9；
5. 保存后 `mtime` 与 hash 一致。

**演示**：新建文档 → 写一段中文 → 外部改同一文件 → 应用内保存 → 冲突 → 重新载入 → 再保存 → 退出重开。

## 8. 风险与回退

- **自动保存与输入法打架**：保存只在 500ms 空闲后触发；组合中不保存（`isComposing`）。
- **fsync 慢**：本机实测；若单次保存 > 50ms，记录并评估去掉目录 fsync（文件 fsync 保留）。
- **rename 跨卷失败**：`.iris/tmp/` 与 vault 同卷；若 vault 内存在挂载点导致跨卷，回退同目录临时文件并记录警告。
- **关闭冲刷竞态**：关闭进入只读态后仍允许一次保存完成；超时 2s 则弹确认。

## 9. 交付物

- `crates/iris-core/src/write.rs`
- `doc.save` / `doc.create` 命令与测试
- `src/editor/DocEditor.tsx`、`src/editor/autosave.ts`、`src/shell/ConflictDialog.tsx`
- `scripts/crash-write.sh` 与测试记录
