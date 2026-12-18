# 「砚」设计基线 · v1（评审稿）

> 2026-11-27 评审 · 依据 [spec §3.5](../spec.md) 视觉契约（v0.50）· 2026-12-05 状态：**设计基线 v1 + v0.2.4 视觉精修 + v0.5.0 视觉缺陷修复；屏 1/2/4/5/6/7/8 已实现（屏 7/8 为 M2 S0 补齐的视图基线）**
> v0.2.5 为地基收口、v0.2.6 为自检补丁，均无视觉变更；v0.5.0（M3 S3.5）只做「实现与已写契约冲突」与「明确 bug」的修复，**不新增 token、不新增动效能力、不改 spec §3.5 既有条款**——需要改契约的部分见下方「v0.6.0 待办」。
> 形态：HTML 静态稿（[mockups/](mockups/)），颜色/字体只经 `src/design/tokens.css`；版本号、命令数、文档数均为目标态示意，不是 M0 现状。

## 十屏与对应阶段

| # | 界面 | 阶段 | 文件 |
|---|---|---|---|
| 1 | 主壳（三栏 + 状态栏） | M1a 起持续 | [1-shell.html](mockups/1-shell.html) |
| 2 | 编辑器（排版 / 页边槽 / 徽记 / 引用） | M1a | [2-editor.html](mockups/2-editor.html) |
| 3 | ⌘P 统一搜索（浮层语言基准；v0.11.19 起文档/内容同屏分区） | M0 回归基准 → v0.11.19 统一搜索浮层 | [3-quickopen.html](mockups/3-quickopen.html) |
| 4 | 反链面板 | M1a | [4-backlinks.html](mockups/4-backlinks.html) |
| 5 | 属性面板（笔记字段） | M1b | [5-properties.html](mockups/5-properties.html) |
| 6 | 设置面板（应用偏好） | M2 薄壳（v0.4.0） | [6-settings.html](mockups/6-settings.html) |
| 7 | 视图 · 表格（列宽/排序/空态/错态/窄屏） | M2 S3（v0.4.0） | [7-view-table.html](mockups/7-view-table.html) |
| 8 | 视图 · 看板（卡片/列/拖拽/空列） | M2 S5（v0.4.0） | [8-view-board.html](mockups/8-view-board.html) |
| 9 | 长文组件（callout/题注/编号/公式/mermaid/表格合并/页边脚注） | M3 S0 评审稿 | [9-longform.html](mockups/9-longform.html) |
| 10 | 导出浮层（格式/路径/进度/失败态） | M3 S0 评审稿 | [10-export.html](mockups/10-export.html) |

## 已定决策

- **浮层语言统一**：半透明墨色遮罩（`--overlay`），无模糊；⌘K / ⌘P / 冲突对话框 / 设置面板同一语言。
- **偏好 / schema 分界**：设置面板只放**跨 vault 的应用级偏好**；`types` / `dialect` / `plugins.enabled` 属 vault schema，不在设置面板。vault 级偏好不存在。
- **文件清单**：M1a 起文件浏览器只读列出 vault 内 md 与常见附件（图片、PDF 等）；附件不进入块索引/全文检索，M1 只做展示与路径定位，不承诺预览或外部打开。扫描/索引仍只收 `.md`。
- **齿轮入口**：状态栏**最左侧**，线性齿轮图标 20px（带齿轮廓，非太阳辐条），不带文字。
- **设置范围分层**：M2 只做**主题深浅、正文字号、正文栏宽、关于**；字体、强调色、段首缩进在 M4 补齐。**v0.8.0（M3d）新增「章节编号」开关**（应用级偏好、默认关，见 spec v0.45 §3.5 与 [ADR-0029](../decisions.md)）。设置面板不承载 vault schema。
- **主题化**：默认强调色为朱砂；承认主题化，允许用户切换深浅主题与强调色；所有颜色/字体只经 token，主题不写入 vault。
- **正文排版**：17px / 1.8 / 68ch 居中；标题 1.5/1.3；段距 0.75em（spec §3.5）；块间空行在渲染视图折叠为零高（v0.12.5，ADR-0045）。
- **反模式红线**：无卡片阴影堆叠、无玻璃拟态、无彩色标签云（chips 一律发丝描边）、无装饰动画。
- **控件语言**：~~选中 = 朱砂侧线 + 淡朱砂底（树/列表/分类同一语言）~~ **已被 v0.9.0 取代**——外壳选中由**一块 `--raised` 面**表达（spec §3.5「选中语言」，见下文「契约合规修正」表）；开关用墨色轨道；等宽数字用于数值。
- **评审稿组件统一**：1/2/3/4/5/6 屏共用同一双栏文件浏览器结构（文件夹树 + 选中文件夹文件列表）；不得混用未定义的简化树样式；屏 7/8 只消费同一套 token 与行高/列宽标尺，不另立视觉语言。

## 评审第一轮结论（2026-11-27）

1. **文件浏览器**：采用 file-tree-alternative 的**双栏模型**（Evernote 式）——上格文件夹树（名称加粗 + 笔记数 + 子层引导线），下格为**选中文件夹的文件列表**，中间拖拽分隔条；双击文件夹可“聚焦”该夹。
   - **图标**：符号线性图标、无填充——文件夹（打开/关闭两态，以形状区分）+ md 文档（折角页）；图片、PDF 等用**文字格式徽标**（png / pdf 等字样小框）。
   - **下格列出文件夹内全部文件**（md、图片、PDF 等），单行紧凑：图标 + 文件名，不显示正文预览。
2. **“空态”改叫“空白提示”**：没有内容可显示时的提示文字；每屏的空白提示在实现时按注记补齐。
3. **块徽记**：保持等宽描边小框；行尾 `^xxxxx` 与正文最后一个字之间保留一个空格。
4. **侧栏可调可收**：左侧文件树与右侧面板在所有三栏界面都支持拖拽调宽与收起/展开；宽度记忆到本机偏好（应用级）。
5. **评分（rating）**：不是软件功能，是示例数据里的一个字段——给文献打的分（1–5 星）。属性面板演示用它；控件为可点星级 + 数值。正式界面的字段名以中文标签显示，键名小字附注。
6. **说明文字规范**：面向人类用户写，专业、自然、完整；不自说自话、不堆术语、不写速记体。范例：「设置界面菜单与面板使用的字体。」

## 第二轮问题处置（2026-11-30）

| # | 问题 | 处置 |
|---|---|---|
| 1 | 主壳空白提示文案 | M1a 实现采用“还没有 vault / 未选择文档”的短提示；文案可在 M4 统一打磨，不阻塞功能 |
| 2 | 块徽记形态 | 保留等宽描边小框；M1a E1 截图已验收；更轻形态留 M4 评估 |
| 3 | 页边槽宽度 / 800×560 降级 | 主壳与反链在 880px 已收起右栏；页边槽与最小窗宽的完整降级留 M4 |
| 4 | 属性面板 rating 控件 | 归 M1b 属性面板设计，不在 M1a 定稿 |
| 5 | 设置面板密度 | 归 M2 设置薄壳；M2 只做主题深浅/字号/栏宽/关于 |

## 状态矩阵（实现验收项）

| 界面 | 空白提示 | 错误/失效 | 窄屏（800×560） |
|---|---|---|---|
| 主壳 | 未打开文件夹、未选文档 | 打开失败、索引中 | 侧栏收窄/可收起，正文不横向滚动 |
| 编辑器 | 无文档 | 外部删除、冲突、解析失败 | 页边槽降级为文末注 |
| ⌘P | 空查询、无匹配 | 无 | 面板宽度 ≤ 视口，列表内部滚动 |
| 反链 | 还没有反向链接 | 悬空引用快照 + 标记 | 右栏收起 |
| 属性 | 这篇笔记还没有信息字段 | 类型错误保留原内容 | 右栏收起（不做堆叠） |
| 表格视图 | 没有符合条件的笔记 | 查询错误就地显示 | 横向滚动（详见 M2 对齐节） |
| 看板视图 | 空列「拖到此处」 | 查询错误就地显示 | 横向滚动（详见 M2 对齐节） |
| 设置 | — | 偏好读取失败回退默认 | 分类栏收窄，内容滚动 |

