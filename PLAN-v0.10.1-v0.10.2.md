# Iris v0.10.1（纯文档补丁）+ v0.10.2（代码补丁）方案

> **状态（v0.10.1 落地后订正）**：本文件是**规划提案的历史快照**，不再是权威来源。
> 落地后的权威文档是 [docs/debt.md](docs/debt.md)（债台账，唯一维护处）与
> [docs/m3f/plan.md](docs/m3f/plan.md)（施工计划）。二者与本文件冲突时以它们为准；
> 本文件按「历史不重写」原则保留，供对照最初的调查证据与判断。


> 生成日期：2026-12-09
> 基线：`branch-v0.10.0` @ `756d897`（v0.10.0 进行中，最新 tag 为 `v0.9.0`）
> 契约基线：`docs/spec.md` v0.47（冻结）· `docs/commands.md` · `docs/platforms.md` · `docs/decisions.md`（33 个 ADR）
> 调查方法：只读。三轮——① 设计评审（4 张实机截图 + 60 张视觉基线 + 全仓实现）② 技术债盘点（文档 23 项必须修 / 代码 12 项必须修）③ 门禁覆盖矩阵（21 条设计规则 + 6 条文档规则 + 28 步门禁）
> 性质：本文件是**规划提案**，不是契约。落地时须按 `docs/README.md` 维护规则 2 的顺序（vision → platforms → spec → architecture → roadmap → decisions → glossary / AGENTS）拆成 `docs/debt.md` 与 `docs/m3f/plan.md`。

---

## 0. 怎么读这份文档

| 你想知道的 | 看哪一节 |
|---|---|
| 为什么要做这件事（不是"再修几个 bug"） | §1 |
| 债有多少、什么形状、该不该清 | §2（结论在 §2.8） |
| 方案分几个版本、先后顺序、硬前置 | §3 |
| **v0.10.1 纯文档补丁做什么** | §4（D0–D6） |
| **v0.10.2 代码补丁做什么** | §5（S1–S4） |
| 哪些事明确不做、为什么 | §6 |
| 怎么验证 | §8 |
| 会踩什么坑 | §9 |
| 上一轮设计评审的完整结论（色彩/线条/动效/布局/功能设计 + 五个问题） | 附录 A |
| 数字口径与出处 | 附录 B |

**一句话结论**：债需要清，但分三类、只该清两类。核心不是"修实现"，是**先把门禁的判据从外壳层补到纸面层**——因为同一类缺陷在这个项目里已经复发过三次，而项目自己的文档已经写下了病因和解法。

---

## 1. 背景：为什么做这件事

### 1.1 项目自己的历史已经写下了病因

`docs/design/README.md:184-190` 记着两次同样的失败：

> **v0.5.1 回填**：下表三行此前标「已修」但实际未修——S4/S5/S6 各自复发了一次…**根因是这三条没有门禁，只靠人工评审把关**。
>
> **v0.5.2 补**：`PropertiesPanel.module.css:124-125` 在 v0.5.1 仍是字面值（`accent 45%` + `outline-offset: 1px`）——v0.5.1 的 S3 提交信息声称「已改走 `--focus-outline` / `--focus-offset`」，实际未改，且被当时门禁的三处死代码漏过（`HAIRLINE_PROPS` 从未被调用，`check_value()` 只在 `prop in SPACING_PROPS` 时调用）。v0.5.2 **同时修掉实现与门禁**。

同一节还有一个标题叫「**为什么此前门禁全绿而界面依然难看**」（`design/README.md:268`），结论是：

> `check-design-consistency.sh` 的 13 条规则全是**一致性**判据（不许写死 px、不许引用未定义 token、不许死 token、热区 ≥24×24……），**没有一条管「看不看得见」**。

v0.9.0 据此补了规则 14–18（相邻面差 / hover 可见度 / 最小字号 / 状态不派生自强调色 / 外壳结构线位置），并由 ADR-0030 裁定「视觉层的可感知判据自 v0.9.0 起入门禁，违反即与 S2 同级」（`decisions.md:526`）。

### 1.2 本轮发现的正是这五条判据的盲区

规则 14–18 **只覆盖外壳（`--shell`）这一层**：

| 规则 | 实际检查面 | 盲区 |
|---|---|---|
| 14 相邻面差 ≥1.2:1 | 只判 `paper↔shell` 与 `raised↔shell`（`check-design-consistency.sh:843`）；注释 `:839-841` 自陈「paper 与 raised 不相邻（raised 只出现在 shell 上），故不判」 | **这个前提与实现不符**：`--raised` 实际被用在 `--paper` 上 6 处，浅色下 `--raised` 与 `--paper` 完全同值（`tokens.css:38` / `:46` 均为 `#fefdfb`），对比度 1.00:1 |
| 15 hover 可见度 ≥1.15:1 | 只判 `--hover` 叠 `--shell`（`:889`） | `--hover` 叠 `--paper` 实测 **1.01:1**（等于没有反馈），12 处调用点 |
| 18 状态不派生自 `--accent` | `STATE_TOKENS` 10 项（`:909-913`） | **不含 `--focus-outline`**，而它的值就是 `color-mix(--accent 45%)` |

**后果**：纸面这一层的可见性完全没有机械检查。于是——

**`src/editor/DocEditor.tsx:183-185` 把 CM6 文本选区底色设成 `var(--raised)`，浅色下 `--raised` 就是 `--paper`：在编辑器里选中文字完全不可见。** 而 `tokens.css:282-284` 自己写着「原生 `::selection` 必须与 CM6 的 `.cm-selectionBackground` 同色——同一个「选中」在两处不同色是缺陷」，`::selection` 用的是 `--selection`（1.34:1，可见）。

同一根因让 **6 处选中态在浅色下是对比度 1.00:1 的空操作**：⌘K 选中行、⌘P 选中行、搜索选中行、表格选中单元格、CM6 文本选区、补全弹窗选中项。**实机截图里命令面板没有任何一行有选中底色——按 ↓ 看不出选中了哪一条。**

而 `spec.md:381` 早就把答案写好了：

> **纸面浮层同理**：`--raised` 与 `--paper` 同值，在 `--paper` 底上 `--raised` 是空操作，**此时选中改用 `--shell`**（与「外壳上提亮到 `--raised`」互为镜像），仍是面表达、不派生自 `--accent`——v0.9.0 的导出对话框格式 chip 曾因照抄 `--raised` 而两个选项长得一模一样。

`spec.md:384` 也明写「CM6 的 `.cm-selectionBackground` 与原生 `::selection` 必须同色」。**只有导出对话框按契约修过（`ExportDialog.module.css:62`），其余 6 处全部违反。**

### 1.3 所以这不是"再修几个 bug"

这是**同一类缺陷第三次复发**，而且项目已经用两次补丁（v0.5.1 / v0.5.2）总结出解法：**同时修实现与门禁**。

本轮的核心不是修实现，是**先把判据补到纸面层**。这正是"文档先行"在这个项目里的确切含义——`docs/README.md` 维护规则 4 写着「文档中的『必须』都要有测试、bench 或 E1 证据对应」，而现在大量「必须」没有对应的机械检查。

---

## 2. 技术债评估

### 2.1 三类债，性质完全不同

| 类 | 特征 | 规模（本轮实测） | 处置 |
|---|---|---|---|
| **A · 契约违反型** | 契约写了、实现没达标；**会持续产生新缺陷** | 18 处纸面 token 空操作（6 选中 1.00:1 + 12 hover 1.01:1）+ 4 处选中项 hover 零反馈 + 1 处 toast 退场缓动 + 1 处筛选框焦点环被抑制 + 1 处 callout 渲染泄漏原始关键字 + 1 处右栏 tab 2px 墨线逃过规则 16 | **必须清**（v0.10.2），且先补门禁（v0.10.1） |
| **B · 文档漂移型** | 同一事实多处各写一遍、部分已过期；**会误导评审与实现** | **23 项必须修 + 8 项建议修**；债无单一台账（34 条 ADR 重估触发 + 13 个文档 ~70 条残余） | **必须清**（v0.10.1） |
| **C · 结构型** | 规模 / 边界 / 死资产；**清理代价远超补丁** | `App.tsx` 3328 行 / 53 useState / 14 项职责；Rust 侧 13 个 >500 行文件（`index.rs` 3808）；5 组命令分支零测试；19 个模块零测试；10 个零引用 TS export；3 处注释与实现不符 | **不动**（推 M4/M5 或接受） |

### 2.2 A 类 · 契约违反型（逐条）

| # | 缺陷 | 证据 | 契约依据 | 影响 |
|---|---|---|---|---|
| A1 | **P0**：编辑器文本选区不可见 | `DocEditor.tsx:183-185` `.cm-selectionBackground { backgroundColor: var(--raised) }`；浅色 `--raised` = `--paper` = `#fefdfb` | `spec.md:384` + `tokens.css:282-284`（「必须同色」） | 浅色下选中文字完全不可见 |
| A2 | ⌘K 选中行不可见 | `CommandPalette.module.css:52` `.selected { background: var(--raised) }`（浮层底是 `--paper`） | `spec.md:381` | 键盘 ↓ 看不出选中项 |
| A3 | ⌘P 选中行不可见 | `QuickOpen.module.css:53` | 同上 | 同上 |
| A4 | 搜索结果选中行不可见 | `SearchPanel.module.css:69` | 同上 | 同上 |
| A5 | 表格选中单元格不可见 | `editor.css:273` `.cm-table td/th.cm-table-sel { background: var(--raised) }` | 同上 | 表格拖拽选区无反馈 |
| A6 | 补全弹窗选中项不可见 | `DocEditor.tsx:361` `.cm-tooltip-autocomplete > ul > li[aria-selected] { background: var(--raised) }` | 同上 | `[[` 补全看不出选中项 |
| A7–A18 | 12 处纸面 hover 是 1.01:1 空操作 | `PropertiesPanel.module.css:268`、`CommandPalette.module.css:48`、`QuickOpen.module.css:49`、`SearchPanel.module.css:65`、`ExportDialog.module.css:46`、`ViewPane.module.css:81`/`:213`、`BoardPane.module.css:100`、`CellEditor.module.css:84`、`Button.module.css:92`（`.ghost`）、`Button.module.css:64`（`.secondary` 的 paper 调用点）、`DocEditor.tsx:216`（`.cm-block-id-source` 把 `--hover` 当**静态底色**用） | `spec.md:380`「hover 可见度 ≥1.15:1」 | 浮层 / 表格 / 看板 / 单元格编辑器全部无 hover 反馈 |
| A19–A22 | 4 处「选中项 hover 零反馈」 | `BacklinksPanel.module.css:117` vs `:122`、`:256` vs `:262`、`SettingsPanel.module.css:60` vs `:66`、`FileTree.module.css:456` vs `:462`——选中规则与 hover 规则同特异度且后置，hover 被吃成 `--raised` | `spec.md:380` | 悬停当前项零反馈 |
| A23 | toast 退场缓动与契约冲突 | `App.module.css:299` `.toastLeaving { animation: fadeOut var(--dur-fast) var(--ease) }`（ease-out）；其它退场（`Overlay.module.css:69`/`:74`、`BacklinksPanel.module.css:289`）都用 `--ease-in` | `spec.md:387`「退场与过渡是契约的一部分」+ 要求退场用 `--ease-in` | 契约与实现冲突，按铁律 3 即缺陷 |
| A24 | 侧栏筛选框无焦点环 | `FileTree.module.css:112` `.filterInput { outline: none }` 与全局 `tokens.css:30` `:where(input):focus-visible` 特异度打平（均 0,1,0），而 `main.tsx:3` 先加载 `tokens.css`、CSS Module 后注入 → 模块规则胜出；全文件无 `.filterInput:focus-visible` | `spec.md:361`「焦点环统一 2px 朱砂 45%」约束可聚焦控件 | 键盘用户在筛选框无焦点指示（WCAG 2.4.7） |
| A25 | callout 渲染泄漏原始类型关键字 | `04-editor-longform.wide.png` 里渲染成 `提示 note 提示`（本地化标签 + 原始类型 `note` + 标题三者并列）；定位 `editor/longformViews.ts` 的 callout 徽记 | `spec.md:217` 类型封闭清单 | 原始语法泄漏到界面 |
| A26 | 右栏 tab 激活态 2px 墨色结构线逃过规则 16 | `BacklinksPanel.module.css:54` `.tab[aria-selected="true"] { border-bottom-color: var(--ink) }`——拆成 `border-bottom-color` 声明，而规则 16 的 `BORDER_PROPS`（`:978`）只含 5 个简写属性；`.tab` 也不在 `REGION_LINES`（BacklinksPanel 只登记 `.panel`）也不匹配 `CHROME_LINE_OK` | `spec.md:360` + 规则 16（v0.10.0 刚立的区域线白名单） | v0.10.0 刚立的契约被同一批改动里的另一处违反 |

**另有三处与 A 类同源但归入 S3 的视觉修正**（无 spec 条款、无门禁覆盖，属交互打磨）：激活标签 2px `--ink` 指示线（`TopBar.module.css:124-133`，全界面最重的一条线）、设置面板 520px 固定高度留约 105px 死空间（`SettingsPanel.module.css:9`）、`src/ipc/exportAssets.ts:54` 导出 SVG 的 `fill="#2b2c2e"` 与 `--ink`（`#1b1a18`）已漂移。

### 2.3 B 类 · 文档漂移型（23 项必须修）

