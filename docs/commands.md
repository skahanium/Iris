---
kind: contract
owner: skahanium
review_when: 命令或事件增删改时
---

# 命令与事件目录

本文回答：命令 ID、参数、作用、可见性、里程碑，以及事件与只读 IPC 的登记。
本文不回答：交互行为（见 [spec.md](spec.md) §3.2）；插件接缝与调用方契约（见 [architecture.md](architecture.md) §7.1）。

> 活文档：先登记后实现。命令 ID 稳定；**自 v0.14.0 起，插件可达的公共命令按 semver 兼容**（8 条，冻结清单见 [plugins.md](plugins.md) §11）；其余公共命令与内部命令不承诺兼容（[spec.md](spec.md) §3.2、[decisions.md](decisions.md) ADR-0064）。契约见 [spec.md](spec.md) §3.2，插件边界见 [architecture.md](architecture.md) §7.1。

## 约定

- ID 形如 `namespace.verbNoun`；核心用功能域（app / doc / folder / editor / view / export / search），插件命令必须以 `pluginId.` 为前缀。
- 本表登记 ID、参数、作用、可见性与里程碑；返回、`when`、可取消性在实现时于代码中定义。
- 长任务命令的取消与超时：`long_running` 命令按宿主为该命令 ID 维护的预算超时（`export.*` 与 `app.openVault` 300s、`index.rebuild` / `index.verify` 600s；唯一来源是 IPC 的 `execution_budget_ms`，每个 `long_running` 命令都必须有预算）。调用方用 `runId` 关联一次运行，`command_cancel` 取消以该 `runId` 登记的运行并返回 `{accepted, reason}`——`runId` 即取消凭据，宿主内不做调用者鉴权。取消或超时后原调用以 `CANCELLED` / `TIMED_OUT` 结束，或以更早的成功为准；已过提交点返回 `accepted: false`。取消与超时不留半截产物，也不改动现库。
- 只读查询不强制走命令；事件只作失效信号，订阅者必须回查（spec §3.2 与 S3）。
- 命令表分公共与内部两栏；插件只能调用公共命令。**可见性只约束插件通道，不约束宿主 UI**：宿主可列出并执行全部命令。
- 参数类型严格：可选参数若存在但类型错误，返回 `INVALID_PARAMS`，不得静默视为缺省。写入类命令只接受文档路径（`.md`、非 `.iris`、非 dot 缓存目录）。

## 命令目录（初版）

| ID | 参数 | 作用 | 可见性 | 里程碑 |
|---|---|---|---|---|
| `app.openVault` | path | 打开文件夹为 vault（候选在锁外构建、提交点才安装；可取消，预算 300s） | 内部 | M0 |
| `app.about` | — | 显示版本与构建信息 | 公共 | M0 |
| `doc.create` | folder, name, content? | 新建文档 | 公共 | M0 |
| `folder.create` | folder?, name | 在当前文件夹下新建单层文件夹；must-not-exist | 内部 | M1a |
| `doc.openQuickly` | query? | 宿主 UI：请求打开统一搜索浮层（文档区），返回 `{action:"quickOpen",query?}`；候选来自 `doc_list` | 内部 | M0 |
| `doc.save` | path, content, expectedHash | 保存当前文档（带 expectedHash 前置条件） | 公共 | M0 |
| `doc.reload` | path | 从磁盘重载 | 内部 | M0 |
| `doc.saveAsset` | doc, ext, data | 将剪贴板图片（base64）经写入闸门落盘至文档同级 `assets/`，文件名 `<时间戳>-<随机>.<ext>`；返回 vault 相对路径 | 内部 | v0.15.0 |
| `index.rebuild` | — | 全量重建索引（影子库执行，成功后换入；可取消，预算 600s） | 内部 | M0 |
| `index.verify` | — | 全量内容 hash 校验；不一致即重索引（不受对账时间预算限制；影子库执行，可取消，预算 600s） | 内部 | v0.4.1 |
| `app.openSettings` | — | 打开设置面板（宿主 UI 意图；外观 / 插件 / 关于三页签，外观按主题 / 正文排版 / 启动分组） | 内部 | M2 |
| `editor.toggleSource` | — | 切换源码模式（显示/隐藏块 ID 等语法标记；只改装饰，不改文档） | 公共 | M1a |
| `editor.focusMode` | — | 专注模式（隐藏侧栏/右栏/状态栏，只留正文；宿主 UI 意图，返回 `{action:"toggleFocusMode"}`） | 公共 | M4 |
| `editor.normalizeParagraphs` | — | 把当前选区（无选区时为全篇）顶层普通段落内的软换行转为空行（块分隔）；显式可撤销，不自动触发；见 spec §3.1 | 公共 | v0.15.0 |
| `search.fullText` | query, limit? | 全库检索（⌘⇧F 打开统一搜索浮层并锚定内容分区；浮层内的检索经同语义的只读 IPC `search_full_text` 发起） | 公共 | M1b |
| `link.insert` | sourceDoc, targetDoc, targetBlock?, text? | 插入标准文档链接 / 块引用；块地址首次引用经 block.freeze | 公共 | M1a |
| `block.freeze` | doc, address | 冻结块 ID | 内部 | M1a |
| `block.copyLink` | doc, blockId, sourceDoc? | 复制标准块链接（同文档 `#^id` / 跨文档相对路径） | 公共 | M1a |
| `panel.toggleBacklinks` | — | 打开/关闭右侧反链面板（宿主 UI 意图） | 内部 | M1a |
| `doc.rename` | path, newName | 重命名文件并重写全库链接 | 公共 | M1b |
| `doc.move` | path, newFolder | 移动文件并重写全库链接 | 公共 | M1b |
| `doc.delete` | path, expectedHash | **物理删除笔记**（不可恢复；写入闸门 actor/expectedHash） | 公共 | M4 |
| `links.rewrite` | oldPath, newPath | 内部：重写全库链接 | 内部 | M1b |
| `view.create` | folder, name, row_type? | 新建视图（`row_type` 声明新建行的类型） | 公共 | M2 S5 |
| `view.addRow` | viewPath | 按 `folder` 新建行 | 公共 | M2 S5 |
| `view.state` | viewPath, columns?, sort?, clearSort?, collapse? | 写视图本地状态（列宽/排序/折叠，落 `.iris/view_state.json`） | 内部 | M2 S3 |
| `property.set` | doc, key, value, expectedHash | 写回属性 | 内部 | M1b |
| `export.docx` | doc, dest, assets?, numbering? | 导出 docx（assets 为 mermaid SVG 资源；`numbering` 见命令细节；可取消，预算 300s） | 公共 | M3 S2 |
| `export.pdf` | doc, dest, assets?, numbering? | 导出 PDF（同上） | 公共 | M3 S2 |
| `export.typst` | doc, dest, assets?, numbering? | 导出 Typst 源（调试与黄金样例；可取消，预算 300s） | 内部 | M3 S2 |
| `table.mergeCells` | — | 合并表格组件中当前选中的连续单元格；产生合并时升格为 HTML table 块（spec §2.7，合并不丢） | 公共 | M3 |
| `table.splitCell` | — | 拆分当前单元格的合并；全部合并拆除且可由 GFM 表达时降格回 GFM 表格 | 公共 | M3 |
| `table.insertRowAbove` | — | 在当前行上方插入空行 | 公共 | M3 |
| `table.insertRowBelow` | — | 在当前行下方插入空行 | 公共 | M3 |
| `table.deleteRow` | — | 删除当前行 | 公共 | M3 |
| `table.insertColLeft` | — | 在当前列左侧插入空列 | 公共 | M3 |
| `table.insertColRight` | — | 在当前列右侧插入空列 | 公共 | M3 |
| `table.deleteCol` | — | 删除当前列 | 公共 | M3 |
| `app.pluginList` | — | 列出已发现的插件及其启用、准入与授权状态 | 内部 | M6-8 |
| `app.pluginSetEnabled` | pluginId, enabled | 启停插件（写 vault 根 `iris.yaml` 的 `plugins.enabled`，经写入闸门） | 内部 | M6-8 |
| `app.pluginGrant` | pluginId, capability | 授予某插件一项能力（写宿主 app data，不进 vault） | 内部 | M6-8 |
| `app.pluginRevoke` | pluginId, capability | 撤销某插件的一项能力（下一次网关调用前生效） | 内部 | M6-8 |

