# S4 · 大纲、块引用与嵌入

> **归档说明（v0.2.1）**：本文是 M1a 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M1a · 依赖：S3 · 规模：M（2–3 天） · 状态：完成（2026-11-29）
>
> 契约依据：[spec §2.3 / §2.4 / §3.1 / §3.4](../../spec.md)
> 设计依据：[1 · 主壳](../../design/mockups/1-shell.html)、[2 · 编辑器](../../design/mockups/2-editor.html)

## 1. 目标

S4 结束时，侧栏能按标题层级显示大纲并定位；正文中的链接显示为可读文字，块引用有目标快照/来源提示，独占段落嵌入只读渲染；缺失目标退化为快照，不写入文件。

## 2. 范围

### 做

- 索引 heading 生成大纲（标题层级、文本、heading_index、块地址）；
- 侧栏 `文件树 / 大纲 / 反链` 切换；
- 点击大纲滚动到准确块偏移；当前标题高亮；
- 块引用悬停卡：目标文档/块、快照、来源；
- 独占段落链接的只读嵌入渲染；`{.embed}` 支持；
- 缺失目标/缺失附件退化为占位或快照；
- 只读实现，不产生跨文件写入。

### 不做

- 所见即所得的全部标记显隐（M4 打磨）；
- 表格/公式/Mermaid 组件（M3）；
- 属性面板（M1b）；
- 反向编辑嵌入内容。

## 3. 前置条件

- S3 反链与查询可用；
- 索引 blocks 偏移与 CM6 UTF-16 坐标一致（M0 已验证）；
- 设计屏 1/2 已评审；页边槽/嵌入样式以设计稿为准；
- 30k 文档性能基线可用。

## 4. 施工步骤

### 4.1 大纲数据

- 从 blocks 读取 heading；层级用 `level`，顺序用 heading_index；
- 返回 `{level, text, blockId?, address, startUtf16}`；
- 文档无标题时显示“这篇文档还没有标题”；
- 大纲与文档同源，不做第二份解析。

### 4.2 侧栏

- 文件树/大纲/反链同一容器切换；切换不改变当前文档；
- 点击滚动：同文档 `EditorView` reveal，跨文档先打开再定位；
- 当前标题高亮根据光标位置；
- 窄屏侧栏收起，保留按钮。

### 4.3 链接与嵌入显示

- 链接节点只显示文字，隐藏路径；源码模式显示完整 Markdown；
- 块引用显示快照；悬停卡显示目标与来源；
- 独占段落单一链接渲染为只读嵌入；缺失目标显示快照 + 占位；
- `{.embed}` 后缀按 spec 解析；
- 装饰不写入文件。

### 4.4 失效

- 目标删除/ID 丢失 → 快照 + “目标已删除”；
- 缺失附件 → 占位 + 路径；
- 索引不可用 → 保留原文，不隐藏内容。

## 5. 接口与数据

- 只读：`outline(doc)`、`missing_assets(doc)`、`links_for_source`、`block_get_by_id` / `doc_read`（嵌入内容来源）；
- 编辑器视图模型：块 ID/类型/范围/选区（architecture S9）；
- 事件：`doc.changed`/`links.changed` 触发重新查询；
- 本步不新增命令；链接插入已在 S2。

## 6. 测试清单

### Rust

1. 大纲层级与 heading_index；
2. 30k 文档 heading 偏移准确；
3. 链接/块引用/嵌入数据；
4. 缺失目标状态。

### 前端

1. 大纲展开/折叠/点击定位；
2. 链接显示隐藏路径；
3. 悬停卡快照/来源；
4. 嵌入只读、缺失退化；
5. 窄屏侧栏收起；
6. 切换文档不丢未保存内容。

### 手动

- 30k 文档大纲滚动/定位；
- 嵌入块在源/目标两端显示一致；
- 目标删除后快照保留。

**结果（2026-11-29）**：Rust 1–4 全部有自动化用例（含 30k 偏移逐一断言与 `missing_assets` 附件判定）；前端 1–5 全部有测试（大纲展开/折叠/点击、路径隐藏、悬停卡 DOM、嵌入只读/缺失退化/占位框、窄屏沿用 S3 CSS）；第 6 项「切换文档不丢未保存内容」由既有导航守卫测试（瞬态 `[[` 冲刷、脏状态三选一）覆盖。手动三项由 `scripts/accept-s4.sh`（E1）执行——30k 定位由 E2 `outline_offsets_are_exact_in_30k_doc` 锚定、E1 `outline_located` 真实定位；嵌入卡片内容与 `lit.md` 目标块一致；目标外部删除后 `embed_views` 退化全悬空且快照保留（`m1a-s4-target-deleted.png`）。