| # | 事实 | 正确处 | 过期处 |
|---|---|---|---|
| B1 | 视觉基线张数 **60** | `gates.sh:463`、两份 `gates.txt`、磁盘 60 张 PNG | **8 处写 59**：`roadmap.md:75`/`:76`、`decisions.md:533`/`:567`（**同行自相矛盾**：`decisions.md:567` 同时写「视觉回归 60/60 全红…59 张像素对拍全部超阈值」与「gates.txt 里 60 张 `0.000%`」）、`visual-regression.mjs:312`（同文件 `:13` 写「实测 60/60 DIFF」）、`accept-visual-baseline.sh:5-6`/`:421`（**算式本身不成立**：34 状态 × 2 视口 = 68，却写 44；真实口径是 23 wide-only + 2 narrow-only + 10 双视口 = 35 状态 → 23+2+20 = 45 张 light）、`measure-chrome.mjs:7`、`accept-chrome-geometry.sh:9`。**`docs/m3/acceptance.md:151` 记录 v0.5.2 曾在同一脚本同一位置修过 29/39 → 32/42 的同类漂移** |
| B2 | 测试数 **658 passed \| 1 skipped (659)** | `v0.9.1/gates.txt:823-824`、`v0.9.0/gates.txt:954-955` | `measure-chrome.mjs:7`、`accept-chrome-geometry.sh:9` 写「655 个测试」 |
| B3 | 内核模块数 **18** | `architecture.md:59`「18 个模块，M3 S2 增 `export`」+ §2 表 18 行 + `lib.rs:6-23` 18 个 `pub mod` | `architecture.md:157`「当前 17 个」（**同文件自我矛盾**）、`glossary.md:40` 列 17 个（漏 `export`）——且 glossary 自称「以 `lib.rs` 的 `pub mod` 与 `architecture.md` §2 表为准」却自带一份过期副本 |
| B4 | 命令标题 | `commands.rs:274`「切换源码模式」 | `commands.md:27`「源码模式切换」 |
| B5 | 命令里程碑 | `commands.rs` 的 `milestone` 字段 | `commands.md` 6 条不一致：`folder.create` v0.2.3↔M1a（`:20` vs `:169`）、`view.create`/`view.addRow` M2↔M2 S5（`:37`/`:38` vs `:379`/`:394`）、`export.docx`/`export.pdf`/`export.typst` M3↔M3 S2（`:41`-`:43` vs `:427`/`:444`/`:461`）。可见性列 34/34 一致 |
| B6 | 命令参数 | `commands.rs:373-388` 三参数（`folder` 必填 / `name` 必填 / `row_type` 可选） | `commands.md:37` 写 `folder, name`，缺 `row_type?`——**与同文件 `:332` 维护节自述矛盾**（「v0.4.1 … `view.create` 新增可选 `row_type` 参数」） |
| B7 | `editor.focusMode` 不在 registry | `commands.rs::registry()` 34 条 | `commands.md:28` 登记 35 行（公共 / M4）——与 `commands.md:10`「宿主可列出并执行全部命令」冲突：`command_list` 走 registry，该命令永不会被 ⌘K 列出 |
| B8 | 代码描述落后于 spec | `spec.md:390` + `commands.md:187` 均为**五项**（含 v0.45 新增的章节编号） | `commands.rs:130` `app.openSettings` description 仍是「主题/字号/栏宽/关于」四项 |
| B9 | `--dur-exit` = **120ms** | `tokens.css:178`；`App.tsx:2712` 用 `motionMs("--dur-exit")` | **4 处写 160ms**：`App.tsx:2700` 注释、`BacklinksPanel.tsx:42` 注释、`design/README.md:97`、`m1a/results.md:107`。（`SettingsPanel.tsx:79` 的「160ms 进入动画」= `--dur-enter`，正确） |
| B10 | 字号**六档** | `spec.md:362`/`:492`④、`tokens.css:129-136` | `roadmap.md:72`、`:123` 写七档——`roadmap.md:166`（v0.9.1 行）自述「顺带订正本表 v0.9.0 行的『字号七档』为六档」但**只改了 `:165`** |
| B11 | M3e 已收口 | `m3e/README.md:3`、tag `v0.9.0` | `roadmap.md:78`「状态（2026-12-08）：v0.9.0（本分支）进行中」 |
| B12 | 当前里程碑 **M3f** | `check-doc-sync.sh:33` `CURRENT_MILESTONE_DIR="docs/m3f"` | `check-doc-sync.sh:32` 注释说「v0.9.0：…当前里程碑为 M3e」；`docs/README.md:39` 推荐阅读顺序仍写「**当前 M3e**」；`m3f/README.md:25` 把**已完成**的 `CURRENT_MILESTONE_DIR` 改动列为待办契约门槛 |
| B13 | `visual-baseline-win32/` **已删** | `m3e/acceptance.md:44`（S7）、`m3e/results.md:31` | `roadmap.md:75`、`design/README.md:346` 写「随重拍失效（v1.1 补）」暗示仍存在；`m3f/README.md:19` 写「Windows 视觉基线仍在 v1.1」。目录实际不存在 |
| B14 | 字体三项承诺的交付版本 | `roadmap.md:167`（v0.10.0 = M3f 区域结构线）、`:94`（字体栈归 M4 / v0.11.0） | **15 处指向 v0.10.0，0 处承接**：`spec.md:265`/`:382`/`:491`（§6 v0.46 行）、`platforms.md:51`/`:53`、`tokens.css:120-121`、`design/README.md:233`/`:345`、`decisions.md:524`/`:533`、`m3e/README.md:16`/`:29`、`m3e/results.md:29`/`:77`、`m3e/acceptance.md:16`。**同一件事被同时承诺给 v0.10.0 与 v0.11.0** |
| B15 | `platforms.md:53` 引用小节号 | `m3e/results.md:75` 是 `## 6. v0.10.0 输入` | `platforms.md:53` 写「见 `m3e/results.md` **§4**」（`:43` 是 `## 4. 本轮修掉的既有缺陷`）。`check-doc-links.sh` 只验文件存在，不验小节号 |
| B16 | spec §6 ↔ §3.5 **正向缺口** | — | `spec.md:360`「**区域线必须与相邻面直接相邻**——中间不得夹着拖拽条死区或别的面（**v0.10.0** 实测发现…已由 `--resizer-overlap` 消除）」带「必须」+ v0.10.0 标记，`spec.md:496`（v0.47 行）①③④ 无此项 → **违反 `docs/README.md:46` 维护规则 3「冻结项：修改必须在 spec §6 登记」** |
| B17 | spec §6 ↔ §3.5 **反向缺口** | — | `spec.md:494`③ 声明「§3.5『界面尺度』补侧栏 / 右栏缺省宽度以 `tokens.css` 的 `--sidebar-w`（272px）/ `--panel-w`（264px）为唯一来源…由规则 20 断言」，但 `spec.md:361` 全文无 `--sidebar-w` / `--panel-w` / 272 / 264（`grep` 只命中 `:494` 一行） |
| B18 | `--hairline` → `--quote-bar` / `--line` 改名 | `spec.md:492`⑤ | 只落地了 `:373`（引用条用 `--quote-bar`）；`:371`（代码块「发丝描边（`--hairline`）」）与 `:375`（hr「1px `--hairline`」）未落地 |
| B19 | 标题行高 **1.4** | `spec.md:369` + `editor.css:488/495/502` 用 `--lh-tight`（`tokens.css:140` = 1.4） | `design/mockups/shared.css:151-153` `.prose h1/h2/h3 { line-height: var(--lh-head) }` = 1.25；`editor.css:483-485` 注释自称「数值与 `docs/design/mockups/shared.css` 的 `.prose` 基线一致」——**不成立**。规则 21 只查 token 名 / 字号 / 断点，不查值 |
| B20 | 门禁报错文案指向不存在的 token | `tokens.css` 92 个 token | `check-design-consistency.sh:15`/`:648`/`:668` 三处写「边框必须走 `var(--border)`」，**`--border` 定义数 = 0**（`var(--border)` 全仓零命中，`:1337`/`:1551` 是临时目录里的自检夹具）；`:651`/`:669` 提到 `var(--view-toolbar-h)` 同样不存在。`design/README.md:341` 自述「规则 19 让规则 9 重新生效」——规则生效了，但**修复指引指向一个不存在的 token** |
| B21 | 孤立文档 | — | `docs/m0/perf.md`（零入链）、`docs/m3/handover-v0.6.2.md`（零入链 + 内容过期：`:27`「`gates.sh` 24 PASS / 2 SKIP / 2 FAIL」而现为 28 步；`:39`「`docs/m3/evidence/v0.6.2/` 该目录当前空着」而现已有 gates.txt / m2-settings / shell-tabs / visual-baseline）+ `docs/m3/evidence/v0.6.2-windows/README.md`（唯一入链来自上一条） |
| B22 | 引用不存在的路径 | — | 5 项：`docs/design/visual-baseline-win32/`（已删）、`docs/m3/evidence/v0.9.1/gates-final.txt`（`decisions.md:581` 声明但未产出）、`docs/m3f/{plan,acceptance,results}.md`（`check-doc-sync.sh:91/99/114/160/194/201/205` 引用，靠 `[ -f ] \|\| continue` 静默跳过）、`docs/m3e/plan.md`、`benches/`（`spec.md:423`「固定基准脚本（`benches/`）」，根级无，实际在 `crates/iris-core/benches/m0.rs`） |
| B23 | IPC 目录不完整 | `src-tauri/src/main.rs:50-77` 注册 **26** 个 | `commands.md:64-85` 只读 IPC 表只列 **20** 个，**缺 `command_execute`（唯一写通道）与 `command_list`（命令清单接口）——活文档零提及**（只在 `docs/m0/*.md` 历史文档出现），另缺 `asset_url`（只在 `:283` 的 M3 S0 冻结节出现，未进主表） |

**建议修 8 项**：

| # | 项 | 证据 |
|---|---|---|
| B24 | spec §3.5 内部：主题化（3 项）vs 设置面板（5 项） | `spec.md:389`「M2 只交付深浅主题、字号、栏宽；字体、强调色、段首缩进在 M4 交付」vs `:390`「**五项**：…**章节编号（v0.45 新增）**…关于」；§6 v0.45③ 只登记了「设置面板」条，`:389` 未同步 |
| B25 | 29 个历史文档无归档 banner | `check-doc-sync.sh:235` 规则 4 只覆盖 `docs/{m1a,m1b,m2,m3}/archive/*.md`（maxdepth 1）。缺 banner：`docs/m0/*.md`（11 个全部）、`docs/m1a/{README,acceptance,results}.md`、`docs/m1b/plan.md`、`docs/m2/{plan,s6-closeout}.md`、`docs/m3/{plan,s7-closeout}.md`、`docs/m3c/{README,acceptance,results}.md`、`docs/m3d/{…}`、`docs/m3e/{…}` |
| B26 | `docs/README.md` 阶段表自身不一致 | `:22`（M0）与 `:23`（M1a）链 results + 证据 manifest；`:25`（M2）只链 acceptance.md，**不链 results.md 也不链 evidence/README.md**；`:26`（M3）链 plan/acceptance/results；`:27-29`（M3c/M3d/M3e）链 README/acceptance/results；`:30`（M3f）只有 README.md |
| B27 | 证据目录 README 覆盖不齐 | 有 README：`docs/m3/evidence/{v0.5.1,v0.5.2,v0.5.3,v0.6.2-windows}/`；无 README：其余 12 个版本目录。`v0.9.1/` 只有 `gates.txt`（`v0.9.0/` 有 33 个文件） |
| B28 | spec 用内核函数名指代 IPC | `spec.md:47`/`:426`/`:495` 用 `read_doc` / `write_doc`（内核 Rust 函数名 `iris_core::vault::read_doc` / `iris_core::write::write_doc`），IPC 实际叫 `doc_read`（`main.rs:53`） |
| B29 | 重复维护（同一事实多处定义 = 漂移源） | 视觉基线张数 **49 处提及 / 19 文件**（`design/README.md:107` 已自认「复述就会再次漂移…改为只指向该节、不复述数字」但**未推广**）；门禁步数「28 步」**30+ 处 / 15 文件**（`gates.sh:36` 自陈是活断言）；焦点环「2px 朱砂 45%」4 处 / 3 文件；字体承诺 15 处 / 11 文件；右栏退出时长 4 处 / 4 文件 |
| B30 | 证据目录与里程碑目录分叉 | `scripts/lib/evidence-out.sh:33` **硬编码 `docs/m3/evidence/v${ver}`**，而 `check-doc-sync.sh:33` 的当前里程碑是 `docs/m3f` → M3c/M3d/M3e/M3f 的证据全堆在 `docs/m3/` 下，这四个里程碑目录**没有 `evidence/`**。`check-evidence-writes.sh` 只拒 `docs/(m1a\|m1b\|m2)/evidence` |
| B31 | 规则 4 / 规则 8 的「只查名字不查值」盲区 | `all_defined`（`:326-330`）= tokens.css ∪ **所有** `src/**/*.css` 里的 `(--X):` 声明 → 组件局部 token 也算「已定义」，「tokens.css 是唯一来源」不受规则 4 保护。现存实例：`FileTree.module.css:151 --depth: 0`、`editor.css:88-145` 的 `--callout-bar` / `--callout-tag-ink`（5 组） |

### 2.4 门禁覆盖盲区（A 类债反复复发的根因）

**完全无机械检查的契约 7 项**：

1. 命令注册表 ↔ `docs/commands.md`（铁律 9）——`commands.md:311` 自陈「代码注册表必须与这里同步，不以代码生成替代评审」= 纯人工
2. 命令 `title` / `description` 文案质量——`commands.rs:1032` 只断言**非空**，而 description 确实渲染到用户界面（`CommandPalette.tsx:139-140`）
3. 事件登记 ↔ `docs/commands.md`——`event.rs:13-48` 的 8 个 `KernelEvent` 变体与 `commands.md:100-113` 无对拍；`event.rs:38` 注释自陈「此前注释里的 `render` 与 commands.md 事件载荷都不一致」——**漂移已发生过**
4. 平台承诺（铁律 7）——唯一涉及是 `check-doc-sync.sh:97` 把 `platforms.md` 纳入规则 2（过期措辞）
5. spec §3.5「界面尺度」「字体栈」「光标与当前行」「elevation」「装饰层三态 / 脚注 / 页边槽 / CJK / 主题化 / 设置面板」——44px 顶栏 / 32px 树行 / 30px 状态栏 / 38px 右栏 tab / 120–230px 标签的值全部无人查；唯一机械手段 `accept-chrome-geometry.sh` + `measure-chrome.mjs` **都不在 28 步**
6. `.iris/` 写入面白名单（铁律 1）——只有 E1 脚本 `accept-s1.sh:150-171` / `accept-s3.sh:97-107`（都不在 28 步）验证「删 `.iris` → 重建 → 文件 hash 不变」；`cargo test` 侧断言的是「重建不写 vault」，**不是**「`.iris/` 里没有不可再生数据」
7. spec §6 变更记录完整性——唯一读 `spec.md` 的脚本是 `check-doc-sync.sh`（`:70` 存在性 / `:77` 第 3 行版本号）

**自检夹具缺口（`roadmap.md:76` 的 DoD 断言在当前脚本上不成立）**：

DoD 写「质量规则自检（**每条至少一条 `expect_fail` + 一条 `expect_pass`**）通过」，实际（`check-design-consistency.sh:1431-1554`，共 37 `expect_fail` + 9 `expect_pass` + 1 基线）：