评审图见 `renders/`（CSS 视口 1200×800，2× 高清）。窄屏验收改用真实应用 E1 截图（`docs/m1a/evidence/v0.2.3/`，已按 docs/README 维护规则 8 删除，见 git tag `v0.2.3`），不再维护单独的窄屏渲染目录。

## v0.2.3 主壳/文件树修订

> **已被 v0.9.0 取代（历史记录，勿当现状读）**：本节的「双栏文件树 / 上下工具条 / 可拖拽细线 /
> 关闭文件面板」在 v0.9.0（M3e）改为**单窗格递归树 + 库头 + 常驻筛选框**，见下方
> 「v0.9.0 设计兑现」章节与 spec §3.2「文件树（v0.46 修订）」。

- 窗口使用 macOS titlebar overlay：红绿灯、侧栏开关、文档标签、`+`、面板开关同一行；不再有第二条正文顶栏。**v0.6.2 起 Windows 改为自绘标题栏**：不绘制原生标题栏与原生菜单栏，窗口控制按钮在顶栏右侧（[ADR-0026](../decisions.md)）。
- 侧栏不设 vault header，树根即库名。
- 文件树按 File Tree Alternative：文件夹工具条（新建文件夹/排序/全部折叠/全部展开）+ 树；文件工具条（关闭文件面板/显示隐藏子文件夹文件/搜索/排序/新建笔记）+ 文件夹标题 + 文件清单。
- 两格之间只有一条可拖拽细线；文件行 1px 分隔；当前行/hover 使用「砚」token。
- mockup 1/2/4 的静态 HTML 仍是 v1 结构稿；v0.2.4 的视觉以当时 E1 截图为准（`docs/m1a/evidence/v0.2.4/`，已按 docs/README 维护规则 8 删除，见 git tag `v0.2.4`），旧 `.side-head`/双线 divider 不再代表实现。

## v0.2.4 视觉与交互精修基线

> **已被 v0.9.0 取代（历史记录，勿当现状读）**：本节的**顶栏 38px** 在 v0.9.0 放宽为 **44px**
> （spec §3.5「界面尺度」v0.46）；macOS 红绿灯随之由 `trafficLightPosition.y = 21` 调为
> **24.5**（tao 常量：灯中心距窗口顶 = `y − 2.5`，44px 栏中心 22 → y = 24.5）。
> 「文件树」与「状态语言」两行的双栏结构、4%/7%/12% 状态底同样已被单窗格递归树与
> 「选中 = 一块 `--raised` 面」取代。

- **顶栏**：38px（border-box）；红绿灯视觉中心与栏中心对齐；文档标签固定 168×30、圆角 6、12px 字；左右按钮 24×24；面板按钮保留“面板/收起面板”文字。
- **Windows 窗口控制（v0.6.2）**：最小化/最大化·还原/关闭按钮占满 38px 顶栏高度，命中区不小于 24×24；自绘标题栏下窗口以 1px 发丝描边收边，最大化时取消。
- **文件树**：去掉三层胶囊。文件夹/文件工具条 32px 平铺 + 底部发丝线；文件夹标题 28px 左对齐 13/600；根文件夹 13/600，子文件夹/文件 13；行高 28px；文件夹计数 11px mono 无胶囊；附件徽标固定 26×16。
- **状态语言**：hover 4%；键盘 cursor 7% + 1px 内描边；selected 12% + 2px 朱砂左线。可读次要文本用 `--text-secondary`（实测 5.46:1 on shell / 6.14:1 on paper）；`--muted` 只用于图标、装饰线、禁用态。**语法标记用专用 token `--text-marker`（v0.43，spec §3.5：标记与注释的染色必须可区分，不得复用 `--text-secondary`）**。
- **浮层**：portal + 焦点陷阱 + 背景 `inert`；统一 8px 圆角、**无阴影**（v0.6.0 S2：靠 `--overlay` 遮罩 + 纸白底 + 发丝描边表达层级；`--shadow-modal` 已删）、标题 14/600、正文 13、按钮 12；命令面板/统一搜索/冲突/新建文件夹同一语言。
- **窄屏与调宽**：窗口 ≤880px 右栏自动收起且开关禁用；左栏 160–480px、右栏 200–420px 可拖拽并记忆；文件树上下分隔条可键盘调整。
- **动效**：hover/状态 120ms；浮层进入 160ms；右栏进入 200ms、退出 120ms；toast 退出 120ms（v0.2.4 时口径；现行时长以 `src/design/tokens.css` 的 `--dur-*` 与 spec §3.5「动效」为准）；`prefers-reduced-motion` 全局生效。条件卸载模态保持即时关闭，避免关闭动画期间焦点/惰性悬空；此取舍是有意的。
- 静态 mockup 1/2/4 不再逐像素维护；当前视觉真相是 `docs/design/visual-baseline/` 的视觉基线（E1 截图证据已按 docs/README 维护规则 8 删除）。
- 子层引导竖线、编辑器标题 1.5/1.3/1.15、语法标记显隐留 M4；v0.2.4 只保证树层级、行高与缩进可读。（后续变更：编辑器标题排版已在 v0.6.0 S8 落地；语法标记显隐改归 M3c / v0.7.0——[ADR-0027](../decisions.md)）

## 实现状态（v0.2.4）

- 屏 1 主壳、屏 2 编辑器、屏 4 反链面板：M1a 已实现；v0.2.4 完成顶栏、文件树、浮层与窄屏视觉精修（验收档案已按 docs/README 维护规则 8 删除，见 git tag `v0.2.4`）。
- 屏 3 ⌘P：M0 已交付，M1a 只做回归，不重做视觉。**v0.11.19**：改为统一搜索浮层（文档/内容同屏分区），侧栏唯一搜索入口为假输入框（⌘P 角标），顶栏搜索按钮与 ⌘K 胶囊撤销、导出与命令面板移编辑区右缘竖直悬浮按钮列（[ADR-0038](../decisions.md)）；文件行日期列撤销（让位完整文件名）。
- 屏 5 属性面板：M1b S3 已实现；屏 6 设置面板：M2 S1 已完成；屏 7 表格视图：M2 S3 已完成；屏 8 看板：M2 S5（各验收/证据档案已按 docs/README 维护规则 8 删除，见 git tag `v0.3.0` / `v0.4.0`）。
- 深色主题切换、编辑器标题排版/语法标记显隐、trailer 徽记归 M4；v0.2.4 只补编辑器选区/光标与只读徽标。（后续变更：语法标记显隐与 trailer 徽记复核改归 M3c / v0.7.0——[ADR-0027](../decisions.md)）
- **v0.5.0（M3 S3.5）**：视觉缺陷修复落地，见下方「v0.5.0 视觉缺陷修复」节（施工档案 `m3/archive/s3-5-visual-defects.md` 已按 docs/README 维护规则 8 删除，见 git tag `v0.5.0`）。视觉回归基线（`docs/design/visual-baseline/`）自此成为视觉验收依据之一；**基线规模只以本文「视觉回归」节为准**（该节是唯一口径，本行不复述数字——复述就会再次漂移：v0.5.2 自查发现本行曾写「以 29 状态 / 39 张为准」而该节已是 32 / 42）。本行原写的「26 状态 / 32 张」是 v0.5.0 时期的旧口径。

## M1b 属性面板对齐（2026-11-30 · S0 评审）

- 右侧栏 tab 顺序按现状与 spec §3.2：`大纲 / 反链 / 属性`；屏 5 的两 tab 稿不再作为当前口径。属性面板是右栏 tab，不新增独立窗口。
- 字段标签来自 `iris.yaml` 的 `label`，缺失回退键名；键名以小字 mono 附注。
- 字段密度：字段行高 28–32px，与树行/工具条尺度一致；错误位就地预留，不靠弹窗。
- `rating` 在 M1b 用 number 输入；屏 5 的星级控件留 M4 视觉收口评估。
- 空值/非法值：空输入提交 `""`（保留空值），删除字段提交 `null`（删键，入口显式）；非法值就地标红并保留原内容，不落盘、不猜类型。
- ≤880px 右栏自动收起；M1b 不做堆叠布局。
- 属性面板支持类型选择、空行占位、“添加字段”和“删除字段”；空态文案保留“点此添加”。

## M2 视图与设置对齐（2026-12-01 · S0 评审）