## 7. 验收与演示

**DoD**：

1. 大纲与标题树一致；
2. 30k 文档点击定位准确；
3. 嵌入只读且不写入；
4. 缺失目标显示快照/占位；
5. 性能记录；
6. 设计屏 1/2 核心结构一致。

**演示**：打开长文 → 大纲跳转到章节 → 在笔记中嵌入文献块 → 目标删除后显示快照。

**证据**：`docs/m1a/evidence/m1a-s4-outline-embeds.jsonl`、CM6 测试、30k 定位记录、设计屏 1/2 截图。

## 7.1 DoD 核验（2026-11-29）

| DoD | 证据 |
|---|---|
| 1 大纲与标题树一致 | Rust `outline_lists_headings_with_levels_and_addresses`（层级/地址/ID/显示文本）+ E1 `outline_probe`（笔记标题/方法/结论） |
| 2 30k 文档点击定位准确 | E2 `outline_offsets_are_exact_in_30k_doc`（60 标题 UTF-16 偏移逐一精确）+ E1 `outline_located` offset=45（`#2/¶1`） |
| 3 嵌入只读且不写入 | `独占段落嵌入渲染为只读卡片，含标题与内容`（文档字节断言）+ E1 SHA256 前后一致（`m1a-s4-disk.txt`） |
| 4 缺失目标显示快照/占位 | `嵌入缺失目标退化为快照 + 目标已删除占位` + `missing_assets_reports_absent_attachments_and_illegal_paths`；E1 `m1a-s4-missing.png`（快照占位）、`m1a-s4-embed.png`（`〔缺失附件 · …〕`）、`m1a-s4-target-deleted.png`（外部删除后动态退化） |
| 5 性能记录 | `m1a-s4-perf.txt`：outline 30k 查询均值 398µs（预算 50ms）；定位由索引偏移直给 |
| 6 设计屏 1/2 核心结构一致 | `m1a-s4-outline.png` / `m1a-s4-outline-detail.png`（大纲 tab 层级/折叠/当前项朱砂线）；`m1a-s4-hover.png`（悬停卡目标/快照/来源）；`m1a-s4-embed.png`（嵌入卡片 + 行内 `［引：］`） |

## 8. 风险与回退

- **装饰性能**：视口外不渲染 widget；30k 文档性能预算超限则先只做大纲/链接，不做嵌入。
- **偏移漂移**：只用索引 UTF-16 偏移；语料测试锁死。
- **嵌入写入**：嵌入是只读视图，任何编辑回到源块；不得在嵌入中直接改目标。
- **CM6/parser 漂移**：共用 corpus。

## 9. 交付物

- 大纲查询与 UI
- CM6 链接/块引用/嵌入装饰
- 悬停卡组件
- 测试与证据
- 设计屏 1/2 实现截图

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计屏 | `docs/design/mockups/1-shell.html`、`2-editor.html` |
| marker | `m1a-s4-outline-embeds.jsonl`（outline_probe/outline_loaded/outline_located、embed_views、missing_assets） |
| 性能 | 30k 文档大纲/定位/嵌入记录 |
| 截图 | 大纲、悬停卡、嵌入、缺失目标 |
| 契约 | spec §2.4 嵌入形态、§3.1 标记显隐 |
## 11. 实施记录（2026-11-29）

### 11.1 内核与 IPC

- `resolver::heading_display_text`：大纲显示文本（去 ATX 前缀/Setext 下划线/行尾 ID，Setext 先剥下划线再剥 ID）；
- `index::OutlineItem + outline()`：与 blocks 同源查询（`kind='heading'` 按 `heading_index, ordinal` 排序），不做第二份解析；
- `session::outline`：文档不存在 NOT_FOUND、索引不可用 INDEX_UNAVAILABLE、无标题返回空；
- IPC `outline(doc)` 与 TS 绑定（ts-rs 生成 `OutlineItem.ts`）；commands.md 只读 IPC 表已登记。

### 11.2 侧栏（右栏容器，S3 大纲 tab 落地）

