---
kind: contract
owner: skahanium
review_when: 命令或事件增删改时
---

# 命令与事件目录

> 活文档：先登记后实现。命令 ID 稳定；公共命令自首次对外发布起按 semver（发布尚未立项，见 [decisions.md](decisions.md) ADR-0053），内部命令不承诺兼容。契约见 [spec.md](spec.md) §3.2，插件边界见 [architecture.md](architecture.md) §7.1。

## 约定

- ID 形如 `namespace.verbNoun`；核心用功能域（app / doc / folder / editor / view / export / search），插件命令必须以 `pluginId.` 为前缀。
- 本表登记 ID、参数、作用、可见性与里程碑；返回、`when`、可取消性在实现时于代码中定义；M1a 起按阶段补入本表。
- 只读查询不强制走命令；事件只作失效信号，订阅者必须回查（spec §3.2 与 S3）。
- 命令表分公共与内部两栏；插件只能调用公共命令。**可见性只约束插件通道，不约束宿主 UI**：宿主可列出并执行全部命令。
- 参数类型严格：可选参数若存在但类型错误，返回 `INVALID_PARAMS`，不得静默视为缺省。写入类命令只接受文档路径（`.md`、非 `.iris`、非 dot 缓存目录）。

## 命令目录（初版）

| ID | 参数 | 作用 | 可见性 | 里程碑 |
|---|---|---|---|---|
| `app.openVault` | path | 打开文件夹为 vault | 内部 | M0 |
| `app.about` | — | 显示版本与构建信息 | 公共 | M0 |
| `doc.create` | folder, name, content? | 新建文档 | 公共 | M0 |
| `folder.create` | folder?, name | 在当前文件夹下新建单层文件夹；must-not-exist（v0.2.3 交付，内核 `milestone` 记 `M1a`） | 内部 | M1a |
| `doc.openQuickly` | query? | 宿主 UI：请求打开统一搜索浮层（文档区；v0.11.19 起替换原快速打开面板），返回 `{action:"quickOpen",query?}`；候选来自 `doc_list` | 内部 | M0 |
| `doc.save` | path, content, expectedHash | 保存当前文档（hash 必填） | 内部 | M0 |
| `doc.reload` | path | 从磁盘重载 | 内部 | M0 |
| `index.rebuild` | — | 全量重建索引 | 内部 | M0 |
| `index.verify` | — | 全量内容 hash 校验；不一致即重索引（不受对账时间预算限制） | 内部 | v0.4.1 |
| `app.openSettings` | — | 打开设置面板（宿主 UI 意图；M2 薄壳五项，M4 扩八项：主题/字号/栏宽/章节编号/字体/强调色/段首缩进/关于） | 内部 | M2 |
| `editor.toggleSource` | — | 切换源码模式（显示/隐藏块 ID 等语法标记；只改装饰，不改文档） | 公共 | M1a |
| `editor.focusMode` | — | 专注模式（隐藏侧栏/右栏/状态栏，只留正文；宿主 UI 意图，返回 `{action:"toggleFocusMode"}`） | 公共 | M4 |
| `search.fullText` | query, limit? | 全库检索（⌘⇧F 打开统一搜索浮层并锚定内容分区，v0.11.19；浮层内的检索经同语义的只读 IPC `search_full_text` 发起） | 公共 | M1b |
| `link.insert` | sourceDoc, targetDoc, targetBlock?, text? | 插入标准文档链接 / 块引用；块地址首次引用经 block.freeze | 公共 | M1a |
| `block.freeze` | doc, address | 冻结块 ID | 内部 | M1a |
| `block.copyLink` | doc, blockId, sourceDoc? | 复制标准块链接（同文档 `#^id` / 跨文档相对路径） | 公共 | M1a |
| `panel.toggleBacklinks` | — | 打开/关闭右侧反链面板（宿主 UI 意图） | 内部 | M1a |
| `doc.rename` | path, newName | 重命名文件并重写全库链接 | 公共 | M1b |
| `doc.move` | path, newFolder | 移动文件并重写全库链接 | 公共 | M1b |
| `doc.delete` | path, expectedHash | **物理删除笔记**（不可恢复；写入闸门 actor/expectedHash） | 公共 | M4 |
| `links.rewrite` | oldPath, newPath | 内部：重写全库链接 | 内部 | M1b |
| `view.create` | folder, name, row_type? | 新建视图（v0.4.1 增可选 `row_type`，声明新建行的类型） | 公共 | M2 S5 |
| `view.addRow` | viewPath | 按 `folder` 新建行 | 公共 | M2 S5 |
| `view.state` | viewPath, columns?, sort?, clearSort?, collapse? | 写视图本地状态（列宽/排序/折叠，落 `.iris/view_state.json`） | 内部 | M2 S3 |
| `property.set` | doc, key, value, expectedHash | 写回属性 | 内部 | M1b |
| `export.docx` | doc, dest, assets?, numbering? | 导出 docx（assets 为 mermaid SVG 资源，见 M3 S0 冻结；`numbering` 见 v0.8.0 增补） | 公共 | M3 S2 |
| `export.pdf` | doc, dest, assets?, numbering? | 导出 PDF（同上） | 公共 | M3 S2 |
| `export.typst` | doc, dest, assets?, numbering? | 导出 Typst 源（调试与黄金样例） | 内部 | M3 S2 |
| `table.mergeCells` | — | 合并表格组件中当前选中的连续单元格；产生合并时升格为 HTML table 块（spec §2.7，合并不丢） | 公共 | M3 |
| `table.splitCell` | — | 拆分当前单元格的合并；全部合并拆除且可由 GFM 表达时降格回 GFM 表格 | 公共 | M3 |
| `table.insertRowAbove` | — | 在当前行上方插入空行 | 公共 | M3 |
| `table.insertRowBelow` | — | 在当前行下方插入空行 | 公共 | M3 |
| `table.deleteRow` | — | 删除当前行 | 公共 | M3 |
| `table.insertColLeft` | — | 在当前列左侧插入空列 | 公共 | M3 |
| `table.insertColRight` | — | 在当前列右侧插入空列 | 公共 | M3 |
| `table.deleteCol` | — | 删除当前列 | 公共 | M3 |

说明：`app.openSettings` 在 M0 不注册；M2 薄壳实现时登记并出现在命令面板，避免提前出现“看似可用但执行报错”。

