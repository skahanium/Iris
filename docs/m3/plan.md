# M3 分步建设计划：长文与导出（v0.5.0）

> **归档说明**：本文件是 M3 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**S0–S7 完成（2026-12-06，spec v0.42），M3（macOS）技术验收通过**。本文件是 M3 的步骤、决策与验收口径唯一来源；入口见 [README.md](README.md)，验收见 [acceptance.md](acceptance.md)，性能/残余见 [results.md](results.md)。S0–S6 实施记录见归档施工文档（S5 裁定：全量路径，R3 关闭；S6 彩排修复导出保真三缺口；S7 收口修复四类自检缺陷并完成 DoD 取证）。
> 分支：M3 主体版本 v0.5.0 已合入 `main` 并打 annotated tag、同名分支已删除 · 收口补丁 `v0.5.1` 同样已合入并删分支 · 本收口补丁二分支：`v0.5.2` · 版本：0.5.2 · 契约：[spec.md](../spec.md)（v0.42：S0 v0.32 → S1 v0.33 → S2 v0.34 → 自检修复 v0.35 → 二轮 v0.36 → S3.5 v0.37 → S5 v0.38 → 收口补丁 v0.39 → 收口补丁二 v0.40 → 自查补丁 v0.40 → M3b v0.41 → v0.6.2 顶栏 v0.42）· 命令：[commands.md](../commands.md) · 平台：[platforms.md](../platforms.md)
> 前置：M2 已收口（v0.4.0 主验收 + v0.4.1 收口补丁 + v0.4.2 自检补丁，tag 不动）；**S0 先用真实材料写一篇长文（dogfood），据痛点清单收敛范围**（[roadmap §M3](../roadmap.md)）。

## 1. 目标与 DoD

M3 把 Iris 从「可整理的知识库」推进到「能写长文、能交稿」：

- **方言**：题注、章节编号、交叉引用、callout、脚注五种扩展落地（三形态齐备，铁律 4）；公式与绘图补齐编辑器渲染（磁盘形态已在 spec §2.7）。
- **导出**：docx（Pandoc）与 PDF（Markdown→Pandoc→Typst 源→typst crate）管线与过滤器；依赖锁定 + 黄金样例（铁律 8）。
- **外壳**：表格组件（含合并往返，R3）、KaTeX、Mermaid（含导出 SVG 预渲染）、题注与脚注渲染、导出命令。
- **DoD**：一篇带图表公式的真实报告从 Iris 导出 docx 与 PDF，**无需手工修补**（真实材料，不以 curated 冒充）；导出黄金样例三件套（docx / typst 源 / PDF）全绿；导出预算达标（spec §4.1：3 万字 + 20 图 PDF <10s、docx <5s）。
- **演示**：写一节含表格图表的论文，导出投稿版 PDF。

## 2. 已定决策