- 规则 1b（motion 兜底表）、规则 5b（`--muted` 派生中间变量被 `color` 消费）、规则 3 的 TS 侧、规则 9/10/11/12 的 TS 侧**无任何 `expect_fail`**
- **15 条规则无 `expect_pass`**（1、2、3、4、5、6、8、10、12、13、14、15、17、18、20）
- 只有 6 条规则（7、9、11、16、19、21）同时有正负向夹具
- **规则写错了也不会被发现**
- 另：`lib/changed-tier.sh --self-test`（34+1 条断言）**无人调用**——不在 `gates.sh` 28 步、不在 `gates.sh --self-test`、不在 `ci.yml`
- 已入库证据早于当前脚本：`v0.9.1/gates.txt` 记 39 条夹具行，脚本现有 46 条（差 7 条是 v0.47 / ADR-0033 新增的区域线夹具）

**规则 16 三处已被触发的结构盲区**（v0.10.0 刚立的契约被同一批改动违反）：

| 实例 | 为什么打不到 |
|---|---|
| `BacklinksPanel.module.css:54` `.tab[aria-selected="true"] { border-bottom-color: var(--ink) }` | 拆成 `border-bottom-color` 声明；`BORDER_PROPS`（`:978`）只含 5 个简写属性。基线 `.tab { border-bottom: 2px solid transparent }`（`BUILTIN_LEGACY` `:289-290`）提供线宽线型 → **右栏 tab 激活态有一条 2px 墨色结构线**，而 `.tab` 不在 `REGION_LINES`（BacklinksPanel 只登记 `.panel`）也不匹配 `CHROME_LINE_OK` |
| `BacklinksPanel.module.css:127` `.item[data-dangling="true"] { border-left-style: dashed }` | 同上；且即便写成简写，`CHROME_LINE_OK` 里的 `dashed` 子串也会放行 |
| `ViewPane.module.css:225` `.row td[data-editable="true"]:hover { box-shadow: inset 0 -1px 0 var(--text-secondary) }` | 规则 16 **不检查 `box-shadow`**；规则 3/7 查但 1px 在 `HAIRLINE_PX_OK` 豁免 |

**`CHECKED_PROPS` 只 28 个属性**（`:238-250`）= `SPACING_PROPS`（font-size / border-radius / padding* / margin* / gap / row-gap / column-gap）+ `HAIRLINE_PROPS`（border* / outline* / box-shadow）。**不在内**：`width` / `height` / `max-*` / `min-*` / `top` / `right` / `bottom` / `left` / `inset` / `opacity` / `z-index` / `transform` / `flex-basis` / `letter-spacing` / `text-indent` / `border-*-color` / `border-*-style` / `background` / `transition` / `animation` / `outline-offset`。仓库现存 20+ 处 px 字面量落在这些属性上（浮层边距 `32px` 在 8 文件 12 处无 token；`outline-offset` **11 处硬编码 vs 2 处 token**）。

**规则 4/8 的值盲区**：92 个 token 里值被机械判定的约 30 个（规则 1 / 1b / 2 / 13 / 14 / 15 / 17 / 18 / 19 / 20），其余 60+ 个无人查，其中直接对应 spec §3.5 明文判据的有：`--text-secondary` ≥4.5:1、`--muted` ≥3:1、`--danger` vs `--accent` ΔRGB 82/95、`--border-control` ≥3:1（WCAG 1.4.11）、`--focus-outline` = 2px 朱砂 45%、`--dur-*` = 120/160/200ms、`--topbar-h`=44 / `--row-h`=32 / `--statusbar-h`=30 / `--panel-tab-h`=38 / `--tab-min-w`=120 / `--tab-max-w`=230 / `--content-width`=68ch。

**28 步内零覆盖的契约**：spec §4 性能预算全部硬门槛（7 个 `perf-*.sh` 全靠手动；`gates.sh:467` 的「基准可编译」只是 `cargo bench --no-run`；`cargo test` 里 perf 相关全 `#[ignore]`）；系统 chrome 几何（`measure-chrome.mjs` / `accept-chrome-geometry.sh`）；全部 E1 `accept-*.sh`（除 `accept-m3-export.sh`）。

**其它门禁盲区**：`check-boundaries.sh` 只扫 `$ROOT/src`（`:165`）——**`crates/` Rust 侧零网络无任何门禁**（`Cargo.toml` 无 reqwest/hyper/ureq/curl 是现状不是断言）、`src-tauri/` 不在扫描范围、R3 清单不含 `sendBeacon` / `EventSource` / `WebRTC` / `importScripts`；`check-evidence-writes.sh` 只 `find scripts/`（`:45`）；导出依赖两处漂移无门禁（`export-pins.json:12-13` 的 `typst.crate: "0.15.1"` vs `Cargo.toml:28-31` 的 `=0.15.1`；`export/mod.rs:28 PANDOC_VERSION_PIN = "3.14"` vs `export-pins.json:4` ——`mod.rs:7` 注释自称「同源」但常量是字面量、**不读 JSON**，升级 Pandoc 需改 6 处）；方言三形态门禁缺口（`m3_corpus.rs:31-41` 的 `DIALECT_ITEMS` 只有 9 项，缺 `spec.md:197-212` 的「块 ID / 块引用 / 嵌入」3 项；§2.7.1 的 21 项标准 Markdown 构造无对应清单断言；`forms` 的**内容**不与实现对拍，只查非空）；`DECL_RE`（`:367`）要求结尾分号（规则块最后一条无分号的声明对规则 3/4/5/7/16/19 全部不可见，当前未触发但属潜伏缺口）。

**只跑 commit 层的路径**（`changed-tier.sh:30-52` 的 21 条 `BEHAVIOR_PATTERNS` 之外）：`docs/**`、6 个 `check-*.sh`、`scripts/visual-regression/**`、31 个 `accept-*.sh`、7 个 `perf-*.sh`、`measure-chrome.mjs` / `gen-vault.mjs` / `crash-app*.sh` / `disk-full-*.sh`。**即所有「契约文字」与「检查器本身」的改动都缺少行为层验证**（无 `cargo test` / `pnpm test` / `pnpm build` / Tauri 构建 / 黄金对拍 / 崩溃烟测）。

**门禁自身的成本与口径**：`gates.sh` 完全不计时（`run` / `run_export` / `run_vr` / `run_golden` 只输出名称、命令、PASS/FAIL/SKIP）；release 28 步实测 ≈ **9 分钟**（`v0.9.1/gates.txt` 的 `date=2026-12-09T05:30:24Z` → 文件 mtime `13:39:24` 本地，`dirty=no`，cargo 缓存热）。`gates.sh:31` 的「commit 18 步……秒级」与 `AGENTS.md:17` 是**注释断言、无证据支撑**——commit 层含 `cargo clippy --locked --all-targets`，冷缓存下不可能秒级。`check-design-consistency.sh` **无缓存**（`grep -n "cache\|缓存\|mtime\|sha256\|hashlib"` 零命中），全量重扫 24 个 CSS × 8 遍 + 183 个 TS/TSX × 5 遍 + 12 份设计资产；`--self-test` 跑 47 次 python3 + ~94 次目录树复制。

**SKIP 与 DoD**：`gates.sh:380-384` 的可 SKIP 名单 5 项（导出依赖 / cargo test / bindings 漂移 / 黄金样例对拍 / 视觉回归）。pypdf 不可用 / Chrome 不可用 / runner exit 77 → `gates.sh` 返回 **3** → `docs/m3e/acceptance.md:56` 与 `roadmap.md:76`/`:88` 的「28 步全绿零 SKIP」DoD **不成立**。`GATES_ALLOW_SKIP=1` 会打印「SKIP 不计入失败」后 **`return 0`**——汇总行仍是 `skipped=N`，但退出码 0 会被只判退出码的调用方读成「全绿」。

### 2.5 C 类 · 结构债（不动，记入台账）

**规模**：`src/App.tsx` **3328 行**（JSX 从 `:2748` 起 → 逻辑 2747 行 / 渲染 580 行）/ **53 个 `useState`**（49 个连续排在 `:141-238`）/ 49 `useCallback` / 25 `useEffect` / 35 `useRef` / **14 项职责**（vault 生命周期、文档会话 + tab、保存协调 + 冲突、命令分发器 19 个显式分支、浮层状态机、布局与响应式、外观偏好、编辑器装饰数据源、文件树数据、视图编排、属性写同步、toast 系统、Windows 自绘标题栏、E2E 测试钩子 60+ `testMarker` 调用点）。前端另有 9 个 >500 行文件（`FileTree.tsx` 1320、`dialect.ts` 1274、`longformViews.ts` 1235、`ViewPane.tsx` 908、`blockIds.ts` 844、`DocEditor.tsx` 804、`tableGrid.ts` 747、`tableViews.ts` 706、`PropertiesPanel.tsx` 512）；Rust 侧 13 个 >500 行（`index.rs` 3808、`view.rs` 2592、`parser.rs` 2372、`commands.rs` 2305、`session.rs` 2183——单个 `Session` 暴露 46 个 `pub fn` 横跨 vault / 写入 / 索引 / 查询 / 视图 / 属性 / 搜索 / 导出、`properties.rs` 1960、`export/filter.rs` 1542、`vault.rs` 1120、`write.rs` 1110、`src-tauri/src/ipc.rs` 856、`watcher.rs` 855、`resolver.rs` 724、`view_state.rs` 711）。

**层级方向无门禁**：`check-boundaries.sh` R1–R4 只拦 `invoke(` / `plugin-fs` / `plugin-http` / `node:*` / `fetch(` / `XMLHttpRequest` / `WebSocket` / Tauri 平台 API，**没有一条规则管层级方向**。现存三条跨层双向边：`editor/longformViews.ts:29` → `shell/breakpoints`（值）、`shell/ViewPane.tsx:16` → `editor/autosave`（值）、`ipc/exportAssets.ts:8` → `editor/renderMermaid`（值）。`dialectField.ts:3-8` 已为断环做过一次手工补丁。

**测试覆盖缺口**：`src/**/__tests__/` 60 个测试文件 658 用例，但 **5 组命令分支零覆盖**（`export.docx`/`export.pdf` `App.tsx:2398`、`search.fullText` `:2374`、`table.*` 前缀 `:2409`、`view.create` `:2455`、`links.rewrite` + `retryRewrite` `:1092`，以及必填参数兜底 toast `:2461`）——**`view.create` 的 v0.9.0 缺陷（`:2456-2458` 注释记录「⌘K 入口落到兜底 → INVALID_PARAMS」）无回归测试**。`App.test.tsx` 1861 行只覆盖 5 个主题。19 个模块零测试（含 `motion.ts` 33 行、`recentVaults.ts` 105 行、`BoardPane.tsx` 217 行、`usePropertiesPanel.ts` 243 行）。`SettingsPanel.test.tsx:47-53` 的几何断言是 `expect.any(Object)` × 2 + `expect.any(Array)`——**空转**。`ViewPane` 列宽防抖落盘竞态（`saveTimerRef:188`）无测试。

**死资产**：`Registry.plugins_enabled` 只写不读（`properties.rs:708`，写 `:790`/`:988`，零读点；`parse_plugin_level:979` 整个函数只为它存在）；`Registry.raw_keys` 生产只写（读仅在自身单元测试 `:1935-1937`）；`Actor::Plugin` 零生产构造（`model.rs:14`）；`properties::snapshot_from_entries`（`:1126`）与 `Indexer::view_rows`（`index.rs:1788`）死函数；10 个零引用 TS export（8 个图标在 `icons.tsx:97/105/125/143/151/159/167/186` + `longformRangesOf` + `clearLongformAssetCaches`）；4 个零引用 binding（`Actor` / `CommandRequest` / `IpcError` / `PropertyValue`）；44 个导出类型零外部 import。

**重复常量无对拍**：`CALLOUT_TYPES` 三份逐字相同的拷贝（`editor/dialect.ts:134` / `parser.rs:897` / `m3_corpus.rs:27`）——内核与编辑器各自维护 S0 冻结清单，漂移时编辑器渲染与导出 fenced div 静默不一致；`COLUMN_MIN=60` / `COLUMN_MAX=800` 两侧各写（`ViewPane.tsx:61-62` / `view_state.rs:19-20`）——UI 钳制与持久化钳制可分离；Pandoc 版本 6 处硬编码。

**UI 文案重复**：`先打开一篇文档` × 9（`App.tsx:886/1175/1218/1376/1435`、`PropertiesPanel.tsx:156`、`TopBar.tsx:256`、`BacklinksPanel.tsx:168/241`）；`先打开一个文件夹` × 3；`先打开一个库` / `先打开一个文档` 各 1（**同义不同词**）；`保存未完成` 4 个变体。`StatusBar.tsx:55` 硬编码 `"索引不可用"` 绕过 `copy.ts:36-40` 的 `indexErrorText()`，而 `StatusBar.test.tsx` 用 `toBe("索引不可用")` **把偏离固化**。`editor/copy.ts` 与 `shell/copy.ts` 是两个互不相通的文案模块。

**注释与实现不符 3 处**（比 TODO 更危险，因为注释是本仓唯一的欠账载体）：`breakpoints.ts:4-6` 声称有 `breakpoints.test.ts`（**文件不存在**，实际对拍由规则 2 承担）；`export/mod.rs:7` 声称与 `export-pins.json`「同源」（**实为独立字面量**）；`longformViews.ts:545` 声称 `clearLongformAssetCaches` 会被调用（**零调用点**）。

**存量债豁免清单**：`check-design-consistency.sh:265-305` 的 `BUILTIN_LEGACY` **15 条**（不是 17）。其中 **6 条的豁免理由写着「v0.6.0 S5/S6 待收敛」「v0.6.0 S6 必改」，已挂账 4 个版本**（v0.6.0 → v0.10.0）：4 份 `2px solid var(--danger)` 左线宽度未 token 化（`editor.css:277` / `BacklinksPanel:279` / `BoardPane:281` / `CellEditor:283`）+ `BacklinksPanel.module.css:289` `.tab { border-bottom: 2px solid transparent }`（「v0.6.0 S6 必改」）+ `editor.css:297` 页边注朱砂左线 + `DocEditor.tsx:303` 嵌入块左线（唯一 TS 侧豁免）。`:267-268` 注释记录 v0.10.0 已删掉两条 resizer 豁免——**清单在被维护，但收敛速度远低于新增速度**。