- 位置口径：S4 §4.2「文件树/大纲/反链同一容器」按设计屏 4 与 m1a README「依赖 S3 的右栏容器」落地为**右栏大纲/反链 tab**；左树不动（双栏文件浏览器归 S5）。
- `src/shell/outline.ts` 纯逻辑：`currentOutlineIndex`（光标→当前标题）、`outlineRows`（最小层级归零缩进 + 折叠过滤）、`toggleCollapsed`；
- 面板：层级行 + 折叠箭头（hasChildren）、当前标题朱砂左线（光标 120ms 防抖偏移）、点击 `start_utf16` reveal + 聚焦；空态「这篇文档还没有标题。」、索引错误态；
- 窄屏沿用 S3 的 ≤900px CSS 收起与收起按钮。

### 11.3 链接与嵌入显示

- `src/editor/linkViews.ts`：宿主注入的链接视图模型（架构 S9）；raw → {kind,status,snapshot,target,标题,内容}；
- 行内块引用：`［引：快照］` 出处框（设计屏 2「朱砂下划线 + 方括号出处」）+ 朱砂下划线；文档链接保持 S2 普通形式；
- 嵌入：独占段落（行内只有链接，容忍 `{.embed}`/`{ .embed }` 后缀）整行替换为只读卡片（发丝描边 + 朱砂左线 + 目标标题/块 + 正文）；装饰不写入，文档字节不变；
- 嵌入内容解析（宿主）：`block_get_by_id` / `doc_read`，去行尾 ID 徽记，80 行/2000 字符截断（已知边界）；解析失败按悬空呈现；
- 同 raw 行内+独占双出现：视图合并为 embed（装饰层按行判独占，行内仍渲染引框）；E1 抓到过 Map 去重吞掉 embed 记录的缺陷，已修 + 回归测试；
- `src/editor/linkHover.ts` 悬停卡（hoverTime 120ms）：目标/快照/来源三行 + 悬空标记；DOM 构建函数可单测。

### 11.3b 自查完善（2026-11-29 第二轮）

- **缺失附件占位（S4 §4.4 补齐）**：parser 收集 Image 与非 `.md` 链接目标（`ParsedDoc.assets`，不进 links 表）；`missing_assets` 只读查询（URL 不报、逃逸非法路径报占位、存在附件不报、md 目标仍走悬空链路）；编辑器 `〔缺失附件 · 路径〕` 虚线占位框（嵌套时跳过子节点，避免装饰重叠）；
- **索引不可用保留原文**：链接视图查询失败 → `preserveRaw` 停用一切链接/嵌入装饰，不隐藏内容（S4 §4.4）；
- **状态修正**：大纲折叠态换文档重置（块地址跨文档不通用）；打开文档即给大纲当前标题（光标 0）；
- **E1 动态退化**：外部删除 `lit.md` → `links.changed` 链路 → 嵌入卡片实时退化为「快照 + 目标已删除」，行内引用同步显示失效标记（`m1a-s4-target-deleted.png`）。

### 11.4 测试与证据

- Rust：173 lib + 21 集成全绿（+outline 层级/30k 偏移/显示文本/会话/INDEX_UNAVAILABLE/`missing_assets`，perf 手动档 `outline_30k_perf_budget`）；
- 前端：23 文件 191 测试（+outline 纯逻辑 4、面板 5、linkDisplay 引框/嵌入/占位/保原文 8、悬停卡 2、App 集成 6）；
- E1：`scripts/accept-s4.sh`（真实应用：outline_probe/outline_loaded/outline_located、embed_views 2 条、悬停卡截图、SHA256 零写入）；
- 悬停 E1 依赖鼠标移动流（单次瞬移不触发 hover 跟踪），脚本内分步小移动。

## 12. 已知边界

- 嵌入内容为纯文本只读预览（不渲染目标的 Markdown 排版）；80 行/2000 字符截断，完整内容回目标文档看；
- 存在的图片/附件不做行内预览（M0 现状，预览能力归后续阶段）；S4 只对**缺失**附件出占位框；
- 大纲 tab 与反链 tab 共用右栏（设计屏 4），左树三切（S4 §4.2 字面）未做——按设计与 S3 容器口径，双栏文件浏览器归 S5；
- 悬停卡不支持悬停区内滚动/点击跳转（点击行内引用跳转未在本步范围）；
- 大纲当前标题随光标 120ms 防抖刷新；不随滚动视口联动；
- 嵌入 widget 不做视口虚拟化（与反链面板同一口径，数百条时留后续）。