| 议题 | 决定 | 理由 |
|---|---|---|
| 范围收敛机制 | S0 先用 v0.4.2 现有能力写真实材料长文（≥1 万字，含表格/图片/公式文本/链接），痛点按「数据丢失 / 慢 / 导出坏 / 写不下去」分类成清单；清单是 M3 范围唯一加码来源，无痛点支撑不加特性 | roadmap §M3 前置；避免为想象中的需求过度设计 |
| 方言范围 | 锁死 spec §2.7 五种扩展：图/表题注、章节编号、交叉引用、callout、脚注；公式与绘图只补渲染；表格合并归 S5 组件（渲染）与 S2 过滤器（导出映射）；**不发明新语法** | 铁律 3/4；I6 三形态缺一不进规范 |
| 计数与引用 | 图/表/章编号在内核解析层计算（文档顺序、三线独立计数）；`{-}` 不编号不占序；编辑器渲染与导出共享同一计数结果 | 两端一致，防编辑器与 PDF 编号漂移 |
| callout 类型 | S0 冻结封闭类型清单；未知类型退化为引用块并在渲染层标注 | 可枚举才能保证三形态 |
| 脚注 | 沿 spec §2.7 已冻结的最小实现：GFM 语法、自动编号、页边注 + 悬停、PDF 页底；不做自定义编号、多流、尾注切换 | 契约已冻结，防蔓延 |
| 导出过滤器 | 内核预处理（comrak AST）+ 自有过滤器生成目标 Markdown / Typst；**不引入 pandoc-crossref 二进制**；Pandoc 只做 docx 与 Markdown→Typst 两段转换 | 依赖最小化；记法兼容但不背工具链 |
| mermaid 导出 | 外壳用本地打包 mermaid 渲染 SVG，经导出命令的资源通道交给内核嵌入；v1 仅应用内导出；渲染失败显式报错，不落空图 | spec §2.8 / R9；核心零网络、不引第二 JS 引擎 |
| 公式 | 编辑器 KaTeX 懒渲染；docx 走 Pandoc OMML、PDF 走 Typst math，公式文本不预渲染 | architecture §5 选型既定 |
| 版本锁定 | Pandoc 3.14 / typst 0.15.x 进 pin 文件并由内核校验随包 Pandoc 版本；黄金样例三件套（docx / typst 源 / PDF）+ CI；升级必须过样例 | 铁律 8 / R5 |
| 表格组件（R3） | S5 先 spike 验证 HTML 合并往返手感；触发口径 S0 冻结，不达标走保底：**只读渲染 + 源码编辑** | R3 是本阶段最大不确定项；导出保真不受编辑退化影响 |
| 表格磁盘形态 | 默认 GFM；出现合并单元格时升格为 HTML table 块并由组件管理；升格/降格规则 S0 冻结（合并不丢） | spec §2.7 既定 |
| 视图/看板导出 | 退化形态：`iris` 块导出为代码块 + 说明文字；行集静态表不进 v0.5.0，记 [architecture](../architecture.md) 缺口表 | M2 [results §4](../m2/results.md) 待定项裁定；导出 DoD 是报告不是数据库 |
| 注册表编辑 UI | **S0 已裁定后移 M4+**（ADR-0019）：真实长文 dogfood 中 `iris.yaml` 一次写定后未再改，无真实阻塞痛点；维持手编 + `INVALID_REGISTRY` 校验提示工作流 | ADR-0013 重估点已消费；不为想象需求设计 |
| dialect 只读模式 | S1 落地：`Session` 持 `SUPPORTED_DIALECT`，`dialect >` 支持时只读打开并在 `VaultInfo` 告警；全部写命令入口加 `ensure_writable` | architecture 缺口表指定「M3 导出/方言落地前」 |
| note_ref 改链 | S1 收口：rename/move 重写 frontmatter `note_ref`/`note_refs` 值（复用单键 span 写回），并计入反链（面板与 `backlinks`/`backlinks_count`）；spec §2.4 已补「frontmatter note_ref 视为入链」 | architecture 缺口表指定 M3 属性与链接收口 |
| 导出输入与失败 | 导出输入永远是磁盘文本；导出前活动文档 `ensureSaved`；进度走 `export.progress` / `export.done`；版本不符、编译失败给可执行修复指引，不静默降级 | spec §2.8 既定 |
| DoD 口径 | 真实材料报告（非 curated）含图表公式，docx + PDF 无需手工修补；保真判据 = 黄金样例对拍 + 文本层 diff + 人工抽检 | roadmap §M3 DoD；M1b/M2「curated 不冒充」的教训 |
| S3.5 视觉缺陷修复的准入判据 | 只做「实现与已写契约冲突」与「明确 bug」；不新增 token、不新增动效能力、不改 spec §3.5 既有条款。**唯一例外**：520px 紧凑档先补 spec 条款再实现（v0.37；`docs/spec.md` 紧凑档条与 [ADR-0021](../decisions.md)） | 把需要改契约的工作集中到下一个大版本一次性评审；未覆盖情况仍须 spec-first |
| S0 范围裁定 | 主线七项（方言五扩展/KaTeX/Mermaid/表格/导出）全部被痛点 P-01…P-11 支撑，维持不动；图片宽度/对齐控制记缺口表（M4+ 评估）；多行公式对齐（align）不扩范围，S2 黄金样例观察 | [痛点清单](evidence/v0.5.0/s0-dogfood-painlog.md)；范围收敛机制既定 |
| S5 spike 裁定 | ADR-0017 四条客观判据全过（20 次随机合并/拆分往返、IME 架构规避 + 结构测试、撤销单事务复原、升格/降格合并不丢）、主观判据不触发 → **全量路径**，保底不启用，R3 关闭 | 对照表见 [s5 §7](archive/s5-table-component.md)；双侧语料 `m3-table-roundtrip.json` |
| S7 收口自检 | 真实报告首验暴露并修复四类缺陷：合并表题注在 Typst 侧丢 label（PDF 编译失败）、mermaid 标签偏移/偏淡、编辑器插图 asset 协议未启用、图内烘焙题注重影；另修长文延迟脚本缩进错误。修复均对齐既有契约（无 spec 变更），黄金 fixture 补「表题注 + HTML 合并表」锁回归 | [s7 §7](s7-closeout.md)；`export_filter`/`exportAssets` 测试；ADR-0022 |