- **新增屏 7/8**（此前 mockups 仅 1–6，视图屏缺失）：[7-view-table.html](mockups/7-view-table.html)（表格视图）、[8-view-board.html](mockups/8-view-board.html)（看板）。S3/S5 只消费本节与屏 7/8 结论，不再另立视觉语言。
- **表格（屏 7）**：行高 32px（与属性字段行同密度带）；列宽可拖拽并记忆（落 `.iris/view_state.json`）；排序指示在表头（视图本地状态，不改文件 `sort` 子句）；字段标签复用 label/键名规则；行点击跳转笔记；iris 查询源折叠为一行摘要、可展开；空态「没有符合条件的笔记」；查询错误在工具行下就地显示；≤880px 表格横向滚动。
- **看板（屏 8）**：列序 = `group` 选项声明序，尾列「未分组」；卡片 = 行摘要（标题 + 元信息 11px muted），发丝描边、radius-md；列宽 220px 固定（不进本地状态）；拖拽换列 = 写回分组属性 + 单步撤销，拖拽中卡片朱砂虚线描边；键盘 ←/→ 移列；≤880px 横向滚动。
- **设置（屏 6；v0.8.0 起五项）**：主题深浅（**跟随系统/浅/深**，v0.6.0 S7 起三值）、正文字号（15–21px）、正文栏宽（48–96ch）、**章节编号（开关，默认关，v0.8.0 新增；只作用于章编号线）**、关于（只读）；此前「四项锁死」的措辞已被 spec v0.45 §3.5 取代；半透明墨色遮罩浮层（无模糊）；错误态 = 写失败提示并回退默认；不承载 vault schema（注册表编辑 UI 后移 M3，见 ADR-0013）。
- **新建行入口**：表格工具行右侧「＋ 新建行」（S5 兑现；S3 可禁用）；看板同位。

### 状态矩阵（M2 增补）

| 界面 | 空白提示 | 错误/失效 | 窄屏（800×560） |
|---|---|---|---|
| 表格视图 | 没有符合条件的笔记 | 查询错误就地显示（工具行下）；索引不可用 | 横向滚动，列宽记忆生效 |
| 看板视图 | 空列「拖到此处」 | 同上 | 横向滚动，列不塌陷 |
| 设置 | — | 读失败回退默认；写失败提示 | 浮层不溢出，五项滚动（v0.8.0） |

## M3 对齐节（2026-12-04 · S0 评审稿）

- **屏 9/10 是 M3 目标态评审稿**（[9-longform.html](mockups/9-longform.html)、[10-export.html](mockups/10-export.html)），实现归 S3–S6，S0 不写组件；示例长文中的版本号、命令数均为目标态示意。
- **Callout 封闭类型清单 6 种**：`note` / `tip` / `important` / `warning` / `caution` / `quote` → 提示 / 技巧 / 重要 / 警告 / 注意 / 引言。未知类型退化为引用块并在块首标注原类型；不新增类型，不把类型开放为用户可配色标签。
- **题注与编号**：图/表题注小号居中次要色（图注在插图下方、表注在表格上方）；交叉引用「图 N」「表 N」「N.N 节」为朱砂链接色，编号由解析层统一计数；带 `{-}` 的标题不编号、不占序（编号样式当前固定：1 / 1.1 / 1.1.1）。**v0.8.0 起章节编号默认关**（设置面板开关，spec v0.45 §2.7 / §3.5）；图/表题注编号不受该开关影响。
- **脚注**：正文上标引用 + 页边槽小号内容与编号，悬停预览；≤880px 退化为文末脚注（与编辑器页边槽同一降级口径）。
- **表格合并态** = HTML table 块，组件内管理；全量编辑或保底只读，待 R3 spike 后裁定，S0 稿只定发丝线与 32px 行高带。
- **公式**：行内与块级均为渲染态（KaTeX，非源码）；块级居中。**Mermaid**：本地渲染，导出预渲染 SVG。
- **导出浮层**沿 `--overlay` 语言（半透明墨色遮罩、无模糊；纸白浮层、发丝描边、无阴影）；格式选择沿「朱砂侧线 + 淡朱砂底」选中语言；失败态必须给可执行修复指引（说清下一步做什么），不许只报错；mermaid 渲染失败同样显式报错，不落空图；进度态「取消」按命令契约（v0.5.0 不承诺中途取消，「取消」= 关闭浮层、任务继续，以 `export.done` 为准）；焦点环统一 2px 朱砂 45%（`--focus-outline`；v0.5.0 时口径，现行见 spec §3.5「界面尺度」）。

### 状态矩阵（M3 增补）

| 界面 | 空白提示 | 错误/失效 | 窄屏（800×560） |
|---|---|---|---|
| 长文组件 | —（随文档；无文档走编辑器空态） | 解析失败就地显示原文；mermaid/公式失败显式报错 | 页边脚注退化为文末脚注 |
| 导出浮层 | — | 失败态给可执行修复指引；可重试 | 浮层不溢出，内容滚动 |

## v0.5.0 视觉缺陷修复（2026-12-05 · M3 S3.5）

> 施工文档：`m3/archive/s3-5-visual-defects.md`（已按 docs/README 维护规则 8 删除，见 git tag `v0.5.0`）· 契约：[spec §3.5](../spec.md) v0.50
> 准入判据：只做「实现与已写契约冲突」或「明确 bug」；**不新增 token、不新增动效能力、不改 spec §3.5 既有条款**。

### 修正的明确 bug

| # | 问题 | 修法 |
|---|---|---|
| 1 | `.dbItem:hover`（0,2,0）压过 `.dbItemSelected`（0,1,0）——鼠标一悬停选中的视图项就退回 hover 底色 | 选中态声明移到 hover 之后 + 补 2px 朱砂左线，与树/列表统一 |
| 2 | 选中行 / cursor 行**完全没有 hover 反馈**：`FileTree.tsx` 三元只挂 `.selectedFolder`/`.selectedDoc`，DOM 上没有基础类，而 hover 规则只写在基础类上 | 补 `.cursorFolder:hover` / `.selectedFolder:hover` / `.cursorDoc:hover` / `.selectedDoc:hover`，hover 叠在选中之上（更浓）而不是顶掉 |
| 3 | tab 激活指示线沿圆角弯成弧形：`inset 0 -2px 0 var(--accent)` 画在 `border-radius: 6px` 盒上，内阴影会沿圆角走 | 改独立伪元素，两端内缩一个圆角半径 |
| 4 | `--danger` token **不存在**，`var(--danger, #b33)` 永远渲染 `#b33`（与 `--accent #b03a2e` 是两种红）+ 6 处死 fallback | 统一到 `--accent`，删全部死 fallback |
| 5 | 深色下阴影变**白色光晕**：阴影色用 `color-mix(var(--ink) N%)`，而深色 `--ink` 是暖白 | 阴影固定用黑 rgba |
| 6 | 表格 sticky 表头分隔线滚动时消失（`border-collapse: collapse` 不随 sticky 单元格绘边框） | 改 `separate` + `border-spacing: 0` |
| 7 | 列宽拖拽手柄常驻 1px 竖线，与行底发丝线交叉成网格 | 常态透明，悬停表头时显现 |
| 8 | 单元格左内边距为 0，第 N+1 列文字紧贴第 N 列右边界 | 左右对称 `var(--sp-3)` |
| 9 | `data-editable` 写了但无任何 CSS 消费——用户无法预知哪些单元格可编辑 | `cursor: text` + 悬停内描边 |
| 10 | 文件树分隔条 1px 线落在半像素（父盒 7px，`top: 50%` = 3.5px）→ 1x 屏渲染成 2px 灰雾 | `top: 3px` 落整数像素 |
| 11 | 搜索面板每次按键 `setHits([])` → 列表反复「清空 → 150ms 空白 → 弹出」闪烁 | 保留上一轮结果 + `stale` 标记禁止打开旧命中（这才是当初清空的真实目的） |
| 12 | `input[type=search]` 未重置外观 → WebKit 渲染系统原生圆角搜索框 + 原生蓝色清除按钮 | `appearance: none` + `::-webkit-search-cancel-button` 重置 |
| 13 | 属性面板一个渲染错误会把**整个应用**（含正在编辑的文档）替换成全屏错误页 | 新增 `ScopedErrorBoundary`，文件栏 / 编辑区 / 右侧面板各自局部降级（含「重试」），应用级边界退为最后防线 |
| 14 | 补全弹窗 CSS 特异度被击穿：`.cm-tooltip-autocomplete > ul`（0,2,1）输给 autocomplete base theme 的 `.cm-tooltip.cm-tooltip-autocomplete > ul`（0,3,1）——`fontFamily`/`maxHeight`/`padding` 三条覆盖全是死代码，弹窗退回等宽 17.6px 行 | 选择器补 `.cm-tooltip` 前缀 |
| 15 | mermaid 用内置 `default`/`dark` 主题 → 淡紫 `#ECECFF` / 中紫 `#9370DB` / 纯黄 `#fff400`，是全应用唯一一处紫色，违反 spec §3.5「唯一强调色朱砂」 | `theme: "base"` + `themeVariables` 映射墨/纸/发丝；新增 `mermaidTheme.test.ts` 对拍 `tokens.css` 防漂移 |
| 16 | `EditorView.theme` 写在 `useEffect` 里 → 每次切文档新建一份 StyleModule，`@codemirror/view` 无 `unmount`，旧模块永不卸载 | 提到模块级；建 light/dark 两份实例 + Compartment 按 `data-theme` 重配（同时修深色下 base theme 注入 light 值） |
| 17 | Modal `inert` 无引用计数（两浮层叠加时关上面那个会立刻解冻背景）；keydown 走冒泡阶段被 PathDialog 的 `stopPropagation` 打穿 focus trap | `inert` 引用计数；keydown 改捕获阶段 + IME 守卫 |
| 18 | ⌘K 无 `scrollIntoView`（面板约 12 行、命令 26+ → 选中行滚出可视区）；⌘P `scrollIntoView` 依赖 stale；palette `onMouseEnter` 劫持键盘选中；焦点离开输入框后 Esc 失效（键盘陷阱） | 补 `scrollIntoView` + 依赖含 `results`；鼠标位移阈值；Esc 交给 Modal 捕获阶段 |
| 19 | 列表浮层缺 `aria-activedescendant` + option `id`；空态 `<li>` 在 `role="listbox"` 内无 `role`；`CommandDescriptor.shortcut` 存在却从不渲染；无 footer 提示条 | 逐项补齐 |
| 20 | 文件行操作菜单键盘不可达（`⋯` 是 `tabIndex={-1}`，焦点由 listbox 以 `aria-activedescendant` 持有） | listbox 加 ContextMenu / Shift+F10 入口 |