**挂账 6 个版本的已知缺口**：`src/editor/blockIds.ts:178`「**已知缺口（v0.4.1 记录，AGENTS 铁律 6）**：内核（comrak）把围栏代码 / 公式 / 表格 / …」——自 v0.4.1 未动。

**第三断点 `720px` 只在 CSS + 门禁**：`SettingsPanel.module.css:345` `@media (max-width: 720px)` + `check-design-consistency.sh:202` `allowed = {narrow, compact, 720}  # 720 = SettingsPanel 既有断点`——**门禁自己硬编码了一个断点**，而 `breakpoints.ts:1-6` 声称是「响应式断点的单一来源」却只有 `NARROW_MAX=880` / `COMPACT_MAX=520`。

**44 个脚本无自动化调用方**：`gates.sh` 只调 11 个；`accept-phase-bc.sh` **零执行点**（仅自身 + `accept-s4.sh:243` 一句注释）；`accept-phase-a.sh` / `perf-properties.sh` 仅历史文档提及。`dogfood/` 150 个文件已跟踪（不在 `.gitignore`），被 5 处脚本强依赖。

### 2.6 流程债与合规债（非技术，但更硬）

**流程债**：`branch-v0.10.0` 的提交序列是 `35e86d1 v0.9.1/s8-shell-spacing` → `d5b7d2a v0.10.0/s1-region-lines` → … → `756d897 v0.10.0/s4-adjacency`，最新 tag 仍是 **`v0.9.0`**。也就是说 **v0.9.1 从未合入 `main`、从未打 tag**，8 个提交直接叠在 v0.10.0 分支上；而 `docs/README.md:29`、`m3e/README.md:3`、`m3f/README.md:4` 都还写着「补丁 v0.9.1 待验收合入」，`docs/m3/evidence/v0.9.1/gates.txt` 却已入库（`head=fb6cbaa`、`dirty=no`）。

这正是 AGENTS.md 版本判据列的**反模式第 1 条**（「把里程碑之后的收口捆进同一个版本一起发」），而且比那更糟——**v0.9.1 连发都没发**。ADR-0032（`decisions.md:581`）声明的 `docs/m3/evidence/v0.9.1/gates-final.txt` 也不存在。

**合规债**：仓库**没有任何 LICENSE / COPYING / NOTICE 文件**（根目录清单核实）。`deps/fonts/NotoSansSC-VF.ttf` 是 OFL-1.1（`export-pins.json` 记着 `"license": "OFL-1.1"`），`deps/pandoc/pandoc-3.14-arm64` 是 GPL-2.0+，两者都随安装包分发（`deps/` 被 `.gitignore:16-17` 忽略，字体走 `fetch-export-deps.sh`）。OFL 要求许可证文本随字体分发。`m3e/results.md:77` 已把「**OFL 许可证文本**（仓库当前无任何许可证文件）」列为 v0.10.0 输入——而 v0.10.0 是 M3f，不含它。

### 2.7 债的量化

| 维度 | 数字 | 出处 |
|---|---|---|
| 活文档（不含 archive/evidence） | 49 个 `.md` / **6383 行** | `find docs -name '*.md' -not -path '*/archive/*' -not -path '*/evidence/*'` |
| 文档总量（含 archive/evidence） | 96 个 `.md` | 同上 |
| 前端 `src/**` | **37751 行** | `.ts` + `.tsx` + `.css` |
| Rust（`crates/` + `src-tauri/`） | **32144 行** | `.rs` |
| 脚本 `scripts/` | **17094 行** / 58 个文件 | `.sh` + `.mjs` |
| **真正的 TODO / FIXME 标记** | **0** | 全仓扫 `TODO\|FIXME\|XXX\|HACK`；5 个命中全是 `mktemp -d "XXXXXX"` 模板 |
| 「已知残余 / 待办 / 重估触发」 | **~70 条，散落 13 个文档** | `decisions.md` 34 条重估触发（33 个 ADR）、`roadmap.md` 9、`commands.md` 5、`m3e/results.md` 4、`design/README.md` 3 节、`platforms.md` 2、`architecture.md` 3、`spec.md` 3、`README.md` 3、`glossary.md` 2、`vision.md` 1、`m3f/README.md` 1、`m3e/acceptance.md` 1 |
| 设计 token | 92 个（值被机械判定约 30 个） | `tokens.css` |
| 命令注册表 | 34 条（20 public + 14 internal） | `commands.rs:114-565` |
| IPC | 26 个（`commands.md` 只列 20） | `main.rs:50-77` |
| 内核模块 | 18 个 `pub mod` | `lib.rs:6-23` |
| 视觉基线 | 60 张（35 状态 × 2 视口 = 45 light + 15 dark） | `states.mjs` / `gates.sh:463` |
| 前端测试 | 60 个文件 / 658 passed \| 1 skipped (659) | `v0.9.1/gates.txt:823-824` |
| 设计门禁规则 | 21 条（37 `expect_fail` + 9 `expect_pass` + 1 基线） | `check-design-consistency.sh` |
| 发布门 | 28 步（commit 18 + behavior 9 + 视觉回归 1） | `gates.sh:429-468` |
| 存量债豁免 | 15 条（6 条挂账 4 个版本） | `check-design-consistency.sh:265-305` |

**关键特征**：文档只占总量的 7%（6383 / 93372 行），**债不在体量，在漂移**。而项目**不用 TODO/FIXME 标记**，欠账全部写在中文注释与 `docs/` 里 → **机械扫描发现不了**，只能靠门禁 + 定期评审。而「已知残余」散落 13 个文档、无单一台账 → **要回答"还有哪些没做"必须通读 13 个文档**。这直接解释了你问"到底还有哪些功能没展示出来"时的困难。

### 2.8 是否需要清理：需要，但只清 A + B

**判据来自项目自己的历史**：`design/README.md:184-190` 已经证明「没有门禁的契约 = 标了已修但没修，且会复发三次」。A 类债的根因不是"没人修"，是**门禁的判据只覆盖了外壳层**——不补门禁，修完还会复发。

**C 类不动**的三条理由：

1. `App.tsx` 3328 行的拆分是重构级工作，会触及全部 34 条命令的调用路径，风险与补丁级别不匹配
2. `Actor::Plugin` / `plugins_enabled` / `CommandVisibility` 是 ADR-0007 / ADR-0011 明确「只冻结契约轮廓，不实现」的插件接缝，动它们等于提前兑现一条被刻意推迟的边界（`architecture.md:167`「**立边界，不建运行时**」）
3. 4 个零引用 binding 是 ts-rs 的完整镜像，删了会让 `bindings 漂移` 门禁（`gates.sh:438`）与 Rust 侧脱钩

**清理的边界**：A 类（18+6 处）由 v0.10.2 修实现、v0.10.1 补门禁；B 类（23+8 项）由 v0.10.1 纯文档清；C 类（12+15 项）记入 `docs/debt.md` 并标注「推 M4/M5 / 接受」，不做代码改动。

---

## 3. 方案总览

### 3.1 两个补丁版本

| 版本 | 性质 | 内容 | 触发层 |
|---|---|---|---|
| **v0.10.1** | **纯文档补丁**（零应用代码） | D0 债台账 · D1 契约与路线图对齐 · D2 规划成文 · D3 门禁补强 · D4 流程债 · D5 合规债 · D6 注释失真订正 | `docs/**` + `scripts/check-*.sh` + `scripts/lib/**` → **只跑 commit 层**（`changed-tier.sh:122-131`） |
| **v0.10.2** | 代码补丁 | S1 命令面板与命令元数据 · S2 能力面入口 · S3 纸面层契约违反修复 · S4 动效破口 + 基线 | `src/**` + `crates/**` → commit + behavior |

**为什么这样拆**：

1. 你要求文档先行
2. `docs/README.md` 维护规则 2 规定的改动顺序就是 **`vision → platforms → spec → architecture → roadmap → decisions → glossary / AGENTS；实施文档最后同步`**
3. **有现成先例**：v0.7.2 / v0.7.3 / v0.7.4 三个补丁版本都是「不改应用代码」的文档补丁（`roadmap.md:162-164` 逐条写「不改应用代码」）；v0.9.1 是以门禁 / 工具为主的补丁（ADR-0032）
4. v0.10.1 的门禁（规则 22 等）会成为 v0.10.2 的安全网，防止回退
5. 门禁脚本改动只触发 commit 层，成本低、风险小

### 3.2 前置条件（必须先做，否则版本纪律已破）

`main` 还停在 v0.9.0。正确顺序：

| 步 | 动作 | 依据 |
|---|---|---|
| 1 | 从 `branch-v0.10.0` 切出 v0.9.1 的 8 个提交 → 合入 `main` → 打 annotated tag `v0.9.1` → 删分支 | AGENTS.md「补丁版本同样走完整流程」；`evidence_guard_file` 按文件粒度拒绝覆盖已入库证据，验收输出需 `--out docs/m3/evidence/v0.9.1/gates-final.txt` 或 `IRIS_EVIDENCE_FORCE=1`（ADR-0032 已立此先例，做法记进验收档案，不静默覆盖） |
| 2 | v0.10.0 验收（60 张基线在基线机重拍 + `--threshold 0` 复验 + 发布门）→ 合入 → tag `v0.10.0` → 删分支 | `m3f/README.md:33`；`roadmap.md:87` |
| 3 | 从 `main` 新建 `branch-v0.10.1`（纯文档）→ 验收 → 合入 → tag → 删 | AGENTS.md 分支纪律（`branch-` 前缀） |
| 4 | 从 `main` 新建 `branch-v0.10.2`（代码） | 同上 |

版本号五处同步（`Cargo.toml` `[workspace.package].version` / `package.json` / `src-tauri/tauri.conf.json` / `AGENTS.md`「当前版本」行 / `Cargo.lock` 全部 workspace 成员），`scripts/check-version.sh` 校验（期望版本来源 = 显式参数 > `branch-vX.Y.Z` > Cargo 回退；旧式裸名硬失败）。

### 3.3 一条关键先例：补丁版本改 spec 不用升 spec 版本号

`spec.md:495` 那行是：

```
| 2026-12-09 | v0.46 | v0.9.1 补丁（**收窄扫描口径，不改既有条款**）：§2.2 扫描 / 监听 / `file_list` 一律跳过 macOS AppleDouble 伴生文件… |
```

**版本列写的是当时的 `v0.46`**（spec 头部现在是 `v0.47`，由 v0.10.0 升的）。也就是说：**补丁版本的 spec 改动登记在当前 spec 版本号下，不 bump**。

这大幅降低 D1 的成本与风险——不需要 bump 到 v0.48，也就不会触发 `check-doc-sync.sh` 规则 1 / 1b / 6a / 6b 的同步链（`docs/README.md:11`、`README.md:7`、`design/README.md:3`/`:154`、`m3f/README.md:5`）。

---

## 4. v0.10.1 · 纯文档补丁（零应用代码改动）

### D0 · 债台账成文（文档先行的核心交付）

新建 `docs/debt.md` 作为**单一债台账**，汇总：

- 34 条 ADR「重估触发」（`decisions.md`，33 个 ADR）——逐条过一遍，标出哪些已触发、哪些已失效
- 13 个文档里散落的 ~70 条「已知残余 / 待办」
- 本轮 A 类（26 项）、B 类（23 必须修 + 8 建议修）、C 类（12 必须修 + 15 建议修）
- 门禁覆盖矩阵的 7 项零覆盖契约 + 自检夹具缺口

每条标注：**「本轮修 / 推 0.11.0 / 推 M5 / 接受」+ 依据（文件:行号）+ 发现日期 + 已挂账版本数**。

`docs/README.md` 维护规则新增第 9 条：

> **债只记在 `docs/debt.md`**；其余文档的「已知残余」改为引用，不复述。

这落实维护规则 1「事实只定义一处；看到重复即缺陷」，并把 `design/README.md:107` 已自认但**未推广**的自律（「复述就会再次漂移…改为只指向该节、不复述数字」）变成规则——目前视觉基线张数被复述 49 处 / 19 个文件，「28 步」被复述 30+ 处 / 15 个文件。

> **建议先只做 D0 给你过目**，再排 D1–D6 的优先级。本方案的清单是定向调查的起点，D0 的任务是把它做穷尽。

### D1 · 契约与路线图对齐订正（B 类 23 项必须修）

| 动作 | 文件 | 备注 |
|---|---|---|
| 字体三项承诺的交付指向 v0.10.0 → M4（15 处） | `spec.md:265`/`:382` + **§6 加一行（版本列写 `v0.47`，不 bump）**、`platforms.md:51`/`:53`、`tokens.css:120-121` 注释、`design/README.md:233`/`:345`、`decisions.md:524`/`:533`、`m3e/README.md:16`/`:29`、`m3e/acceptance.md:16` | `m3e/results.md:29`/`:77` 是历史档案，按 `docs/README` 规则 8「历史不重写」不改写，改为在 `docs/debt.md` 记「承诺已改期」 |
| `platforms.md:53` 的 `§4` → `§6` | `platforms.md` | `check-doc-links.sh` 不验小节号 |
| 模块数 17 → 18（2 处）+ 删 glossary 副本改为引用 | `architecture.md:157`、`glossary.md:40` | 落实维护规则 1 |
| 59 → 60 张基线（8 处）+ 修 `accept-visual-baseline.sh:5,421` 的算式（34×2=68≠44） | `roadmap.md:75`/`:76`、`decisions.md:533`/`:567`、`visual-regression.mjs:312`、`accept-visual-baseline.sh:5-6`/`:421`、`measure-chrome.mjs:7`、`accept-chrome-geometry.sh:9` | **优先做**：v0.5.2 曾在同一位置修过同类漂移（`m3/acceptance.md:151`） |
| 测试数 655 → 658/659（2 处） | `measure-chrome.mjs:7`、`accept-chrome-geometry.sh:9` | |
| 命令标题 / 里程碑 / 参数对齐 + `editor.focusMode` 处置 + IPC 目录补 `command_execute` / `command_list` / `asset_url` | `docs/commands.md`（`:20`/`:27`/`:28`/`:37`/`:41-43`/`:64-85`） | 铁律 9 的直接违反（唯一写通道在活文档零提及） |
| `commands.rs:130` `app.openSettings` 描述补章节编号 | `crates/iris-core/src/commands.rs:130` | **这是 Rust 改动，会触发 behavior 层**；若要严格保持 v0.10.1 纯文档，留到 v0.10.2 的 S1 一起改 |
| 字号七档 → 六档（2 处） | `roadmap.md:72`、`:123` | `roadmap.md:166` 的订正只做了 `:165` |
| M3e 状态行 + 推荐阅读顺序 + `CURRENT_MILESTONE_DIR` 注释 + `m3f/README.md:25` 的已完成待办 | `roadmap.md:78`、`docs/README.md:39`、`check-doc-sync.sh:32`、`m3f/README.md:25` | |
| `visual-baseline-win32/` 三种说法统一为「已删」 | `roadmap.md:75`、`design/README.md:346` | 目录实际不存在 |
| spec §6 ↔ §3.5 三处缺口（正向 `--resizer-overlap` / 反向 `--sidebar-w` / 部分落地 `--hairline` 改名） | `spec.md:360`/`:361`/`:371`/`:375`/`:494`/`:496` | 三类缺口均无门禁覆盖 |
| 标题行高 spec ↔ mockup 不一致 + 修 `editor.css:483-485` 的失真注释 | `design/mockups/shared.css:151-153`、`editor.css:483-485` | **CSS/TS 改动 → 触发 behavior**；若保持纯文档则只记台账 |
| 门禁报错文案指向不存在的 token | `check-design-consistency.sh:15`/`:648`/`:668`/`:651`/`:669` | `--border` / `--view-toolbar-h` 定义数为 0 |
| 孤立文档与死引用 | `docs/m0/perf.md`、`docs/m3/handover-v0.6.2.md`（加归档 banner 或删）、`docs/m3/evidence/v0.6.2-windows/README.md`；`spec.md:423` 的 `benches/` → `crates/iris-core/benches/m0.rs`；`decisions.md:581` 的 `gates-final.txt`（未产出） | |
| glossary 补「库（UI 用语）= vault」 | `docs/glossary.md` | 落实 `design/README.md:225` v0.6.0 已裁定的「概念统一叫「库」，「文件夹」只保留给选择器动作」 |
| 证据目录不再硬编码 `docs/m3` | `scripts/lib/evidence-out.sh:33` 改为从 `check-doc-sync.sh` 的 `CURRENT_MILESTONE_DIR` 推导 | 需同步 `check-evidence-writes.sh` 拒绝清单与 `gates.sh --self-test` |

