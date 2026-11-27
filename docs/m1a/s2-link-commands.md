# S2 · 链接命令与编辑器

> 所属：M1a · 依赖：S1 · 规模：M（2–3 天） · 状态：未开始
>
> 契约依据：[spec §2.4 / §3.1 / §3.2](../spec.md)、[commands](../commands.md)
> 设计依据：[2 · 编辑器](../design/mockups/2-editor.html)

## 1. 目标

S2 结束时，用户可以在编辑器里插入标准链接/块引用、用 `[[` 搜索目标、复制块链接、冻结当前块；落盘仍然是普通 Markdown，不产生 wikilink。

## 2. 范围

### 做

- `link.insert`：插入文档链接或块引用；首次引用触发 `block.freeze`；
- `block.copyLink`：复制标准块引用；
- `block.freeze` 接编辑器块选择（当前命令层已有，UI 未接）；
- `[[` 触发目标补全，输出标准 Markdown；
- 链接显示层隐藏路径，只显示链接文字；源码模式显示完整语法；
- 块徽记悬停/点击可复制链接；
- 编辑器内不跨块写入；跨文件写入只经 `block.freeze`。

### 不做

- 反链面板、大纲（S3/S4）；
- 嵌入渲染（S4）；
- rename/move/改链（M1b）；
- 属性面板、全文搜索（M1b）。

## 3. 前置条件

- S1 links 数据可用；`block_get`/`block_get_by_id` 可用；
- 设计屏 2 已评审；`[[` 面板样式沿用 QuickOpen 语言但不改变 ⌘P；
- 命令目录已登记 `link.insert`、`block.copyLink`、`block.freeze`；
- 插件边界规则：UI 不直接 `invoke(`，只走 `src/ipc/`。

## 4. 施工步骤

### 4.1 命令层

- 注册 `link.insert`、`block.copyLink`；参数：
  - `link.insert { targetDoc, targetBlock?, text? }`；
  - `block.copyLink { doc, blockId }` 返回标准链接字符串；
- `block.freeze` UI 需要当前块地址：由 S0 的 block 查询或编辑器光标块提供；
- 插入/复制只返回数据或意图，不直接写文件；写入仍由编辑器保存或 `block.freeze` 完成。

### 4.2 `[[` 补全

- 在 CM6 中检测 `[[` 触发补全；
- 候选来自索引文档列表与块查询；支持标题/文档名/块快照；
- 选中后输出：
  - 文档链接：`[显示文本](相对路径.md)`；
  - 块引用：`[快照](doc.md#^id)` 或同文档 `#^id`；
- 禁止落盘 `[[...]]`；
- 组合输入（IME）不误触发补全。

### 4.3 显示层

- 链接节点渲染为显示文字；路径隐藏；源码模式完整显示；
- 块引用显示快照 + 目标标记；悬空显示快照 + “目标已删除”；
- 徽记（`^id`）可点击/悬停复制标准链接；
- 不改变文档字节，装饰只是视图。

### 4.4 写入边界

- 链接插入只改当前编辑事务；不跨块重写；
- `block.freeze` 是唯一跨块写路径，必须走 `write_doc(expectedHash)`；
- 任何失败保留原文档，不产生半截写入。

## 5. 接口与数据

- 命令：`link.insert`、`block.copyLink`、`block.freeze`（内部）；
- 只读：文档/块查询；`[[` 候选查询；
- 返回：标准链接字符串、快照、目标状态；
- 错误：目标不存在 → 仍可生成快照 + dangling；路径非法 → `INVALID_PATH`；
- 事件：`doc.changed`（保存后）、`links.changed`（S1 已有）。

## 6. 测试清单

### Rust

1. `link.insert` 生成标准 doc/block 链接；
2. 首次引用触发 freeze，返回 ID 与快照；
3. `block.copyLink` 格式与 spec §2.4 一致；
4. 非法目标/路径错误码；
5. 写入失败不产生半截文件。

### 前端

1. `[[` 触发、过滤、选择、IME 组合态不误触；
2. 落盘无 `[[`；
3. 链接显示隐藏路径；源码模式可见；
4. 徽记复制链接；
5. 命令面板出现“插入链接/复制块链接”，不出现无参假入口。

### 手动

- 从文献块首次引用 → 自动冻结 → 自己笔记插入块引用 → 保存重开 → 链接仍有效；
- 在代码块内输入 `[[` 不触发补全。

## 7. 验收与演示

**DoD**：

1. 文档链接/块引用落盘为标准 Markdown；
2. `[[` 不落盘 wikilink；
3. 首次引用冻结且全库唯一；
4. 复制链接可用，格式正确；
5. 写入不跨块，不产生半截文件；
6. 命令目录与面板一致。

**演示**：打开文献笔记 → 选中块 → 复制/插入块引用 → 在自己的笔记中显示快照 → 保存重开 → 链接仍指向该块。

**证据**：`docs/m1a/evidence/m1a-s2-commands.jsonl`、命令单测、CM6 测试、设计屏 2 截图。

## 8. 风险与回退

- **补全与 IME 冲突**：组合态一律忽略快捷键；沿用 M0 的 IME 守卫。
- **链接写入越界**：只允许当前编辑事务；跨块只走 freeze。
- **路径转义**：链接目标必须经路径校验；失败不写盘。
- **`[[` 落盘**：在序列化/保存前断言不存在 `[[`；违者测试失败。
- **命令假入口**：未接 UI 的命令不注册；已注册命令必须有宿主处理。

## 9. 交付物

- `crates/iris-core/src/commands.rs`（link/copyLink 命令）
- `src/editor/` 补全、链接装饰、徽记操作
- `src/App.tsx` 命令分发
- `src/shell/` 必要的补全面板样式（复用 QuickOpen 语言）
- 测试与 fixture
- `docs/m1a/evidence/m1a-s2-commands.jsonl`

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计屏 | `docs/design/mockups/2-editor.html` |
| 补全样式 | 复用 `3-quickopen` 的浮层语言，不改变 ⌘P |
| marker | `m1a-s2-commands.jsonl` |
| 截图 | 编辑器插入/复制块链接（实现后补） |
| 边界 | `check-boundaries.sh`；无 `invoke(` 越界 |