## 3. 步骤总表

| 步骤 | 施工文档 | 目标 | 退出条件 | 依赖 |
|---|---|---|---|---|
| S0 | [archive/s0-scope-contract.md](archive/s0-scope-contract.md) | 范围收敛与契约 | 真实长文 dogfood 痛点清单；spec/commands/ADR/语料/设计评审通过 | M2 v0.4.2 |
| S1 | [archive/s1-dialect-kernel.md](archive/s1-dialect-kernel.md) | 方言内核与链接收口 | 五扩展识别/退化、dialect 只读、note_ref 改链；一致性语料全绿 | S0 |
| S2 | [archive/s2-export-pipeline.md](archive/s2-export-pipeline.md) | 导出管线内核 | 版本 pin、过滤器、`export.*` 内核、黄金样例骨架；E2 + E3 导出预算记录 | S0/S1 |
| S3 | [archive/s3-katex-mermaid.md](archive/s3-katex-mermaid.md) | 公式与绘图渲染 | KaTeX/Mermaid 编辑器渲染；SVG 预渲染通道打通 | S0（可与 S1/S2 并行） |
| S3.5 | [archive/s3-5-visual-defects.md](archive/s3-5-visual-defects.md) | 视觉缺陷修复（不改契约） | 契约合规与明确 bug 清零；视觉回归基线 32/32 确定性；局部错误边界落地 | S3（S4/S5 的基线前置） |
| S4 | [archive/s4-longform-render.md](archive/s4-longform-render.md) | 题注/callout/脚注渲染 | 组件渲染 + 页边脚注 + 交叉引用跳转；E1 | S1 |
| S5 | [archive/s5-table-component.md](archive/s5-table-component.md) | 表格组件（R3） | spike 裁定 → 合并往返全量或保底；E1 | S0（可与 S3/S4 并行） |
| S6 | [archive/s6-export-ui.md](archive/s6-export-ui.md) | 导出 UI 与全链路 | 导出命令/进度/失败态；黄金样例全量；全链路彩排 | S2/S3/S4/S5 |
| S7 | [s7-closeout.md](s7-closeout.md) | 收口与验收 | DoD 真实报告导出；acceptance/results/evidence；tag v0.5.0（**完成**） | S0–S6 |

每步有独立施工文档（目标/做与不做/前置条件/施工步骤/验收/风险与退出），完成后归档到 `docs/m3/archive/`。S0–S7 在同一 `v0.5.0` 分支内按顺序提交；S3/S4/S5 互不依赖、可并行；S2 的过滤器骨架与版本 pin 可在 S1 期间先行，方言相关过滤语义等 S1 落地。**S3.5 插在 S3 与 S4 之间**：S4/S5 都写明「样式走「砚」token」，不先修基线它们会在破基线上固化问题。S3.5 只做「实现与已写契约冲突」与「明确 bug」，不新增 token、不新增动效能力、不改 spec §3.5 既有条款——需要改契约的部分（语义色、elevation、动效 token、共享组件层、排版契约兑现）推到 v0.6.0（M3b）。发现缺陷开 `v0.5.x` 补丁分支，不混入 M4。

## 4. 分步详情

### [S0 · 范围收敛、契约与设计](archive/s0-scope-contract.md)

**交付**

