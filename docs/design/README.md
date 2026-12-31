---
kind: contract
owner: skahanium
review_when: 设计资产、视觉基线或门禁变更时
---

# 「砚」设计基线

本文回答：设计资产有哪些、视觉回归怎么跑、哪些机械门禁在守设计。
本文不回答：视觉契约条款（见 [spec.md](../spec.md) §3.5）；选型理由（见 [decisions.md](../decisions.md)）。

> 视觉契约以 [spec.md](../spec.md) §3.5 为唯一真相；本文件记设计资产、已定决策与视觉回归的**当前**口径。
> 方向稿/评审稿是**目标态示意**，不是实现规格；实现以 spec §3.5 与 `cargo run -p xtask -- design-check` 为准。

## 十屏与对应阶段

| # | 界面 | 阶段 | 文件 |
|---|---|---|---|
| 1 | 主壳（三栏 + 状态栏） | M1a 起持续 | [1-shell.html](mockups/1-shell.html) |
| 2 | 编辑器（排版 / 页边槽 / 徽记 / 引用） | M1a | [2-editor.html](mockups/2-editor.html) |
| 3 | ⌘P 统一搜索（浮层语言基准；文档/内容同屏分区） | 统一搜索浮层 | [3-quickopen.html](mockups/3-quickopen.html) |
| 4 | 反链面板 | M1a | [4-backlinks.html](mockups/4-backlinks.html) |
| 5 | 属性面板（笔记字段） | M1b | [5-properties.html](mockups/5-properties.html) |
| 6 | 设置面板（应用偏好） | M2 薄壳 | [6-settings.html](mockups/6-settings.html) |
| 7 | 视图 · 表格（列宽/排序/空态/错态/窄屏） | M2 | [7-view-table.html](mockups/7-view-table.html) |
| 8 | 视图 · 看板（卡片/列/拖拽/空列） | M2 | [8-view-board.html](mockups/8-view-board.html) |
| 9 | 长文组件（callout/题注/编号/公式/mermaid/表格合并/页边脚注） | M3 | [9-longform.html](mockups/9-longform.html) |
| 10 | 导出浮层（格式/路径/进度/失败态） | M3 | [10-export.html](mockups/10-export.html) |

## 已定决策