说明（v0.11.19，[ADR-0038](decisions.md)）：**面板可见性是宿主展示策略，不是命令契约**。以下 11 条已登记命令砍出 ⌘K 命令面板——它们不是死入口，而是各有更直接的常驻入口：`app.about`（设置面板「关于」页）· `app.openSettings`（状态栏齿轮）· `doc.save`（自动保存 + ⌘S）· `doc.rename` / `doc.move`（文件行 ⋯ 菜单）· `doc.openQuickly`（统一搜索：⌘P 与侧栏搜索入口，仍经命令层）· `search.fullText`（统一搜索内容分区：⌘⇧F 直接开浮层）· `panel.toggleBacklinks`（顶栏右栏开关 + ⌘⇧B）· `view.create`（侧栏视图分区）· `export.docx` / `export.pdf`（编辑区右缘导出按钮 → 导出浮层）。注册表 ID / 参数 / 可见性均不变。

**计划中（未注册，不进 `command_list`）**：**当前为空**——所有已登记的命令都已注册
（v0.11.4：`editor.focusMode` / `doc.delete` 均已从本表移入正式表）。保留表头是为了
让「先登记后实现」有落点；新增未注册命令时填入本表。

| ID | 参数 | 作用 | 可见性 | 里程碑 |
|---|---|---|---|---|

> 未注册的命令不得出现在命令面板（`command_list` 走 `registry()`），否则与「宿主可列出并执行全部命令」冲突（[debt.md](debt.md) B7）。

## 宿主 UI 行为（不新增命令）