- **真实长文 dogfood**：用 v0.4.2 现有能力写一篇真实材料长文（≥1 万字，含表格/图片/公式文本/链接），产出痛点清单（按「数据丢失 / 慢 / 导出坏 / 写不下去」分类，归 `dogfood/m3/`）；据清单收敛 M3 范围并回写本文件 §2。
- spec 升 v0.32：§2.7 五扩展细化（callout 类型清单；图/表/章计数与重排、`{-}` 规则；表格升格/降格规则；脚注细则复核）；§2.8 过滤器清单细化、mermaid SVG 资源通道、视图导出退化口径；§2.4 补「frontmatter note_ref 视为入链」；变更记录登记。
- commands 冻结：`export.docx` / `export.pdf` / `export.typst`（doc/dest + mermaid SVG 资源通道形态定案）与事件 `export.progress` / `export.done` 载荷；先登记再实现（铁律 9）。
- ADR：导出过滤器机制（内核预处理 + 自有过滤器）；表格组件保底触发口径；视图/看板导出呈现；注册表编辑 UI 评估结论（ADR-0013 重估）。
- 语料先行：方言三形态 golden（M3 全部方言项：五扩展 + 表格合并 + 公式/绘图导出映射，磁盘/退化/导出期望 JSON）；导出黄金样例 fixture（feature-complete 特性全覆盖基准，自包含资产）与目录口径冻结（3 万字 + 20 图为性能基准文档，S2 bench 从 fixture 扩展生成，不入库）。
- 设计评审：屏 9（长文组件：callout/题注/页边脚注/公式/mermaid/表格）与屏 10（导出浮层/进度/失败态），或并入屏 2 细化；结论回写 [design README](../design/README.md)。

**退出条件**：dogfood 痛点清单 + 范围裁定入册；spec/commands/ADR/语料/设计评审通过；不写功能实现。

### [S1 · 方言内核与链接收口](archive/s1-dialect-kernel.md)

**交付**

- parser/index：五扩展识别与块边界（题注附着图/表、章节 `{#sec:id}`/`{-}`、`[@…]` 交叉引用、callout 引用块变体、脚注定义/引用）；块 ID trailer 规则不受影响；CommonMark 退化形态自动可得。
- 一致性语料（铁律 6）：Rust 与 CM6 共享用例补齐五扩展；三形态逐项测试（I6）。
- dialect 只读模式：`SUPPORTED_DIALECT`、`dialect >` 支持时只读打开 + `VaultInfo` 告警、写命令统一 `ensure_writable`（architecture 缺口表）。
- note_ref/note_refs 随 rename/move 改链（复用 properties 单键 span 写回；`note_refs` 列表逐项改写）；部分失败与幂等沿改链既有口径。

**退出条件**：语料全绿（两侧对拍）；dialect 只读 E2；note_ref 改链测试（同目录/跨目录/部分失败）通过；不碰导出与 UI 渲染。

### [S2 · 导出管线内核](archive/s2-export-pipeline.md)

**交付**

- 版本 pin（Pandoc 3.14 / typst 0.15.x）+ 随包 Pandoc 版本校验；缺失/不符返回可执行修复指引（spec §2.8）。
- 过滤器：被引用块 ID → 导出锚点、其余剥离；嵌入展开（跨文档可）；callout → fenced div；题注/交叉引用 → Typst label 与 docx 交叉引用域；mermaid SVG 嵌入点。
- `export.docx` / `export.pdf` / `export.typst` 内核实现：docx = Pandoc；PDF = Pandoc→Typst 源→typst crate 进程内编译；模板与思源字体子集随包。
- 黄金样例骨架：fixture 导出三件套（docx / typst 源 / PDF）入库与对拍脚本（文本层 diff）。
- E3：导出预算 bench（3 万字 + 20 图：PDF <10s、docx <5s）；失败注入（Pandoc 缺失/版本不符、Typst 编译失败、目标只读）。

**退出条件**：无 UI 全链路可跑（fixture → 三件套）；黄金样例骨架全绿；E2 + E3 记录落证据目录。

### [S3 · 公式与绘图](archive/s3-katex-mermaid.md)

**交付**