**建议修 8 项**（B24–B31）同步处理：spec 主题化 3 项 vs 设置面板 5 项、29 个历史文档归档 banner、`docs/README.md` 阶段表不一致、证据目录 README 覆盖不齐、spec 用内核函数名指代 IPC、重复维护（改为引用）、证据目录与里程碑分叉、规则 4/8 的值盲区登记。

### D2 · v0.10.2 的规划成文

- `docs/roadmap.md` §1.3 加两行（照 v0.9.1 行的写法：`**补丁**：<分条内容>；[ADR-00XX](decisions.md)` + 分支列）：
  - `v0.10.1` | **补丁·纯文档**：债台账 `docs/debt.md` + 契约/路线图对齐（23 项）+ 门禁补强（规则 22/23 + 自检夹具补齐 + 注册表↔commands.md 对拍）+ 流程与合规债；不改应用代码 | `branch-v0.10.1`
  - `v0.10.2` | **补丁**：命令面板兑现 / 能力面入口 / 纸面层契约违反修复 / 动效破口 | `branch-v0.10.2`
  - `v0.11.0` 行补 M4 首批条目（面差判据修订 / hover 极性 / 焦点环 / 壳色 / 第三层面 / 设置扩项 / 视图 0 视图空态 / 删除 / ⌘F）
- `docs/decisions.md` 新增 ADR（照 ADR-0032 格式：背景 → 选项 → 决定 → 后果（正面/负面）→ 可逆性 → 重估触发）：
  1. 「可感知判据从外壳层扩展到纸面层」的判据与理由（引用 v0.5.1 / v0.5.2 的历史教训）
  2. 「0.10.x 不做设计语言修订」的裁定（ADR-0033 `decisions.md:606` 的先例：「设计语言修订 + spec 实质修订 → 小版本」）
  3. v0.9.1 未合入 / 未打 tag 的处置
- 新建 `docs/m3f/plan.md`（v0.10.1 + v0.10.2 的分步计划、验收清单、风险）——**注意 `check-doc-sync.sh:111-125`（规则 1b）与 `:190-197`（规则 6a）会检查它的契约行必须指向当前 spec 版本**
- `docs/spec.md` §6 登记 v0.10.2 将落地的「补未覆盖情况」（⌘K 的 `view.create` 在无选中文件夹时的落点选择；`spec.md:336` 只规定了侧栏入口的禁用与提示）
- `docs/README.md`「阶段入口与验收」表补 v0.10.1 / v0.10.2 行

### D3 · 门禁补强（文档可验证的机械保障）

依据 `docs/README.md` 维护规则 4「文档中的『必须』都要有测试、bench 或 E1 证据对应」。

| 规则 | 内容 | 为什么要 |
|---|---|---|
| **规则 22（新增）** | `--raised` / `--hover` 的使用点必须在「文件::选择器」白名单上（`--raised` 只允许 5 个外壳选中选择器：`FileTree` 的 `.selectedFolder`/`.selectedDoc`/`.dbItemSelected`、`SettingsPanel` 的 `.navItem[aria-current="page"]`、`BacklinksPanel` 的 `.item[data-current="true"]`/`.outlineItem[data-current="true"]`；`--hover` 只允许外壳 hover 选择器）。白名单外一律阻断，报错文案指向 `spec.md:381` 的「纸面上用 `--shell`」。与规则 16 的 `REGION_LINES`（`:946-952`）同构（文件+选择器双键 + 腐化检测） | **本可拦住全部 18 处纸面 token 空操作**；规则 14 的注释声称「raised 只出现在 shell 上」但无机械检查 |
| **规则 16 补三条盲区** | `BORDER_PROPS`（`:978`）扩 `border-*-width` / `border-*-color` / `border-*-style`；`background` 分支（`:1023`）补 `var(--hairline)`；`box-shadow` 画 1px 线纳入检查 | 三处已被触发：`BacklinksPanel.module.css:54`（**右栏 tab 2px 墨线**）、`:127`、`ViewPane.module.css:225` |
| **`CHECKED_PROPS` 扩项** | 加 `outline-offset`（11 处硬编码 vs 2 处 token）、`width` / `height` / `max-*` / `min-*` / `left` / `top` / `inset`；TS 侧 `TS_STYLE_PROPS`（`:414-418`）加 `maxWidth` / `maxHeight`（命中 `DocEditor.tsx:291`/`:352`/`:354`） | 扩项会立即拦下现存 20+ 处字面量 → **v0.10.1 以「登记 + 存量豁免清单」形式落地**（照 `LEGACY_ALLOW` 的做法），v0.10.2 清零后移除豁免 |
| **自检夹具补齐** | 规则 1b / 5b / 规则 3 的 TS 侧 / 规则 9-12 的 TS 侧补 `expect_fail`；15 条无 `expect_pass` 的规则补正向夹具 | `roadmap.md:76` 的 DoD 断言「每条至少一条 `expect_fail` + 一条 `expect_pass`」**当前不成立**；规则写错不会被发现 |
| **`check-doc-sync.sh` 规则 7（新增）** | `commands.rs::registry()` ↔ `docs/commands.md` 逐条对拍（id / 可见性 / 参数名与必填 / 里程碑 / title / description 的术语黑名单） | 目前**不存在**这个门禁；`commands.md:27` 与 `commands.rs:274` 已实际不一致而 28 步全绿 |
| **`check-doc-sync.sh` 规则 8（新增）** | `spec.md` §3.5 每条带「vX.YY 修订」标记的条款必须在 §6 有对应行（反之亦然） | §6 完整性零覆盖；B16/B17/B18 三处缺口都是人工发现的 |
| **`check-design-consistency.sh` 规则 23（新增）** | `mock-ipc.mjs` 的 `COMMANDS` 桩 ↔ `commands.rs::registry()` 对拍 | 否则 60 张基线对命令面板文案层永久失效（3/7 条标题已不一致） |
| **`check-doc-sync.sh` 规则 9（新增）** | `export-pins.json` ↔ `PANDOC_VERSION_PIN`（`export/mod.rs:28`）↔ `Cargo.toml` typst 版本 三处对拍 | `mod.rs:7` 注释自称「同源」但常量是字面量；升级 Pandoc 需改 6 处，漏一处只在运行时炸 |
| **接线 `changed-tier.sh --self-test`** | 加进 `gates.sh --self-test`（不占 28 步） | 34+1 条断言目前**无人调用** |
| **规则 18 扩项（只登记，不启用）** | `--focus-outline` 加入 `STATE_TOKENS` 会立即失败（当前值派生自 `--accent`），必须与值改一起做 → 推 0.11.0 | 记入 `docs/debt.md` |
| **规则 15 保持** | 不扩展到 paper（`--hover` 的值在 paper 上是 1.01:1，扩展会立即失败；修完后 `--hover` 不再出现在 paper 上） | 避免门禁与实现互相锁死 |

### D4 · 流程债

`docs/debt.md` 记录 v0.9.1 未合入 / 未打 tag 的处置；`docs/README.md` 维护规则补一条：

> 版本分支合入前，`docs/README.md` 与里程碑 README 的「状态」行必须与 git tag 一致。

目前三处文档都写「v0.9.1 待验收合入」而 tag 里没有 v0.9.1，**没有任何门禁发现**（`check-doc-sync.sh` 规则 5 只查「已合入版本不得写成活分支」，方向相反）。

### D5 · 合规债

仓库补 `LICENSE`（项目自身许可）+ `THIRD_PARTY_LICENSES.md`：

- OFL-1.1 全文 → Noto Sans SC（现随包）+ Noto Serif SC（v0.11.0 补宋体时）
- GPL-2.0-or-later → Pandoc 3.14
- MIT / Apache-2.0 → typst crate 0.15.1

不改应用代码，属补丁档（AGENTS.md「证据链补全」「文档 / 注释 / 工具脚本改进」）。`m3e/results.md:77` 已把「OFL 许可证文本（仓库当前无任何许可证文件）」列为待办。

### D6 · 注释失真订正

注释是本仓**唯一的欠账载体**（零 TODO/FIXME），注释失真 = 欠账不可见。

3 处注释与实现不符：

| 位置 | 声称 | 实际 |
|---|---|---|
| `src/shell/breakpoints.ts:4-6` | 「配一个测试（`breakpoints.test.ts`）逐个对拍 CSS 文件里的字面量」 | 文件不存在；对拍由 `check-design-consistency.sh:190-224`（规则 2）承担 |
| `crates/iris-core/src/export/mod.rs:7` | 「版本锁定：Pandoc 3.14 / typst 0.15.x（`scripts/export-pins.json` 同源）」 | 常量是独立字面量，不读 JSON |
| `src/editor/longformViews.ts:545` | 「清空资源缓存（换文 / 需要重新解析 asset 路径时调用）」 | `clearLongformAssetCaches` 零调用点 |

加 8 处 `160ms` → `120ms`（`App.tsx:2700`、`BacklinksPanel.tsx:42`、`design/README.md:97`、`m1a/results.md:107`）。

> D6 改 `src/**` 与 `crates/**` 会触发 behavior 层（`changed-tier.sh:30-52`）。若要严格保持 v0.10.1「零应用代码」，把 D6 整体挪到 v0.10.2 的 S4。

### v0.10.1 的验证

```
bash scripts/gates.sh --tier commit      # 18 步，含 6 个 check-*.sh 各跑两遍（自检 + 主体）
bash scripts/gates.sh --tier release     # 28 步（约 9 分钟），需干净树 + 基线机
```

`scripts/check-*.sh` 与 `docs/**` 改动只触发 commit 层（`changed-tier.sh:122-131`），不跑 `pnpm test` / build / 黄金样例——这正是纯文档补丁成本低的原因。`gates.sh:338-357` 的自检在 `docs/m3/evidence/v0.10.1/gates.txt` 尚未入库时会**跳过**段名对拍（`:352`），首次跑不会因缺证据而红。

---

## 5. v0.10.2 · 代码补丁

### S1 · 命令面板与命令元数据

**现状**：注册表 34 条（`commands.rs:114-565`），⌘K 实际 33 条（前端只额外剔掉 `property.set`），但 `.panel` 的 `max-height: min(50vh, 560px)`（`Overlay.module.css:29`）让它在你的窗口高度下只露出前 9 条且**无任何提示**（无计数、无分组、无「还有 N 条」）。`CommandPalette.tsx:41-42` 的注释自陈「面板 max-height 约 12–13 行，命令数通常 26+」。

**改动**：

