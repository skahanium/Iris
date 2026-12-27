---
kind: transient
owner: skahanium
review_when: Markdown 体系系统整治按阶段全部交付、契约与门禁落定后删除
---

# Markdown 语法与排版体系根治方案与施工计划

本文回答：针对 [audit.md](audit.md) 暴露的 23 项问题，产品方向如何拍板、架构如何重构，以及分阶段落地的验收口径。
本文不回答：缺陷实证细节（见 [audit.md](audit.md)）；既有冻结契约全文（见 [spec.md](../spec.md)）。

> 进度（2026-12-27）：**阶段 0 契约修订已完成**——[spec.md](../spec.md) v0.54（阶段 2 落地时订正为 v0.55，阶段 3 落地时订正为 v0.56）、[commands.md](../commands.md)（`editor.normalizeParagraphs` 阶段 2 已注册实现；`doc.saveAsset` 阶段 3 已注册实现）、[decisions.md](../decisions.md) ADR-0066–0068、[spec-history.md](../spec-history.md)。**阶段 1 P0 止血与双侧解析对齐已完成**——自动链接非嵌入 / CJK 边界统一、全部裸链由 IR 重写、软换行导出保留、FTS 跨行归一与 CJK 快照、单波浪线 / IdPlacement / `...` frontmatter / 引用表对齐 / 未引用脚注 / 列表打断；136 组双侧审计探针除 1 项 spec §2.7.1 已登记已知差异（leading-pipe 单列表）外全部对齐。**阶段 2 换行、块分隔、跨选与排版重塑已完成**——跨选不展开折叠空行、拖拽期间与非空选区不展开沿途标记也不撤回列表标记列（拖拽结束后仅当整个选区完整落在单个行内结构内才按需展开）；全块级块底距 0.75em，容器内分隔行同样折叠、容器内段距不再叠加整行行高（[spec.md](../spec.md) v0.55 / [ADR-0066](../decisions.md) 修正）；全栈 `isBlankLine` 统一（保护 `U+3000` / `NBSP`）；`Enter` / `Shift+Enter` / `Backspace` / `Tab` 对称性与 `editor.normalizeParagraphs` 命令；容器内探测、围栏去正则化（typography / markerHide / longform 全部走 `CodeMark` 节点）、多行 Setext、空 ATX 标题、链接 label 的 code span、块公式源码屏蔽、生产多光标。验收：vitest 1160 项全绿、真实浏览器几何探针 13 项全绿（《条例》三图场景零异常：跨选几何零跳动、标记不炸开、删后回车只加一次 0.75em 块底距）、视觉基线重拍后 `--threshold 0` 复验 156/156 全绿。**阶段 3 粘贴与任务勾选已完成**——编辑器粘贴处理器：HTML 富文本清洗转标准 CommonMark / GFM（标题、强调、删除线、代码/围栏、引用、嵌套列表与任务项、GFM 表格、链接白名单与图片、硬换行；一次 CM6 事务入撤销栈），剪贴板图片经内核 `doc.saveAsset`（写入闸门）原子落盘至文档同级 `assets/`（`<时间戳>-<随机>.<ext>`，撞名重试、临时文件 fsync + rename、失败零残留）并插入标准图片链接，失败显式提示且不插坏链接，纯文本走默认粘贴；任务列表复选框点击原地切换 `[ ]` ↔ `[x]`（保留引用/缩进前缀，单事务入撤销栈并触发自动保存；只读、IME 组合、源码模式与 `preserveRaw` 不切换）。验收：内核写入原子性 10 项单测、粘贴 / HTML 转换 / 任务勾选 41 项与 App 粘贴接线 2 项新测试、Vitest 全量 1206 项与 `xtask gates --tier behavior` 全绿，契约同步至 [commands.md](../commands.md) 与 [spec.md](../spec.md) v0.56。下一阶段：阶段 4（单轨化与门禁收口）。

## 1. 已拍板的产品决策（4 项）

**结论**：不背历史债务，以中文长文写作手感、所见即所导与长期工程质量为准，确立四项核心方向。