说明：`app.openSettings` 在 M0 不注册；M2 薄壳实现时登记并出现在命令面板，避免提前出现“看似可用但执行报错”。

说明（[ADR-0038](decisions.md)）：**面板可见性是宿主展示策略，不是命令契约**。以下 11 条已登记命令砍出 ⌘K 命令面板——它们不是死入口，而是各有更直接的常驻入口：`app.about`（设置面板「关于」页）· `app.openSettings`（状态栏齿轮）· `doc.save`（自动保存 + ⌘S）· `doc.rename` / `doc.move`（文件行 ⋯ 菜单）· `doc.openQuickly`（统一搜索：⌘P 与侧栏搜索入口，仍经命令层）· `search.fullText`（统一搜索内容分区：⌘⇧F 直接开浮层）· `panel.toggleBacklinks`（顶栏右栏开关 + ⌘⇧B）· `view.create`（侧栏视图分区）· `export.docx` / `export.pdf`（编辑区右缘导出按钮 → 导出浮层）。该轮不改注册表 ID / 参数 / 可见性（`doc.save` 的可见性在 M6-8D 复核后续升为公共，见上表；面板仍不列它）。

**计划中（未注册，不进 `command_list`）**：当前没有计划中命令（v0.15.0 的 `doc.saveAsset` 已在阶段 3 注册并实现）。保留本节是为了让「先登记后实现」有落点；新增未注册命令时填入下表。

| ID | 参数 | 作用 | 可见性 | 里程碑 |
|---|---|---|---|---|

> 未注册的命令不得出现在命令面板（`command_list` 走 `registry()`），否则与「宿主可列出并执行全部命令」冲突（[debt.md](debt.md) B7）。

## 宿主 UI 行为（不新增命令）