| # | 动作 | 文件 | 依据 |
|---|---|---|---|
| S1-1 | 顶栏胶囊统一走 `openPalette()` | `App.tsx:2769` 改成调 `openPalette()`（`:2292-2312`） | 现在胶囊用 `commands` state（`App.tsx:2519-2530` 填充，**不过滤** `property.set`），⌘K 现拉 + 过滤 → 点胶囊比按 ⌘K 多一条必报错的命令 |
| S1-2 | 剔除 6 条死入口 | `folder.create` / `links.rewrite` / `view.state` / `view.addRow` / `export.typst` / `property.set` | `docs/commands.md:53` 自述的原则「避免出现看似可用但执行报错」；现在点了只弹「需要在对应位置操作（需要参数：X、Y）」（`App.tsx:2460-2469`），把内核参数名抛给用户。同步订正 `docs/m0/acceptance.md:27` 的「⌘K 列出全部已实现命令」口径为「列出全部**可从面板执行**的命令」 |
| S1-3 | 按命令 ID 命名空间分组 + 4 条收进「内部」折叠区 | `CommandPalette.tsx` | 分组键 = `docs/commands.md:7` 已定义的功能域（`app / doc / folder / editor / view / export / search / block / link / panel / index / table`），零新增元数据。折叠 `block.freeze` / `doc.reload` / `index.rebuild` / `index.verify`（分别已有行尾徽记点击、冲突对话框等替代入口）。`app.openSettings` / `app.openVault` / `doc.openQuickly` / `doc.save` / `panel.toggleBacklinks` 虽标 internal 但是宿主 UI 意图且有快捷键，**留在正常区**——否则会把 ⌘O/⌘P/⌘S/⌘⇧B 的发现入口藏起来 |
| S1-4 | `index.rebuild` / `index.verify` 加确认 | `App.tsx:2457-2475` 兜底分支前插 `dialogConfirm` | 参数为空 → 兜底**直接执行**全库重索引/校验，无确认、无进度、无其它入口。复用 `App.tsx:606` 的 `dialogConfirm` |
| S1-5 | 8 条 `table.*` 按上下文置 `aria-disabled` | `CommandPalette.tsx` + `editor/tableViews.ts` 探测 | `when` 是 `HasDoc` 而非「光标在表格内」，光标不在表格里时点它们只弹「不在可编辑表格中」（`App.tsx:2414`）。**不动内核 `when` 谓词**（那是契约） |
| S1-6 | 34 条 title/description 去内核术语 | `crates/iris-core/src/commands.rs:116-563` | 删掉 `宿主 UI 意图`（×2）、`内部：`、`spec §2.8`（×3）、`调试与黄金样例`、`（hash 必填）`、`frontmatter`、`落 .iris/view_state.json`、`row_type`、`升格为 HTML table 块`、`降格回 GFM 表格`、`全库块级…（标题单独加权）`、`不受对账时间预算限制`；`vault` → 「库」（`design/README.md:225` 已裁定）；`（单层）` 这类实现约束删掉；`commands.rs:130` 补章节编号。同步 `docs/commands.md` 的「作用」列 |
| S1-7 | 快捷键写法统一 | `src/shell/shortcutLabel.ts:15-17` | macOS 分支原样返回 `Cmd+O`，而 `hintKey`（`:10-12`）用 `⌘O` —— 同一应用两套写法 |
| S1-8 | 组标题 + 计数 | `CommandPalette.tsx` + `.module.css` | 解决「33 条只露 9 条无提示」；`.description { max-width: 50% }`（`:63-72`）会把长描述截成残句，改写后控制在 20 字内 |
| S1-9 | UI 文案收口 | `src/shell/copy.ts` | `先打开一篇文档` × 9、`先打开一个文件夹` × 3、`先打开一个库` / `先打开一个文档` 各 1（同义不同词）、`保存未完成` 4 变体；`StatusBar.tsx:55` 硬编码 `"索引不可用"` 绕过 `copy.ts:36-40` 的 `indexErrorText()`，且 `StatusBar.test.tsx` 用 `toBe("索引不可用")` 把偏离固化 |
| S1-10 | 更新测试 | `src/shell/__tests__/CommandPalette.test.tsx` | `:67` 断言 `toHaveLength(3)`，分组后需同步改 |

### S2 · 能力面入口（暴露既有能力）

| # | 动作 | 文件 | 依据 |
|---|---|---|---|
| S2-1 | 顶栏加导出 / 全文检索图标按钮 | `src/shell/TopBar.tsx` | 导出只有 ⌘K 两条 + 文件行 hover ⋯ 菜单；全文检索只有 ⌘⇧F / ⌘K。`disabled` 条件与现有 `onTogglePanel`（`:248`）同风格。spec 未规定顶栏控件清单，属宿主 chrome（`docs/commands.md:55-61`「宿主 UI 行为（不新增命令）」） |
| S2-2 | `view.create` 无选中文件夹时弹落点选择 | `App.tsx:2092-2095` 改弹 `PathDialog` | 现在只弹 toast「先在侧栏选一个文件夹」并 return。复用 `src/shell/PathDialog.tsx`（`title/hint/label/initialValue/submitLabel/error/onSubmit`），hint 里列 `fileFolders`（`App.tsx:162`）。**需 `spec.md` §6 登记一条「补未覆盖情况」**——`spec.md:336` 只规定了侧栏入口的禁用与提示，未规定 ⌘K 该情形 |
| S2-3 | 侧栏文件行显示修改时间 | `src/shell/FileTree.tsx` + `.module.css` | `FileEntry.mtime_ms` 已存在；排序菜单里已有「文件 修改时间 新→旧」（`:746-749`）但行不显示该值。复用 `src/shell/recentVaults.ts:80` 的 `recentLabel`（今天 / 昨天 / MM-DD / YYYY-MM-DD）。**颜色必须用 `--text-secondary`**——规则 5（`check-design-consistency.sh:471-492`）拦 `--muted` 作文字色；字号走 `--fs-12` |
| S2-4 | 筛选框提示 `all:` / `tag:` / `-词` 语法 | `src/shell/FileTree.tsx:919-929` | `spec.md:332` 已规定这套语法，只是从未写进 UI——标签系统在整个应用里唯一的 UI 就是这个无说明的 `tag:` 前缀 |
| S2-5 | 状态栏去冗余 | `src/shell/StatusBar.tsx` | 库名·篇数在侧栏库头（`FileTree.tsx:783-786`）、分区标签（`:931-934`）、状态栏（`StatusBar.tsx:92-97`）出现三次。**实现前须核实 `scripts/accept-*.sh` 与 `StatusBar.test.tsx` 是否断言状态栏文本** |

### S3 · 纸面层契约违反修复（零 spec 修订）

`spec.md:381` / `:384` 已规定修法，本节全部是「契约与实现对齐」。

| # | 动作 | 文件 | 契约依据 |
|---|---|---|---|
| S3-1 | **P0**：`.cm-selectionBackground` → `var(--selection)` | `src/editor/DocEditor.tsx:183-185` | `spec.md:384` + `tokens.css:282-284`「必须与原生 `::selection` 同色」；`--selection` 叠 paper = 1.34:1 |
| S3-2 | 5 处纸面选中 → `var(--shell)` | `CommandPalette.module.css:52`、`QuickOpen.module.css:53`、`SearchPanel.module.css:69`、`editor.css:273`、`DocEditor.tsx:361` | `spec.md:381`「在 `--paper` 底上 `--raised` 是空操作，此时选中改用 `--shell`」；`--shell` 叠 paper = 1.27:1。四处既有先例：`App.module.css:209`、`FileTree.module.css:569`/`:681`、`ExportDialog.module.css:62` |
| S3-3 | 12 处纸面 hover（1.01:1）→ `var(--shell)`（1.27:1） | `PropertiesPanel.module.css:268`、`CommandPalette.module.css:48`、`QuickOpen.module.css:49`、`SearchPanel.module.css:65`、`ExportDialog.module.css:46`、`ViewPane.module.css:81`/`:213`、`BoardPane.module.css:100`、`CellEditor.module.css:84`、`Button.module.css:92`、`Button.module.css:64`（`.secondary` 的 paper 调用点）、`DocEditor.tsx:216`（`.cm-block-id-source` 把 `--hover` 当**静态底色**用） | `spec.md:380`「hover 可见度 ≥1.15:1」。`Button.module.css` 的 `.secondary` 同时用在 shell 与 paper 上：**拆成两个变体，或 hover 改走边框色**（`--border-control` → `--ink`）——后者与底面无关，两种面都成立 |
| S3-4 | 4 处「选中项 hover 零反馈」 | `BacklinksPanel.module.css:117`/`:122`、`:256`/`:262`、`SettingsPanel.module.css:60`/`:66`、`FileTree.module.css:456`/`:462` | 把 hover 规则移到选中规则之后（现在同特异度且后置，hover 被吃成 `--raised`） |
| S3-5 | 右栏 tab 2px 墨线 + 顶栏激活标签 2px `--ink` 线减重 | `BacklinksPanel.module.css:54`、`TopBar.module.css:124-133` | 前者违反 v0.10.0 刚立的区域线白名单（规则 16 打不到它）；后者是全界面最重的一条线（纯近黑 2px，压在顶栏 1px 区域线上），无 spec 条款、无门禁覆盖 |
| S3-6 | 设置面板 520px 固定高度 → 自适应 | `SettingsPanel.module.css:9` | `height: min(520px, calc(100vh - 32px))` 而「外观」内容只占约 415px，留约 105px 死空间 |
| S3-7 | `outline-offset` 11 处硬编码 → token | `Resizer:9`、`ViewPane:230`、`TopBar:120`、`QuickOpen:26`、`SearchPanel:31`、`BoardPane:58`/`:110`、`CommandPalette:27`、`FileTree:146`（均 `-2px`）、`editor.css:279`（`-1px`）、`PathDialog:32`（`0`） | `--focus-offset` 已有 token 但只有 `CellEditor:39` / `PropertiesPanel:124` 两处用；`outline-offset` 不在 `CHECKED_PROPS`，门禁永远看不见 |
| S3-8 | 筛选框焦点环 | `FileTree.module.css:112` 补 `.filterInput:focus-visible` | 特异度与全局 `:where(input):focus-visible` 打平、`main.tsx:3` 加载顺序导致模块规则胜出 → 键盘用户无焦点指示（WCAG 2.4.7 + `spec.md:361`） |
| S3-9 | 3 处硬编码 `--accent` outline | `editor.css:278`（表格活动单元格 1px）、`BoardPane.module.css:57`（拖放目标 2px dashed）、`:109`（拖拽卡 2px dashed） | 走 `--focus-outline` 或新增专用 token（规则 8 要求有消费点）。**注意** `design/README.md:259` 已记 CM6 编辑器的 `outline: none` 为有意（「编辑区的焦点由光标与当前行高亮表达」，spec §3.5 的焦点环约束的是可聚焦控件）→ **不动** |
| S3-10 | 导出 SVG 墨色漂移 | `src/ipc/exportAssets.ts:54` `fill="#2b2c2e"` vs `--ink` `#1b1a18` | 导出 PDF/docx 里的 mermaid 标签墨色与屏内不同，无任何对拍 |
| S3-11 | callout 渲染去原始类型关键字 | `src/editor/longformViews.ts` 的 callout 徽记 | `04-editor-longform.wide.png` 渲染成 `提示 note 提示` |
| S3-12 | `LEGACY_ALLOW` 15 条中 6 条挂账 4 个版本的收口 | 5 份 `2px solid var(--danger)` 左线宽度 token 化（`editor.css:277` / `BacklinksPanel:279` / `BoardPane:281` / `CellEditor:283` / `ViewPane:285`）+ `BacklinksPanel:289` `.tab` + `editor.css:297` 页边注朱砂左线 + `DocEditor.tsx:303` 嵌入块左线（唯一 TS 侧豁免） | 豁免理由自陈「v0.6.0 S6 必改」，已挂 4 个版本 |
| S3-13 | 10 个零引用 TS export 清理 | 8 个图标（`icons.tsx:97/105/125/143/151/159/167/186`）+ `longformDecor.ts:199` `longformRangesOf` + `longformViews.ts:546` `clearLongformAssetCaches` | `clearLongformAssetCaches` 的注释描述了一个从未发生的调用 |

### S4 · 动效破口 + 基线

| # | 动作 | 文件 | 依据 |
|---|---|---|---|
| S4-1 | toast 退场 `--ease` → `--ease-in` | `src/App.module.css:299` | `spec.md:387` 要求退场用 `--ease-in`；其它退场（`Overlay.module.css:69`/`:74`、`BacklinksPanel.module.css:289`）都用 `--ease-in`。时长上 `--dur-fast`(120) 与 `--dur-exit`(120) 数值巧合相同，所以没暴露 |
| S4-2 | 光标闪烁走 token | `editor.css:711-712` 字面量 `ease-in-out` + `DocEditor.tsx:532` 硬编码 `cursorBlinkRate: 1200` | 全应用唯一绕过 token 的动效。`spec.md:384` 要求「渐隐渐显（不得硬切 `steps(1)`）+ 尊重减少动态效果」。新增 `--dur-caret` 并同步 `motion.ts` 的 `MOTION_TOKEN_FALLBACK`（规则 1b 对拍） |
| S4-3 | 两处过期注释 | `App.tsx:2700`、`BacklinksPanel.tsx:42` | 「160ms」→ 120ms（若 D6 已做则跳过） |
| S4-4 | 60 张基线重拍 + 零容差复验 | 基线机 | `node scripts/visual-regression.mjs --update` 后必须 `--threshold 0` 复验，不通过再 `--update` 一次（`design/README.md:211`）。**注意 `--threshold 0` 不是字节级零容差**——`png.mjs:114` 的单像素单通道容差硬编码为 8，alpha 通道不参与比较 |

---

## 6. 明确不做

| 项 | 阻塞原因 | 归属 |
|---|---|---|
| hover 极性（提亮→压暗） | `spec.md:380`「hover 为向外壳**提亮**半档」+ `:381`「与「hover 向纸面提亮半档」构成同一套层级语言」→ 需 spec 正文修订 → 按 ADR-0033（`decisions.md:606`）「设计语言修订 + spec 实质修订 → 小版本」 | 0.11.0 / M4 |
| 焦点环去朱砂 | `spec.md:361`「焦点环统一 2px 朱砂 45%」→ 需 spec 正文修订。（与 `:380`「状态不得派生自 `--accent`」自相矛盾，但解法仍是修订） | 0.11.0 / M4 |
| 壳色提亮 | 提到 `#ece8e0` 后 hover/shell 跌到 **1.141:1**，跌破规则 15 的 1.15:1；且规则 1 对 `renderMermaid.ts:102` 的 `#e6e2da` 逐字对拍会硬失败。必须连带改 hover → 连带 spec 修订 | 0.11.0 / M4 |
| 第三层面（`--raised` ≠ `--paper`） | **数学不可能**：要同时比 shell 亮 1.2:1（需 L ≥ 0.9254）又比 paper 暗 1.2:1（需 L ≤ 0.8123），两个条件互斥；且 ADR-0033 选项 B 已否决（`decisions.md:599`）+ `m3f/README.md:17` 列为非目标 | 不可行 |
| 设置面板扩项（暴露侧栏宽 / 右栏宽 / 树排序） | `spec.md:390` 冻结五项 + `commands.md:187` 冻结 `app.openSettings` 返回「内部字段为五项」 | 0.11.0 / M4 |
| 视图 0 视图空态 | `spec.md:336` 明文「**0 个视图时整段不渲染**——不占位、不显示「暂无视图」」 | 0.11.0 / M4 |
| 删除笔记（无 `doc.delete` / 回收站） | 新能力面（用户可见能力面新增） | 待排期 |
| ⌘F 文档内查找（无 `@codemirror/search`） | 新能力面 | 待排期 |
| 动效体系扩展（stagger / 共享元素 / 骨架屏） | `roadmap.md:94` 明确归 M4 | 0.11.0 / M4 |
| `App.tsx` 3328 行拆分 / 层级方向门禁 | 重构级，风险与补丁级别不匹配 | M5 |
| 插件接缝兑现（`Actor::Plugin` / `plugins_enabled` / `CommandVisibility` / 围栏渲染器注册表） | ADR-0007 / ADR-0011 明确「只冻结契约轮廓，不实现」；`architecture.md:167`「**立边界，不建运行时**」；`roadmap.md:196-198` 排在 v1 之后且「不承诺顺序」 | v1 之后 |
| 4 个零引用 binding 删除 | ts-rs 生成产物，删了会让 `bindings 漂移` 门禁（`gates.sh:438`）与 Rust 侧脱钩 | 接受 |
| 19 个零测试模块 / 5 组命令分支零覆盖 | 补测试是 M4 打磨范围（`roadmap.md:94`「可访问性、截图回归」） | 记入台账 |
| 31 个 E1 验收脚本的存活性 | 不删（它们是历史里程碑的验收程序，被 `docs/*/acceptance.md` 与 evidence 引用）；只订正 `accept-visual-baseline.sh:6,421` 的 59/60 口径并记入台账 | 记入台账 |
| `LEGACY_ALLOW` 剩余 9 条 | 均为语义必要（visually-hidden `-1px`、透明占位、虚线环、3px callout 色条等） | 接受 |