| 决策项 | 选定方案 | 对契约与体验的直接含义 |
|---|---|---|
| 1. 单换行（段内换行）导出语义 | **保留真实换行（所见即所导）** | 编辑器内单 `\n` 视觉为段内紧换行，导出 PDF / docx 同样保留为段内换行（不糊成一段、不在中文间插 ASCII 空格）。需修订 [spec.md](../spec.md) §2.7.1 `soft_break` 与 §2.8 `EXPORT_READER`。 |
| 2. 外部单换行文档的回车模型 | **`Enter` 换段 + `Shift+Enter` 段内换行 + 显式整理命令** | `Enter` 写 `\n\n`（独立块 + 段距）；`Shift+Enter` 写 `\n`（同块内紧换行）；新增显式命令「规范化段落分隔（单换行 → 空行分段）」，支持选区或全文、进入 CM6 撤销栈，严守不静默写盘（I8 / I13）。 |
| 3. 块分隔空行的视觉形态 | **折叠规范空行 + 跨选绝对不弹开** | 顶层规范块分隔空行在渲染态保持 0 高，段距统一由块底距表达；**非空选区拖拽跨越该行时严禁展开**；连续多空行的其余空行逐行可见，源码模式全展开。 |
| 4. 交互与粘贴补齐范围 | **一并纳入本次大修** | 落地 [spec.md](../spec.md) §3.1 承诺的富文本转 Markdown 与剪贴板图片落盘 `assets/`；任务列表复选框改为可点击原地切换 `[ ]` ↔ `[x]`。 |

## 2. 五大工程支柱（根治设计）

### 支柱一：统一换行、块分隔、块间距与键位模型（解决 M-03 ~ M-05、M-08、M-09、M-10）

**结论**：让「段内换行 / 换段 / 多空行留白」在视觉、光标、选区、退格与缩进五处完全对称且零跳动。

1. **零跳动块分隔**：修改 `src/editor/typography.ts` 的 `isBlockGapLine`，仅在「折叠光标（`r.empty`）意外落入该行」或「源码 / `preserveRaw` 模式」下解除折叠；非空选区（`!r.empty`）跨过时保持 `.cm-ink-block-gap` 零高。
2. **全块级底部呼吸间距**：在 `typography.ts` 与 `editor.css` 中把顶层块尾底距补齐至全部块类型——`Paragraph`、`H1–H6`、`FencedCode` / `CodeBlock` 末行、`Blockquote` 末行、`List` 末项、`Table` / `Math` / `Callout` / `HTMLBlock`，消除顶层空行折叠后的粘连；同步收敛容器内部（引用块 / 松散列表）的段距表现。
3. **全栈空行口径统一**：废除 `blockIdCommands.ts` 等处的 `.trim() === ""`，统一抽出 `isBlankLine(text) = /^[ \t]*$/.test(text)`，彻底保护全角空格 `U+3000` 与 `NBSP` 不被误删。
4. **修复 `Enter` / `Shift+Enter` / `Backspace` / `Tab` 对称性**：
   - `Shift+Enter` 显式插入段内单换行 `\n`；
   - `mergeBlockBackward` 探测改用 `line.from` + `side=1`（修单字符段）；仅在处于空行后的真块首触发；遇到多个连续空行时一次只删一个可见空行，只剩规范单空行时再合并两块；补齐前块为标题/引用/代码时的自然退格行为；
   - `listIndent.ts` 的 `blockAt` 改为正向探针，确保光标在段首（offset 0）按 Tab 缩进整个段落；
   - 新增可撤销命令 `editor.normalizeParagraphs`（选区或全文单换行转空行，登记到 [commands.md](../commands.md)）。

### 支柱二：重塑 Live Preview 选区与全容器渲染质量（解决 M-06、M-11 ~ M-17）

**结论**：拖选复制不再引发整屏源码炸开与折行抖动，所有标准与嵌套 Markdown 容器恢复准确排版。

1. **区分「单点编辑」与「范围拖选」的标记显隐**：
   - 折叠光标（`range.empty`）进入结构时照常展开标记；
   - 鼠标拖拽期间或跨多块的非空选区，冻结沿途 `markerHide` 展开与 `cm-ink-li-shown` 列表缩进撤回；仅当选区严格落在单个行内结构内且拖拽结束时才按需展开。