### 契约合规修正（spec §3.5 已写，实现未达标）

> **v0.5.1 回填**：下表三行此前标「已修」但实际未修——S4/S5/S6 各自复发了一次
> （S4 figure 状态 + quote 标签色 + 脚注热区；S5 `--danger` 死 token + 表格无
> hover/cursor；S6 `--muted` 回归 + ExportDialog 零 token）。根因是这三条**没有门禁**，
> 只靠人工评审把关。v0.5.1 起由 `scripts/check-design-consistency.sh` 的四条规则
> （字面量字号/圆角/间距、未定义 token、`--muted` 作文字色、热区 ≥24×24）硬失败拦截，
> 存量 129 处已清零。

| 项 | 契约 | 修前 | 修后 |
|---|---|---|---|
| 可交互图标按钮 24×24px | §3.5 界面尺度 | 14 处 <24px（齿轮 20×20、关闭 20×20、删除 20×20、chip 移除 14×14、折叠钮 16×24、caret 16×16、行操作 22×20） | 全部 24×24（视觉尺寸保持处用伪元素外扩命中区）。**v0.5.1 补**：`.cm-fn-marker`（≈8×11）、`.cm-fn-end-num`（≈7×17）、`.cm-crossref` 用伪元素外扩；`.outlineToggle` / `.warnToggle` 补 min-width/min-height |
| 可读次要文本 ≥4.5:1 | §3.5 界面尺度 | 13 处 `--muted`（3.19:1）当正文用；深色 `--accent` 3.37–4.04:1 | 改 `--text-secondary`（5.46–7.83:1）；深色 `--accent` 调至 `#e8705f`（5.43/4.92/4.53:1）。**v0.5.1 补**：ExportDialog `.formatChip` / `.progressPct`、callout quote 标签（后者把 `--callout-bar` 拆成色条与 `--callout-tag-ink` 两个变量） |
| 字号下限 | token `--fs-2xs: 10px` | 3 处 9/9.5px（键名、查询摘要、排序箭头） | 全部回 token |
| 焦点环统一 | §3.5 界面尺度 | 偏移三套（1px / -2px / 0）；`PropertiesPanel` 复制 token 字面值 | 收敛到 `--focus-offset`。**v0.5.2 补**：`PropertiesPanel.module.css:124-125` 在 v0.5.1 **仍是字面值**（`accent 45%` + `outline-offset: 1px`）——v0.5.1 的 S3 提交信息声称「已改走 `--focus-outline` / `--focus-offset`」，实际未改，且被当时门禁的三处死代码漏过（`HAIRLINE_PROPS` 从未被调用，`check_value()` 只在 `prop in SPACING_PROPS` 时调用）。v0.5.2 同时修掉实现与门禁 |
| 紧凑档 | §3.5 v0.37 新增 | 无 520px 断点 → 左栏 160 + 正文 360 = 520px 以下必然横向溢出 | ≤520px 左栏自动收起；工具条换行；状态栏隐藏库名 |
| 装饰层渲染三态 | spec §3.5 v0.39 新增 | figure widget 把加载失败也标 `rendered` → E1 的 `figure>=1` 对「〔插图不可用〕」恒真 | `pending` / `rendered` / `error` 三态；E1 断言 `figure_error=0` |
| 脚注定义块折叠 | spec §3.5 v0.39 新增 | 定义块恒在正文流内，同一段脚注文本在两种视口下各出现两次 | 页边注 / 文末注激活时折叠为一行可点按徽记，光标进入或源码模式展开 |

### 图标体系

- **线宽统一**：`strokeWidth` 此前固定 1.7 写在 24 单位 viewBox 上，图标以 12/16/20px 渲染 → 实际线宽 0.85 / 1.13 / 1.42px。改为按尺寸反推，任何尺寸下渲染线宽恒为 **1.25px**。
- **unicode 字符换真 SVG**：`▦`（且 `FileTree.tsx` 的三元两个分支返回同一个字符——死代码）/ `＋` / `⋯` / `×` / `▲▼` / `⚠`（macOS 上可能渲染成彩色 emoji）。
- **补 6 个缺失图标**：`MoreIcon` / `AlertIcon` / `TableIcon` / `BoardIcon` / `ArrowUpIcon` / `ArrowDownIcon`。

### 视觉回归