- KaTeX 编辑器渲染：`$…$` / `$$…$$` widget，视口懒渲染（R4）；源码模式显示原文；公式文本不改写。
- Mermaid 围栏实时渲染：本地打包 mermaid，懒渲染；编辑与导出共用同一渲染器；未知围栏仍退化代码块。
- 导出 SVG 预渲染通道：外壳渲染 SVG → 导出命令资源通道 → 内核嵌入；mermaid 渲染失败显式报错（导出中断，不落空图）。

**退出条件**：E1 公式/mermaid 渲染证据；SVG 通道与 S2 管线对接测试通过；3 万字含公式文档输入延迟不回归（E3 对照硬门槛）。

### [S3.5 · 视觉缺陷修复（不改契约）](archive/s3-5-visual-defects.md)

**交付**

- **A0 前置解阻**：`testSetup.ts` 补 `matchMedia` 桩（jsdom 完全没有）；`linkHover.test.ts` 的 `className` 严格相等放宽；`onLongformRendered` 的 5 个 `querySelectorAll` 改 data-attribute 驱动（marker 五项字段与语义不变）；视觉回归基线先建。
- **A1 编辑器**：补全弹窗 CSS 特异度击穿（3 条覆盖此前全是死代码）；mermaid 换 `theme: "base"` + `themeVariables` 映射墨/纸/发丝（消除全应用唯一一处紫色，新增 `tokens.css` 对拍测试）；`EditorView.theme` 提到模块级 + 按主题声明 `dark`（修 StyleModule 泄漏与深色下 base theme 注入 light 值）；tooltip z-index、选区色、7 处 `--muted`、硬编码回 token、`aria-readonly`。
- **A2 壳层**：明确 bug（`.dbItem` hover 覆盖 selected、选中行无 hover、tab 指示线沿圆角弯曲、`--danger` 死 token 与 6 处死 fallback、深色阴影发光、表格 sticky 表头线/列宽手柄/单元格内边距/`data-editable`/分隔条半像素、搜索面板闪烁、`input[type=search]` 原生外观、整页错误边界）；契约合规（`--hairline` alpha、深色 `--accent` 3.37→4.53:1、13 处 `--muted`、3 处 9px 字号、14 处 <24px 触摸目标、滚动条、`::placeholder`、`accent-color`）；图标（unicode 字符换真 SVG + 补 6 个 + 线宽统一 1.25px）；状态与文案（三态拆分、「点此添加」、术语统一、删路线图文案与调试指标、toast 语义变体）；响应式（520px 紧凑档 + 断点单一来源与对拍测试）；a11y 与交互（⌘K `scrollIntoView`、⌘P stale、鼠标位移阈值、Esc 键盘陷阱、Modal `inert` 引用计数 + 捕获阶段 keydown、`aria-activedescendant`、快捷键 chip、footer、文件操作菜单键盘入口）；BoardPane + CellEditor 迁 CSS Module。
- **A3 视觉回归**：`scripts/visual-regression.mjs`（headless Chrome + mock IPC，26 状态 × 2 视口 = 36 张基线图，零新增依赖）+ `scripts/accept-visual-baseline.sh`（真实应用 + WKWebView 窗口级截图 + marker 断言）。
- **A4 文档**：spec v0.37 补 §3.5 紧凑档（`docs/spec.md` 要求未覆盖情况先补本文）+ 四份契约文档同步 + 本步骤文档 + design README 追加对应小节。

**退出条件**：门禁全绿（typecheck / lint 0 error / test 49 文件 474 passed / build / 5 个 check 脚本）；视觉回归 32/32 且连续两轮全量确定性通过；S4/S5 在修正后的基线上开工。

### [S4 · 题注、Callout 与脚注渲染](archive/s4-longform-render.md)

**交付**

- callout 卡片（按 S0 冻结类型清单）；图/表题注样式与自动编号显示；交叉引用「图 1」「2.3 节」渲染与点击跳转。
- 脚注：页边注 + 悬停预览（PDF 页底归导出）；窄屏退化为文末脚注（spec §3.5 页边槽契约）。
- 标记显隐遵循 spec §3.1（题注/callout 语法标记光标进出显隐）；样式走「砚」token。

**退出条件**：E1 截图/交互证据（含窄屏退化）；渲染侧一致性语料绿；不碰表格组件与导出 UI。

### [S5 · 表格组件](archive/s5-table-component.md)

**交付**