2. **修复容器、围栏与边界渲染**：
   - **容器内探测**：`typography.ts` 统一先剥离行首引用链 `>` 与列表标记列，再定位内容节点，修好 `> # 标题`、`- # 标题`、`> - a` 首行与引用内段落段距；多行 Setext 仅排除下划线行（`HeaderMark` 所在行），保留全部正文行标题样式。
   - **围栏去正则化**：`typography` / `markerHide` / `longform` 全部以 `FencedCode` 的首尾 `CodeMark` 节点定位开闭行，先剥容器前缀以支持引用内围栏与 `> ```mermaid`，不再误伤四反引号或代码内容中的 ` ``` `。
   - **扫清边界缺陷**：Setext `enter` 分支补 `return false` 消重复 replace；空 ATX 标题（`###`）取消无内容时的 atomic 锁死；`linkDisplay.ts` 的 `labelEnd` 跳过 code span（或直接读 `LinkMark`）；编辑 `$$…$$` 块公式源码时对公式区间屏蔽普通 Markdown 标记隐身与段落缩进；生产 `DocEditor` 开启 `allowMultipleSelections`。
3. **补齐粘贴与任务勾选**：
   - 在 `DocEditor` 接入 `paste` 处理器：纯文本直贴；HTML 富文本清洗并转换为标准 CommonMark / GFM；剪贴板图片经内核写闸门落盘至同级 `assets/<时间戳>-<随机>.<ext>` 并插入标准图片链接（遵守 I8 / I9）。
   - 任务列表复选框支持点击原地切换 `[ ]` ↔ `[x]`（走 CM6 撤销栈与自动保存）。

### 支柱三：止血 P0 并统一中文本地解析、检索与导出（解决 M-01、M-02、M-07、M-18 ~ M-21）

**结论**：让前端、Rust 内核、SQLite 检索与 Pandoc/Typst 导出对同一份中文 Markdown 给出同一套结构与文本语义。

1. **修死 P0 嵌入误判与裸 URL 边界**：
   - `crates/iris-core/src/parser.rs` 的 `attach_links` 排除 comrak 自动链接节点（裸 URL / 邮箱 / `<url>` / `www.`），自动链接永不判为 `embed`；同步对齐 `[t]()`、尖括号目的地 `<url>`、嵌套括号链接的双侧行为。
   - 制定统一的 CJK 裸链终止符表（中文全角标点与 CJK 字符），Rust comrak 后处理与前端 Lezer 共享同一截断口径；导出关闭 Pandoc `+autolink_bare_uris`，改由 filter 消费 Rust IR 的 `Autolink` span 统一窄重写为显式链接，消灭三方分歧。
2. **打通中文软换行三侧一致性**：
   - **导出**：在 `EXPORT_READER` 中启用 `+hard_line_breaks`（保留段内单换行为真实换行，PDF/docx 与编辑器完全一致），更新 [spec.md](../spec.md) §2.7.1 / §2.8 与 pin 测试；同步评估并收口 `+lists_without_preceding_blankline` 导致的 `段落\n2. 二` 列表打断分歧。
   - **FTS5 检索**：对入库搜索索引文本与查询做一致的软换行归一化（CJK 间折空串、拉丁词间折空格），保证跨软换行检索稳定命中，原文 `blocks.text` 保持不改。
   - **块引用快照**：`resolver.rs` 的 `block_snapshot_impl` 按 CJK 感知拼接多行，不在汉字之间强塞 ASCII 空格。
3. **清理已知双侧语义分歧**：
   - 单波浪线 `~x~`：后端 AST 后处理剔除单 `~` 的 `Strikethrough` 节点，严格遵守只认 `~~x~~`；
   - `IdPlacement`：parser 显式记录 `Inline` / `Trailer`，同步 TS `ir.ts` 与 `syntax_shadow.rs`；
   - `...` 闭合 frontmatter：前端先切 `bodyOffset` 再交给 Lezer 解析并平移坐标，与 Rust `split_frontmatter` 同构；
   - 引用内表格列对齐先剥容器前缀；对齐未引用脚注定义、列表内 Setext 与列表项末行 `^id`（A82）。

### 支柱四：单轨化编辑器语法模型与门禁升级（解决 M-22、M-23）

**结论**：收紧 I10 / I11 落差，防止同类漂移在未来复发。

