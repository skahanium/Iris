# v0.12.16 · 空白文档关闭即销毁（证据）

## 1. 问题

- `src/App.tsx` `createDoc`：点「+」/ ⌘N **立即** `doc.create`（名 `未命名` / `未命名 N`、content `""`），
  `crates/iris-core/src/write.rs` `create_doc` → `write_doc` 立刻落盘（0 字节文件）。
- `closeTab`：非活动标签只改 tab 状态；活动标签走 `flushBeforeNavigate` → `closeTabState` → `closeDoc()`，
  **全程不碰文件**。仓库里也没有任何清扫机制。
- 结果：无意义空白文件永久累积；退出后没有标签指向它们，只能在文件树里逐个找到。

## 2. 判定口径（长期主义，宁可留着也不误删）

| 判据 | 口径 | 理由 |
|---|---|---|
| 名称 | basename 匹配 `^未命名(?: \d+)?\.md$`，正则与 `untitledName` **同源同文件** | 命名方案改动时判定自动跟随，不会两处漂移 |
| 内容 | **磁盘**文本仅 ASCII 空白（空格 / 制表符 / CR / LF） | 与 `isBlockGapLine` 的 blank line 判据同口径；U+3000 / NBSP / BOM / 任何输入都算内容（Tab 缩进会写入 U+3000×2） |
| 时点 | 关闭时先走既有冲刷，再**读盘**判定 | 磁盘有内容（哪怕缓冲是空的）一律保留，不吞外部写入 |
| 销毁 | 复用既有 `doc.delete`（物理删除 + `expectedHash` 闸门 + 索引清理 + 事件） | 不新增命令面，契约面不变 |
| 失败 | 读盘 / 删除失败一律放行 | 关闭流程绝不因此阻塞 |

不选的两条：判定放内核（新命令面，且默认名是外壳命名口径，内核不该知道）；记录「自动创建来源」
（跨重启丢失，恰恰是最需要清理的场景）。

## 3. 实现

- `src/shell/blankDoc.ts`：`untitledName` / `UNTITLED_NAME_RE` / `isBlankText` / `isUntitledPath` /
  `isDiscardable` / `discardBlankDoc`（读盘 → 判定 → 删除，失败返回 false）。
- `src/App.tsx`：
  - `createDoc` 改用 `untitledName(n)`（与判定同源）；
  - `closeTab` 两条分支（活动 / 非活动）关闭后调用 `discardBlank`，销毁成功才刷新树与文档列表，
    并打 `testMarker("doc_discarded")`；
  - 关窗流程：存在默认名标签时 `preventDefault` → 既有 `saveBeforeClose` → best-effort 逐个销毁 →
    `finally` 保证一定 `close()`（退出流程因此变成异步，见 A74 之外的说明）。
- 不弹确认、不进回收站、无 toast。

## 4. 边界

- 已改名 → 保留（改名视为有内容）。
- 磁盘有内容 → 保留（不吞外部写入）。
- 保存失败 / 冲突 → 既有流程已阻止关闭，不销毁。
- 手动建的空 `未命名.md` → 同样销毁（按名字 + 内容无从区分来源；内容为空故无数据损失）→ A75。
- 有人链接到它 → 链接变悬空（既有悬空口径）。

## 5. 验证

- `src/shell/__tests__/blankDoc.test.ts` 12 条：命名同源（n 取 1..100 全部匹配）、名称边界、
  空白字符边界（U+3000 / NBSP / BOM / frontmatter / 只有 `^id`）、读盘失败、删除失败、非默认名不读盘。
- `src/__tests__/App.test.tsx` 3 条集成：默认名 + 磁盘空白 → `doc.delete`（带磁盘 hash 作闸门）；
  默认名但磁盘有内容 → 不删除；关闭有内容的标签 → 不删除。
- 全量前端单测：`Test Files 88 passed | 2 skipped`，`Tests 967 passed | 3 skipped`。