- **⌘F（文档内查找）vs ⌘⇧F（全库检索）**：⌘F 是 CodeMirror 6 `@codemirror/search` 的 `searchKeymap` 内建绑定，只在编辑器焦点内生效，打开编辑器内查找面板（不注册为命令）；⌘⇧F 是 `search.fullText` 全库检索命令（快捷键 `Cmd+Shift+F`），在任意焦点下打开统一搜索浮层并锚定内容分区。两者语义分界：⌘F 限当前文档文本，⌘⇧F 跨全库。
- **Tab / Shift+Tab 缩进**：编辑器行为（spec §3.1「Tab / Shift+Tab 缩进」，[ADR-0039](decisions.md)），不新增命令；⌘] / ⌘[ 与 Tab / Shift+Tab 走同一对列表层级缩进命令。
- **Enter / Shift+Enter**：编辑器行为（spec §3.1「拆分 / 合并」，[ADR-0066](decisions.md)）；`Enter` 写块分隔，`Shift+Enter` 写段内单换行，不新增命令。
- **任务列表勾选**：点击任务列表复选框原地切换，属于 CM6 编辑器事务（spec §3.1），不新增内核写命令。
- **粘贴**：富文本转 Markdown 属于编辑器事务；剪贴板图片经内部命令 `doc.saveAsset` 走内核写入闸门落盘（spec §3.1；命令细节见下）。
- 文档标签的打开/切换/关闭是宿主导航 chrome，不触碰内核；切换/关闭前复用保存守卫（`flushBeforeNavigate`），不新增 `doc.close` 命令。
- `文件 > 打开文件夹…` 与 `⌘O` 复用已登记的 `app.openVault`；`文件 > 关闭标签页` 由宿主执行，不是插件命令。
- 侧栏/右侧面板开关是宿主布局状态；面板开关仍复用内部命令 `panel.toggleBacklinks`，侧栏开关不新增命令。
- 窗口控制按钮（最小化/最大化·还原/关闭）、顶栏拖拽区与双击最大化是宿主窗口 chrome，不触碰内核、不新增内核命令（[ADR-0026](decisions.md)）。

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
| `file_list` | folder? | 文件清单：entries（md + 常见附件，含 size/mtime）+ folders（含空目录）+ warnings；**不含 AppleDouble `._*` 与 `.DS_Store`**（v0.9.1，spec §2.2）；**不含顶层 `plugins/`**（目录名不分大小写，v0.13.3 M6-8E，[plugins.md](plugins.md) §4） | S5/v0.2.3 |
| `link_candidates` | doc, query, limit? | `[[` 补全候选 | S2 |
| `links_for_source` | doc | 来源文档链接清单（含悬空；**v0.35 起追加 frontmatter `note_ref`/`note_refs` 出链**，见下） | S1 |
| `backlinks_for` | doc, blockId? | 目标文档/块反链（含悬空；note_ref 记录的 `status` 按目标是否存在计算） | S1 |
| `properties_get` | doc | 文档属性快照 `{doc,type,properties:[{key,type,value}],warnings}` | M1b S1 |
| `types_get` | — | 类型注册表快照（`iris.yaml`）；malformed 返回 `INVALID_REGISTRY` | M1b S1 |
| `plugin_admission` | — | 插件准入快照（启用列表 + 已准入列表 + 各插件已授权能力 + 已准入插件的渲染器 / 插槽声明），供外壳围栏加载器与状态栏插槽使用；未开库返回空快照 | M6-8B / M6-8G |
| `plugin_render` | pluginId, rendererId, doc, info, source | 围栏渲染器调用：现场准入（启用 + 准入 + 声明归属 + `requires` 全部已授权）→ 插件 `invoke("render", …)`（3 s，每插件并发 ≤2）→ 宿主校验声明式树后返回；错误码见 plugins.md §6（`RENDER_*` / `PLUGIN_ACCESS_DENIED`） | M6-8G |
| `plugin_slot_activate` | pluginId, contributionId | 插槽激活：现场准入（启用 + 准入 + 贡献属该插件 + `ui:slot` 已授权）→ 插件 `invoke("slot.activate", {contributionId})`（5 s）→ 成功返回 `null`；错误码 `SLOT_ACTIVATE_TIMEOUT` / `SLOT_ACTIVATE_ERROR` / `SLOT_UNAVAILABLE`，准入拒绝 `PLUGIN_ACCESS_DENIED`（`details.command` = `plugin_slot_activate`） | M6-8G |
| `plugin_safe_mode` | — | 安全模式状态：`{active, nextLaunch}`——`active` 是本次启动是否处于安全模式（启动标志或「下次以安全模式启动」标记被消费），`nextLaunch` 是标记是否已挂起；app data 不可用时 `nextLaunch` 为 `false` | M6-8H |
| `plugin_safe_mode_apply` | action, enabled? | 安全模式两个入口（[plugins.md](plugins.md) §8）：`action: "nextLaunch"` + `enabled` 挂起 / 取消「下次以安全模式启动」标记（app data 未初始化 → `UNAVAILABLE`）；`action: "unloadAll"` = 「立即卸载全部」——停用全部实例（取消在途）→ 本次会话进入安全模式（不再激活）→ 清空**该 vault** 的插件密钥（`purge_vault`）；**不改写** `iris.yaml` 的 `plugins.enabled`、**不动**授权；返回 `{active, nextLaunch, purgedKeys, purgeError}`（清理失败时 `purgedKeys = 0` 且 `purgeError` 显式回报，停用与安全模式不回滚）；未知 action / 缺 `enabled` → `INVALID_PARAMS` | M6-8H |
| `search_full_text` | query, limit? | 全文检索；与 `search.fullText` 同语义、共享同一实现 | M1b S4 |
| `views_list` | — | `type: view` 笔记清单（path/name/layout） | M2 S2 |
| `export_assets_get` | doc | 导出待预渲染资源清单（mermaid 围栏：key + 源码） | M3 S0 |
| `view_query` | viewPath | 单视图查询（行/列/结构化错误与警告）；非视图 `NOT_FOUND` | M2 S2 |
| `view_state_get` | — | 视图本地状态（`.iris/view_state.json`；坏文件回默认） | M2 S3 |
| `view_note_model` | viewPath | 视图笔记模型：frontmatter 键集 + `iris` 块源码/行号 + 说明文字 + 解析后 `sort`；非视图 `NOT_FOUND`（ADR-0043 决定 7 的 `view.note_model`，只读 IPC 命名按本表惯例） | M5.5 B6b |
| `index_status` / `index_errors` | — | 索引状态/解析错误 | M0 |
| `command_list` | context? | 可用命令清单（按 `when` 谓词过滤；可见性不约束宿主） | M0 |
| `command_execute` | id, params, context?, runId? | **唯一写通道**：执行注册表命令，返回 `{ok, code, value}` 封套；可取消命令用调用方生成的 `runId` 关联 | M0 / M6-7 |
| `command_cancel` | runId | 控制面：请求取消以该 `runId` 登记的长任务（`runId` 即凭据）；返回 `{accepted, reason}`，原调用仍以 `CANCELLED` / `TIMED_OUT` 或更早的成功为准 | M6-7 |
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
| `index.ready` | docs, blocks, runId | 索引可用（首建 / 重建 / 全量对账完成）；`runId` 为发起该运行的标识，watcher 等非命令来源为 `null` |
| `index.progress` | done, total, runId | 索引进度；`runId` 语义同 `index.ready` |
| `doc.changed` | relPath, change | change = modified / created / deleted。**始终逐文件发**——外壳的外部修改/冲突检测依赖 `relPath`，合并会漏掉对活动文档的检测 |
| `docs.changed` | — | 文档集合可能变化（目录移动/删除、need_rescan、**批量变更**）；订阅者回查 `doc_list`。同一批次 ≥2 个文件变更时内核在批次末尾**追加一次**，供外壳做一次批量刷新 |
| `index.error` | relPath, message, runId | 单文件解析/索引失败；relPath 可为空表示全局索引不可用；`runId` 语义同 `index.ready` |
| `links.changed` | relPath | 链接 / 反链失效（M1a）；空字符串表示全库失效（目录移动 / need_rescan / 重建）。**同一批次内合并为一次**：≥2 个来源时只发一次 `relPath: ""`（v0.4.1，防事件风暴） |
| `export.progress` | phase, pct, runId | 导出进度（M3）；`runId` 用于并发导出互不串线 |
| `export.done` | path, format, runId | 导出完成（M3）；`runId` 同 `export.progress` |

## 命令细节

> 错误码以 `crates/iris-core/src/error.rs` 的 `code()` 为唯一来源；IPC 层不手写错误码。只读 IPC 与公共命令共享同一实现，禁止两套语义。

### `property.set`（内部）

- 参数：`doc`、`key`、`value: string|number|boolean|string[]|null`、`expectedHash`（必填）。
- 值语义：`null` 删除该顶层键；空字符串 / 空列表保留为空值，不删键；text 值含换行拒绝。
- 校验：非 `null` 值写入时 `key` 须为 `type` 或笔记所属类型已声明的属性；`value: null` 可作用于可安全写回的现有键（不要求已声明；unsupported 结构仍拒绝 `INVALID_FRONTMATTER`）。`type` 键豁免「已声明属性」检查，但值必须是注册表中的类型名（注册表为空时 `type` 亦只读）；select 值须在 `options`；note_ref(s) 为 vault 内安全路径（NFC 归一、不带 `%` 编码），允许暂时缺失。
- 返回：`{hash, key, value}`（写后全文 hash 与归一化值）。
- 错误：`WRITE_CONFLICT`（expectedHash 不符）、`INVALID_PROPERTY`（非法值 / 未声明属性 / 未知类型类型化写 / text 换行）、`INVALID_FRONTMATTER`（坏 frontmatter 或目标键为锚点 / 别名 / 多行块 / 自定义 tag）、`INVALID_PARAMS`、`DOC_NOT_FOUND`、`PERMISSION_DENIED` / `IO`（只读或写失败，原文件不变）。
- 写后：同步索引与 `properties_get`；不广播 `doc.changed`（自写过滤），面板用返回值刷新；活动文档按 spec §3.1 重挂缓冲。

### `doc.rename` / `doc.move`（公共）

- 参数：`doc.rename(path, newName)`——`newName` 仅文件名；`doc.move(path, newFolder)`——`newFolder` 仅目录路径。
- 校验：源为已存在 `.md`；目标在 vault 内；拒绝非 `.md`、`.iris` / dot 目录、symlink 组件、NFC 重名、目标已存在；大小写-only 重命名允许（冲突判定排除源文件自身，必要时经临时名两步），不产生仅大小写 / 仅归一化不同的一对文件。
- 改链两向：入链按解析目标（NFC）匹配旧路径改 destination span；`doc.move` 跨目录另把被移文档自身相对出链（含图片 / 附件目标）重定基到新目录（目标不变）；`doc.rename` 不换目录，出链不动。显示文本、快照、fragment、`{.embed}`、同文档 `#^id` 不动。
- 返回：`{path, partial, rewritten, failed}`——`path` 为新路径；`rewritten` / `failed` 为改链的来源文档相对路径清单。文件已改名即成功，改链部分失败只体现为 `partial: true`，不报成改名失败。
- 错误：`INVALID_PARAMS`、`INVALID_NAME`、`INVALID_PATH`、`DOC_NOT_FOUND`、`DOC_EXISTS`、`PERMISSION_DENIED` / `IO`。改链逐文件的失败进入 `failed` 清单，不冒泡为命令错误。
- 写后：更新打开标签路径与索引；活动文档按 spec §3.1 重挂缓冲；rename 与改链之间崩溃可能留下悬空链接（不自动重放）。
- 入口：文件行 ⋯ 菜单「重命名… / 移动…」→ 落点对话框（[ADR-0038](decisions.md)）。

### `links.rewrite`（内部）

- 参数：`oldPath`、`newPath`。不要求 `oldPath` 仍存在于磁盘（rename 后重试是正常路径）。
- 语义：按解析后的目标（NFC 身份键）匹配，目标等于 `oldPath` 才改；只替换 destination 的 path span；显示文本、快照、fragment、`{.embed}`、同文档 `#^id` 不动；保持原相对路径风格与 `%23` / `%25` 编码。幂等：再次运行只处理仍指向 `oldPath` 的链接。
- 返回：`{rewritten, failed}`。
- 错误：`PARTIAL_REWRITE`（携带同一形状清单）、`INVALID_PARAMS`、`INVALID_PATH`、`INDEX_UNAVAILABLE`。

### `search.fullText`（公共） / `search_full_text`（只读 IPC）

- 参数：`query`、`limit?`（默认 50，上限 50——超出静默截断）。空查询返回空列表。
- 查询：去首尾空白；≥3 个 Unicode 标量用 FTS5 trigram 索引的 `LIKE` 下推（`%query%`；`%` / `_` 不转义）作为候选，再由 SQL `instr` 精确复核字面（空格 / 标点按字面），标题在 `documents` 单独匹配并置顶（`address=null`）；正文在有限候选窗口内按命中密度排序。候选可含原文语法标记，命中判定与 snippet 以剥离标记后的纯文本为准（语法标记不产生命中）。1–2 个标量走 `LIKE` 扫描（转义 `%` / `_`）并标 `short_query`。
- 返回：`{path, title, address, snippet, ranges: [{start, end}], score, short_query}[]`。`address` 为块地址（标题命中为 `null`）；`snippet` 为纯文本，不返回 HTML；`ranges` 为相对 `snippet` 的 UTF-16 半开区间 `[start, end)`；同一文档多块命中按块返回、同块去重；结果数受 `limit` 约束。
- 错误：`INVALID_PARAMS`、`INDEX_UNAVAILABLE`、`UNAVAILABLE`（无 vault）。

### `editor.normalizeParagraphs`（公共，v0.15.0）

- 参数：无。作用对象为当前文档的当前选区；无选区时为全篇。
- 语义：只把选区内（或全篇）**顶层普通段落**（`paragraph` 构造）中的软换行 `soft_break` 替换为块分隔 `\n\n`；围栏 / 缩进代码块、公式块、表格、HTML 块、frontmatter、列表项与引用块内部的换行不变（spec §3.1）。
- 写回：作为一次 CM6 编辑器事务进入撤销栈并触发自动保存；没有可改写的软换行时不产生变更、不写盘。只在显式执行该命令时发生，打开 / 保存 / 导出不自动改写（I13）。
- 返回：宿主意图；执行后由外壳驱动当前编辑器事务。
- 错误：`INVALID_PARAMS`（参数非空）、`UNAVAILABLE`（无活动文档）。

### `doc.saveAsset`（内部；v0.15.0）

- 参数：`doc`（目标文档 vault 相对 `.md`）、`ext`（图片扩展名：`png` / `jpg` / `jpeg` / `gif` / `webp`）、`data`（base64 编码字节，不带 `data:` 前缀）。
- 语义：经内核写入闸门把图片字节原子落盘到目标文档同级 `assets/`（vault 根文档为 `vault/assets/`）；目录不存在时创建。文件名由内核生成 `<时间戳>-<随机>.<ext>`，不得由外壳指定路径或穿越目录。返回 `{path}`（vault 相对路径）供外壳插入标准图片链接 `![…](<path>)`。
- 写回：一次调用一个文件（must-not-exist：目标随机名已存在就重新生成，不覆盖）；临时文件在 `.iris/tmp/`，fsync 后 rename，失败清理；成功后发 `docs.changed` 刷新文件树，不触索引（非 `.md`）。
- `when`：`HasDoc`（当前有活动文档）。
- 错误：`INVALID_PARAMS`（参数类型 / 扩展名不在清单 / base64 解码失败 / 空图片数据）、`INVALID_PATH`（非 `.md` / 越界 / 符号链接 `assets` 目录或文档）、`DOC_NOT_FOUND`、`UNAVAILABLE`（无活动文档）、`READ_ONLY`、`PERMISSION_DENIED` / `IO`。失败不留半截附件，也不得插入坏链接。

### `properties_get`（只读 IPC）

- 参数：`doc`。
- 返回：`{doc, type: string|null, properties: [{key, type, value}], warnings}`（不含 raw）。`properties[i].type` 为八类之一或 `"unknown"`。坏 frontmatter：`properties` 为空、`warnings` 携带可展示说明；未闭合 frontmatter 沿用 `frontmatter_error` 口径。
- 错误：`DOC_NOT_FOUND`、`INDEX_UNAVAILABLE`。

### `types_get`（只读 IPC）

- 参数：无。不依赖索引。
- 返回：`{dialect: number|null, types: Record<string, {properties: Record<string, {type, label?, options?}>, property_order: string[]}>, warnings}`；`property_order` 是 `iris.yaml` 声明顺序，UI 按此展示。`iris.yaml` 不存在：返回空注册表（`types: {}`），不是错误。属性定义支持 `key: <type>` 简写与 `{type,label?,options?}`；`label` 缺失回退键名。
- 错误：`INVALID_REGISTRY`（malformed：类型化写入禁用，vault 照常打开）。

### `app.openSettings`（内部）

- 参数：无。`when`：无（应用级，无 vault 亦可开）。返回 `{action: "openSettings"}`（宿主意图；外壳渲染设置浮层）。
- 设置浮层三页签：外观（主题 / 正文排版 / 启动）、插件（宿主管理面）、关于（版本 / 构建，只读）。外观页正文排版依次为正文字号、正文栏宽、正文字体、强调色、段首缩进、章节编号；启动组为「启动时自动打开上次的库」开关。偏好读写失败在面板内提示并回退默认，不作为命令失败。
- 关于数据：复用 `app.about` 的 `{name, version, build, platform}`；`build` 为 `IRIS_BUILD_ID` 或 debug / release 标识（只读，不含机器信息）。
- 错误：无（除 `INTERNAL`）。

### `view.create`（公共）

- 参数：`folder`（视图笔记落盘目录；同值写入 frontmatter `folder` 作为行创建落点，可手改）、`name`（视图名，写 `name` 属性）、`row_type?`（声明新建行的类型）。
- 返回：`{rel_path, hash}`（新建 `type: view` 笔记：frontmatter 键集 `type / name / layout: table / folder`（给了 `row_type` 时加该键）+ **单个** `iris` 块，块内是示例查询 `sort: created desc, title asc` / `columns: [title]` / `limit: 20`（给了 `row_type` 时再加 `where: type = <row_type>`，`row_type` 按 §2.5 canonical YAML 序列化），块后一段「改查询」的引导说明）。
- 语义：`name` / `folder` 按 §2.5 的 canonical YAML 序列化写入（歧义值加双引号），不得裸插值——否则 `#` 等字符会被 YAML 当注释，导致 `name` / `folder` 静默变 null。空 `iris` 块合法（等价于列出全部非 `view` 的带 frontmatter 笔记）；模板正文是说明性内容（spec §2.6）：示例查询必须带 `limit` 或窄 `columns`，不得新建即全库扫描；引导文字写在 `iris` 块之后，渲染为视图说明。
- 入口：侧栏视图分区「＋」；`folder` 取当前选中文件夹（无选中时入口不禁用，点击弹出落点选择，列出库内现有文件夹）；⌘K 命令面板不列本命令。
- 错误：`INVALID_PARAMS`、`INVALID_NAME`、`INVALID_PATH`、`DOC_EXISTS`、`NOT_FOUND`（落盘目录不存在）、`PERMISSION_DENIED` / `IO`。

### `view.addRow`（公共）

- 参数：`viewPath`（`type: view` 笔记路径）。
- 返回：`{rel_path, hash, visible}`（按视图 `folder` 新建的行笔记；自动名 `未命名-YYYYMMDD-HHmmss`，创建后可走 `doc.rename` 改名）。`visible` 表示该行是否进入当前视图行集——`where` 的范围条件（如 `rating >= 4`）无法自动满足，新建行不保证可见；界面在 `visible=false` 时必须提示并提供打开该笔记的入口。
- 语义：行类型取视图 frontmatter 的 `row_type`；缺省时从 `where` 的 `type =` 唯一候选推导。两者都不可得时返回 `INVALID_PARAMS`——不得创建类型未注册、因而属性不可编辑的行。同时预填 `where` 中可确定的等值条件（`type`、`select` 等值），使新行在多数视图里立即可见且可编辑。
- 错误：`NOT_FOUND`（视图不存在）、`INVALID_PARAMS`（视图未声明 `folder`，或无法确定行类型）、`INVALID_PATH`、`DOC_EXISTS`、`PERMISSION_DENIED` / `IO`。

### `views_list`（只读 IPC）

- 参数：无。不依赖视图解析，只列 `type: view` 笔记。
- 返回：`[{path, name, layout: "table"|"board"}]`；`name` 缺省回退文件名（去扩展名）。
- 错误：`INDEX_UNAVAILABLE`、`VAULT_NOT_FOUND`（无 vault）。

### `view_query`（只读 IPC）

- 参数：`viewPath`。非 `type: view` 笔记与不存在的路径返回 `NOT_FOUND`，空路径 / 非 `.md` 返回 `INVALID_PARAMS`。frontmatter 无法解析但正文含 `iris` 块的疑似视图返回结构化 `errors`（行集为空），不返回 `NOT_FOUND`。
- 返回：`{name, layout: "table"|"board", group: string|null, folder: string|null, row_type: string|null, columns: string[], rows: [{path, fields, error?}], errors: string[], warnings: string[], truncated: boolean, excluded_parse_errors: number}`。
  - `folder` / `row_type` 供界面判断「新建行」是否可用。`row_type` 是 `view.addRow` 将实际使用的类型：视图 frontmatter 的 `row_type` 优先，否则 `where` 的 `type =` 唯一候选；两者都不可得时为 `null`，界面必须禁用「新建行」（[ADR-0015](decisions.md)）。
  - `fields` 值形态 = 属性值形态（`string|number|boolean|string[]|null`；`backlinks` 为 `string[]`、`backlinks_count` 为 number）；键集至少含 `columns` ∪ where 涉及字段 ∪ sort 涉及字段 ∪ `group` 字段，缺失字段以 `null` 出现。字段名允许 Unicode（CJK 键合法）。`group` 必须进投影，否则看板无法分组（[ADR-0015](decisions.md)）。
  - 看板（`layout: board`）行序 = 组内按同一排序规则（无 `sort` 时 `path` 升序）；组序 = `group` 字段 options 声明序，未分组值进尾部「未分组」列。
  - `errors`：查询语法错误 / 缺查询块 / 多查询块 / frontmatter 无法解析等结构化说明（供视图顶部就地显示，不抛崩）；`errors` 非空时行集为 `[]`、`truncated` 为 false。行级类型不符进 `rows[i].error`，行保留。
  - `warnings`：可降级情形（如未知 `layout` 回退 `table`）；`warnings` 非空不清行集。错误文案中的行号为视图笔记全文 1-based 绝对行号。
  - `truncated`：结果被 `limit` 截断时为 true；无 `limit` 子句时服务端上限 5000 行，超出同样置 `truncated=true`（spec §4.1）。
  - `excluded_parse_errors`：因解析失败而未入集的笔记数（`documents.parse_status = 'error'`），与 `index_errors` / 状态栏「解析错误」**同谓词、同源**，界面据此在视图顶部提示并给出查看解析错误的入口（spec §2.6）。**全库口径**：解析失败的笔记没有属性，无法判定它本应属于哪个视图，故不做视图内收窄；计数为 0 时界面不得显示提示条。查询有 `errors`、行集为空时照常返回该计数。
  - 无 `sort` 子句按 `path` 升序；字符串比较 UTF-8 字节序；缺失字段为 `null`，与空字符串 `""` 不相等；排序时缺失值恒在尾部。
- 错误：`NOT_FOUND`、`INDEX_UNAVAILABLE`、`INVALID_PARAMS`、`VAULT_NOT_FOUND`（无 vault）。查询语法错误不是 IPC 失败：`errors` 非空 + 空行集返回。

### `view.state`（内部）

- 参数：`viewPath`（vault 相对 `.md`）；`columns?: Record<string, number>`（列宽 px，60–800 钳制；数值型，小数 / 负数 / 越界一律钳制不报错，非数值才 `INVALID_PARAMS`）；`sort?: {field, dir: "asc"|"desc"}`；`clearSort?: boolean`（清除本地排序，回到文件 `sort` 顺序）；`collapse?: {query: boolean}`（查询摘要折叠态）。
- 语义：只写 `<vault>/.iris/view_state.json`；`columns` 按列合并；`sort` 设置本地排序；`clearSort` 清除；`collapse` 整对象替换；不写 vault 文档、不写视图笔记（[ADR-0014](decisions.md)）。字段名语法同 DSL（Unicode 字母 / 数字 / `_` / `.`）。
- 返回：`{version: 1, views: {[viewPath]: {columns, sort: {field, dir} | null, collapse: {query: boolean}}}}`。
- 错误：`INVALID_PARAMS`（参数类型 / 列名非法——列名非法必须报错，不静默丢弃；宽度越界则钳制 60–800，不报错）、`INVALID_PATH`（非 `.md` / 逃逸路径）、`VAULT_NOT_FOUND`、`PERMISSION_DENIED` / `IO`（`.iris` 不可写）。
- 文件缺失 / 坏 JSON：读为默认空状态（可丢弃）；下一次写入重建为合法 JSON。读盘时对坏键 / 越界宽度做清理不报错。

### `view_state_get`（只读 IPC）

- 参数：无。返回同 `view.state` 的 store 形状；文件缺失 / 坏 JSON 回默认空状态，不报错。错误：`VAULT_NOT_FOUND`。

### `view_note_model`（只读 IPC）

- 参数：`viewPath`（vault 相对 `.md`）。
- 返回：`{name, layout, folder, row_type, iris: {query, start_line, end_line} | null, explanation, sort: Array<[字段, 是否降序]>, errors, warnings}`（字段与 `src/ipc/bindings/ViewNoteModel.ts` 逐字对应）。
  - `name`：frontmatter 无 `name` 键时为空串（工具行标题仍以 `view_query.name` 为准）。
  - `iris` 来自内核 `syntax::iris::scan`（唯一实现）：`~~~` / 反引号、散 info、顶层判定同口径；缺块 / 多块 / 未闭合时整体为 `null` 且 `errors` 非空（不取第一块、不返回半截块）。`start_line` / `end_line` 为视图笔记全文 1-based 绝对行号，分别指向开栏行与闭栏行（`query` 不含围栏行）。
  - `explanation`：去 frontmatter、去 `iris` 块（含围栏行）、去开头 H1 后的正文（trim）；其它围栏是正文的一部分，不剥。
  - `sort` = 内核 `Query.sort`（解析成功才有值；`errors` 非空时为空数组）——外壳 `fileSort` 的唯一来源。
  - `errors` / `warnings` 口径同 `view_query`（结构化错误不清 IPC 成功）。
- 错误：`NOT_FOUND`（非 `type: view` 且正文无 `iris` 块；疑似视图照常返回带 `errors` 的模型）、`INVALID_PARAMS`（空路径 / 非 `.md`）、`VAULT_NOT_FOUND`、`IO`。纯文件读，不依赖索引句柄。
- 与 `view_query` 的关系：同一 `parse_view_note` 的两个只读投影——`view_query` 产行集，`view_note_model` 产笔记结构；两者 `errors` 一致。外壳不得自行扫描视图笔记（[ADR-0043](decisions.md)）。

### `tag:` 过滤（宿主能力）

- 非命令：统一搜索浮层**文档分区**的查询前缀语法（口径见 spec §3.2）；范围恒为全库、只列笔记。内容分区只收自由词——`tag:` 段、`all:` 前缀与 `-` 取反词不进全文检索。
- 口径：`tag:<值>` 精确成员判断、区分大小写；多个 `tag:` 为 AND；空值 `tag:` 忽略；`all:` 语义不变（全库）；`-词` 文件名取反不受影响；`-tag:x` 不是标签语法，按取反文件名词处理。
- 实现：`FileEntry.tags` 由索引 `tags`（multi_select）成员装配；`tree.ts::parseSearchQuery` / `filesInFolder` 客户端过滤。

### `links_for_source` / `backlinks_for` 的 note_ref 口径

- `links_for_source`：在正文链接之后追加 frontmatter `note_ref` / `note_refs` 出链记录：`kind = "note_ref"`、`source_block = ""`（无块坐标，宿主降级为打开文档）、`target_block = null`、`source_text = raw = snapshot = "<key> = <value_json>"`、`target_doc` = 目标磁盘路径（目标不存在时为 NFC 归一值）、`status` = `ok` / `dangling`（与正文链接同一判定，含 NFC 键歧义 → `dangling`）；排序为正文链接在前、note_ref 记录按 frontmatter 声明序在后，同一 `(target, display)` 重复声明只出一条。宿主按 `kind` 过滤时须显式排除 `note_ref`。
- `backlinks_for`：note_ref 记录的 `status` 按目标是否存在计算（悬空目标路径查询返回 `dangling`，与正文链接口径一致）。
- 索引：派生表 `note_ref_links`（NFC 目标列 + 目标 / 文档索引）；旧库首次打开触发全量重建（索引可丢弃，铁律 1）。状态翻转时来源文档与目标文档都会收到 `links.changed`（note_ref 不进 `links` 表，由派生表显式补集）。

### `export.docx` / `export.pdf` / `export.typst`（公共 / 公共 / 内部）

- 参数：`doc`（vault 相对 `.md`）、`dest`（目标文件路径，必须在 vault 外——导出物不是 vault 数据）、`assets?: {key, svg}[]`（mermaid 预渲染资源；无 mermaid 文档可省略）、`numbering?: boolean`（是否在产物中写章节编号；缺省 `false` = 不写标题编号、`[@sec:id]` 写标题文字；只作用于章编号线，图 / 表题注编号不受影响；类型错误返回 `INVALID_PARAMS`，不得静默视为缺省）。
- `dest` 校验：非空、非目录、父目录必须存在、扩展名必须与 `format` 一致（`docx` / `pdf` / `typst`）、不得落在 vault 内（vault 零写入，且不得覆盖源文档）；任一不满足 → `INVALID_PARAMS`。
- 语义：导出输入永远是磁盘文本——调用方须先 `ensureSaved`（活动文档按 spec §3.1 处理）；管线与产物见 spec §2.8（docx = Pandoc；PDF = Pandoc→Typst 源→typst crate；`export.typst` 只产 Typst 源）。vault 与源文档零写入；图片与 mermaid SVG 全部物化到导出临时目录（Drop 清理），Pandoc 的 `--resource-path` 只指向该目录。
- `assets` 口径：`key` 必须来自 `export_assets_get` 的返回（同一请求内配对）；`svg` 非 `<svg` 开头、含 mermaid 围栏但缺对应资源、或 SVG 无法被 typst / Pandoc 消费 → 一律 `EXPORT_FAILED` 显式失败，不落空图、不静默降级为代码块（spec §2.8）。
- 返回：`{path, format: "docx"|"pdf"|"typst"}`（`path` = 规范化绝对路径）。
- 错误：`INVALID_PARAMS`（含 `dest` 校验失败）、`DOC_NOT_FOUND`、`EXPORT_DEPENDENCY`（随包 Pandoc 缺失 / 版本不符、typst 编译依赖异常、本构建未启用 `export-pdf` 特性时的 `export.pdf`；携带可执行修复指引文案）、`EXPORT_FAILED`（过滤器 / 编译 / 资源渲染失败；携带结构化 detail）、`IO`（目标只读 / 写失败）、`CANCELLED`（调用方经 `command_cancel` 取消）、`TIMED_OUT`（预算 300s 到点）。失败不产生半截产物（同目录临时文件 + rename）；取消与超时同样不留半截产物，Pandoc 子进程被终止、导出临时目录被清理。
- 进度与事件：执行中发射 `export.progress`（在真实阶段边界）；成功发射 `export.done`。导出为可取消长任务：调用方带 `runId` 发起，取消后原调用以 `CANCELLED` / `TIMED_OUT` 结束；浮层可关闭但任务继续，结果以 `export.done` 或命令返回为准。
- 外壳消费：导出浮层经命令返回值 + 宿主回调（`onDone` / `onFail`）消费结果，两者都从 `runExport` 的闭包发出，浮层卸载后仍能调用；`export.done` 事件供其他消费者（插件）使用。失败经 `onFail` 显式提示（spec §2.8「失败必须显式」）。
- `render` 阶段不发射：mermaid 预渲染在外壳侧（`collectExportAssets`）完成，不产生内核进度事件；外壳显示「渲染插图」文案但不伪造 `export.progress`（pct 不动）。
- 入口：编辑区右缘悬浮导出按钮（活动文档）与文件行 ⋯ 菜单「导出…」→ 导出浮层（格式在浮层内选）；⌘K 命令面板不列导出条目（[ADR-0038](decisions.md)）。

### `asset_url`（只读 IPC）

- 参数：`rel`（vault 相对附件路径，如 `assets/fig.png`）。
- 返回：`string | null`——附件的绝对路径（前端经 `convertFileSrc` 转 asset URL 显示插图）；路径越界 / 符号链接 / 不存在 / 非普通文件 → `null`。
- 用途：图题注渲染（`![题注](img){#fig:id}` 的插图显示）。不注册为命令。
- 错误：`VAULT_NOT_FOUND`；单个附件解析失败返回 `null` 而非报错（缺失附件按 spec §3.4 走占位框）。
- 边界：走 `path::resolve_read_target`（spec §2.9：不跟随符号链接、不得越出 vault）。
- asset 协议：返回路径前只把该附件所在目录加入运行时 asset scope（静态 scope 为空）；前端无需改动，`convertFileSrc` 生成的 `asset://` 请求仅对这些目录可达（[ADR-0022](decisions.md)）。

### `export_assets_get`（只读 IPC）

- 参数：`doc`。
- 返回：`[{key, source}]`——`doc` 展开嵌入后的全部 mermaid 围栏（info string 为 `mermaid`；跨文档嵌入的 mermaid 也列出）；`key` 为裸源码的内容哈希 `mm-<fnv1a64 十六进制>`（同一源码第 n 次出现带 `-n`），`source` 为剥掉围栏的裸源码（外壳可直接交给 mermaid）。无 mermaid 时返回空数组。
- 口径：key 用内容哈希而非块地址——块地址是位置型瞬时地址，嵌入展开会改变它，外壳与过滤器必须对同一批围栏算出同一组 key。只列待渲染资源，不渲染；未知围栏不列入（按代码块退化，spec §2.7）。
- 错误：`DOC_NOT_FOUND`、`INDEX_UNAVAILABLE`、`VAULT_NOT_FOUND`。
- `export.pdf` 依赖 `iris-core` 的 `export-pdf` 特性（[ADR-0020](decisions.md)，默认开）：未启用时返回 `EXPORT_DEPENDENCY`，docx / typst 源导出不受影响。

### 事件载荷

- `export.progress`：`{phase: "prepare"|"filter"|"pandoc"|"typst"|"write", pct: number, runId: string|null}`（pct 0–100 单调；phase 语义随实现可缺省阶段，不得回退）。`render` 不在内核发射（mermaid 预渲染在外壳侧）。
- `export.done`：`{path, format: "docx"|"pdf"|"typst", runId: string|null}`。失败不发 `export.done`，以命令错误返回为准。
- `runId`（M6-7D）：`index.progress` / `index.ready` / `index.error` / `export.progress` / `export.done` 五个事件都带它，取值是发起该次运行的标识（调用方在 `CommandRequest.runId` 给出，或宿主生成）；订阅方按它过滤并发运行。watcher、保存后重索引等**非命令来源**为 `null`。重复 `runId` 由 IPC 以 `INVALID_PARAMS` 显式拒绝（不得静默降级为不可取消执行）。
- 长任务的终态：取消以命令错误 `CANCELLED` 返回、超时以 `TIMED_OUT` 返回；`command_cancel` 受理（`accepted: true`）不等于已停住，原调用仍以这两个终态之一或更早的成功为准。
- 取消 / 超时的响应上界（已知残余）：Pandoc 子进程阶段与版本校验可即时 kill；**不可中断阶段**（整库扫描、影子库整库复制、PDF 进程内编译）内被抢占的终态在该阶段结束后才生效——期间不产生半截产物，提交点之后的产物照常落盘。Pandoc 取消只回收直接子进程；包装脚本派生的孙进程不在保证内。
- 不设 `properties.changed`：`property.set` 为自写，面板用返回值刷新；链接 / 文档集合变化沿用 `doc.changed` / `docs.changed` / `links.changed`。
- 不设 `view.changed`：设置变更即时生效（prefs 本地）；视图 / 表格在文档切换、`doc.changed`、编辑写回后由宿主重查 `view_query`。

## 插件命令（M6-8）

条款本体见 [plugins.md](plugins.md)（§1 命名与冲突、§2 启用与授权、§5 命令）；本节只写与命令目录相关的口径。

- **命名与并入**：插件命令 ID 必须以 `<pluginId>.` 为前缀，插件加载后并入注册表；插件命令**只返回数据**，不产生宿主 UI 副作用；插件之间不可互调。 反例：插件命令不带前缀，或插件 A 调用插件 B 的命令。
- **与公共 / 内部两栏的关系**：插件只能调用**公共**命令，且只有冻结清单列出的 8 条对插件可达（[plugins.md](plugins.md) §11）；这 8 条自 v0.14.0 起按 semver 兼容，其余公共命令与内部命令不承诺兼容。内部命令对插件不可达。插件命令本身不占上表两栏——它们在加载后动态并入，未加载时不出现。 反例：把内部命令登记为对插件可达。
- **来源字段**：`CommandDescriptor.origin` 为 `host` 或 `plugin`，标明这条命令来自宿主注册表还是活动插件贡献。它是数据来源的显式声明，不是可见性字段；外壳据此决定展示策略——**插件命令不进 ⌘K 命令面板**（manifest 只声明命令 ID，没有参数 schema 与可读说明），但 `command_list` 仍包含它们。 反例：靠命令 ID 的前缀猜测来源，或把 `origin: plugin` 当成权限。
- **能力标注与可达性**：公共命令对插件的可达性逐条登记所需能力，**不得出现所需能力为空的可达命令**；可达性表是宿主侧私有表，不是 `CommandDescriptor` 字段。 反例：一条写命令对插件开放却不要求 `fs-write`。
- **写入**：插件写命令必须带前置条件，写入者由宿主准入身份产生（`Actor::Plugin`），不能由请求参数指定；改写 / 删除既有内容带 `expectedHash`，创建类命令以 must-not-exist 为前置条件（已存在即拒绝）。`view.addRow` 先读视图笔记再以 must-not-exist 建行，故要求 **`fs-read` + `fs-write` 两项**。 反例：插件写文档不带 `expectedHash`，覆盖用户刚改的内容；或只要求 `fs-write` 就让它读视图笔记。
- **长任务**：对插件开放的长任务走 session 锁外分派 + 预算超时 + 取消令牌，终态口径与宿主一致（`CANCELLED` / `TIMED_OUT`、提交点前零副作用）。插件长任务与宿主长任务**共用同一张 `RunRegistry`**：`runId` 由宿主生成并出现在事件里，`command_cancel(runId)` 可取消；撤权 / 禁用 / 停用仍按插件取消其全部在途令牌。 反例：插件触发的导出在 session 锁内同步等待；或插件长任务不登记 `runId`，只能靠停用插件来打断。
- **UI 上下文**：UI 上下文命令仍宿主专属；无 UI 上下文的公共命令对插件可用。 反例：插件调用 `doc.openQuickly` 打开宿主浮层。
- **拒绝原因**（结构化，命令与渲染器共用）：`plugin_disabled` / `not_admitted` / `command_not_public` / `command_not_exposed` / `capability_not_granted`。
- **宿主管理面**：`app.pluginList` / `app.pluginSetEnabled` / `app.pluginGrant` / `app.pluginRevoke` 四条内部命令（见上「命令目录」主表，内部栏，M6-8B 实现），**不进 ⌘K 命令面板**，入口是设置页。
- **安全模式入口不是命令**：「下次以安全模式启动」与「立即卸载全部」是宿主 IPC（`plugin_safe_mode` / `plugin_safe_mode_apply`，见上「只读 IPC」表，M6-8H），管理面仍只有上面四条内部命令；启动标志 `--safe-mode` / `IRIS_SAFE_MODE=1` 是进程参数。 反例：把安全模式入口登记成第五条内部命令或公共命令。

## 维护

- 新命令先登记再实现；删除或改名视为破坏性变更。插件命令以 `pluginId.` 为前缀，权限在 manifest 声明（architecture §7.1）；插件条款本体在 [plugins.md](plugins.md)。
- 本目录是契约与评审视图；代码注册表必须与这里同步，不以代码生成替代评审。`xtask doc-check` 规则 7 / 11 / 28 机械对拍注册表、事件与只读 IPC。
- 命令细节只写契约（参数 / 返回 / 错误 / 写入语义 / 入口）；实现状态与施工记录按维护规则 8 删除，不在此复述。
- 里程碑列与 roadmap 的里程碑对齐；新命令的里程碑填首次登记时的所属阶段。
