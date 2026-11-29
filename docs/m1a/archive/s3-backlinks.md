# S3 · 反链与悬空

> **归档说明（v0.2.1）**：本文是 M1a 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M1a · 依赖：S2 · 规模：M（2 天） · 状态：完成（2026-11-28）
>
> 契约依据：[spec §2.4 / §3.4](../../spec.md)、[commands](../../commands.md)
> 设计依据：[4 · 反链面板](../../design/mockups/4-backlinks.html)、[1 · 主壳](../../design/mockups/1-shell.html)

## 1. 目标

S3 结束时，打开一篇被引用的文档或块，右侧反链面板能显示所有来源、上下文快照与悬空状态；点击反链可回到来源位置。

## 2. 范围

### 做

- 反链查询：目标文档/目标块；
- 右侧面板：来源文档名、上下文摘录、朱砂/发丝线区分当前块；
- 悬空引用：快照文本 + “目标已删除”标记，不消失、可找回；
- `⌘⇧B` 打开/关闭反链；
- 点击反链跳转到来源文档/块；
- `links.changed`、`doc.changed` 驱动刷新；1 秒内更新；
- 空态、索引不可用态、窄屏收起。

### 不做

- 大纲（S4）；
- 嵌入渲染（S4）；
- 全局搜索（M1b）；
- 图谱视图。

## 3. 前置条件

- S2 命令与编辑器链接可用；
- S1 的 links 表与 `links.changed` 可用；
- 设计屏 4 已评审；右栏宽度/收起入口已确认（设计基线的面板收起项）；
- 反链查询是只读 IPC，不注册为命令。

## 4. 施工步骤

### 4.1 查询

- `backlinks_for(doc, blockId?)` 返回按来源文档分组的记录；
- 每条包含 source_doc/source_block、snapshot、status；
- 查询走索引；索引不可用返回 `INDEX_UNAVAILABLE`，不阻塞编辑。

### 4.2 面板

- 右栏与“大纲”共用容器，tab 切换；当前文档无引用时显示“还没有反向链接”；
- 悬空记录保留快照，显示“目标已删除”；
- 点击跳转：同文档滚动到块；跨文档 rekey 打开并定位；
- `⌘⇧B` 走命令/快捷键，不绕过 `executeCommand`。

### 4.3 刷新与失效

- 订阅 `links.changed`、`doc.changed`；只刷新面板，不打断编辑；
- 目标文档变化不刷新来源快照（快照是历史值）；
- 1 秒内可见更新。

## 5. 接口与数据

- 只读：`backlinks_for(doc, blockId?)`；
- UI 类型：`BacklinkGroup { sourceDoc, items: BacklinkItem[] }`；
- 事件：`links.changed`、`doc.changed`；
- 错误：索引不可用 → 空态 + 原因，不阻塞编辑。

## 6. 测试清单

### Rust

1. 目标文档/块的反链集合；
2. 悬空状态与快照保留；
3. 目标编辑不刷新快照；
4. 重建索引后反链一致；
5. 无链接返回空集合。

### 前端

1. 面板分组、悬空标记、空态；
2. `⌘⇧B` 开关；
3. 点击同文档/跨文档跳转；
4. `links.changed` 1 秒内刷新；
5. 窄屏右栏收起。

### 手动

- 20 条真实引用 → 打开目标 → 反链两端可见 → 点击回到来源 → 删除目标块 → 悬空快照保留。

## 7. 验收与演示

**DoD（全部通过，2026-11-28）**：

1. ≥20 条真实链接/反链往返：E1 基线 21 条（19 文档链接 + 1 块引用 + 1 悬空块引用），外部新增后 22 条；面板计数与索引一致；
2. 块引用反链定位到具体块：点击 `00-block.md` 条目后 `backlink_located` 记录 `doc=00-block.md, offset=9`，正好是 `#1/¶2` 段首；
3. 目标编辑不改历史快照：外部编辑 `target.md` 后，面板刷新前后 `items`（含 snapshot/status/target_block）逐条相等；
4. 悬空不丢快照：预置的 `target.md#^zzzzz` 持续显示“丢失块快照（目标已删除）· 悬空”；再删除目标块的 `^tgt01` 后，原本 ok 的 `00-block.md` 条目转 dangling，快照仍为“历史快照”；点击仍可回到来源；
5. 面板 1 秒内刷新且不打断编辑：外部新增链接后 `backlinks_loaded` 记录 `ms=122`（含 120ms 防抖），未触发 `doc.save`；
6. 设计屏 4 核心结构一致：右栏 240px、大纲/反链 tab、计数、来源分组、两行摘录、当前块朱砂左线、悬空灰标、空态与窄屏收起。

**演示**：打开目标文档 → 光标进入被引用块 → `⌘⇧B` → 当前块反链显示朱砂线、悬空条目保留快照 → 点击第一条反链跳到来源块 → 来源文档空态 → 外部新增链接后 122ms 刷新。

**证据**：