- **spike 先行**：HTML table 合并往返手感验证（合并/拆分/编辑/撤销）；按 S0 冻结触发口径裁定全量或保底，结论写入本文件与 decisions。**裁定（2026-12-05）：全量路径**（ADR-0017 四判据全过，对照见 [s5 §7](archive/s5-table-component.md)）。
- 全量路径：GFM 表格 widget（视口渲染）+ 合并单元格升格 HTML table 块、升格/降格往返不丢合并 + 编辑手感。**已交付**。
- 保底路径：只读渲染 + 源码编辑（导出保真不受影响）；记录取舍，不硬凑手感。**未启用**。

**退出条件**：E1 表格编辑/往返证据或保底记录 + 裁定入册；R3 关闭或降级为已知残余。

### [S6 · 导出命令 UI 与全链路](archive/s6-export-ui.md)

**交付**

- 导出命令 UI：命令面板/菜单入口、导出浮层（目标路径/格式，屏 10）、`export.progress` 进度、失败态（可执行修复指引）；导出前 `ensureSaved`。**已交付**（浮层三态 + 失败注入矩阵，E1 四段证据）。
- 黄金样例全量回归：三件套对拍 + 文本层 diff + 人工抽检（图表公式脚注 callout 逐项）。**已交付**（回归入 gates；fixture 补 date 覆盖；人工抽检见 `m3-s6-manual-check.md`）。
- 全链路彩排：真实报告半成稿先试导出一轮，按「数据丢失 / 慢 / 导出坏」优先修，遗留显式记录。**已交付**（半成稿 `dogfood/m3/report-draft.md`；修保真三缺口：标题块 date 非法 Typst、mermaid foreignObject、CFF CID 字体空轮廓）。
- 注册表编辑 UI（仅 S0 裁定做时）：types 薄壳（增删改 + 校验提示 + `iris.yaml` 写回边界），挂独立入口不进设置面板。**不做**（ADR-0019 后移 M4+，评估结论已入册）。

**退出条件**：真实应用导出可用；黄金样例全绿；彩排问题清零或显式记录；`export.*` 与 commands.md 对账。

### [S7 · 收口与验收](s7-closeout.md)

**交付**

- DoD：真实材料报告（含图表公式）导出 docx 与 PDF 无需手工修补（E1）；导出预算实测与回归记录入 results。
- `docs/m3/acceptance.md`（唯一 pass/fail 矩阵）与 `results.md`；证据 `docs/m3/evidence/v0.5.0/`。
- 文档同步：README/roadmap/platforms/spec/decisions/commands；步骤文档归档 `docs/m3/archive/`；缺口表回写（视图行集导出等）。
- 版本 0.5.0 三处同步；`check-version.sh 0.5.0`、`check-boundaries.sh`、`check-doc-links.sh`；合入 `main` + annotated tag `v0.5.0`，合入后删除同名分支（AGENTS.md 版本纪律）。

**退出条件**：DoD 全过；已知残余显式记录；M4 入口接续。

## 5. 验收与证据

| 级别 | 用途 |
|---|---|
| E1 | 真实应用 + 真实 vault + 磁盘/审计：长文组件渲染、表格往返、导出 docx/PDF、导出失败态、全链路彩排 |
| E2 | 内核/会话：方言解析/退化、过滤器、`export.*`、dialect 只读、note_ref 改链 |
| E3 | bench/模拟：导出预算（3 万字 + 20 图）、公式/mermaid 懒渲染下的输入延迟对照 |
| S | 环境性 SKIP；不得计入通过 |

- DoD 必须是**真实材料**（非 curated）；黄金样例以三件套对拍为准（人工抽检 + 文本层 diff）。
- 导出预算按 spec §4.1 硬门槛判定：3 万字 + 20 图 PDF <10s、docx <5s（基准机 release）。
- M3 证据只写 `docs/m3/evidence/v0.5.0/`，不覆盖 M2 的 `docs/m2/evidence/`。
- 每个 DoD 项必须有 E1 或显式降级理由（如表格组件走保底）；降级写入 results，不冒充。

## 6. 门禁与工具