- **浮层语言统一**：半透明墨色遮罩（`--overlay`），无模糊；⌘K / ⌘P / 冲突对话框 / 设置面板同一语言。
- **偏好 / schema 分界**：设置面板只放**跨 vault 的应用级偏好**；`types` / `dialect` 属 vault schema，不在设置面板。vault 级偏好不存在。**唯一例外是插件管理**（v0.13.3 M6-8H）：契约 [plugins.md](../plugins.md) §5 指定宿主管理面（四条内部命令）的入口就是设置页，它写 `plugins.enabled` 与宿主授权，但**不是偏好**、也不编辑 `types` / `dialect`——页签独立，呈现的是「状态 + 动作」，不是可保存的偏好项。
- **文件清单**：文件浏览器只读列出 vault 内 md 与常见附件（图片、PDF 等）；附件不进入块索引/全文检索，只做展示与路径定位，不承诺预览或外部打开。扫描/索引仍只收 `.md`。
- **齿轮入口**：状态栏**最左侧**，线性齿轮图标 20px，不带文字。
- **设置范围**：六页签「外观 / 文件与库 / 索引与维护 / 命令与快捷键 / 插件 / 关于与诊断」；左侧页签栏底部为「搜索设置」（跨页签检索六页签入口与既有控件的标题 / 说明，点击结果定位控件、不改值）。外观按「主题 / 正文排版」分组——主题（跟随系统/浅/深）、正文排版（正文字号 15–21px、正文栏宽 48–96ch、正文字体、强调色、段首缩进、**章节编号开关（默认关，只作用于章编号线）**）；文件与库按「布局 / 最近打开 / 启动 / 类型注册表」四组——布局（侧栏 / 右栏当前宽度只读 + 恢复默认，仅打开库时渲染）、最近打开（名称 + 相对时间，不显示路径，逐条移除与清空全部）、启动（启动时自动打开上次的库开关，默认开）、类型注册表（仅打开库时渲染：`iris.yaml` 的 dialect / types / warnings 只读，属性按 `property_order`，label 缺省回退键名，options 列出可选值；空注册表与 malformed / 读取失败分开）；索引与维护按「索引状态 / 维护 / 解析错误」分组——状态与文档数只读，维护为全量重建 / 全量校验两个入口（确认、进度、取消），解析错误清单只读；命令与快捷键只读列出宿主命令（按命令功能域分组，快捷键按平台符号化，插件命令与宿主界面快捷键不列）；插件（宿主管理面、空态指引与「重新读取插件列表」、安全模式两个入口，M6-8H）；关于与诊断（应用与诊断只读；「清除界面偏好并重载」先确认、冲刷保存、清 `iris.*` 后重载）。设置面板不提供 `iris.yaml` 的编辑入口（类型注册表只读；插件 `plugins.enabled` 管理是唯一写回例外）。
- **主题化**：默认强调色为朱砂；所有颜色/字体只经 token，主题不写入 vault。
- **正文排版**：17px / 1.8 / 68ch 居中；标题 1.5/1.3/1.15；全顶层块底距统一 0.75em（spec §3.5）；块间分隔空行（顶层与容器内部）在渲染视图折叠为零高，非空选区触碰或跨过时不展开（[ADR-0045](../decisions.md) 修正、[ADR-0066](../decisions.md) 及其阶段 2 修正）。
- **选中由一块 `--raised` 面表达**（外壳侧）；**朱砂只表示引用与当前块**。
- **反模式红线**：无卡片阴影堆叠、无玻璃拟态、无彩色标签云、无装饰动画；模态浮层一级投影 `--shadow-overlay`，卡片与面板禁止投影。
- **控件语言**：开关用墨色轨道；等宽数字用于数值；可交互图标按钮命中区 ≥24×24。
- **状态矩阵**（空白提示 / 错误态 / 窄屏）：由 spec §3.5 与各界面组件实现；窄屏分档 880px（右栏收起）与 520px（紧凑档）。
- **说明文字规范**：面向人类用户写，专业、自然、完整；不自说自话、不堆术语、不写速记体。
- **表格视图**：行高 32px；列宽可拖拽并记忆（落 `.iris/view_state.json`）；排序指示在表头；行点击跳转笔记；≤880px 横向滚动。
- **看板视图**：列序 = `group` 选项声明序，尾列「未分组」；列宽 220px 固定；拖拽换列 = 写回分组属性 + 单步撤销；键盘 ←/→ 移列。
- **Callout 封闭类型清单 6 种**：`note` / `tip` / `important` / `warning` / `caution` / `quote`。未知类型退化为引用块并在块首标注原类型；不新增类型。
- **题注与编号**：图注在插图下方、表注在表格上方；交叉引用为朱砂链接色；编号由解析层统一计数；带 `{-}` 的标题不编号。`章节编号` 开关只影响章编号线，不影响图/表题注编号。
- **脚注**：正文上标引用 + 页边槽；≤880px 退化为文末脚注。
- **首屏「扉页」**（v0.16.0，[ADR-0070](../decisions.md)）：未打开库时不渲染工作台外壳，只留 44px 裸顶栏 + 纸面扉页；五段（书眉 / 标识与 40px 衬线标题 / 目录式打开文件夹 / 最近索引 / 页脚），主体光学抬升；最近库只显示名称与相对时间、不显示路径；标识双主题反相（深色页片用 `--ink`）；导引点线是唯一装饰；朱砂仅标识圆点一处。
- **导出浮层**沿 `--overlay` 语言；失败态必须给可执行修复指引；mermaid 渲染失败显式报错，不落空图。

## 视觉回归

- **唯一非 Rust 工具**：`scripts/visual-regression.mjs`（headless Chrome + mock Tauri IPC）+ `scripts/visual-regression/{cdp,mock-ipc,png,states}.mjs`；`scripts/test-visual-cdp-timeout.mjs` 是 `cdp.mjs` 超时逻辑的单测。
- **状态清单** `states.mjs` 当前 **47 个状态**（各带 `viewports` 白名单）；基线目录 `docs/design/visual-baseline/`（**186 张 PNG**，以 git 跟踪的文件数为唯一口径；本行是唯一声明处，其它文档不复述数字）。
- **跑法**：`node scripts/visual-regression.mjs`（对拍，超阈值失败）· `--update`（重写基线）· `--only <name>` · `--threshold 0.002`。基线更新后必须跑一次 `--threshold 0` 复验。
- **不进 CI**：基线绑定单台开发机（字体 + 光栅化器跨机器不可比），只在基线机本地随 `xtask gates --tier release` 执行（`xtask gates` 的 visual 步骤）。
- **确定性**：mock 冻结 `Date`、清除 localStorage（状态可用可选 `storage` 种子覆盖，每个 target 独立）、`STABILIZE_CARET` 固化输入光标、`app.about` 版本用中性占位 `0.0.0-vr`（版本一致性由 `xtask version-check` 管）。
- **平台维度**：darwin 用 `docs/design/visual-baseline/`，其他平台用 `docs/design/visual-baseline-<platform>/`；目录不存在时显式 SKIP（exit 77）。Windows 基线属 Windows 真机验收（未立项）。
- **窗口级（WKWebView）基线门禁已删**：`accept-visual-baseline.sh` 随 v0.12.21 大清理删除（ADR-0057）；现存基线全部来自上述 headless 内环。