- **内环** `scripts/visual-regression.mjs`：headless Chrome + mock Tauri IPC，**36 个状态**（各带 `viewports` 白名单，见 `scripts/visual-regression/states.mjs`）× **4 档视口**（wide 1200×800 / narrow 800×560 / large 1440×900 / medium 1024×768，v0.11.0 补的后两档）→ light 与 dark 两套基线图，逐像素对拍 `docs/design/visual-baseline/`。**当前基线张数以 `docs/design/visual-baseline/` 的磁盘文件数为准**（当前 154 张；实拍张数由 `visual-regression.mjs` 运行时自己打印；本行是唯一声明处，其它 live 文档不复述——复述就会再次漂移，见 [debt.md](../debt.md) B29）。**dark 维度是 v0.6.0 S7 新增**——深色主题此前从未被视觉验证过，而 S7 让首启跟随 `prefers-color-scheme`；把未验证的主题变成首启默认是不可接受的，故同版本内补上。dark 由 `Emulation.setEmulatedMedia` 仿真`prefers-color-scheme: dark`（**不**预置 localStorage），因此连「system 跟随系统」这条路径本身也被验证，而不只是「存了深色」。零新增依赖（PNG 解码用 `node:zlib`，CDP 走 Node 内置 WebSocket）。v0.5.1 新增导出浮层三态（`27-export-form` / `28-export-progress` / `29-export-error`）——此前 26 个状态无 export，浮层改动无回归保护。**v0.5.2 新增 3 个主按钮状态**（`30-property-type-confirm` / `31-new-folder-dialog` / `32-relocate-dialog`）——S6 统一的 4 处主按钮此前不在任何状态里，「视觉回归全绿」对那次改动是零证据。**v0.5.1 起进 `gates.sh`**（`CHROME_OK` 守卫，无 Chrome 时显式 SKIP）。**v0.9.1 起只在发布层执行**（`gates.sh --tier release`）：基线绑定单台开发机（字体 + 光栅化器跨机器不可比），在 `macos-latest` 上结构性必红（实测 60/60 DIFF，自 v0.5.1 引入起从未绿过），故 **CI 不跑视觉回归**，发布门是基线机本地的验收动作（[ADR-0032](../decisions.md)）。
**v0.9.0 S9 三处升级**：①`__vr.click` 由 `el.click()` 改为 runner 经 CDP 派发**真实指针**（mouseMoved → mousePressed → mouseReleased），并加**遮挡断言 fail-closed**——合成点击不走命中测试、不触发 `:hover` / `:active` / `:focus-visible`，「死控件」与被遮挡元素在截图里与正常控件一模一样；②新增 `gone` 负向就绪判据，`ready` / `gone` 存在时 `wait` 退化为判据满足后的稳定时间；③**每个状态开拍前清空 localStorage**——`Target.createTarget` 复用同一 browser context，应用级偏好跨状态共享，`34-heading-numbering-on` 的 light 跑把开关打开后 dark 跑再点一次会把它关掉（既有 dark 基线拍的其实是「编号关闭」）；④新增 `35-sidebar-no-views`（mock-ipc 加 `no-views` 模式）覆盖「0 视图时视图区整段隐藏」这条新行为。另加两个逃生舱 `VR_BASELINE_DIR` / `VR_VIEWPORTS`，供 1440 / 1024 两档人工复核拍到临时目录（基线只覆盖 1200×800 与 800×560）。
- **v0.11.19（ADR-0038）状态改道**：`10-quickopen` / `11-search` 两个互不相干的状态换成统一搜索三态——`10-unified-search`（空查询：文档区最近打开 + 内容区提示）、`11-unified-search-query`（⌘P 打开后输入：内容结果异步到达不抢游标，选中项仍在文档区）、`11b-unified-search-anchor`（⌘⇧F 打开后输入：锚定内容区，选中项落进内容结果）。导出三态（`27` / `28` / `29`）的驱动由「⌘K → 输入「导出」→ 点「导出 Word」」改为**真实指针点击右缘悬浮按钮列的导出按钮**（`[data-chrome-export]`）——导出不再经命令面板，旧驱动会找不到条目。
- **确定性（v0.5.2 修）**：mock 注入脚本**冻结整个 `Date`**（固定 2026-01-01 09:30:00）。根因：状态栏保存态显示「已保存 HH:MM:SS」（`autosave.ts` 的 `formatTime()` 取 `new Date()`），而 `16-link-completion` 是唯一会输入文字（→ 脏 → 自动保存）的状态，墙钟让它的基线每次运行都不同——实测两次运行间抖动 0.042% / 0.031%，用 `--threshold 0` 逼出实际图后逐像素定位到状态栏右下角 153×22 的 save-state 文本（**不是**补全弹窗）。冻结是安全的：`src` 内**零** `Date.now()` 使用（防抖/节流走 `setTimeout` 与 `performance.now()`），`new Date()` 仅 3 处且都是显示/命名用途。**基线不是零容差可复现的**——见下。**操作口径：`--update` 后必须跑一次 `--threshold 0` 复验，不通过就再 `--update` 一次**（v0.6.0 S6 实测：dev server 冷启动后的首帧与后续帧有 0.002–0.05% 的文字抗锯齿差异，裁图放大对比视觉上完全相同；两次连续 `--update` 只差 `16-link-completion` 一张，说明 `--update` 本身自洽、差异来自冷/热启动）。**v0.11.20 补**：浮层输入框的原生光标按 500ms 眨眼，而 runner 固定在最后一个动作后约 500ms 截图——落在眨眼边界上，`09-palette` / `10-unified-search` / `11-unified-search-query` / `11b-unified-search-anchor` 实测各 80 像素（1×20 CSS 像素）的一列在基线与复验之间相位不同（基线是输入框底色、复验是墨色）。四个状态加 `STABILIZE_CARET` 动作（截图会话内注入 `input, textarea { caret-animation: manual !important; }`，不进产品代码）后光标常亮，零容差复验稳定；光标的眨眼相位不属于任何设计断言。
- **mock 版本号用中性占位 `0.0.0-vr`**（v0.5.2 修）：`app.about` 此前写死 `version: "0.5.1"`，基线图状态栏显示「Iris 0.5.1」而树是 0.5.2，且视觉回归永远测不出版本漂移。写真实版本又会让每次版本号提升都强制重建全部基线，把像素对拍与发版流程耦在一起——版本一致性由 `scripts/check-version.sh` 管。
- **平台判据来自 `app.about`（v0.6.2）**：Windows 顶栏自绘的分支由 `app.about` 的 `platform` 驱动（`windows-x86_64` / `macos-aarch64`）；视觉回归的 mock 跟随 runner 平台注入对应值（见下条）。禁用 `navigator.userAgent` 判据——它会让基线随运行机器的 OS 漂移。
- **平台维度（v0.6.2）**：像素由「字体 + 光栅化器」决定，跨平台不可比（macOS 的 SF Pro/苹方 + CoreText vs Windows 的 Segoe UI/微软雅黑 + DirectWrite；harness 已用 `--hide-scrollbars` / `--force-color-profile=srgb` / `--disable-lcd-text` 排除滚动条、色彩与次像素干扰）。故基线按平台分目录：darwin 用既有 `docs/design/visual-baseline/`，其他平台用 `docs/design/visual-baseline-<process.platform>/`；mock IPC 的 `platform` 随之切换，**Windows 基线拍到的是 Windows 分支**（含自绘标题栏的窗口控制簇）。该平台基线目录不存在时 runner 显式 SKIP（exit 77，gates 记 SKIP 不记 FAIL），生成方式是在该平台设 `CHROME_PATH` 后跑 `--update`；若该 Chromium 的沙箱访问不到可执行文件（报 `Sandbox cannot access executable … 拒绝访问`），再设 `VR_CHROME_ARGS=--no-sandbox`。代价：维护翻倍（每次视觉改动需在两个平台各跑一次 `--update`），且 CI 只有 `macos-latest`，Windows 基线只能靠本地跑——属 Windows 真机验收（未立项）要补的口子。
- **发布门** `scripts/accept-visual-baseline.sh`：真实应用 + WKWebView，窗口级截图（`CGWindowListCopyWindowInfo` + `screencapture -l`）+ marker 机器断言，补 headless Chromium 与 WKWebView 的渲染差异（[architecture.md](../architecture.md) R8）。
- 状态清单含此前从未被窗口级验证过的**看板**与**单元格编辑态**。
- **v0.7.1 新语法进基线（此前是零证据）**：v0.7.0 把加粗 / 斜体 / 行内代码 / 删除线 / 任务列表 / HTML 注释 / 原生 HTML 追加到 mock 文档**末尾**，而 `03-editor` 只拍顶部、没有任何状态滚到文末——「视觉基线覆盖新语法」在 v0.7.0 并不成立（审查 P1-5）。v0.7.1 把这批构造**移到 `文献/注意力机制.md` 的顶部可见区**，于是 `03-editor`（wide + narrow × light + dark 共 4 张）直接拍到：frontmatter 徽记、标记全部隐身后的加粗 / 斜体 / 行内代码 / 删除线、任务复选框、注释徽记、原生 HTML 标签。
- **v0.8.0 新增 `34-heading-numbering-on`（wide × light/dark = 2 张）**：章节编号偏好**默认关**（v0.8.0 起其余状态拍到的都是无编号正文），该状态经设置面板真实点击开关把编号打开，锁住开启路径的呈现（编号 widget 与「N 节」交叉引用）；同时**全量重拍**——默认改关会改动 `03-editor` 等含编号的状态。
- **v0.7.1 新增 `33-source-mode`（wide × light/dark = 2 张）**：经命令面板执行 `editor.toggleSource`（mock 补了该命令桩与 `{action:"toggleSource"}` 宿主意图）进入源码模式，锁两件事——① 标记与注释的染色**可区分**（spec §3.5 的数值判据由 `check-design-consistency.sh` 规则 13 机械校验，这里给视觉证据）；② 源码模式下 frontmatter 徽记 / 标记 / 任务复选框 / 注释徽记一律原文（§3.1）。
- **v0.11.20 列表呈现进基线（[ADR-0039](../decisions.md)）**：mock 文档 `文献/注意力机制.md` 顶部（任务列表之后）加一段列表样例——无序 `-` / `+`、起始号为 3 的有序列表、`1)` 嵌套子项、带续行的列表项。`03-editor` / `33-source-mode` / `34-heading-numbering-on` 等拍到文档顶部的状态直接拍到渲染视图的标记列（符号 / 编号、嵌套每层 1.5em、续行与首行正文对齐），源码模式状态给出原文对照。受影响状态重拍（`--update` → `--threshold 0` 复验）；状态数与张数不变。