- `docs/m1a/evidence/m1a-s3-backlinks.jsonl`：真实应用 marker（面板开合、21/22 条加载、当前块、点击定位、122ms 刷新）；
- `docs/m1a/evidence/m1a-s3-panel.png`：完整窗口，当前块朱砂线与悬空条目；
- `docs/m1a/evidence/m1a-s3-panel-detail.png`：右栏特写；
- `docs/m1a/evidence/m1a-s3-narrow.png`：880px 窄屏右栏收起；
- `docs/m1a/evidence/m1a-s3-empty.png`：来源文档空态；
- `docs/m1a/evidence/m1a-s3-dangling.png`、`m1a-s3-dangling-detail.png`：删除目标块后，原块引用转悬空且快照保留；
- `docs/m1a/evidence/m1a-s3-disk.txt`：21→22 条、刷新耗时、定位偏移、快照不变；
- 可复跑：`bash scripts/accept-m1a-s3.sh`（需 `pnpm tauri build --debug --no-bundle`）。

## 8. 风险与回退

- 反链查询阻塞编辑 → 异步只读 IPC + 索引锁短持有；
- 悬空快照被误刷新 → 快照只来自 links 记录，不重新读取目标；
- 大文档面板卡顿 → 只渲染可见列表，必要时分组折叠；
- 索引不可用 → 面板显示原因，不阻塞编辑器。

## 9. 交付物

- 反链查询 IPC/类型
- `src/shell/` 反链面板
- `src/App.tsx` 接线、`⌘⇧B`
- 测试与证据
- 设计屏 4 实现截图

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计屏 | `docs/design/mockups/4-backlinks.html`、`1-shell.html` |
| marker | `m1a-s3-backlinks.jsonl` |
| 真实数据 | 22 篇真实 Markdown 文件的验收 vault（真实应用/磁盘/键鼠，非单测 fixture；本机未发现带 20+ 链接图的个人 dogfood vault） |
| 截图 | `m1a-s3-panel.png`（普通+悬空）、`m1a-s3-panel-detail.png`、`m1a-s3-narrow.png`、`m1a-s3-empty.png`、`m1a-s3-dangling.png` / `-detail.png` |
| 磁盘校验 | `m1a-s3-disk.txt`（21→22 条、刷新 122ms、定位 offset、快照一致） |
| 复跑脚本 | `scripts/accept-m1a-s3.sh` |
| 性能 | 22 条反链首屏加载 ms=3；事件刷新 122ms（含 120ms 防抖） |


## 11. 实施记录（2026-11-28）

### 11.1 查询与类型

- 复用 S1 只读 `backlinks_for(doc, blockId?)`，含悬空记录；未新增命令；
- 前端纯函数 `groupBacklinks` 按来源文档分组；`backlinkExcerpt` 把原始链接替换为朱砂内联引用并剥离块尾 ID；
- `isCurrentBlock` 只对 effective 目标块 ID 命中；`sourceTitle` 优先文档标题、缺失退回路径。

### 11.2 面板

- `src/shell/BacklinksPanel.tsx` + CSS module：大纲/反链 tab、收起、计数、分组、两行摘录、当前块朱砂左线、悬空 `悬空 · 目标已删除`、空态、索引错误态；
- 240px 右栏，样式只用「砚」token；≤900px 由 CSS 收起；
- 大纲 tab 在 S3 只保留占位，不实现 S4 功能。

### 11.3 宿主接线

- 新增内部命令 `panel.toggleBacklinks`（`Cmd+Shift+B`，Host intent `{action:"toggleBacklinks"}`）；快捷键与面板按钮都经 `executeCommand`；
- 面板打开/文档切换查一次反链；`links.changed`/`doc.changed`/`docs.changed`/`index.ready` 经 120ms 防抖刷新；
- 当前块：编辑器 `selectionSet/docChanged` → 120ms 防抖 → `block_at` → `currentBlockId`；
- 点击反链：`block_get(source_doc, source_block)` 取 `start_utf16` → 同文档直接 dispatch selection + `EditorView.scrollIntoView`；跨文档先 `selectDoc`，在 `onReady` 定位；失败保留来源文档并提示。

### 11.4 测试与证据

- Rust：S3 完成时 162 lib + 9 app + 2/10/1/8 集成，全部通过；Phase B/C 后 167 passed + 2 ignored lib；新增目标编辑快照不刷新、反链重建一致、命令 host intent 测试；
- 前端：S3 完成时 20 个文件 150 测试通过（连续 8 轮全绿）；Phase B/C 后 21 个文件 161 测试；含分组/摘录/悬空/空态/错误、`⌘⇧B`、1s 刷新、同/跨文档定位；
- E1：`scripts/accept-m1a-s3.sh` 在真实应用中以真实键盘/鼠标完成 21→22 条反链、悬空、空态、定位与 122ms 刷新。

## 12. 已知边界

- 大纲是 S4 范围；S3 的大纲 tab 只显示占位，避免提前承诺未实现内容。
- 当前块朱砂线只对 effective 块 ID 生效；文档级反链与无 ID 块保持发丝线。
- 面板当前一次性渲染全部反链（E1 为 22 条）；数百条以上的虚拟化留后续性能打磨。
- 摘录按第一条 `raw` 出现位置切分，CSS 两行截断；同一块内重复同一链接只高亮第一次。
- ≤900px 时右栏按设计稿 CSS 收起（E1 以 880px 截图验证）；面板状态仍保留，恢复宽屏后继续显示。
- 本机现有个人 vault 没有 Iris 链接图；E1 使用 22 篇真实 Markdown 的验收 vault，未改写个人文件。