### 差异报告（v0.13.1 / M6-4）

视觉差异不再只报一个像素百分比，而要能回答「**哪一层、哪个 token、哪一行**」：

- **三层**（逐帧：state × viewport × theme）
  1. **像素层**：变化比例 + **变化区域 bbox**（`png.mjs::diffPng` 返回 `bbox`：`{x,y,w,h}`，无变化时 `null`）。
  2. **几何层**：与 bbox 相交的元素（稳定选择器路径 + 整数化 box，按相交面积排序取前 N）。
  3. **样式层**：对候选元素取命中规则；对含 `var(--x)` 的声明报告 **token 名 + `src/design/tokens.css` 中的定义行 + 规则来源文件与行号**（headless 下取不到规则来源时，降级为「不可得」并在报告标注）。
- **结论二选一**：**可解释**（归因到具体元素 / 规则 / token / 行）或 **不可解释**（如字体光栅化、抗锯齿）——必须显式标注，不得把不可解释伪装成可解释。
- **同帧稳定性自检**：每帧采集两次 DOM / 几何签名，不一致则标注「页面不稳定」（动画 / 异步未落定），不引入新的失败判据。
- **产物**：`target/vr-report.json`（不跟踪）+ 控制台摘要；`.actual.png` 行为不变；退出码语义不变（工具不进 CI）。
- **标志**：`--explain`（对所有帧强制归因，默认只对超阈值帧）、`--report <path>`。
- **边界**：不新增 154 个跟踪的签名基线——归因针对「当前帧」而非「基线拍摄当时的 DOM / 几何」；因此不承诺对历史 DOM 漂移做差分。
- **验证**：现有 154 张基线全量对拍 `OK=154`（0 帧差异）；3 个受控探针（改 `--ink` 色值、`--sp-4` 16→24px、新增 `--m6-4-probe` + `#root` outline）均 `explained`，分别归因到 `--ink@54`、`--sp-4@168` via `padding`、`--m6-4-probe@55` + 规则 `#root { outline }` @ `tokens.css:379`（探针改完即回退，未重拍基线）。

## 机械门禁

`cargo run -p xtask -- design-check`（规则编号沿用旧脚本注释）：

- 1 / 1b / 1c：mermaid、motion 兜底表与导出墨色对拍 tokens.css
- 2：响应式断点 `breakpoints.ts` ↔ CSS `@media`
- 3–8：组件样式 token 纪律（字面量 px、未定义 token、`--muted` 文字色、热区 ≥24×24、死 token、`setProperty` 无消费者）
- 9–12：硬编码收敛（border 简写 / font-weight / line-height / 控件高）
- 13：`--text-marker` 字面色值且与 `--text-secondary` 对比度 ≥1.5:1
- 14–18：感知质量（相邻面差、hover 可见度、结构线白名单、字号 ≥12px、状态 token 不得派生自 `--accent`）
- 16b：`border-*-color` / `border-*-style` 结构线补盲
- 19：border 简写只给颜色 = 隐形边框
- 20：侧栏 / 右栏缺省宽度 `App.tsx` ↔ `tokens.css`
- 21：设计资产（方向稿 / mockup）不得与实现脱节
- 22：`--raised` / `--hover` 只允许出现在外壳层（白名单）
- 23：选中项 hover 必须级联安全且有可见反馈
- 24：CALLOUT_TYPES 五处对拍
- 26：spec §3.5 ↔ tokens.css 值级对拍
- 27：随包字体族名必须在 `--font-*` 栈里

规则的正/负夹具在 `crates/xtask/src/design_tests.rs`（`cargo test -p xtask`）。

## 实现约定

- 全部颜色/字体/间距只经 CSS 变量消费，组件不写死色值；token 在 `src/design/tokens.css`。
- **说明文字**按已定决策执行——这是设计基线的一部分。
- 静态稿 1/2/4 为 v1 结构稿；当前视觉真相是视觉基线与 spec §3.5。
- 主题扩展接口：token 结构预留；主题包不属当前设置范围（强调色、正文字体、段首缩进等已由设置面板提供）。
- mockup 是结构稿：只消费同一套 token 与行高/列宽标尺，不另立视觉语言。