### 状态与文案

- 加载 / 空 / 错误三态拆分（此前加载态与空态共用同一 class，只换文案）。
- 属性面板空态文案从「点此添加」（纯 `<p>` 不可点）改为指向真实入口。
- 术语统一：概念统一叫「库」，「文件夹」只保留给选择器动作。
- 删除设置面板的路线图文案（「将在 M4 提供」）与状态栏的调试指标（「N 条命令」）。
- toast 语义变体：错误 = 朱砂左线 + 警告图标 + `role="alert"`（assertive 播报）；此前成功/信息/错误共用同一个深墨色 pill。

## v0.6.0 待办（M3b · 需改 spec §3.5 契约）——**已全部落地，保留作历史**

> 状态（v0.9.0 复核）：下列各项在 v0.6.0–v0.8.1 已实现；其中「统一选中语言」「elevation」
> 「字号阶梯」三项在 **v0.9.0（M3e）被重新定义**（选中由面表达、模态浮层一级投影、字号六档
> 最小 12px）——见下方「v0.9.0 设计兑现」章节。**字体**一项在 v0.9.0 复核时仍未闭合（随包衬线子集归 M4；原写 v0.10.0，改期历史见 [debt.md](../debt.md) B14），**已由 M4（v0.11.0）交付**，现行口径见 [spec §3.5](../spec.md)「字体栈」与 [platforms.md](../platforms.md) §4。

以下项**不在 v0.5.0 范围**（需要新增 token、动效语言或组件层，属契约变更）：

- **语义色 token**（`--danger` / `--warning` / `--success` / `--info` + `-surface` / `-border`）——需改 §3.5「唯一强调色朱砂」的表述。
- **elevation 层级**——需改 §3.5 反模式「无卡片阴影堆叠」的边界（浮层/菜单/拖拽抬起三级允许，卡片/面板禁止）。
- **动效 token**（`--ease-in` / `--dur-enter` / `--dur-exit`）+ 浮层退场 + 左栏宽度过渡 + caret rotate + 列表增删 + 骨架屏/spinner/进度条——需改 §3.5「120–200ms ease-out；命令面板 0.98→1 浮现」。
- **共享组件层**（`<Button>` / `<IconButton>` / `<Tooltip>` / `<Menu>`）——触达 architecture.md §UI 结构。
- **排版契约兑现**：标题 1.5/1.3/1.15、段距 0.75em、代码块/引用/列表/分割线样式、语法高亮——需新增 `@codemirror/language` + `@lezer/highlight` 直接依赖（两者已在 pnpm store，但 `nodeLinker: isolated` 下未被提升，直接 import 会 TS2307）。
- **KaTeX 对齐**：字号 1.21em → 对齐正文、`font-display` 预热字体、`MathWidget.estimatedHeight`（MermaidWidget 有，Math 没有 → 每次公式渲染都触发布局跳动）。
- **光标平滑闪烁与当前行高亮**（v0.6.0 S10 已做）：**此前 `drawSelection()` 全仓零命中**——`.cm-cursor` / `.cm-cursorLayer` / `.cm-selectionBackground` 从不在 DOM 里，`EDITOR_THEME_SPEC` 里那两条规则是**死代码**；实际用的是浏览器原生 caret + `::selection`。所以「CM6 base 是 `steps(1) cm-blink 1.2s infinite` 硬闪」这句**当时并不成立**（base 从未生效）。S10 装上 `drawSelection({cursorBlinkRate: 1200})` 后两条规则才生效，光标改渐隐渐显（CSS 只覆盖 `animation-name` / `timing-function`——`cursorBlinkRate` 经 `setBlinkRate` 写**内联** duration，CSS 写 duration 会被压过）；`highlightActiveLine` 的 base 青蓝 `#cceeff44` **违反「唯一强调色朱砂」**，覆盖为 `--state-active-line`（朱砂 5%）；`prefers-reduced-motion` 下停止闪烁。
- **收敛硬编码**（v0.6.0 S0 复核实测，原数字全部偏低、且两条映射**语义是错的**）：
  - `1px solid var(--hairline)` **71** 处（CSS 66 + `DocEditor.tsx` 5）→ `--border`。另有 11 处非 `1px solid` 形态（`1px dashed` ×2、`2px solid` ×2、作 `color`/`background`/`color-mix`）需显式豁免或另设 token。
  - `inset 2px 0 0 var(--accent)` **11** 处（CSS 10 + `DocEditor.tsx` 1）+ `inset 3px 0 0` **1** 处（`.toastError`，**错误**语义不是选中，需独立决策）→ `--selected-line`。另有 2 处 `inset 0 0 0 1px` 是键盘 cursor 环，不归此 token。
  - `28px` **18** 处，其中 **3 处是 token 定义本身**（`--content-gutter` / `--row-h` / `--statusbar-h`），组件侧 **15** 处：`height` 11 + `min-height` 3（**控件高** → `--control-h`）+ `line-height` 1（行高 → `--row-h`）。**原写的「14 处 → `--row-h`」会把按钮高度绑到行高 token**——必须拆成 `--control-h` 与 `--row-h` 两个。另有 7 处同族控件高（`30px`×4、`32px`×2、`36px`×1）一并收口。
  - `line-height` 字面量 **22** 处、**八档**（`0`×1 / `1`×2 / `1.4` / `1.5` / `1.6`×4 / `1.7`×8 / `1.75` / `1.8`×4）→ 建阶梯 `--lh-tight:1.4` / `--lh-ui:1.45` / `--lh-snug:1.6` / `--lh-normal:1.7` / `--lh-prose:1.8`。**原写的「15 处 → `--lh-prose`」对 19 处是错的**；且**必须豁免 `0`**（`SUPERSCRIPT_RE` 靠 `editor.css` 的 `line-height: 0` 识别上标类标记）与 `1`（图标/徽标居中）。
  - `font-weight` 字面量 **31** 处（600×24 / 500×5 / 400×2）→ `--fw-regular:400` / `--fw-medium:500` / `--fw-semibold:600`。这是唯一可机械替换的一类。
- **统一「选中」语言**为「12% 底 + 2px 朱砂左线」（面板 tab、大纲当前项、反链、数据库项各有各的）。
- **`prefers-color-scheme` 首启兜底**（改 `appearance.ts` 默认值逻辑）。
- **字体**（v0.5.0 时缺口）：[platforms.md](../platforms.md) §4 已承诺「正文与标题随包捆绑思源宋体/黑体子集」，但当时 `deps/fonts/` 只有 `NotoSansCJKsc-Regular.otf`（无衬线，导出用）——契约缺口，属 M4；**已由 M4（v0.11.0）交付**（现行字体清单见 spec §2.8 与 `scripts/export-pins.json`）。

### 已知残余（v0.5.0 未处理）