1. **统一前端 IR 消费面**：扩展 `EditorModel` / `SyntaxModel` 投影（承载块表、容器前缀、列表层级、围栏开闭行、段落边界、链接 span），迁移 `typography` / `markerHide` / `listIndent` / `linkDisplay` / `blockScan` 退出直接读 `.tree`；升级 `xtask boundaries` R7 禁止 `ir.ts` / `editorModel.ts` 之外直接访问 `.tree`。
2. **补齐中文真实语料与端到端导出门禁**：
   - 新增 30+ 条高风险中文与边界语料（单换行长段、全角空格、中文标点紧贴加粗/网址、独占 URL、单波浪线、`...` frontmatter、四反引号、引用内围栏/表格/标题、多行 Setext、空标题、含 `` `]` `` 链接、`段落\n2. 二`）；
   - 建立不受 `IRIS_UPDATE_*` 覆盖的人工冻结断言集；md 双侧对拍纳入 `diagnostics`；导出门禁补齐「filter → 真实 Pandoc 3.14 → Typst / docx」验证；恢复或明文清理 [spec.md](../spec.md) 中悬空的 allowlist 条款。

## 3. 分阶段施工路线图

**结论**：按「契约先行 → P0 止血 → 排版与交互重塑 → 粘贴与勾选 → 架构单轨与门禁收口」五批推进，每批独立可验收。

| 阶段 | 核心交付 | 覆盖编号 | 验收判据 |
|---|---|---|---|
| **阶段 0：契约修订** | 修订 [spec.md](../spec.md)（§2.7.1 / §2.8 / §3.1 / §3.5）、[commands.md](../commands.md)（登记计划中命令 `editor.normalizeParagraphs`、`doc.saveAsset`）、登记 ADR 至 [decisions.md](../decisions.md) 与 [spec-history.md](../spec-history.md) | 4 项决策 | `xtask doc-check` 全绿，契约与后续实现无冲突 |
| **阶段 1：P0 止血与双侧解析对齐** | 修自动链接误判 embed、统一三侧裸 URL 中文边界、修单波浪线 / `IdPlacement` / `...` frontmatter / 引用表对齐 / 未引用脚注 / 列表打断；打通导出 `+hard_line_breaks`、FTS5 跨行归一化与 CJK 块快照 | M-01, M-02, M-07, M-18 ~ M-21 | 136 组双侧差分归零；Pandoc 实跑导出与 FTS5 跨行检索全绿；`xtask gates --tier behavior` 全绿 |
| **阶段 2：换行、块分隔、跨选与排版重塑** | 跨选不展开折叠空行；范围拖选冻结标记炸开；全块级底距统一；全栈 `isBlankLine` 修全角空格误删；修 Backspace / Tab / `Shift+Enter` 与段落规范化命令；修容器排版、围栏、Setext、空标题、链接 label、块公式源码、多光标 | M-03 ~ M-06, M-08 ~ M-12, M-14 ~ M-16 | Vitest/jsdom 交互探针与真实浏览器视觉回归全绿；原《条例》三图场景零异常 |
| **阶段 3：粘贴与任务勾选** | 实现 HTML 富文本转 Markdown、剪贴板图片原子落盘 `assets/` 并插标准链接；实现任务列表复选框原地点击切换 | M-13, M-17 | 粘贴单测 + 写入原子性测试 + 复选框撤销/自动保存测试全绿 |
| **阶段 4：单轨化与门禁收口** | 前端迁移至统一 IR 投影并升级 R7 禁读 `.tree`；补齐 30+ 冻结语料、md diagnostics 对拍与 Pandoc 端到端导出断言；收口 [debt.md](../debt.md) 对应旧债并删除本阶段目录 `docs/markdown-overhaul/` | M-22, M-23 | `xtask gates --tier release` 全绿，结论迁入契约文档后按规则 8 删除阶段文档 |

## 4. 版本与分支纪律提醒

依据 [AGENTS.md](../../AGENTS.md)：
- 仅落盘本阶段规划与纯文档修订属于规则面；进入阶段 1 触及 `src/**` / `crates/**` / `tests/**` 时，须从 `main` 新建对应版本分支（`branch-vMAJOR.MINOR.PATCH`），因涉及 [spec.md](../spec.md) 实质修订与用户可见能力变化（导出单换行口径、段落规范化命令、粘贴与勾选），定级应为**小版本**（`v0.15.0`），并在 [roadmap.md](../roadmap.md) §1.3 登记。