- **⌘F（文档内查找）vs ⌘⇧F（全库检索）**：⌘F 是 CodeMirror 6 `@codemirror/search` 的 `searchKeymap` 内建绑定，只在编辑器焦点内生效，打开编辑器内查找面板（不注册为命令）；⌘⇧F 是 `search.fullText` 全库检索命令（快捷键 `Cmd+Shift+F`），在任意焦点下打开统一搜索浮层并锚定内容分区（v0.11.19）。两者语义分界：⌘F 限当前文档文本，⌘⇧F 跨全库。
- **Tab / Shift+Tab 缩进**：编辑器行为（spec §3.1「Tab / Shift+Tab 缩进」，v0.11.20，[ADR-0039](decisions.md)），不新增命令；⌘] / ⌘[ 与 Tab / Shift+Tab 走同一对列表层级缩进命令。
- 文档标签的打开/切换/关闭是宿主导航 chrome，不触碰内核；切换/关闭前复用保存守卫（`flushBeforeNavigate`），不新增 `doc.close` 命令。
- `文件 > 打开文件夹…` 与 `⌘O` 复用已登记的 `app.openVault`；`文件 > 关闭标签页` 由宿主执行，不是插件命令。
- 侧栏/右侧面板开关是宿主布局状态；面板开关仍复用内部命令 `panel.toggleBacklinks`，侧栏开关不新增命令。
- 窗口控制按钮（最小化/最大化·还原/关闭）、顶栏拖拽区与双击最大化是宿主窗口 chrome，不触碰内核、不新增内核命令（v0.6.2，[ADR-0026](decisions.md)）。

## 只读 IPC（不注册为命令）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `doc_list` | — | 文档清单 | M0 |
| `doc_read` | relPath | 读取文档正文/hash | M0 |
| `block_get` | doc, address | 按块地址查询 | S0 |
| `block_get_by_id` | id | 按 effective ID 查询 | S0 |
| `block_at` | doc, offset | 光标 UTF-16 偏移所在块 | S2 |
| `outline` | doc | 文档大纲（标题层级/文本/地址/起点） | S4 |
| `missing_assets` | doc | 缺失附件清单（图片/非 md 目标，raw + 路径） | S4 |
| `invalid_links` | doc | 非法链接清单（路径逃逸/绝对路径等，raw + 路径） | v0.2.1 |
| `file_list` | folder? | 文件清单：entries（md + 常见附件，含 size/mtime）+ folders（含空目录）+ warnings；**不含 AppleDouble `._*` 与 `.DS_Store`**（v0.9.1，spec §2.2） | S5/v0.2.3 |
| `link_candidates` | doc, query, limit? | `[[` 补全候选 | S2 |
| `links_for_source` | doc | 来源文档链接清单（含悬空；**v0.35 起追加 frontmatter `note_ref`/`note_refs` 出链**，见下） | S1 |
| `backlinks_for` | doc, blockId? | 目标文档/块反链（含悬空；note_ref 记录的 `status` 按目标是否存在计算） | S1 |
| `properties_get` | doc | 文档属性快照 `{doc,type,properties:[{key,type,value}],warnings}` | M1b S1 |
| `types_get` | — | 类型注册表快照（`iris.yaml`）；malformed 返回 `INVALID_REGISTRY` | M1b S1 |
| `search_full_text` | query, limit? | 全文检索；与 `search.fullText` 同语义、共享同一实现 | M1b S4 |
| `views_list` | — | `type: view` 笔记清单（path/name/layout） | M2 S2 |
| `export_assets_get` | doc | 导出待预渲染资源清单（mermaid 围栏：key + 源码） | M3 S0 |
| `view_query` | viewPath | 单视图查询（行/列/结构化错误与警告）；非视图 `NOT_FOUND` | M2 S2 |
| `view_state_get` | — | 视图本地状态（`.iris/view_state.json`；坏文件回默认） | M2 S3 |
| `view_note_model` | viewPath | 视图笔记模型：frontmatter 键集 + `iris` 块源码/行号 + 说明文字 + 解析后 `sort`；非视图 `NOT_FOUND`（ADR-0043 决定 7 的 `view.note_model`，只读 IPC 命名按本表惯例） | M5.5 B6b |
| `index_status` / `index_errors` | — | 索引状态/解析错误 | M0 |
| `command_list` | context? | 可用命令清单（按 `when` 谓词过滤；可见性不约束宿主） | M0 |
| `command_execute` | id, params, context? | **唯一写通道**：执行注册表命令，返回 `{ok, code, value}` 封套 | M0 |
| `asset_url` | path | 附件显示 URL（Tauri asset 协议，scope 按附件目录动态放行；ADR-0022） | v0.5.0 |

## 窗口 chrome（宿主 UI，不新增 IPC）

窗口控制按钮（最小化/最大化·还原/关闭）、顶栏拖拽区与双击最大化走 Tauri 核心窗口 API（`minimize` / `toggleMaximize` / `close` / `isMaximized`），权限在 `src-tauri/capabilities/default.json` 声明；不新增 IPC、不触碰内核（ADR-0026）。

## 测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `test_config` | — | 返回测试 vault/doc/perf/input 配置；未启用返回 `UNAVAILABLE` | M0 测试 |
| `test_marker` | step, data? | 向 `IRIS_EVIDENCE_DIR` 追加 JSONL 标记（目录须绝对路径） | M0 测试 |

这是 debug 测试 IPC，不进入命令注册表/插件通道；未设置 `IRIS_TEST_HOOK=1` 时返回 `UNAVAILABLE`。

## 事件（初版）

逻辑事件名使用点号；Tauri 传输层不允许点号，实际统一走单个合法事件 `iris:kernel`，载荷为 `{ name, payload }`；前端 `src/ipc/events.ts` 按逻辑名分发。

| 事件 | 载荷 | 说明 |
|---|---|---|
| `index.ready` | docs, blocks | 索引可用（首建 / 重建 / 全量对账完成） |
| `index.progress` | done, total | 索引进度 |
| `doc.changed` | relPath, change | change = modified / created / deleted。**始终逐文件发**——外壳的外部修改/冲突检测依赖 `relPath`，合并会漏掉对活动文档的检测 |
| `docs.changed` | — | 文档集合可能变化（目录移动/删除、need_rescan、**批量变更**）；订阅者回查 `doc_list`。同一批次 ≥2 个文件变更时内核在批次末尾**追加一次**，供外壳做一次批量刷新 |
| `index.error` | relPath, message | 单文件解析/索引失败；relPath 可为空表示全局索引不可用 |
| `links.changed` | relPath | 链接 / 反链失效（M1a）；空字符串表示全库失效（目录移动 / need_rescan / 重建）。**同一批次内合并为一次**：≥2 个来源时只发一次 `relPath: ""`（v0.4.1，防事件风暴） |
| `export.progress` | phase, pct | 导出进度（M3） |
| `export.done` | path, format | 导出完成（M3） |

## M1b S0 契约冻结（spec v0.23；S3 增补 property_order 至 v0.24；S4 查询法与 S5 删除语义措辞演进；S7 口径补白至 v0.25）

> 状态：参数、返回、错误码已冻结（S0 评审）；实现归 M1b S1–S5，不在本步写功能代码。
> UI 调用只读 IPC，插件调用公共命令，二者共享同一实现，禁止两套语义。
> 错误码以 `crates/iris-core/src/error.rs` 的 `code()` 为唯一来源；新增码（`INVALID_PROPERTY` / `INVALID_FRONTMATTER` / `INVALID_REGISTRY` / `PARTIAL_REWRITE`）随 S1/S2 实现补入该枚举，不得在 IPC 层手写。

### `property.set`（内部 · M1b S2）

- 参数：`doc: string`、`key: string`、`value: string|number|boolean|string[]|null`、`expectedHash: string`（必填）。
- 值语义：`null` 删除该顶层键；空字符串/空列表保留为空值，不删键；text 值含换行拒绝。
- 校验：非 `null` 值写入时 `key` 须为 `type` 或笔记所属注册表类型已声明的属性；删除（`value: null`）可作用于可安全写回的现有键（不要求已声明；unsupported 结构仍拒绝 `INVALID_FRONTMATTER`）。`type` 键豁免“已声明属性”检查，但值必须是注册表中的类型名（注册表为空时 `type` 亦只读）；select 值须在 `options`；note_ref(s) 为 vault 内安全路径（NFC 归一、不带 `%` 编码），允许暂时缺失。
- 返回：`{hash: string, key: string, value: string|number|boolean|string[]|null}`（写后全文 hash 与归一化值）。
- 错误：`WRITE_CONFLICT`（expectedHash 不符）、`INVALID_PROPERTY`（非法值/未声明属性/未知类型类型化写/text 换行）、`INVALID_FRONTMATTER`（坏 frontmatter 或目标键为锚点/别名/多行块/自定义 tag）、`INVALID_PARAMS`、`DOC_NOT_FOUND`、`PERMISSION_DENIED` / `IO`（只读或写失败，原文件不变）。
- 写后：同步索引与 `properties_get`；不广播 `doc.changed`（自写过滤），面板用返回值刷新；活动文档按 spec §3.1 重挂缓冲。

### `doc.rename` / `doc.move`（公共 · M1b S5）

- 参数：`doc.rename(path, newName)`——`newName` 仅文件名；`doc.move(path, newFolder)`——`newFolder` 仅目录路径。
- 校验：源为已存在 `.md`；目标在 vault 内；拒绝非 `.md`、`.iris`/dot 目录、symlink 组件、NFC 重名、目标已存在；大小写-only 重命名允许（冲突判定排除源文件自身，必要时经临时名两步），不产生仅大小写/仅归一化不同的一对文件。
- 改链两向：入链按解析目标（NFC）匹配旧路径改 destination span；`doc.move` 跨目录另把被移文档自身相对出链（含图片/附件目标）重定基到新目录（目标不变）；`doc.rename` 不换目录，出链不动。显示文本、快照、fragment、`{.embed}`、同文档 `#^id` 不动。
- 返回：`{path: string, partial: boolean, rewritten: string[], failed: string[]}`——`path` 为新路径；`rewritten`/`failed` 为改链的来源文档相对路径清单。文件已改名即成功，改链部分失败只体现为 `partial: true`，不报成改名失败。
- 错误：`INVALID_PARAMS`、`INVALID_NAME`、`INVALID_PATH`、`DOC_NOT_FOUND`、`DOC_EXISTS`、`PERMISSION_DENIED` / `IO`。改链逐文件的失败进入 `failed` 清单，不冒泡为命令错误。
- 写后：更新打开标签路径与索引；活动文档按 spec §3.1 重挂缓冲；rename 与改链之间崩溃可能留下悬空链接（不自动重放，M2 评估 repair）。
- 入口（v0.11.19）：文件行 ⋯ 菜单「重命名… / 移动…」→ 落点对话框；⌘K 命令面板条目已砍除（[ADR-0038](decisions.md)）。

### `links.rewrite`（内部 · M1b S5）

- 参数：`oldPath: string`、`newPath: string`。不要求 `oldPath` 仍存在于磁盘（rename 后重试是正常路径）。
- 语义：按解析后的目标（NFC 身份键）匹配，目标等于 `oldPath` 才改；只替换 destination 的 path span；显示文本、快照、fragment、`{.embed}`、同文档 `#^id` 不动；保持原相对路径风格与 `%23`/`%25` 编码。幂等：再次运行只处理仍指向 `oldPath` 的链接。
- 返回：`{rewritten: string[], failed: string[]}`。
- 错误：`PARTIAL_REWRITE`（携带同一形状 `rewritten`/`failed` 清单）、`INVALID_PARAMS`、`INVALID_PATH`、`INDEX_UNAVAILABLE`。

### `search.fullText`（公共） / `search_full_text`（只读 IPC · M1b S4）

- 参数：`query: string`、`limit?: number`（默认 50，上限 50——超出静默截断）。空查询返回空列表。
- 查询：去首尾空白；≥3 个 Unicode 标量用 FTS5 trigram 索引的 `LIKE` 下推（`%query%`；`%`/`_` 不转义）作为候选，再由 SQL `instr` 精确复核字面（空格/标点按字面），标题在 `documents` 单独匹配并置顶（`address=null`）；正文在有限候选窗口内按命中密度排序。候选可含原文语法标记，命中判定与 snippet 以剥离标记后的纯文本为准（语法标记不产生命中）。1–2 个标量走 `LIKE` 扫描（转义 `%`/`_`）并标 `short_query`。匹配按 **ASCII 大小写不敏感**（与 SQLite `lower()`/`LIKE` 同口径），Unicode 等价形不折叠。不得注入 FTS 语法。
- 返回：结果项数组，形状固定为 `{path: string, title: string, address: string|null, snippet: string, ranges: [{start: number, end: number}], score: number, short_query: boolean}`。
  - `address` 为块地址（标题命中为 `null`）；`snippet` 为纯文本，不返回 HTML；`ranges` 为相对 `snippet` 的 UTF-16 半开区间 `[start, end)`。
  - 同一文档多块命中按块返回，同块去重；结果数受 `limit` 约束。
- 错误：`INVALID_PARAMS`、`INDEX_UNAVAILABLE`、`UNAVAILABLE`（无 vault）。

### `properties_get`（只读 IPC · M1b S1）

- 参数：`doc: string`。
- 返回：`{doc: string, type: string|null, properties: [{key: string, type: string, value: string|number|boolean|string[]|null}], warnings: string[]}`（不含 raw）。
  - `type` 为笔记 `type` 属性值；`properties[i].type` 为八类之一或 `"unknown"`。
  - 坏 frontmatter：不伪装成功——`properties` 为空、`warnings` 携带可展示说明；未闭合 frontmatter 沿用 `frontmatter_error` 口径。
- 错误：`DOC_NOT_FOUND`、`INDEX_UNAVAILABLE`。

### `types_get`（只读 IPC · M1b S1）

- 参数：无。不依赖索引。
- 返回：`{dialect: number|null, types: Record<string, {properties: Record<string, {type: string, label?: string, options?: string[]}>, property_order: string[]}>, warnings: string[]}`；`property_order` 是 `iris.yaml` 声明顺序，UI 按此展示。
  - `iris.yaml` 不存在：返回空注册表（`types: {}`），不是错误。
  - 属性定义支持 `key: <type>` 简写与 `{type,label?,options?}`；`label` 缺失回退键名。
- 错误：`INVALID_REGISTRY`（malformed：类型化写入禁用，vault 照常打开）。

### 事件

M1b 不新增 `properties.changed`：`property.set` 为自写，面板用返回值刷新；链接/文档集合变化沿用 `doc.changed` / `docs.changed` / `links.changed`。如需属性事件，先在 spec 说明再登记。

## M2 S0 契约冻结（spec v0.31 · S1–S5 全部已实现并对账；v0.4.1 补丁修订见各条目）

> 状态：参数、返回、错误码已冻结（S0 评审）。`app.openSettings`（S1）、
> `views_list` / `view_query`（S2）、`view.state` / `view_state_get`（S3）
> 与 `view.create` / `view.addRow`（S5）**全部已实现并与代码注册表对账**。
> UI 调用只读 IPC，插件调用公共命令，二者共享同一实现，禁止两套语义。
> 错误码以 `crates/iris-core/src/error.rs` 的 `code()` 为唯一来源；新增码随实现补入该枚举，不得在 IPC 层手写。

### `app.openSettings`（内部 · M2 S1 · 已实现）

- 状态：M2 S1 已登记进命令注册表（无 vault 亦可执行）；入口为状态栏齿轮（v0.11.19 起命令面板条目砍除，[ADR-0038](decisions.md)）。
- 参数：无。`when`：无（应用级，无 vault 亦可开）。
- 返回：`{action: "openSettings"}`（宿主意图；外壳渲染设置浮层，内部字段为**五项**（v0.8.0 起，spec v0.45 §3.5）：主题深浅/正文字号/正文栏宽/**章节编号（开关，默认关）**/关于）。
- 错误：无（除 `INTERNAL`）。偏好读写失败在设置面板内提示并回退默认，不作为命令失败。
- 关于数据：面板复用 `app.about` 的 `{name, version, build, platform}`；`build` 为 `IRIS_BUILD_ID` 或 debug/release 标识（只读，不含机器信息）。

### `view.create`（公共 · M2 S5 · 已实现）

- 状态：M2 S5 已实现（`session.view_create` + 侧栏视图分区「＋」）；v0.4.1 修订模板与 YAML 安全。**v0.9.0 修订入口**：侧栏分区改称「视图」且**仅在已有视图时渲染**；`folder` 由**当前选中文件夹**提供（无选中时侧栏入口禁用并提示「先在侧栏选一个文件夹」）——此前宿主硬编码 `folder: "library"`，必然 `目标不存在`。**v0.11.19**：⌘K 命令面板条目砍除（入口收敛到侧栏，[ADR-0038](decisions.md)）。
- 参数：`folder: string`（视图笔记落盘目录；同值写入 frontmatter `folder` 作为行创建落点，可手改）、`name: string`（视图名，写 `name` 属性）。
- 返回：`{rel_path: string, hash: string}`（新建 `type: view` 笔记：最小 frontmatter `type/name/layout: table/folder` + **带 `columns: [title]` 的最小 `iris` 查询块**）。
- 语义：`name` / `folder` 按 §2.5 的 canonical YAML 序列化写入（歧义值加双引号），**不得裸插值**——否则 `#` 等字符会被 YAML 当注释，导致 `name`/`folder` 静默变 null。空 `iris` 块合法（等价于列出全部非 `view` 的带 frontmatter 笔记），但模板默认给最小 `columns` 以避免新建即全库。
- 错误：`INVALID_PARAMS`、`INVALID_NAME`、`INVALID_PATH`、`DOC_EXISTS`、`NOT_FOUND`（落盘目录不存在）、`PERMISSION_DENIED` / `IO`。

### `view.addRow`（公共 · M2 S5 · 已实现）

- 状态：M2 S5 已实现（`session.view_add_row` + ViewPane「＋新建行」）；v0.4.1 修订行类型语义（ADR-0015）。
- 参数：`viewPath: string`（`type: view` 笔记路径）。
- 返回：`{rel_path: string, hash: string, visible: boolean}`（按视图 `folder` 新建的行笔记；自动名 `未命名-YYYYMMDD-HHmmss`，创建后可走 `doc.rename` 改名）。`visible` 表示该行是否进入当前视图行集——`where` 的范围条件（如 `rating >= 4`）无法自动满足，**新建行不保证可见**；界面在 `visible=false` 时必须提示并提供打开该笔记的入口。
- 语义：行类型取视图 frontmatter 的 `row_type`；缺省时从 `where` 的 `type =` 唯一候选推导。两者都不可得时返回 `INVALID_PARAMS`——**不得**创建类型未注册、因而属性不可编辑的行。同时预填 `where` 中可确定的等值条件（`type`、`select` 等值），使新行在多数视图里立即可见且可编辑。
- 错误：`NOT_FOUND`（视图不存在）、`INVALID_PARAMS`（视图未声明 `folder`，或无法确定行类型）、`INVALID_PATH`、`DOC_EXISTS`、`PERMISSION_DENIED` / `IO`。

### `views_list`（只读 IPC · M2 S2 · 已实现）

- 状态：M2 S2 已实现（`src-tauri` 命令 + `src/ipc/commands.ts` 封装 + TS 绑定）。
- 参数：无。不依赖视图解析，只列 `type: view` 笔记。
- 返回：`[{path: string, name: string, layout: "table"|"board"}]`；`name` 缺省回退文件名（去扩展名）。
- 错误：`INDEX_UNAVAILABLE`、`VAULT_NOT_FOUND`（无 vault）。

### `view_query`（只读 IPC · M2 S2 · 已实现）

- 状态：M2 S2 已实现；非 `type: view` 笔记与不存在的路径返回 `NOT_FOUND`，空路径/非 `.md` 返回 `INVALID_PARAMS`。**frontmatter 无法解析但正文含 `iris` 块的疑似视图返回结构化 `errors`（行集为空），不返回 `NOT_FOUND`**（v0.4.1）。
- 参数：`viewPath: string`。
- 返回：`{name: string, layout: "table"|"board", group: string|null, folder: string|null, row_type: string|null, columns: string[], rows: [{path: string, fields: Record<string, value>, error?: string}], errors: string[], warnings: string[], truncated: boolean}`。
  - `folder` / `row_type` 供界面判断「新建行」是否可用（v0.4.1 增补）。`row_type` 是 **`view.addRow` 将实际使用的类型**：视图 frontmatter 的 `row_type` 优先，否则 `where` 的 `type =` 唯一候选；两者都不可得时为 `null`，界面**必须禁用**「新建行」（ADR-0015）。
  - `fields` 值形态 = 属性值形态（`string|number|boolean|string[]|null`；`backlinks` 为 `string[]`、`backlinks_count` 为 number）；键集至少含 `columns` ∪ where 涉及字段 ∪ sort 涉及字段 ∪ **`group` 字段**，缺失字段以 `null` 出现（列渲染可取值）。字段名允许 Unicode（CJK 键合法）。**`group` 必须进投影**，否则看板无法分组（ADR-0015）。
  - 看板（`layout: board`）行序 = 组内按同一排序规则（无 `sort` 时 `path` 升序）；组序 = `group` 字段 options 声明序，未分组值进尾部「未分组」列。
  - `errors`：查询语法错误/缺查询块/多查询块/frontmatter 无法解析等结构化说明（供视图顶部就地显示，不抛崩）；**`errors` 非空时行集为 `[]`、`truncated` 为 false**。行级类型不符进 `rows[i].error`，行保留。
  - `warnings`：可降级情形（如未知 `layout` 回退 `table`）；**`warnings` 非空不清行集**，行照常返回。
  - 错误文案中的行号为视图笔记全文 1-based 绝对行号。
  - `truncated`：结果被 `limit` 截断时为 true；**无 `limit` 子句时服务端上限 5000 行，超出同样置 `truncated=true`**（spec §4.1）。
  - 无 `sort` 子句按 `path` 升序；字符串比较 UTF-8 字节序；缺失字段为 `null`，与空字符串 `""` 不相等；排序时缺失值恒在尾部。
- 错误：`NOT_FOUND`、`INDEX_UNAVAILABLE`、`INVALID_PARAMS`、`VAULT_NOT_FOUND`（无 vault）。
- 查询语法错误**不是** IPC 失败：`errors` 非空 + 空行集返回。

### `view.state`（内部 · M2 S3 · 已实现）

- 参数：`viewPath: string`（vault 相对 `.md`）；`columns?: Record<string, number>`（列宽 px，60–800 钳制；**数值型，小数/负数/越界一律钳制不报错**，非数值才 `INVALID_PARAMS`）；`sort?: {field: string, dir: "asc"|"desc"}`；`clearSort?: boolean`（清除本地排序，回到文件 `sort` 顺序）；`collapse?: {query: boolean}`（查询摘要折叠态）。
- 语义：只写 `<vault>/.iris/view_state.json`；`columns` 按列合并；`sort` 设置本地排序；`clearSort` 清除；`collapse` 整对象替换；不写 vault 文档、不写视图笔记（ADR-0014）。字段名语法同 DSL（Unicode 字母/数字/`_`/`.`）。
- 返回：`{version: 1, views: {[viewPath]: {columns: Record<string, number>, sort: {field, dir} | null, collapse: {query: boolean}}}}`。
- 错误：`INVALID_PARAMS`（参数类型/列名非法——列名非法**必须报错**，不静默丢弃；宽度越界则钳制 60–800，不报错）、`INVALID_PATH`（非 `.md`/逃逸路径）、`VAULT_NOT_FOUND`、`PERMISSION_DENIED` / `IO`（`.iris` 不可写）。
- 文件缺失/坏 JSON：读为默认空状态（可丢弃）；下一次写入重建为合法 JSON。读盘时对坏键/越界宽度做清理（丢非法键、钳制宽度）不报错。

### `view_state_get`（只读 IPC · M2 S3 · 已实现）

- 参数：无。
- 返回：同 `view.state` 的 store 形状；文件缺失/坏 JSON 回默认空状态，不报错。
- 错误：`VAULT_NOT_FOUND`。

### `view_note_model`（只读 IPC · M5.5 B6b · 已实现）

- 状态：兑现 [decisions.md](decisions.md) ADR-0043 决定 7（`view.note_model`）；外壳不再自行扫描视图笔记（`src/shell/viewNote.ts` 的手写解析已删）。
- 参数：`viewPath: string`（vault 相对 `.md`）。
- 返回：`{name, layout, folder, row_type, iris: {query, start_line, end_line} | null, explanation, sort: Array<[字段, 是否降序]>, errors, warnings}`（字段与 `src/ipc/bindings/ViewNoteModel.ts` 逐字对应）。
  - `name`：frontmatter 无 `name` 键时为空串（工具行标题仍以 `view_query.name` 为准，本字段只供外壳做视图笔记自身展示）。
  - `iris` 来自内核 `syntax::iris::scan`（唯一实现）：`~~~`/反引号、散 info、顶层判定与 A60 已知残余同口径；**缺块/多块/未闭合时整体为 `null`** 且 `errors` 非空（不取第一块、不返回半截块）。`start_line` / `end_line` 为视图笔记全文 **1-based 绝对行号**，分别指向开栏行与闭栏行（`query` 不含围栏行）。
  - `explanation`：去 frontmatter、去 `iris` 块（含围栏行）、去开头 H1 后的正文（trim）；其它围栏是正文的一部分，不剥。
  - `sort` = 内核 `Query.sort`（解析成功才有值；`errors` 非空时为空数组）——外壳 `fileSort` 的唯一来源。
  - `errors` / `warnings` 口径同 `view_query`（结构化错误不清 IPC 成功）。
- 错误：`NOT_FOUND`（非 `type: view` 且正文无 `iris` 块；疑似视图照常返回带 `errors` 的模型）、`INVALID_PARAMS`（空路径/非 `.md`）、`VAULT_NOT_FOUND`、`IO`。纯文件读，不依赖索引句柄。
- 与 `view_query` 的关系：同一 `parse_view_note` 的两个只读投影——`view_query` 产行集，`view_note_model` 产笔记结构；两者 `errors` 一致。

### `tag:` 文件树过滤（宿主能力 · M2 S4 · 已实现；v0.11.19 起在统一搜索浮层）

- 非命令：文件树搜索框前缀能力（口径见 spec §3.2）；与文件名过滤/`all:` 共存，`tag:` 段提取后其余查询仍按文件名过滤。
- **v0.11.19（[ADR-0038](decisions.md)）**：文件树的行内筛选框已撤销，这套语法整体并入统一搜索浮层的**文档分区**（`UnifiedSearch.tsx` 复用 `tree.ts::parseSearchQuery` / `filesInFolder`，范围恒为全库、只列笔记）；下列口径不变。内容分区只收自由词——`tag:` 段、`all:` 前缀与 `-` 取反词不进全文检索。
- 状态：M2 S4 已实现（`FileEntry.tags` 由索引 `tags`（multi_select）成员装配；`tree.ts::parseSearchQuery`/`filesInFolder` 客户端过滤）。
- 口径：`tag:<值>` 精确成员判断、区分大小写；多个 `tag:` 为 AND；空值 `tag:` 忽略；`all:` 语义不变（全库）；`-词` 文件名取反不受影响；`-tag:x` 不是标签语法，按取反文件名词处理。

### `links_for_source` / `backlinks_for` 的 note_ref 口径（v0.35）

- `links_for_source`：在正文链接之后**追加** frontmatter `note_ref` / `note_refs` 出链记录：
  `kind = "note_ref"`（既有 `LinkKind::NoteRef` 变体）、`source_block = ""`（无块坐标，宿主降级为打开文档）、
  `target_block = null`、`source_text = raw = snapshot = "<key> = <value_json>"`（与 `backlinks_for` 的 note_ref 记录同口径）、
  `target_doc` = 目标磁盘路径（目标不存在时为 NFC 归一值）、`status` = `ok` / `dangling`（与正文链接同一判定，含 NFC 键歧义 → `dangling`）；
  排序为正文链接在前、note_ref 记录按 frontmatter 声明序在后，同一 `(target, display)` 重复声明只出一条。
  **不兼容点**：此前「只含正文链接」的隐含假设失效，宿主按 `kind` 过滤时需显式排除 `note_ref`。
- `backlinks_for`：note_ref 记录的 `status` 由硬编码 `ok` 改为按目标是否存在计算（悬空目标路径查询返回 `dangling`，与正文链接口径一致）。
- 索引：新增派生表 `note_ref_links`（NFC 目标列 + 目标/文档索引），`SCHEMA_VERSION` 7 → 8；旧库首次打开触发全量重建（索引可丢弃，铁律 1）。
- 已知残余：note_ref 不进 `links` 表，目标创建/删除导致状态翻转时来源文档收不到 `links.changed`（状态查询时计算，不会陈旧）。

### 事件

M2 不新增事件：设置变更即时生效（prefs 本地）；视图/表格在文档切换、`doc.changed`、编辑写回后由宿主重查 `view_query`。如需 `view.changed` 先在 spec 说明再登记。

## M3 S0 契约冻结（spec v0.32 · 实现归 M3 S2/S3/S6，本步不写功能代码）

> 状态：参数、返回、错误码已冻结（S0 评审）。UI 调用只读 IPC，插件调用公共命令，二者共享同一实现，禁止两套语义。
> 错误码以 `crates/iris-core/src/error.rs` 的 `code()` 为唯一来源；`EXPORT_FAILED` / `EXPORT_DEPENDENCY` 随 S2 实现入枚举，不得在 IPC 层手写。`READ_ONLY` 已随 S1 入枚举（dialect 只读模式，spec §2.7：`dialect >` 支持时 vault 写命令一律显式拒绝；**v0.36 起 `dialect` 键存在但无法解析为整数时同样 fail-closed 只读 + `ScanWarningKind::Dialect` 告警**）。

### `export.docx` / `export.pdf` / `export.typst`（公共 / 公共 / 内部 · M3 S2 实现）

- 参数：`doc: string`（vault 相对 `.md`）、`dest: string`（目标文件路径，**必须在 vault 外**——导出物不是 vault 数据）、`assets?: {key: string, svg: string}[]`（mermaid 预渲染资源；无 mermaid 文档可省略）、**`numbering?: boolean`（v0.8.0 增补，spec v0.45 §2.8）：是否在产物中写章节编号；缺省 `false`（= 不写标题编号、`[@sec:id]` 写标题文字）。该参数只作用于**章**编号线，图/表题注编号不受影响；类型错误返回 `INVALID_PARAMS`，不得静默视为缺省（见本文件「约定」）。**
- `dest` 校验（v0.35）：非空、非目录、父目录必须存在、扩展名必须与 `format` 一致（`docx`/`pdf`/`typst`）、**不得落在 vault 内**（vault 零写入，且不得覆盖源文档）；任一不满足 → `INVALID_PARAMS`。
- 语义：导出输入永远是磁盘文本——调用方须先 `ensureSaved`（活动文档按 spec §3.1 处理）；管线与产物见 spec §2.8（docx = Pandoc；PDF = Pandoc→Typst 源→typst crate；`export.typst` 只产 Typst 源）。vault 与源文档零写入；图片与 mermaid SVG 全部物化到导出临时目录（Drop 清理），Pandoc 的 `--resource-path` 只指向该目录。
- `assets` 口径：`key` 必须来自 `export_assets_get` 的返回（同一请求内配对）；`svg` 非 `<svg` 开头、含 mermaid 围栏但缺对应资源、或 SVG 无法被 typst/Pandoc 消费 → 一律 **`EXPORT_FAILED` 显式失败**，不落空图、不静默降级为代码块（spec §2.8）。
- 返回：`{path: string, format: "docx"|"pdf"|"typst"}`（`path` = 规范化绝对路径）。
- 错误：`INVALID_PARAMS`（含 `dest` 校验失败）、`DOC_NOT_FOUND`、`EXPORT_DEPENDENCY`（随包 Pandoc 缺失/版本不符、typst 编译依赖异常、**本构建未启用 `export-pdf` 特性时的 `export.pdf`**；携带可执行修复指引文案）、`EXPORT_FAILED`（过滤器/编译/资源渲染失败；携带结构化 detail）、`IO`（目标只读/写失败；docx 路径经 Pandoc 失败时可能表现为 `EXPORT_FAILED`）。失败不产生半截产物（同目录临时文件 + rename）。
- 进度与事件：执行中发射 `export.progress`（在真实阶段边界）；成功发射 `export.done`。取消语义：导出为同步长任务，v0.5.0 不承诺中途取消（`when` 不设可取消）；浮层可关闭但任务继续，结果以 `export.done` 为准。
- **外壳消费口径（v0.39 澄清，不改契约）**：导出浮层经**命令返回值 + 宿主回调**（`onDone` / `onFail`）消费结果——两者都从 `runExport` 的闭包发出，浮层卸载后仍能调用，故「关闭浮层后结果仍然到达用户」成立；`export.done` 事件供其他消费者（插件）使用。**失败经 `onFail` 显式提示**（spec §2.8「失败必须显式」）：此前关闭浮层后导出失败完全静默（组件已卸载、`setFail` 无效）。
- **`render` 阶段不发射**：mermaid 预渲染在外壳侧（`collectExportAssets`）完成，不产生内核进度事件；外壳在此期间显示「渲染插图」文案但**不伪造** `export.progress`（pct 不动）。
- 入口（v0.11.19）：编辑区右缘悬浮导出按钮（活动文档）与文件行 ⋯ 菜单「导出…」→ 导出浮层（格式在浮层内选）；⌘K 命令面板的「导出 docx / PDF」条目已砍除（[ADR-0038](decisions.md)）。

### `asset_url`（只读 IPC · M3 S4）

- 参数：`rel: string`（vault 相对附件路径，如 `assets/fig.png`）。
- 返回：`string | null`——附件的绝对路径（前端经 `convertFileSrc` 转 asset URL 显示插图）；路径越界 / 符号链接 / 不存在 / 非普通文件 → `null`。
- 用途：S4 图题注渲染（`![题注](img){#fig:id}` 的插图显示）。**不注册为命令**（只读查询）。
- 错误：`VAULT_NOT_FOUND`；单个附件解析失败返回 `null` 而非报错（缺失附件按 spec §3.4 走占位框）。
- 边界：走 `path::resolve_read_target`（spec §2.9：不跟随符号链接、不得越出 vault）。
- asset 协议（S7 收口，ADR-0022）：返回路径前只把该附件所在目录加入运行时 asset scope（静态 scope 为空）；前端无需改动，`convertFileSrc` 生成的 `asset://` 请求仅对这些目录可达。

### `export_assets_get`（只读 IPC · M3 S0 冻结 / S2 实现）

- 参数：`doc: string`。
- 返回：`[{key: string, source: string}]`——`doc` **展开嵌入后**的全部 mermaid 围栏（info string 为 `mermaid`；跨文档嵌入的 mermaid 也列出）；`key` 为**裸源码的内容哈希** `mm-<fnv1a64 十六进制>`（同一源码第 n 次出现带 `-n`），`source` 为**剥掉围栏的裸源码**（外壳可直接交给 mermaid）。无 mermaid 时返回空数组。
- 口径：key 用内容哈希而非块地址——块地址是位置型瞬时地址，嵌入展开会改变它，外壳与过滤器必须对同一批围栏算出同一组 key（v0.35）。
- 错误：`DOC_NOT_FOUND`、`INDEX_UNAVAILABLE`、`VAULT_NOT_FOUND`。
- 口径：只列待渲染资源，不渲染；未知围栏不列入（按代码块退化，spec §2.7）。
- `export.pdf` 依赖 `iris-core` 的 `export-pdf` 特性（ADR-0020，默认开）：未启用时返回 `EXPORT_DEPENDENCY`，docx / typst 源导出不受影响。

### 事件载荷（M3 S0 冻结）

- `export.progress`：`{phase: "prepare"|"filter"|"pandoc"|"typst"|"write", pct: number}`（pct 0–100 单调；phase 语义随实现可缺省阶段，不得回退）。**`render` 不在内核发射**（mermaid 预渲染在外壳侧，见上文）。
- `export.done`：`{path: string, format: "docx"|"pdf"|"typst"}`。失败不发 `export.done`，以命令错误返回为准。

## 维护

- 新命令先登记再实现；删除或改名视为破坏性变更。
- 插件命令以 `pluginId.` 为前缀，权限在 manifest 声明（architecture §7.1 S4 / S10）。
- 本目录是契约与评审视图；代码注册表必须与这里同步，不以代码生成替代评审。
- 里程碑列与 roadmap 的 M1a/M1b 拆分对齐；`property.set` 属 M1b（属性读写），不提前到 M1a。
- `app.openSettings` 于 M2 薄壳落地（v0.4.0）；M0 未注册，S0 方案中的 stub 未进入实现。M2 S0 已冻结其返回形状（见上节），实现归 S1。
- M1a 分步：`editor.toggleSource` 归 S0，`block.freeze` UI 归 S2，`link.insert`/`block.copyLink` 归 S2，`panel.toggleBacklinks` 归 S3（施工记录已按 docs/README 维护规则 8 删除，见 git tag `v0.2.x`）。
- `block.freeze` 已在 M1a 内核与命令层实现；块选择 UI 接线前由宿主面板过滤，避免无参执行。
- `editor.toggleSource` 已在 S0 实现并出现在命令面板：内核返回 `{action:"toggleSource"}` 宿主意图，外壳切换装饰；切换不写盘、不触发保存。
- `block_get` / `block_get_by_id` 是只读查询，不注册为命令（S0 §4.2）；索引不可用时返回 `INDEX_UNAVAILABLE`。
- spec §3.1（v0.14 登记，v0.16 仍有效）登记了 Enter/Backspace 的块分隔编辑规则；它是编辑器行为，不新增命令。S0 唯一新增的公共命令仍是 `editor.toggleSource`。
- S1 已实现 `links.changed`（载荷 `relPath`）与只读 `links_for_source` / `backlinks_for`；只读查询不注册为命令。schema v3 的 links 表只在索引层。
- S2 已实现 `link.insert`、`block.copyLink` 与 `block.freeze` 宿主 UI；`[[` 补全经 `link.insert` 生成标准 Markdown。`link.insert` 的 `sourceDoc` 用于相对路径/同文档格式，`block.copyLink` 的 `sourceDoc` 缺省为 `doc`。
- S2 新增只读查询 `block_at`（光标块）与 `link_candidates`（`[[` 候选），不注册为命令；`[[查询` 是编辑器瞬态，在保存序列化前经内容过滤剥离（代码区除外），磁盘不落 wikilink。
- `link.insert` 首次引用块地址时委托 `block.freeze` 写目标文件（spec §3.1）；委托写入当前记 `Actor::User`，插件通道启用时须随调用方归因。
- S3 新增内部命令 `panel.toggleBacklinks`（快捷键 `Cmd+Shift+B`）：内核只返回 `{action:"toggleBacklinks"}`，面板开合与查询由宿主完成；反链查询仍是只读 IPC `backlinks_for`，不注册为命令。
- S4 新增只读查询 `outline`（文档大纲）与 `missing_assets`（缺失附件），不注册为命令；本步无新命令。嵌入内容解析复用 `block_get_by_id` / `doc_read`，装饰层只读，不产生写入。
- S5 新增只读查询 `file_list`（文件清单，独立于 documents 表），不注册为命令；附件变化经 `docs.changed` 刷新清单，不触发索引解析。
- v0.2.1 新增只读查询 `invalid_links`（非法链接，不依赖索引）；编辑器以 `〔非法链接 · 路径〕` 占位显示，源码模式保留原文。
- M1b 命令（`search.fullText`、`doc.rename`、`doc.move`、`links.rewrite`、`property.set`）与只读 IPC（`properties_get`、`types_get`、`search_full_text`）已于 S0（spec v0.23；S3 增补 property_order 至 v0.24）冻结参数/返回/错误码，见上节。S1 已实现只读 IPC `properties_get` / `types_get`；S2 已实现内部命令 `property.set`（`INVALID_PROPERTY` / `INVALID_FRONTMATTER` 已入 `error.rs`；删除（null）可作用于可安全写回的现有键，非 null 值写入限 `type`/已声明属性）；S4 已实现公共命令 `search.fullText` 与只读 IPC `search_full_text`（共享 session/index 实现，schema v5）；S5 已实现 `doc.rename` / `doc.move` / `links.rewrite`（解析器保留 destination path span；文件改名后逐篇改链，部分失败回 `partial` / `PARTIAL_REWRITE`，活动文档由宿主重挂）。
- v0.2.3 文件树工具条（排序/折叠展开/搜索/eye/关闭文件面板/定位）是宿主 UI，不新增插件命令；`folder.create` 是内部写入命令。**v0.9.0 修订**：双栏工具条已废（spec §3.2「文件树（v0.46 修订）」），其中「eye（显示隐藏子文件夹文件）」与「关闭文件面板」两个控件**已随双栏结构一并移除**，不再存在对应宿主动作。
- v0.2.5 未新增命令：`doc.save` / `doc.create` / `block.freeze` / `doc.reload` 统一文档路径闸门；`link.insert` 在目标 NFC 键歧义或不存在时返回悬空，不报假成功。插件 caller/capability 尚未实现，当前只有宿主调用；契约在 M1b 入口评审，插件运行时落地。

- M2 命令（`app.openSettings`、`view.create`、`view.addRow`）与只读 IPC（`views_list`、`view_query`）已于 S0（spec v0.26）冻结参数/返回/错误码，见「M2 S0 契约冻结」节；`app.openSettings`（S1）、只读 IPC（S2）、`view.state`/`view_state_get`（S3）与 `view.create` / `view.addRow`（S5）**全部已实现**，代码注册表与本文件已完成对账。
- M2 S0–S3 自检（spec v0.29）：`view_query` 返回增补 `warnings`（未知 layout 等警告不清行集）；字段名放宽为 Unicode；`view.state` 增补 `collapse?` 且非法列名必须 `INVALID_PARAMS`；`views_list`/`view_query` 入册 `VAULT_NOT_FOUND`。
- v0.4.1 补丁修订（spec v0.31 / ADR-0015）：`view_query` 返回增补 `folder` / `row_type`（后者为 `view.addRow` 的实际行类型），`fields` 键集补 `group`，无 `limit` 时 5000 行服务端上限，疑似视图返回结构化 `errors` 而非 `NOT_FOUND`；`view.addRow` 改为按 `row_type` 建行并返回 `visible`，不再写死 `type: note`；`view.create` 新增可选 `row_type` 参数、模板带最小 `columns` 且 `name`/`folder`/`row_type` 走 canonical YAML；`view.state` 的 `columns` 数值钳制不报错；新增内部命令 `index.verify`（全量 hash 校验）；对账增加带时间预算的内容 hash 校验（`IndexStatus.verified_docs` / `verify_partial`）；事件表补批次合并口径。
- M3 命令（`export.docx` / `export.pdf` / `export.typst`，参数增补 `assets?`）与只读 IPC `export_assets_get`、事件 `export.progress` / `export.done` 已于 S0（spec v0.32）冻结参数/返回/错误码，见「M3 S0 契约冻结」节；**S2 已实现内核侧并与本文件对账**（session `export_doc`/`export_assets_get`，`EXPORT_FAILED`/`EXPORT_DEPENDENCY` 已入 `error.rs`），UI 接线归 S6。
- v0.6.2 新增「宿主 UI 行为」的窗口控制条目与「窗口 chrome」小节；无新增内核命令、无新增 IPC（[ADR-0026](decisions.md)）。