- **顶栏 `data-tauri-drag-region="deep"`**：由 Tauri 原生侧处理，仓库内无法验证其语义；本轮用真实 CDP 指针事件驱动过顶栏按钮，响应正常，故不作为缺陷改。需真机 E1 复核。**Windows 无边框下的拖拽区、双击最大化与 8 向缩放同样无法在仓库内验证**（v0.6.2 起需 Windows 真机复核，属 Windows 真机验收项；未立项）。**Snap Layout 已评估后放弃**：命中测试落在 WebView2 另一线程的 `Chrome_RenderWidgetHostHWND` 上，`SetWindowSubclass` 在该窗口返回 false，父窗口与可子类化的中间窗口都收不到 `WM_NCHITTEST`，无法返回 `HTMAXBUTTON`（ADR-0026）。
- **`select` 原生下拉箭头**：箭头粗细/位置与 4px 圆角输入框不完全匹配；选项列表是系统菜单，与「砚」浮层语言脱节。移除箭头需自绘（v0.6.0 组件层）。
- **`MathWidget` pending 态是空元素**（MermaidWidget 有「渲染中…」占位）：真实使用中公式渲染是毫秒级，但极端慢机上会出现短暂空白。v0.6.0 随 `estimatedHeight` 一并处理。
- **窄屏顶栏 tab 横向滚动无渐隐遮罩/箭头**：`mask-image` 在未溢出时会裁掉最后一个 tab 的右缘，无法纯 CSS 判定。
- **编辑器无焦点环**：`&.cm-focused { outline: none }` 是有意的（焦点由光标表达）。这与 spec §3.5「界面尺度」的焦点环条款不冲突（v0.5.0 时口径为 2px 朱砂 45%；v0.11.0 起改用 `--focus-color`，现行以 spec §3.5 为准）——后者约束的是**可聚焦控件**（按钮/输入/菜单项），编辑区的焦点由光标与当前行高亮表达（v0.6.0 S10 起还有 `--state-active-line`）。

## v0.9.0 设计兑现（M3e · [ADR-0030](../decisions.md) · spec v0.46）

> 准入判据：以下项**不是**「修 bug」，而是把「砚」从「只兑现了外壳底色」做成一套真的设计语言。
> 目标态方向稿：[direction-v0.9.html](direction-v0.9.html)（**不是实现规格**——实现以 spec §3.5 与门禁为准）。
> 像素真相仍是 `docs/design/visual-baseline/`（当时 60 张；当前张数见本文「视觉回归」节）与 E1 截图；mockup 是结构稿。

### 为什么此前门禁全绿而界面依然难看

`check-design-consistency.sh` 的 13 条规则全是**一致性**判据（不许写死 px、不许引用未定义 token、
不许死 token、热区 ≥24×24……），**没有一条管「看不看得见」**。叠加 `tokens.css` 的「像素中性」
收敛口径（值与原字面量完全相同，只为收敛），结果是 v0.8.1 实测：

| 项 | v0.8.1 实测 | 判据 | v0.9.0 实测 |
|---|---|---|---|
| 相邻面对比度（paper ↔ shell） | 1.06–1.12 : 1 | ≥ 1.2 : 1（规则 14） | **1.27 : 1**（浅）/ 1.26（深） |
| 外壳 1px 结构线 | 78 处（1.44 : 1） | 0（规则 16） | **0** || hover 可见度 | 1.06 : 1（等于没有） | ≥ 1.15 : 1（规则 15） | **1.18 : 1**（浅）/ 1.24（深） |
| 最小字号 token | 10px / 11px | ≥ 12px（规则 17） | **12px** |
| 状态 token 派生自 `--accent` | 5 个 | 0（规则 18） | **0** |
| 圆角档数 | 5（3/4/6/8/999） | 2 + pill | **2（6/10）+ pill** |

> **v0.10.0（M3f / [ADR-0033](../decisions.md)）修订「外壳 1px 结构线」一行**：判据由「0 处」改为**位置白名单**——
> 面差为 0 的相邻区域（顶栏底边 / 状态栏顶边 / 侧栏右边 / 右栏左边 / 视图分区顶边）允许 1px `--hairline`（共 5 处），
> 白名单之外仍为 0。原因：v0.9.0 的判据只覆盖「外壳 ↔ 正文」，而顶栏 / 侧栏 / 状态栏三者同为 `--shell`、彼此面差为 0，
> 整个 L 形外框读成一整块米色。规则 16 同时堵上三条原漏洞（`var(--hairline)` / `background` 块 / 字面色值）。

### 明确的 bug / 结构缺陷

| # | 问题 | 修法 |
|---|---|---|
| 1 | 侧栏两个窗格：上窗格常空 40% 高度，下窗格另有一套工具栏与分隔条；两条工具栏共 9 个无标签图标 | 单窗格递归树（文件夹展开即见其下文件）；库头 2 个动作（新建 + 「排序与更多」菜单）；筛选框常驻 |
| 2 | 标签固定 168px，标题被截断而顶栏右侧上千像素空白 | 自适应 120–230px |
| 3 | 激活下划线用朱砂，与「朱砂只表示引用与当前块」冲突 | 改墨色 |
| 4 | 状态栏常驻「解析错误 0 条」「5426 块」「就绪」——零值占位 + 内核词汇 | 零值不显示；去块数；「就绪」→「索引完成」；版本号只在未打开库时显示 |
| 5 | 首次启动唯一的入口动作藏在 ⌘O | 40px 衬线标题 + 一句话说清应用做什么 + 主按钮 + 最近打开的库 |
| 6 | 设置面板：步进器（− 17 px +）既不能拖也不能输入；三个主题按钮不是分段控件；底部挂着「字体暂不可调」 | 滑杆 + 主题色块 + 开关不附状态文字；不把未完成写进界面 |
| 7 | 模态浮层无阴影（v0.41 把「卡片不堆阴影」与「浮层不投影」当成一件事） | 模态一级投影 `--shadow-overlay`；**卡片与面板仍禁止投影** |
| 8 | 当前块高亮是朱砂 5% 底（实测 1.07 : 1 的粉色涂抹） | 左槽 2px 朱砂线，不铺底色 |
| 9 | 大纲所有层级同一字号，只靠缩进区分 | S4 曾加三级字号/字重（H1 14px 半粗 / H2 13px / H3 12px）；**用户实测后裁定推翻**：大纲是导航，字号分级与正文标题的视觉语言重复，反而显得杂乱——**删分级，只留缩进**，基类统一 13px |
| 10 | 命令面板功能早已存在但界面上没有入口 | 顶栏 `⌘K` 入口 |
| 11 | **S3 自引入**：`--border: 1px solid var(--hairline)`（简写）被换成纯颜色 `--line`，31 处 `border: var(--line)` 调用点文本原样保留 → CSS 简写省略 `border-style` 取初值 `none`，实测 `width: 0px / style: none`，**正文表格行 / 代码块描边 / hr / 视图分隔全部隐形**；门禁只查「名字对不对」，28 步全绿 | 新增简写 token `--hairline: 1px solid var(--line)`，31 处改指它；新增**规则 19**（`border` 简写的值若为单个 `var(--X)`，`--X` 展开后必须同时含线宽与线型；CSS + TS 双侧） |
| 12 | **S3 自引入**：`--well` 在 `tokens.css` 头注释与 spec §3.5 里被描述，却**从未定义、零消费**（规则 8 本该拦，但描述在注释与文档里，扫不到） | 两处描述删除 |
| 13 | **S3 自引入**：`tokens.css` 头注释与 `--fs-28` 行注释写「七档 / 正文 H1」，而 `--fs-22` 已删、`--fs-28` 只有空态标题在用 | 改「六档」；`--fs-28` 注释改为「空态标题 / 文档标题」 |
| 14 | **S3 自引入**：spec §3.5 正文九类引用 `--fs-md` / `--radius-sm` / `--radius-xs` / `--sp-0-5` / `--hairline` 等**已不存在**的 token 名；`--danger` 与 `--accent` 的 ΔRGB 写 54/67（实测 82/95） | 改为实际 token；ΔRGB 订正 |

### 契约合规修正（spec §3.5 已写，实现未达标）

| 项 | 契约 | 修前 | 修后 |
|---|---|---|---|
| 选中语言 | 外壳选中由面表达 | 朱砂左线 + 粉底（`--selected-line`） | 一块 `--raised` |
| 状态不派生自品牌色 | 状态由面表达 | 五个 token 全是 `--accent` 4%–16% 派生 | `--hover` / `--press` / `--selection` / `--cursor-ring` 中性派生 |
| 字号阶梯 | 最小 12px | 116 处集中在 11/12px | 六档（12/13/14/17/28/40），最小 12px |
| 发丝线只留文档层 | 外壳结构线**只允许在面差为 0 的区域边界**（v0.47） | 78 处 | 5 处区域线 + 白名单（数据表格 / 代码块 / chips / 落区虚线 / Windows 窗口边缘）；其余为 0 |

### 机械门禁（v0.9.0 新增）