---

## 7. 关键复用点

| 需求 | 复用现成物 |
|---|---|
| 危险命令确认 | `App.tsx:606` `dialogConfirm`（Tauri dialog） |
| 视图落点选择弹窗 | `src/shell/PathDialog.tsx`（`title/hint/label/initialValue/submitLabel/error/onSubmit`） |
| 相对时间格式化 | `src/shell/recentVaults.ts:80` `recentLabel(openedAt, now)` |
| 纸面选中 / hover 的面 | `--shell`（`spec.md:381` 已规定；四处既有先例 `App.module.css:209`、`FileTree.module.css:569`/`:681`、`ExportDialog.module.css:62`） |
| 文本选区 | `--selection`（`spec.md:384` + `tokens.css:282-284`） |
| 命令分组键 | 命令 ID 的命名空间前缀（`docs/commands.md:7` 功能域，零新增元数据） |
| 表格上下文探测 | `src/editor/tableViews.ts` 的 `lastTableActionError()` / `runTableAction` |
| 门禁白名单结构 | `check-design-consistency.sh:946-957` 的 `REGION_LINES` / `CHROME_LINE_OK` / `BG_LINE_OK`（文件+选择器双键 + 腐化检测）；`:520-527` 的 `LEGACY_ALLOW` 存量豁免机制 |
| 里程碑目录变量 | `check-doc-sync.sh:33` `CURRENT_MILESTONE_DIR`（v0.7.1 起的单一变量） |
| 补丁版本的文档载体先例 | v0.7.2 / v0.7.3 / v0.7.4（纯文档）、v0.9.1（门禁/工具为主）+ ADR-0032 的 ADR 格式（背景 → 选项 → 决定 → 后果 → 可逆性 → 重估触发） |
| 补丁版本改 spec 的先例 | `spec.md:495`（版本列写当前 spec 版本号，不 bump） |

---

## 8. 验证

### 8.1 机械门禁

```
bash scripts/gates.sh --tier commit      # 18 步，含 6 个 check-*.sh 各跑两遍（自检 + 主体）
bash scripts/gates.sh --tier behavior    # 9 步，含 pnpm test / build / Tauri 构建 / 黄金样例对拍
bash scripts/gates.sh --tier release     # 28 步（约 9 分钟），需干净树 + 基线机
bash scripts/gates.sh --self-test        # 分层不变量，独立跑（不占 28 步）
```

分层核对：commit 18 步（#2,3,6,7,8,9,10,14–23,28）+ behavior 9 步（#1,4,5,11,12,13,25,26,27）+ release 独有 1 步（#24 视觉回归）= 28。

### 8.2 手工验收清单（基线机不可用时这是主要证据，浅色 + 深色各一遍）

| # | 验收项 | 当前状态 |
|---|---|---|
| 1 | 浅色下选中一段正文 → **选区可见** | 不可见（P0） |
| 2 | ⌘K / ⌘P / ⌘⇧F → 按 ↓ → **选中行有底色** | 无 |
| 3 | 鼠标扫过 ⌘K / ⌘P / 搜索结果行、表格行、看板卡、单元格编辑器 chip → **有 hover 反馈** | 1.01:1 无反馈 |
| 4 | 侧栏选中行 + 鼠标悬停 → **有反馈** | 被后置规则吃成零反馈 |
| 5 | 点击侧栏筛选框 → **有焦点环** | 被 `outline: none` 抑制 |
| 6 | 右栏 tab 激活态 → **无 2px 墨色结构线** | 违反区域线白名单 |
| 7 | 打开含表格的文档 → 选中单元格可见、活动单元格描边走 token | 选中不可见 |
| 8 | 顶栏新增的导出 / 检索按钮在无文档时禁用且 tooltip 说明 | 不存在 |
| 9 | ⌘K → 「新建视图」（未选中文件夹）→ **弹落点选择**而非 toast | 只弹 toast |
| 10 | 侧栏文件行显示修改时间；`--text-secondary` 色 | 不显示 |
| 11 | ⌘K 分组显示、6 条死入口不再出现、`index.rebuild` 弹确认 | 无分组 / 有死入口 / 无确认 |
| 12 | 34 条命令描述里搜不到 `宿主 UI` / `spec §` / `frontmatter` / `hash 必填` / `黄金样例` / `GFM` / `.iris/` / `vault` | 全部存在 |
| 13 | 面板里快捷键显示 `⌘O` 而非 `Cmd+O` | 显示 `Cmd+O` |
| 14 | 导出 PDF/docx 里的 mermaid 标签墨色与屏内一致 | `#2b2c2e` vs `#1b1a18` |
| 15 | callout 渲染为 `提示 提示`（无 `note` 原始关键字） | 渲染成 `提示 note 提示` |
| 16 | 60 张基线 `--update` 后 `--threshold 0` 复验 | 基线已过期（相对 v0.10.0 工作树） |

### 8.3 性能与预算

本轮改动不触及 spec §4 性能预算（无新增 IPC、无新增索引路径、无新增渲染层）。但 `gates.sh` 28 步**零 perf 步骤**（`perf-*.sh` 7 个全靠手动；`gates.sh:467` 的「基准可编译」只是 `cargo bench --no-run`；`cargo test` 里 perf 相关全 `#[ignore]`），所以性能回归只能靠 nightly / 手动。命令面板的分组渲染是 O(34)，无预算风险。

---

## 9. 风险

| # | 风险 | 缓解 |
|---|---|---|
| 1 | **v0.9.1 未合入是硬前置** | 不先处理，`branch-v0.10.1` 无从新建（`main` 还在 v0.9.0）。见 §3.2 |
| 2 | **D3 的新规则会立即拦下现存违规**（规则 22 拦 18 处纸面 token、规则 16 补项拦 3 处、`CHECKED_PROPS` 扩项拦 20+ 处字面量） | 必须以「登记 + 存量豁免清单」形式落地（照 `LEGACY_ALLOW` 的做法 + 腐化检测），v0.10.2 清零后移除豁免；否则 v0.10.1 与 v0.10.2 之间的 commit 层会红 |
| 3 | **D1 改 `spec.md` 若 bump 版本号**会触发 `check-doc-sync.sh` 规则 1/1b/6a/6b 的同步链（`docs/README.md:11`、`README.md:7`、`design/README.md:3`/`:154`、`m3f/README.md:5`） | **按 v0.9.1 先例不 bump**（版本列写当前 `v0.47`）即可规避 |
| 4 | **D1 / D6 里混着少量 `src/**` 与 `crates/**` 改动**（`commands.rs:130` 描述、`editor.css:483-485` 注释、`App.tsx:2700` 注释等），会触发 behavior 层 | 要严格「零应用代码」就把它们整体挪到 v0.10.2 |
| 5 | **`evidence_version_dir()` 改推导逻辑**会动 `gates.sh` 的证据落点 | 需同步 `check-evidence-writes.sh` 拒绝清单与 `gates.sh --self-test` |
| 6 | **`CommandPalette.test.tsx:67`** 断言 `toHaveLength(3)` | S1 分组后需同步改 |
| 7 | **基线机依赖**：60 张重拍与 `--threshold 0` 复验绑定单台 macOS 基线机（`m3f/README.md:19` 记本机 Edge 158 起不来）；CI 不跑 release 层（`ci.yml:6-11`，`macos-latest` 上 60/60 DIFF） | 手工验收清单（§8.2）作为主要证据；发布门 SKIP 会让 `gates.sh` 返回 3，「28 步全绿零 SKIP」DoD 不成立 |
| 8 | **`GATES_ALLOW_SKIP=1` 会静默 `return 0`** | 发布门若用这个变量，SKIP 会被只判退出码的调用方读成「全绿」，而 `docs/m3e/acceptance.md:56` / `roadmap.md:76`/`:88` 的 DoD 实际不成立 |
| 9 | **`check-design-consistency.sh` 无缓存**，全量重扫 24 CSS × 8 + 183 TS × 5；`--self-test` 跑 47 次 python3 + ~94 次目录树复制 | D3 新增规则会进一步增加扫描成本；可考虑把「读文件」提到循环外（本轮不做，记入台账） |
| 10 | **规则 22 的白名单是选择器级的**，与规则 16 同构但更易腐化 | 必须带腐化检测（清单条目必须仍然命中，否则报错） |

---

## 附录 A：上一轮设计评审结论（色彩 / 线条 / 动效 / 布局 / 功能设计）

本附录保留设计评审的完整结论。**其中「纸面层」相关项已并入 §2.2 A 类与 §5 S3；「壳色 / hover 极性 / 焦点环 / 第三层面」四项因需 spec 正文修订而推 0.11.0（见 §6）。**

### A.1 总评

结构与契约 80%、排版 70%、色彩 55%、动效 50%、**功能面 45%**。功能面分数最低的原因不是没做，是**做完了没有入口**。

"土"这件事不是细节没修到位，是**体系里少了一层**：项目的设计纪律其实相当好（`tokens.css` 是唯一色/字/间距/动效来源；41 处 `transition` + 8 处 `animation` 零字面量时长；对比度全部实测过；hover/选中/焦点都入门禁），但纪律产出的是**正确**，不是**性格**。每一处都经得起测量，整个界面却没有一个视觉落点。

### A.2 色彩体系：五个可量化的缺口

| # | 问题 | 证据 |
|---|---|---|
| 1 | **浅色模式只有两个面，`--raised` 就是 `--paper`** | `tokens.css:38` 与 `:46` 均为 `#fefdfb`。深色是三个不同值（`#2a2b30` / `#17181a` / `#34353a`）。后果：选中行、筛选框、⌘K 胶囊、设置选中项都跟正文纸面同一个白——纸面不特殊、选中不突出。深色反而比浅色立体 |
| 2 | **壳色太深太黄 → 牛皮纸观感** | `--shell: #e6e2da` 相对亮度 0.763；主流笔记应用侧栏底色在 `#f6f5f3`（0.914）→ 壳比纸亮度低约 20%。数值达标（门禁 ≥1.2:1），但达标方式是**把壳压暗**而不是把纸提亮 |
| 3 | **hover 与选中几乎不可分辨** | `--hover` = 白 65% 叠壳 = `#f6f5f2`（L 0.9132）；`--raised` = `#fefdfb`（L 0.9848）→ **对比只有 1.07:1**。token 注释的判据「hover 相对其所覆盖的面 ≥1.15:1」确实过了（对 shell 1.18:1），但 **hover 对 selected 这条没被测** |
| 4 | **强调色只做线不做面；焦点环用了"报错色"** | `--accent: #a8352a` 用途被收敛成两类（`tokens.css:12-13`），界面上只以 1–2px 线存在。`--focus-outline: 2px solid color-mix(--accent 45%)`（`:170`）→ **红色焦点环在通用语义里等于错误**，命令面板一打开输入框被砖红框住，第一眼像报错 |
| 5 | **冷暖轴在两个主题之间翻转** | 浅色全暖（暖米壳 + 暖白纸 + 暖墨 `#1b1a18`）；深色是冷灰壳 `#17181a` + 冷灰纸 `#2a2b30` + **暖白墨** `#ece8e0`。两套主题对温度的处理策略不一致 |

另：文件行文字用 `--text-secondary`（`FileTree.module.css:230`），图标也用同色（`:315`）→ 侧栏 28 行文字和图标同色、同字号、同字重，**一堵墙**。

### A.3 线条勾勒：最重的那条线放错了地方

按重量排序：激活标签 2px 实心 `--ink`（`TopBar.module.css:124-133`，**最重**）> 树父子引导竖线 2px `--line`（`FileTree.module.css:171-180`）≈ 当前块左槽线 2px `--accent` ≈ 页边注左线 2px `--accent`（`editor.css:397`）> 五条区域线 1px（纸面 1.52:1）> 引用块左线 2px `--line` > 链接下划线 `--accent`。

三个判断：

1. **激活标签的 2px 纯黑线是全界面最重的元素**，而且压在顶栏 1px 区域线上。44px 功能条里放一条纯黑粗线是 2010 年浏览器标签页的语言
2. **朱砂线在长文里会过量**：链接用红色加下划线在米色纸上非常响，长 URL 尤其——既长又红又带下划线，是整页最吵的东西
3. **语义不同的块用了同一种描边**：mermaid 图框、callout 框、代码块都是「白底 + 1px 发丝描边 + 6px 圆角」

### A.4 动效：体系干净，但没有记忆点

**做得好的**：41 处 `transition` + 8 处 `animation` **零字面量时长/缓动**；进场 `--dur-enter` 160ms + `--ease`，退场 `--dur-exit` 120ms + `--ease-in`（方向不对称）；`motionMs()` 把 JS 侧 `setTimeout` 接回同一 token；`prefers-reduced-motion` 全局兜底；拖拽期间 `:root[data-resizing]` 关掉侧栏过渡。

**缺口**：只有 9 个 `@keyframes`（`fade` / `fadeOut` / `sink` / `rise` / `slideIn` / `slideOut` / `iris-caret-fade`），全部是 opacity 和 scale(0.98)。没有 spring（token 注释明确「不弹跳」，有意克制）、没有 stagger、没有骨架屏 / 加载态、没有共享元素过渡、没有「内容变化」的过渡。

**结论**：动效的实现质量高，但表达力接近零。它保证了「没有东西在乱跳」，代价是「没有任何东西有生命」。

**三个破口**：① `editor.css:711` 光标闪烁用字面量 `ease-in-out` + `DocEditor.tsx:532` 硬编码 `1200ms`（全应用唯一绕过 token 的动效）；② `App.module.css:299` toast 退场用 `--ease` 而非 `--ease-in`（契约冲突）；③ `App.tsx:2700` / `BacklinksPanel.tsx:42` 注释写 160ms 实际 120ms。