- Rust：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- 前端：`pnpm typecheck`、`pnpm lint`、`pnpm test`、`pnpm build`。
- 版本/边界/文档：`bash scripts/check-version.sh 0.5.0`、`bash scripts/check-boundaries.sh`、`bash scripts/check-doc-links.sh`。
- 性能：沿用 `perf-gui.sh --strict`；新增 `perf-export.sh`（或等价 bench）断言导出预算，输出 `docs/m3/evidence/v0.5.0/`，禁止覆盖 M2 证据。
- 黄金样例：`accept-m3-export.sh`（命名随 S2 定）三件套对拍入 CI；版本升级必须重跑。
- 规模：夜间 2k/20k 继续；M3 新增导出 bench 与 3 万字长文输入延迟记录。
- 失败注入：Pandoc 缺失/版本不符、Typst 编译失败、mermaid 渲染失败、导出目标只读、HTML 表格坏结构、note_ref 改链部分失败、dialect 只读写入拒绝。

## 7. 风险与回退

| 风险 | 影响 | 缓解 |
|---|---|---|
| R3 表格组件 HTML 往返手感差 | 长文场景受损 | S5 spike 先行 + S0 冻结触发口径；保底 = 只读渲染 + 源码编辑，导出保真不受影响 |
| R5 Pandoc 模板漂移 / Typst 0.x 升级 | 导出保真回退 | 版本 pin + 黄金样例三件套；升级必须回归（铁律 8） |
| R9 mermaid 导出依赖 WebView | 无头导出受限 | v1 仅应用内导出；渲染失败显式报错；无头能力记缺口表 |
| 方言范围蔓延（L 阶段） | 失控拖期 | 语法面锁死 spec §2.7 五项；三形态缺一不进；dogfood 痛点是唯一加码来源 |
| CJK 排版边缘缺口（标点挤压等） | PDF 观感 | 黄金样例人工抽检 + 模板兜底；PDF/A、PDF/UA 不承诺（v1.1 评估） |
| 真实报告 DoD 不达标 | 验收失败 | S6 全链路彩排提前（半成稿试导出）；「数据丢失/慢/导出坏」三类优先修 |
| 过滤器语义漂移（锚点/嵌入/交叉引用） | 导出坏链 | 过滤器语料 golden（Typst 源对拍）；I6 三形态逐项测试 |
| widget 拖垮大文档（R4） | 违反 16ms 帧预算 | 视口渲染 + 惰性实例化；3 万字输入延迟 E3 对照硬门槛 |
| 注册表编辑 UI 冲击主线 | 范围蔓延 | 严格判据（ADR-0013 重估）；默认后移，命中才排薄壳 |

回退：表格组件不达标走保底并记录；mermaid 导出失败可退化为代码块呈现但必须显式提示（不静默）；PDF 管线不达标时保留 docx 导出并记录，不以降级冒充 DoD。

## 8. 分支与版本

- **已收口**：`v0.5.0` 版本分支（自 `main` 的 `545c8a4` 新建）完成 S0–S7，提交信息前缀 `v0.5.0/sN`（AGENTS.md 纪律）；以 `--no-ff` 合入 `main`（合并提交 `cac0553`）并在该合并提交打 annotated tag `v0.5.0`（tag 对象 `e0cab35`）；合入后删除同名分支，见 [results.md](results.md) §5。
- 缺陷修复开 `v0.5.x` 补丁分支；不把 M4 工作混入。
- 旧 tag 不动。
- 前置基线：`main` = v0.4.2（M2 主验收 + 两轮补丁）；`v0.4.x` tag 不动。

## 9. 明确不做

- 插件运行时（1.x）；BibTeX / GB/T 7714 引用管理（R6）；include/多文件组装与跨文件编号（缺口表 M）。
- 连续一周真实个人 dogfood（M4）；Windows 实测（v1.1）；PDF/A、PDF/UA（v1.1 评估）。
- 无头/CLI 导出（R9：v1 仅应用内导出）；LaTeX/TeX 导出（ADR-0002 已排除）。
- 视图行集静态导出为表（记缺口表）；表格透视、公式单元格等高级表格功能。
- 字体、强调色、段首缩进设置项与动效/深色收口（M4）；公式属性、rollup、图谱、导入器、主题包。
- 用数据库替代文件真相；为导出引入第二套 JS 引擎或外部 TeX 工具链。
