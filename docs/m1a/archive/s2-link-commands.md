# S2 · 链接命令与编辑器

> **归档说明（v0.2.1）**：本文是 M1a 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M1a · 依赖：S1 · 规模：M（2–3 天） · 状态：完成（2026-11-28）
>
> 契约依据：[spec §2.4 / §3.1 / §3.2](../../spec.md)、[commands](../../commands.md)
> 设计依据：[2 · 编辑器](../../design/mockups/2-editor.html)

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
  - `link.insert { sourceDoc, targetDoc, targetBlock?, text? }`；
    `targetBlock` 可为 effective ID、`^id`、`#^id` 或块地址 `#h/¶o`；地址走 `block.freeze`，首次引用写入 ID；
  - `block.copyLink { doc, blockId, sourceDoc? }` 返回标准链接字符串；`sourceDoc` 用于同文档/相对路径，缺省为 `doc`；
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

**DoD（全部通过，2026-11-28）**：

1. 文档链接/块引用落盘为标准 Markdown；E1 磁盘 `note.md` 为 `[lit](lit.md)` 与 `[关键段落](lit.md#^l1t1t)`；
2. `[[` 不落盘 wikilink：瞬态输入先经内容过滤再进入 SaveCoordinator；前置正文照常标脏/保存，E1 磁盘无 `[[`；
3. 首次引用块地址经 `block.freeze` 写入全库唯一 ID；E1 将 `未冻结段落` 冻结为 `^a7u98`（每次运行随机），`block.freeze` marker 与磁盘一致；
4. `block.copyLink` 与徽记点击均复制标准块引用；E1 点击徽记后剪贴板为 `[未冻结段落](#^a7u98)`；
5. 链接插入只产生当前编辑事务；跨文件写入仅 `block.freeze`；保存失败保留原文；
6. 命令目录、内核注册与面板一致：面板列出 11 条可用命令，含插入链接/复制块链接/冻结块身份。

**演示**：打开文献笔记 → 光标移入未冻结段落 → 「冻结块身份」→ 徽记点击复制 → 打开自己笔记 → 「插入链接」→ `[[` 选择文献/块候选 → Enter 接受 → 普通模式只显示链接文字 → 源码模式显示完整语法 → 保存后磁盘为标准 Markdown。

**证据**：

- `docs/m1a/evidence/m1a-s2-commands.jsonl`：真实应用 marker（候选、链接变更、冻结、徽记复制、源码切换）；
- `docs/m1a/evidence/m1a-s2-completion.png`、`m1a-s2-completion-block.png`：`[[` 文档/块候选；
- `docs/m1a/evidence/m1a-s2-normal.png`、`m1a-s2-source.png`：链接显示两态；
- `docs/m1a/evidence/m1a-s2-frozen.png`：冻结徽记与 toast；
- `docs/m1a/evidence/m1a-s2-disk.txt`：磁盘/剪贴板校验；
- 可复跑：`bash scripts/accept-s2.sh`（需 `pnpm tauri build --debug --no-bundle`）。

## 8. 风险与回退

- **补全与 IME 冲突**：组合态一律忽略快捷键；沿用 M0 的 IME 守卫。
- **链接写入越界**：只允许当前编辑事务；跨块只走 freeze。
- **路径转义**：链接目标必须经路径校验；失败不写盘。
- **`[[` 落盘**：补全中的 `[[查询` 在序列化前剥离；保存器只接收可落盘文本，前置正文不丢失，E1 校验磁盘无 wikilink。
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
| 截图 | `m1a-s2-completion*.png`、`m1a-s2-normal.png`、`m1a-s2-source.png`、`m1a-s2-frozen.png` |
| 磁盘校验 | `m1a-s2-disk.txt`（含 note/lit 全文、冻结 ID、剪贴板） |
| 复跑脚本 | `scripts/accept-s2.sh` |
| 边界 | `check-boundaries.sh`；无 `invoke(` 越界 |