### A.5 区块布局：冗余与错位

1. **同一个信息在屏幕上出现三次**：`test1` / `28` 出现在侧栏库头（`FileTree.tsx:783-786`）、分区标签「笔记 28」（`:931-934`）、状态栏「test1 28 篇」（`StatusBar.tsx:92-97`）——库名两次、篇数三次
2. **顶栏 44px 里挤了五种视觉记号**：白色 ⌘K 胶囊（`--paper` 底）+ 胶囊里的米色 kbd chip + 2px 纯黑激活线 + 1px 区域线 + 一排图标按钮
3. **状态栏是 IDE 习惯，macOS 上是多余的一层**：30px 米色条与窗口圆角、Dock 抢空间。更关键的是**齿轮是「设置」唯一的常驻入口**（另一个是 ⌘K），放在屏幕最左下角
4. **排序维度存在但列表不显示这些维度**：菜单里有「文件 大小」「文件 修改时间」（`FileTree.tsx:738-751`），但文件行只渲染 `图标 + 文件名 + ⋯`（`:1296-1318`）
5. **正文与表格的版心逻辑完全不同**：正文 68ch 居中；表格视图全宽贴边
6. **`view.create` 要求先选中文件夹**：`App.tsx:2093-2096` 在 `treeFolder === ""` 时只弹 toast，而 `treeFolder` 只有点过文件夹行才非空（`FileTree.tsx:500-504`）→ 根目录库永远走不到

### A.6 功能设计：五个问题的回答

**Q1｜顶栏右侧那个「搜索或执行命令 ⌘K」**

不该以现在这个形态放在这里，三层原因：

- **语义错位**：文案写「搜索或执行命令」，但 `onOpenPalette` 打开的是命令面板（`TopBar.tsx:225-238`）。命令面板搜的是**命令**不是笔记内容。真正的内容搜索在 ⌘⇧F（另一个模态），按标题打开在 ⌘P（第三个模态）
- **入口重复且形态不一致**：三个「搜索框」（顶栏胶囊 → 命令、侧栏筛选框 → 树过滤、⌘⇧F → 全文），三个搜的东西完全不同
- **它是常驻的教学控件**：成熟产品把 ⌘K 藏进快捷键，顶栏只留图标；只有「命令即产品」的应用才常驻胶囊。而 Iris 的命令面板是**兜底层**（因为没有工具栏、没有上下文菜单、没有编辑器工具栏），不是主交互

**面板里列的功能都实现了吗？** 面板不是 9 条是 33 条（注册表 34 条减 `property.set`）；截图那 9 条**正好是注册表前 9 条**（顺序完全一致），被 `.panel` 的 `max-height: min(50vh, 560px)` 截断，其余 24 条在折叠线以下无任何提示。逐条判定：26 条能产生真实效果（含 2 条零保护的危险命令）、**6 条点了只弹错误 toast**（把参数名抛给用户）、1 条面板内永不执行该命令（`search.fullText` 只开面板）。

**Q2｜侧栏顶部的「筛选笔记」框**

它不是搜索，是树过滤器，而且藏了一套查询语言：`all:` 前缀 → 全库平铺、`tag:xxx` → 按标签、否定项。**三个语法在界面上零提示**——placeholder 只写「筛选笔记…」。也就是说**标签系统在整个应用里唯一的 UI 就是这个框里一个没人知道的 `tag:` 前缀**。

28 篇时完全没必要（占侧栏最黄金的一行、满宽、常驻、白色——和选中行、纸面抢同一个白）；但它承载了标签过滤，不能简单删掉。

**Q3｜为什么 ⌘K 功能那么多，设置却只有外观和关于**

**根因：项目没有「能力面分层」，所有能力都被倒进了 ⌘K。** 本该存在的承载层：顶栏工具栏（只有 5 个控件）、编辑器内工具栏（**不存在**——8 条表格命令只有 ⌘K）、右键上下文菜单（只有文件行有；编辑器内没有）、原生菜单（**只有 2 项**，macOS 独占，无快捷键展示）、设置面板（2 个 tab）、侧栏分区（视图在 0 视图时整段消失）。所以 34 条命令里 **9 条公共命令只有 ⌘K 一个入口**。

设置面板本身没有偷懒——它严格符合契约（`spec.md:390` 承诺五项，UI 全部交付，无注释掉的 section、无 TODO）。问题在**契约本身太薄**：`spec.md:389` 明确「字体、强调色、段首缩进在 M4 交付」。偏好项暴露率 **22%**（18 个持久化字段，设置只暴露 4 个）。

**两个功能层面的空白**：**不能删除笔记**（全仓无 `doc.delete`、无回收站、无删除命令）；**文档内查找 ⌘F 不存在**（无 `@codemirror/search`、全局快捷键只有 7 条）——可以全库检索但不能搜当前这一篇。

**Q4｜哪些做完了但没展示出来**（按藏得多深排序）

| 能力 | 入口 | 判定 |
|---|---|---|
| **整套视图/看板系统**（表格、看板、单元格编辑、列宽记忆、表头排序、查询 DSL、行创建、单步撤销） | **库里没有 `type: view` 笔记时，侧栏分区和「新建视图」按钮整段不渲染**（`FileTree.tsx:987`）；引导入口只剩 ⌘K 的 `view.create`，且要求先选中文件夹 | **0 视图库完全不可见**——一整套类似 Notion 数据库的能力藏在一个「0 项时不显示」的规则后面 |
| 导出 docx / PDF（Pandoc + Typst 进程内） | ⌘K 两条 + 文件行 hover ⋯ 菜单；顶栏、状态栏、原生菜单、快捷键全无 | 可达但无常驻入口；`export.typst` 零 UI |
| 全文检索面板 / 快速打开 | 只有 ⌘⇧F / ⌘P / ⌘K，无按钮 | 检索是模态：点一条结果面板就关闭（`App.tsx:1548`），无法边看结果边点 |
| 源码模式（块 ID 徽记显隐） | 只有 ⌘K，无快捷键无按钮 | |
| 索引重建 / 校验 | 只有 ⌘K，零保护直接执行 | |
| 复制块链接 / 冻结块身份 / 插入链接 | 只有 ⌘K | |
| 页边注（Tufte 式脚注槽） | 文档里有脚注才出现 | `04-editor-longform.wide.png` 里做得很完整 |
| Callout / 图题注 / 表题注 / 交叉引用 / 章节编号 | 编辑器内自动渲染 | 12 项方言扩展全部落地 |
| KaTeX 公式 / Mermaid 图（含导出 SVG） | 编辑器内 | |
| 嵌入块 / 链接悬停预览卡 | 编辑器内 | |
| 外部修改冲突三选一对话框 | 仅冲突时 | |
| 扫描警告列表 | 有警告时侧栏顶部 | |
| 表格组件（鼠标拖拽选区、合并往返） | 拖拽可见，操作只在 ⌘K | |
| 最近打开的库 | **只在「未打开任何库」的空态** | 打开库之后永远看不到 |
| 崩溃兜底页 + 「清除界面偏好并重载」 | 仅崩溃时 | 唯一能重置偏好的地方，不在设置里 |

另：**60 张视觉基线已过期**——`09-palette.wide.png` 里命令标题是「反向链接面板」「冻结当前块 ID」「源码模式切换」，当前注册表是「切换反链面板」「冻结块身份」「切换源码模式」。基线用 mock IPC 拍的（`mock-ipc.mjs:155-165` 硬编码 8 条），**不改 mock 就重拍，命令标题的像素不会变**。

**Q5｜插件体系怎么体现**

**它没有被实现，而且这是有意的**——`architecture.md:167` 的设计原则原话是「**立边界，不建运行时**」。

文档层面有 12 条接缝规矩（S1–S12）：单一写入闸门、命令是唯一功能入口、权限清单默认拒绝（`fs-read` / `fs-write` / `network` / `ui:slot` / `editor:decorate` / `secure-storage`）、公共/内部 API 分层、插件不定义新语法只注册围栏渲染器、UI 只提供命名插槽、插件身份与命名空间。

**代码里只有 3 处骨架，且都没有调用方**：`Actor::Plugin(String)`（`model.rs:11-15`，全仓无生产构造）、`Registry.plugins_enabled`（`properties.rs:708`，解析后无人读）、`CommandVisibility::{Public, Internal}`（`model.rs:29-34`，执行路径与 `command_list` 都不检查）。其余全是「文档写了、代码不存在」：围栏渲染器注册表（mermaid 是 `longform.ts:66` 的硬编码字符串比较）、`ext.<pluginId>` 命名空间、manifest / `apiVersion`、六个权限项、UI 命名插槽、`pluginId.` 命令前缀校验、安全模式。

排期：`roadmap.md:196-198` 把「1.x 插件运行时」放在 **v1.0 之后**，标题明写「主题，不承诺顺序」。ADR-0007 / ADR-0011 明确「只冻结契约轮廓，不实现」。

**但这里有一个讽刺的因果关系**：`CommandVisibility` 这个「公共/内部」分栏本来就是为插件准备的接缝——插件只能调公共命令，宿主不受限。因为它被推迟到「插件运行时开工」才落地，**今天 internal 命令和 public 命令在 ⌘K 里完全无法区分**：`links.rewrite`（描述以「内部：」开头）、`export.typst`（「调试与黄金样例」）、`view.state`（「落 `.iris/view_state.json`」）、`property.set`（「frontmatter」）、`doc.save`（「hash 必填」）全都以用户可见文案的形态出现在命令面板里。

所以「插件体系怎么体现」的答案是：**它体现在你今天抱怨的这个现象里——插件接缝没兑现，代价是内核术语泄漏到了用户界面。** `commands.md:10` 那句「可见性只约束插件通道，不约束宿主 UI」是个设计判断，而它带来的 UX 后果没有被评估过。

---

## 附录 B：数字口径与出处

| 数字 | 值 | 出处 |
|---|---|---|
| 活文档 | 49 个 `.md` / 6383 行 | `find docs -name '*.md' -not -path '*/archive/*' -not -path '*/evidence/*'` |
| 文档总量 | 96 个 `.md` | `find docs -name '*.md'` |
| 前端 | 37751 行 | `find src -type f \( -name '*.ts' -o -name '*.tsx' -o -name '*.css' \) \| xargs wc -l` |
| Rust | 32144 行 | `find crates src-tauri -name '*.rs' \| xargs wc -l` |
| 脚本 | 17094 行 / 58 文件 | `find scripts -type f \( -name '*.sh' -o -name '*.mjs' \) \| xargs wc -l` |
| 真正的 TODO/FIXME | **0** | 全仓扫；5 个命中是 `mktemp -d "XXXXXX"` |
| 「已知残余 / 重估触发」 | ~70 条 / 13 个文档 | `grep -rc` 各文档 |
| ADR | 33 个 / 34 条重估触发 | `decisions.md` |
| 设计 token | 92 个 | `tokens.css` |
| 命令注册表 | 34 条（20 public + 14 internal） | `commands.rs:114-565` |
| ⌘K 实际列出 | 33 条（减 `property.set`） | `App.tsx:2299` |
| IPC | 26 个（`commands.md` 只列 20） | `main.rs:50-77` vs `commands.md:64-85` |
| 内核模块 | 18 个 `pub mod` | `lib.rs:6-23` |
| 视觉基线 | 60 张（35 状态 × 2 视口 = 45 light + 15 dark） | `states.mjs:791-794` / `gates.sh:463` |
| 前端测试 | 60 文件 / 658 passed \| 1 skipped (659) | `v0.9.1/gates.txt:823-824` |
| 设计门禁规则 | 21 条（37 `expect_fail` + 9 `expect_pass` + 1 基线） | `check-design-consistency.sh:1431-1554` |
| 发布门 | 28 步（commit 18 + behavior 9 + 视觉回归 1） | `gates.sh:429-468` |
| release 层耗时 | ≈ 9 分钟 | `v0.9.1/gates.txt` 的 `date=` → 文件 mtime |
| 存量债豁免 | 15 条（6 条挂账 4 个版本） | `check-design-consistency.sh:265-305` |
| `CHECKED_PROPS` | 28 个属性 | `check-design-consistency.sh:238-250` |
| `BEHAVIOR_PATTERNS` | 21 条路径 | `changed-tier.sh:30-52` |
| 纸面 token 空操作 | 18 处（6 选中 1.00:1 + 12 hover 1.01:1） | 见 §2.2 |
| hover ↔ 选中（外壳） | 1.07:1 | `#f6f5f2` (L 0.9132) vs `#fefdfb` (L 0.9848) |
| paper ↔ shell | 1.27:1（浅）/ 1.26（深） | `gates.txt:59` |
| raised ↔ shell | 1.27:1（浅）/ 1.45（深） | 同上 |
| hover ↔ shell | 1.18:1（浅）/ 1.24（深） | 同上 |
| 壳色提亮上限 | `#ece8e0`（paper/shell 1.204:1） | 规则 14 的 1.2:1 约束 |
| 第三层面 | 数学不可能（需 L ≥ 0.9254 且 ≤ 0.8123） | 规则 14 的两对约束 |

---

## 附录 C：本方案未覆盖 / 需 D0 补全的部分

本方案的清单来自三轮**定向调查**，不是穷尽盘点。以下需要 D0（`docs/debt.md`）补全：

1. **34 条 ADR「重估触发」逐条过一遍**——标出哪些已触发（该做而没做）、哪些已失效（条件不成立）
2. **13 个文档的 ~70 条「已知残余」逐条归类**——本方案只覆盖了与 A/B 类相关的部分
3. **`crates/iris-core` 的 296 个 pub 符号**——本方案只确认了 5 个死符号（`plugins_enabled` / `raw_keys` / `Actor::Plugin` / `snapshot_from_entries` / `view_rows`）
4. **`src/` 的 259 个 export + 139 个 type**——本方案确认了 10 个死 export + 44 个零外部 import 类型
5. **`dogfood/` 150 个已跟踪文件**的体积与验收语料耦合（被 5 处脚本强依赖）——是否该进 `.gitignore` 或迁到 LFS，需独立评估
6. **44 个无自动化调用方的脚本**——哪些该归档、哪些该接进门禁，需逐个判断（它们是历史里程碑的验收程序，被 `docs/*/acceptance.md` 与 evidence 引用）
7. **Windows 侧全部状态**（`platforms.md` 一级承诺 Windows x64 10 22H2）——本方案未评估；`visual-baseline-win32/` 已删、CI 无 `windows-latest` job、v1.1 才真机验收