`scripts/check-design-consistency.sh` 新增规则 14–18（相邻面 / hover 可见度 / 外壳结构线位置 /
最小字号 / 状态不得派生自强调色），并新增 `resolve_color`（解析 `var()` 与 `color-mix`）与
`over`（alpha 合成）——规则 13 的 `parse_hex` 只认字面色值是它故意的严格，直接复用会把派生
token 误判为非法。每条新规则配一条 `expect_fail`，规则 16 另配一条白名单 `expect_pass`。
顺带修两个既有缺陷：文件头注释补齐规则 9–12；`run_main` 的 root 参数此前用 `${2:-$ROOT}`，
传入的 root 被静默忽略。

**S9 收口新增规则 19–21**（三条都来自「门禁绿但界面不对」的真实缺陷）：

| 规则 | 判据 | 来自的缺陷 |
|---|---|---|
| 19 | `border` / `border-*` 的值若形如单个 `var(--X)`，`--X` 展开后必须同时含线宽与线型（CSS + TS 双侧） | 31 处 `border: var(--line)` 在 `--line` 从简写变成纯颜色后全部变成**隐形边框**（computed `width: 0px / style: none`），而规则 4 与 8 只查「名字对不对」 |
| 20 | App.tsx 的 `loadNumberPref("sidebarWidth" / "panelWidth", N)` 必须等于 tokens.css 的 `--sidebar-w` / `--panel-w` | App 总是内联注入宽度，token 的值**从未生效**：token 写方向稿的 272 / 264，App 缺省仍是 v0.8.1 的 260 / 240 |
| 21 | 设计资产（`docs/design/direction-v0.9.html` + `docs/design/mockups/`）引用的 token 必须在 tokens.css 存在（或以 `--page-` 开头，演示页自身）；不得出现 < 12px 的字面量字号；mockup 断点只能是 880 / 520 | 设计资产不在任何门禁里，悄悄与实现分叉：mockup 断点 1100/900/760、45 处 <12px 字号、3 个死 token；方向稿 15 个自造 token（`--well` / `--fs-22` / `--ink-2` / `--dur-2:180ms`…）与 5 处值漂移（`--shell` #dcd8cf vs #e6e2da） |

规则 19 让规则 9（`border*: 1px solid var(--hairline)` 必须走 token）**重新生效**——此前
`--hairline` 被删，该规则在真实仓库上恒不触发（只有自检注入它才生效）。规则 21 的自检需要
`$TMP/docs` 进快照（`expect_fail` 此前只快照 `$TMP/src`，改动会跨用例累积）。

**S9 收口新增规则 19**（border 简写不得只给颜色）——它来自一个门禁 28 步全绿却没人看见的
缺陷：31 处 `border: var(--line)` 在 `--line` 从简写变成纯颜色后全部变成隐形边框。
判据：`border` / `border-*` 的值若形如单个 `var(--X)`，`--X` 在 `tokens.css` 里展开后必须
**同时**含线宽与线型（CSS 与 TS 双侧，3 条 `expect_fail` / `expect_pass`）。
规则 9（`border*: 1px solid var(--hairline)` 必须走 token）此前因 `--hairline` 被删而**在真实
仓库上恒不触发**（自检注入它才生效），`--hairline` 恢复为简写 token 后该规则重新生效。

### 已知残余

- **正文衬线仍走系统回退（v0.9.0 时）**：`platforms.md` §4 已把状态写实；随包子集与导出一致性归 M4（原写 v0.10.0，已改期；**v0.11.0 起已交付**，现行见 spec §3.5「字体栈」）
  （导出链路把 typst warning 转成 Err，family 名写错会让所有 PDF 导出硬失败；且运行时
  `@font-face` 通路在仓库里不存在）。
- **`visual-baseline-win32/` 随重拍失效**（Windows 真机验收时补；未立项）。
- **当前块标记是行粒度**（`highlightActiveLine`），不是块粒度；多行块只标光标所在行。
- **mockup 是结构稿**：1-shell 的侧栏与 6-settings 的控件已按新设计重画，其余 8 屏靠
  `shared.css` 继承新 token；像素真相仍是视觉基线与 E1 截图。

## v0.10.0 区域结构线（M3f · [ADR-0033](../decisions.md) · spec v0.47）

> 准入判据：这不是「加几条线」，而是补上 v0.9.0 判据的盲区——**面差为 0 的相邻区域没有结构表达手段**。
> 方向稿 [direction-v0.9.html](direction-v0.9.html) 的两处相关表述已就地标注 v0.47 修订；mockup 的
> `shared.css` 已补区域线。像素真相仍是 `docs/design/visual-baseline/`（当时 60 张，需在基线机重拍；当前张数见本文「视觉回归」节）与 E1 截图。

### 加线位置（面差为 0 且确为不同区域）

| 位置 | 声明 | 为什么 |
|---|---|---|
| 顶栏底边 | `TopBar.module.css` `.bar { border-bottom: var(--hairline) }` | 顶栏 ↔ 侧栏同为 `--shell`，面差 0 |
| 状态栏顶边 | `StatusBar.module.css` `.bar { border-top: var(--hairline) }` | 状态栏 ↔ 侧栏同为 `--shell`，面差 0 |
| 侧栏右边 | `App.module.css` `.sidebar { border-right: var(--hairline) }`（折叠态 `border-right-width: 0`） | 侧栏 ↔ 顶栏 / 状态栏面差 0 |
| 右栏左边 | `BacklinksPanel.module.css` `.panel { border-left: var(--hairline) }` | 右栏 ↔ 其余外壳面差 0 |
| 视图分区顶边 | `FileTree.module.css` `.dbSection { border-top: var(--hairline) }` | 视图分区 ↔ 树同为 `--shell`，面差 0 |

**不加线**：库头 ↔ 筛选框（筛选框是纸白面，面差已足够）、其余外壳 ↔ 正文边界（保留 1.27:1 面差）。
线一律 `--hairline`（`--line` 叠在 `--shell` 上实测 1.5:1——可见但安静）。

### 树内父子引导竖线

mockup `shared.css` 的 `.folder-pane .kids::before`（2px `--line`）自 v0.9.0 起就在设计资产里，**实现从未落地**。
v0.10.0：渲染按父分组包一层 `.kids`（`role="group"`），引导线画在 `.kids::before`——一条线覆盖该父的
**全部后代**（含嵌套子树），任意深度连续；`bottom: var(--sp-2)` 让线止于最后一个子行的文字中线附近。
按行画（每行一个 `::before`）只能覆盖直接父级，故不采用。

### 门禁

规则 16 由「外壳层不得用 `var(--line)` 画结构线」改为「**外壳 1px 结构线只允许出现在区域线白名单上，
且必须用 `--hairline`**」，白名单按**文件 + 选择器**登记（`.bar` 在顶栏与状态栏同名、`.panel` 在右栏与
设置对话框同名，纯选择器会误放行）。同时堵三条原漏洞：`var(--hairline)` 不被原正则匹配 /
`background: var(--line)` 画块不在 `BORDER_PROPS` / 字面色值完全不受约束。自检补 6 条
`expect_fail` / `expect_pass`。

### 已知残余

- **当时 60 张基线需在基线机重拍** + `--threshold 0` 复验（线是全局像素变化；当前张数见本文「视觉回归」节）。
- E1 验收脚本与 `states.mjs` 选择器需同步（`.kids` 分组改变了树的 DOM 形状）。
- 高密度视图（视图表格 / 看板）的专属结构线不在本里程碑——ADR-0030 的重估触发仍适用。

## 实现约定（M1a 起）

- 静态稿 1/2/4 为 v1 结构稿；v0.2.4 起以本 README 的尺度表 + E1 截图为视觉验收依据，差异回改此处。
- **主题扩展接口**：全部颜色/字体/间距只经 CSS 变量消费，组件不写死色值；token 结构从 M1a 起预留，但 M1a/M1b 不开放主题设置。M2 只交付深浅主题、字号、栏宽；主题包、字体、强调色、段首缩进在 M4 产品化。
- **说明文字**按已定决策第 6 条执行——这是设计基线的一部分，不是可选项。
- 布局与排版基线在 M1a/b 实现；v0.2.4 已统一基础状态过渡与浮层进入；深色细节、编辑器标题排版、语法标记显隐留 M4。（后续变更：语法标记显隐改归 M3c / v0.7.0——[ADR-0027](../decisions.md)）
- 每屏的空白提示 / 错误态 / 窄屏按状态矩阵补齐。