## 11. 实施记录（2026-11-28）

### 11.1 内核与 IPC

- `resolver`：`relative_link_path`、`format_doc_link`、`format_block_link`、`block_snapshot`（40 Unicode 标量、去块级标记、字素簇不拆）；
- `index`：`block_at`（UTF-16 光标块；文末换行/块间空行回退前一块）、`doc_exists`、`link_candidates`（文档 + effective 块，limit 1..50）；
- `session` 与 Tauri IPC：`block_at`、`link_candidates` 只读接口；
- `commands`：`link.insert`、`block.copyLink`；`block.freeze` 复用唯一写路径；Path 校验拒绝反斜杠与逃逸。

### 11.2 编辑器

- `linkDisplayExtension`：Lezer `Link` 节点；普通模式隐藏 `[` 与 `](path)`，文字保留 `.cm-link-text`；源码模式无装饰；隐藏区进入 atomicRanges；
- `linkCompletion`：`[[` 触发、代码区排除、IME compositionend 补触发；选中经 `link.insert` 落标准 Markdown；查询失败保留原文；
- `blockIdExtension`：徽记 mousedown 复制；补全 active 时 Enter/Backspace 让路给 autocomplete；
- 保存边界：编辑器缓冲保留未完成的 `[[查询`；保存前由 `sanitizeTransientWikilinks` 剥离（代码区除外）再进入 SaveCoordinator，因此前置正文仍会标脏/保存；代码区内的 `[[` 原样保存。
- 悬空：`links_for_source` 的 dangling raw 经 facet 注入 `linkDisplay`，正文显示快照 + “目标已删除”；`links.changed` 后重查。

### 11.3 宿主

- `block.freeze` 接光标块：先保存 → `block_at` → freeze → 重载文档 → toast/marker；
- 徽记点击与命令面板 `block.copyLink` 共用复制路径，`navigator.clipboard` 失败回退 `execCommand`；
- 命令面板“插入链接”写入 `[[` 并打开补全；测试环境新增 `palette_opened`、`cursor_block`、`link_candidates` marker。

### 11.4 测试与证据

- Rust：S2 完成时 160 lib；Phase B/C 后 167 passed + 2 ignored lib（新增 trailer/embed/旧目标/冲突冻结/freeze 语料），集成测试维持 9 app + 2/10/1/8；clippy `-D warnings` 通过；
- 前端：S2 完成时 18 个文件 135 测试；Phase B/C 后 21 个文件 161 测试（新增 sanitizer、瞬态保存/导航、悬空正文、Enter 选区、IME 终态）；Phase D 后 21 个文件 166 测试 + 1 手动 perf（sanitize 嵌套/代码区闭合符边界、选区夹回）；
- E1：`scripts/accept-s2.sh` 在真实应用中以命令面板/`[[` 补全/真实鼠标点击徽记完成，磁盘与剪贴板校验见证据；Phase A 另以 `scripts/accept-phase-a.sh` 验证瞬态保存、math trailer 与 embed。

## 12. 已知边界

- 普通模式目前只隐藏链接语法（路径/方括号），标题、强调、表格等标记仍可见；语法显隐与 trailer 徽记归 M4 编辑器打磨（S6 不做，见 roadmap M4 范围）。
- 独占一段的块引用按 spec §2.4 视为隐式嵌入（索引 `kind=embed`）；这是链接语义，不是 wikilink。
- `block_at` 对文末单个换行与块间空行回退前一块；文末连续多个空行时仍需把光标放进段落内。
- 徽记复制按 S2 契约输出同文档 `[快照](#^id)`；跨文档粘贴需要目标上下文，后续“复制为…”菜单再提供。
- 中文输入法可能把自动键入的 `[[` 转为全角并截获 Enter/Escape；这是输入法行为。手动使用请在英文输入源下键入，或走命令面板“插入链接”；E1 脚本用固定窗口 + CGEvent 点击以避开 IME。
