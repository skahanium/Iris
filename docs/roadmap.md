# 路线图

> 本文回答"先做什么、怎样算做完"。契约见 [spec.md](spec.md)，架构见 [architecture.md](architecture.md)。

## 0. 交付哲学

- 每个里程碑结束时都有**可日常使用**的东西；不求功能面，求纵向深度。
- **先内核后外壳**：每个界面功能在内核里先有对应能力；内核始终可无头回归。
- 里程碑不并行；不提前优化；不为未来需求写现在用不上的抽象。
- 规模用 S（≤1 周）/ M（2–4 周）/ L（1–2 月）表示，按"单人 + AI 协作"的节奏估算，不含 30% 打磨缓冲。

## 1. 里程碑

### M0 · 骨架（规模 M）

- **内核**：openVault 扫描、解析（GFM 基线）、索引文档与块地址、命令注册表、写入闸门（`actor` + `expectedHash`）、⌘P 数据源、原子写、文件监听。
- **外壳**：「砚」token 骨架、文件树、命令驱动的编辑与保存、⌘P、⌘K 命令面板骨架、状态栏。
- **DoD**：完成一次真实使用（打开文件夹 → 写一篇中文纯文本笔记 → 保存 → 退出重开，内容与索引一致）；kill -9 崩溃测试无半截文件。连续多日 dogfood 放在 M4。
- **演示**：打开文件夹 → 新建中文笔记 → 搜索 → 退出重开，内容与索引一致。
- **状态（2026-11-27）**：macOS 验收通过；Windows 全部实测后置 v1.1，连续 dogfood 后置 M4。（验收档案已按 docs/README 维护规则 8 删除，见 tag `m0-macos`）

### M1a · 身份与链接（规模 M · v0.2.0，补丁 v0.2.1–v0.2.6）

- **内核**：R1 拆分/合并仲裁（先无头事务测试、后接 CM6）、块 ID 冻结、标准链接、反链、悬空处理。
- **外壳**：基本徽记、块引用与嵌入、反链面板、大纲（按设计基线实现布局与排版，不追求动效）；文件浏览器的双栏结构落地，只读列出 md 与附件，非 md 不索引。
- **DoD**：完成一次真实摘录工作流（从文献块引用到自己笔记，反链两端可见）；至少 20 条真实链接/反链往返；R1 无头语料全绿。
- **风险**：R1 为第一验证点（已于 S0 验证关闭，[ADR-0004](decisions.md)）；回退预案不再启用。
- **前置**：6 屏静态设计基线先评审（见 §1.2）。
- **状态（2026-11-30）**：S0–S6 技术验收通过；v0.2.1 收口后，v0.2.2 主壳被 v0.2.3 取代；v0.2.3 完成 titlebar overlay、侧栏双工具条与 `folder.create`；v0.2.4 完成顶栏/文件树/浮层的视觉与交互精修；v0.2.5 完成进入 M1b 前的地基收口（NFC 身份键、symlink 不跟随、写入元数据、会话竞态、strict 性能门禁与 20k/500MB 实测）；v0.2.6 为自检补丁，修正原子写复制旧 mtime 的索引对账风险并补 NFC 回退测试。v0.2.0–v0.2.5 tag 保持不动。**真实个人 dogfood 顺延 M4**；S6-1/2 为 curated corpus demo（PARTIAL），release 冷启动亦为 PARTIAL（不以 debug 冒充）。（验收/结果档案已按 docs/README 维护规则 8 删除，见 git tag `v0.2.x`）

### M1b · 属性、搜索与改链（规模 M · v0.3.0）

- **内核**：frontmatter 与类型注册表、属性读写与校验（`property.set` 归此）、FTS5 全文检索、rename/move + 全库改链。
- **外壳**：属性面板、⌘⇧F 搜索面板、重命名/移动命令；附件清单继续只读展示，不参与正文索引。
- **DoD**：文献库开始可用（≥100 条真实文献带属性；若只有 curated 语料则标 PARTIAL，不冒充真实 dogfood）；同一文件重命名 20 次无断链；`property.set` 与命令目录一致。
- **状态（2026-12-01）**：S0–S6 完成，M1b（macOS）技术验收通过；DoD 真实文献为 PARTIAL/curated，release 冷启动 PARTIAL；`v0.3.0` 合入 `main` 并打 annotated tag。（验收/结果档案已按 docs/README 维护规则 8 删除，见 git tag `v0.3.0`）
- **演示**：文献属性批量整理；改文件名后链接全部存活。

### M2 · 视图（规模 M · v0.4.0）——先薄表格，后看板

> **状态（2026-12-04）**：**S0–S6 完成并已合入 `main` + tag `v0.4.0`**；DoD 10/10（金样 11/11 + `dogfood/m1b` 120 条 **curated** 语料全量执行，非真实个人 dogfood）+ 视图文件 git 版本化；设置/表格窗口级 E1。**v0.4.1 为收口补丁**：修复 v0.4.0 发布树跑不过自身 fmt/clippy 门禁、看板 `group` 未进投影、新建行不可见/不可编辑、单元格提交跳走视图等缺陷，并给视图查询定预算与下推（spec v0.31 / ADR-0015）。真实个人 dogfood 顺延 M4。

- **第零步（设置面板薄壳，≤3 天）**：齿轮入口 + **主题深浅、正文字号、正文栏宽、关于**；字体、强调色、段首缩进留 M4。半透明墨色遮罩浮层；不依赖查询与属性深度。
- **第一步（薄表格视图）**：基于 M1b 属性 + 最小 where/sort，验证“文件即数据库”的核心价值；不等属性/查询完全成熟。
- **再扩展**：查询 DSL 完整版、看板（`group`）、侧栏数据库分区、单元格编辑与行创建、属性编辑单步撤销。
- **DoD**：复现 10 个代表性查询（类型/评分/状态过滤、多字段排序、分组、反向链接关联）；视图文件可被 git 版本化。
- **演示**：文献库按评分过滤、按状态分组、拖拽换列。

### M3 · 长文（规模 L · v0.5.0）——真实写作先行

- **前置**：M2 后先用真实材料写一篇长文（dogfood），据真实需求收敛本阶段范围，避免为想象中的需求过度设计。
- **内核**：方言扩展（题注、章节编号、交叉引用、callout、脚注）、导出管线（docx=Pandoc，PDF=Typst）与过滤器。
- **外壳**：表格组件（含合并往返）、KaTeX、Mermaid（含导出 SVG 渲染）、题注与脚注渲染、导出命令。
- **DoD**：一篇带图表公式的真实报告从 Iris 导出 docx 与 PDF，无需手工修补。
- **风险**：R3（表格组件）——本阶段最大不确定项；保底方案见 [architecture.md](architecture.md) §9。
- **演示**：写一节含表格图表的论文，导出投稿版 PDF。
- **状态（2026-12-06）**：**S0–S7 完成，M3（macOS）技术验收通过（v0.5.0）**。DoD 真实报告 `dogfood/m3/report-final.md` 导出 docx + PDF，无手工修补（E1 + 人工抽检）；黄金样例三件套全绿；导出预算 release 194/198ms（预算 5000/10000ms）；表格组件走全量路径（R3 关闭）。真实个人 dogfood 仍顺延 M4；Windows 未实测（v1.1）。（验收/结果/施工档案已按 docs/README 维护规则 8 删除，见 git tag `v0.5.0`）

### M3c · 编辑器语法体系（规模 M · v0.7.0）——标记显隐与标准 Markdown 呈现

- **前置**：v0.6.2 收口（Windows 构建补丁 + 顶栏自绘）已合入；契约缺口先补 spec 再实现（[ADR-0027](decisions.md)）。
- **契约**：spec §3.1 标记显隐改为可实现口径（标记清单 / 严格 overlap 判据 / 源码模式与 `preserveRaw` / 对既有 widget 的让位 / 原子性 / 性能约束）；§3.1 新增 HTML 注释与原生 HTML 条；§3.5 正文补第 9 类「强调」并要求标记与注释染色可区分（新增 `--text-marker`）；新增 §2.7.1 标准 Markdown 构造清单与表格单元格内联子集。
- **外壳**：标记显隐装饰层（复用 `sourceMode` / `preserveRaw` / 严格 overlap / 三阶段 StateField / `atomicRanges`）；强调契约落地与死类清理；HTML 注释折叠为徽记；GFM 基座（`@lezer/markdown` 提为直接依赖并锁版本，只挂 GFM 扩展——不用带上下标 / emoji 的 `markdownLanguage`）+ 删除线样式 + 任务列表只读复选框；表格单元格内联语法。
- **已知残余**：围栏代码块**内部**语法高亮需要 `@codemirror/lang-*` 语言包，按 architecture §6「依赖最小化 / 每个抽象至少两处使用」本版本不引入；围栏与 info string 的显隐、§2.7 注册表渲染与退化已按契约落地。
- **DoD**：标准 Markdown 标记在光标所在结构外全部隐身、源码模式全部可见；强调 / 删除线 / 任务列表 / 注释呈现与 spec §2.7.1 逐项一致；测试与视觉基线覆盖强调、注释与标记显隐（此前零覆盖）；`gates.sh` 全绿 + E1 实跑 + 输入延迟硬门槛与帧预算目标线不回归。
- **风险**：换 GFM 基座会统一两棵并存的语法树（`blockIds` / `linkDisplay` / `linkHover` / `linkCompletion` 已独立用 GFM 树解析），须逐层复核表格双轨与让位；标记显隐会大面积改变正文像素，55 张 macOS 基线需重拍（`visual-baseline-win32/` 同步失效，Windows 验收仍在 v1.1）。
- **状态（2026-12-08）**：v0.7.0 已合入 `main` 并打 tag；收口补丁 `v0.7.1`（[ADR-0028](decisions.md)）已合入并打 tag——门禁先行、spec v0.44、frontmatter 折叠、让位收窄、围栏折叠、单元格收口、内核任务列表块、验收闭环；订正补丁 `v0.7.2` 订正 `docs/m3c/results.md` 的两处事实错误（perf 证据绑定表述、`perf-longform-input.sh` 实跑与 `cursor_move_instrumented` 口径）并在最终树复测入库 perf 证据。订正补丁 `v0.7.3` 再订正残余表第 3 条（「frontmatter 定界错误在索引标错」实为已实现且有单测）与两条措辞（`.actual.png` 被 gitignore 不在仓库；围栏内部高亮 spec 未承诺），并给 `perf-longform-input.sh` 补脏树守卫与证据 `tree=`/`dirty=`。订正补丁 `v0.7.4` 再订正 E1 `theme_attr` 归档值（入库证据为 dark）与 §2/§5 的版本、推送陈述。

### M3e · 设计兑现（规模 M · v0.9.0）——把「砚」从外壳底色做成一套真的设计语言

- **前置**：M3d（v0.8.0–v0.8.1）已合入 `main` 并打 annotated tag、同名分支已删除。契约缺口先补 spec 再实现（[ADR-0030](decisions.md)）。
- **契约**：spec v0.46 §3.5——结构（外壳零 1px 结构线、相邻面 ≥1.2:1）、界面尺度（44/32/38/30）、界面字号（六档、最小 12px）、色（两层面 + 三档墨；朱砂收敛为「可跳转的引用」与「当前块左槽线」两类；状态不得派生自 `--accent`）、选中语言（外壳选中由 `--raised` 面表达）、字体栈（正文衬线；随包子集归 M4，**承诺已于 v0.10.1 改期**，见 [debt.md](debt.md) B14）、光标与当前行（当前块改左槽线、不铺底色）、elevation（模态浮层一级投影，卡片与面板仍禁）、设置面板控件形态。
- **外壳**：侧栏两个窗格合并为单窗格递归树（工具栏 9 个无标签图标收为 2 个）；顶栏标签自适应宽度 + `⌘K` 入口；状态栏去内核词汇与零值；右栏大纲按层级分字号；设置面板步进器改滑杆、分段控件改真分段、主题改色块。
- **门禁**：`check-design-consistency.sh` 新增质量规则 14–18（相邻面 / hover 可见度 / 外壳零结构线 / 最小字号 / 状态不得派生自强调色），并扩展 `parse_hex`（alpha 合成 + `color-mix`）。
- **已知残余**：正文衬线在本版本仍走系统回退（Windows 落系统衬线，与 platforms.md 的两平台一致承诺在 **M4** 前不成立——原写「v0.10.0」，v0.10.0 定为 M3f 后已改期，见 [debt.md](debt.md) B14）；60 张视觉基线全量重拍 + 零容差复验；`visual-baseline-win32/` 已删（v1.1 重拍）；验收脚本与 `states.mjs` 选择器需同步。
- **DoD**：门禁 28 步全绿零 SKIP；60 张基线零容差复验通过；浅/深 × 1440/1024/768 人工复核与方向稿逐屏对照；质量规则自检通过——判据实际为：**每条规则至少一条负向夹具（`expect_fail`）**；新判据（14 起）另有具名正向夹具，历史规则的正向由「一致态基线」统一断言（v0.10.1 实测原表述「每条至少一条 `expect_fail` + 一条 `expect_pass`」不成立，已按实际机制订正并在 D3 补齐负向缺口，见 [debt.md](debt.md) B32）。
- **风险**：token 取值与 24 个 CSS module 的消费点同时变动，回归面覆盖全部界面；基线重拍受冷/热启动抗锯齿差异影响（`--update` 后必须 `--threshold 0` 复验）；`gates.sh` 脏树守卫要求重拍后先提交再跑门禁。
- **状态（2026-12-10 订正）**：v0.9.0 与补丁 v0.9.1 均已合入 `main` 并打 annotated tag（v0.9.1 @ `35e86d1`；四个版本 v0.9.1 → v0.10.0 → v0.10.1 → v0.10.2 于 2026-12-10 线性合入，见 [debt.md](debt.md) §0.1）。**本行原写「v0.9.1 未合入、未打 tag」是过期事实**——规则 27 此前不存在，无门禁发现。

### M3f · 区域结构线（规模 S · v0.10.0）——面差为 0 的相邻区域用 1px 线划分

- **前置**：M3e（v0.9.0）已合入；补丁 v0.9.1 已于 2026-12-10 合入 `main` 并打 tag（[debt.md](debt.md) §0.1）。契约缺口先补 spec 再实现（[ADR-0033](decisions.md)）。
- **背景**：v0.9.0 把外壳 78 处 1px 发丝线全删、改为「层级由面差表达」，但**顶栏 / 侧栏 / 状态栏三者同为 `--shell`**——彼此面差为 0，整个 L 形外框读成一整块米色（实测：顶栏↔侧栏、侧栏↔状态栏之间零边界；顶栏↔正文、侧栏↔正文、状态栏↔正文只有 1.27:1 面差）。这不是「线太多」，是「该有线的地方一条都没有」。
- **契约**：spec v0.47 §3.5「结构」由「外壳内部不使用 1px 结构线」改为「**外壳内部只在面差为 0 的相邻区域之间使用 1px 结构线**，线一律走 `--hairline`；已有纸白面或 `--raised` 面分隔处不再加线」；「反模式」的「外壳层 1px 结构线」改为「外壳层**无差别**的 1px 结构线」。树内父子引导竖线（2px `--line`，mockup `shared.css` 早有设计、实现缺失）一并落地。
- **外壳**：顶栏底边、状态栏顶边、侧栏右边、右栏左边、侧栏视图分区顶边各 1px `--hairline`；树渲染按父分组包 `.kids`（`role="group"`）并在其上画父子引导竖线。
- **门禁**：规则 16 由「外壳层不得用 `var(--line)` 画结构线」改为「**外壳层 1px 结构线只允许出现在区域线白名单选择器上，且必须用 `--hairline`**」，同时堵上原判据三个漏洞（`var(--hairline)` 不被正则匹配、`background: var(--line)` 画块不被检查、字面色值完全不受约束）；自检补对应 `expect_fail` / `expect_pass`。
- **已知残余**：60 张视觉基线需在基线机重拍 + `--threshold 0` 复验；E1 验收脚本与 `states.mjs` 选择器同步。
- **DoD**：规则 16 自检全绿；浅/深 × 宽/窄四档下顶栏 / 侧栏 / 状态栏 / 正文四块边界各只有一条线；树父子引导竖线在任意深度连续；门禁 28 步全绿零 SKIP。
- **风险**：线是全局像素变化，回归面覆盖全部界面；加线位置选错会从「无线」跳到「线太繁复」，故判据写死为「面差为 0 才加」。
- **状态（2026-12-10 订正）**：v0.10.0 已合入 `main` 并打 annotated tag（`756d897`）。**本行原写「进行中」是过期事实**。

### M4 · 打磨（规模 M · v0.11.0）——最后一轮，不是第一次设计

- **范围**：动效收口（120–200ms、减少动态效果）、深色主题、可访问性、截图回归、CJK/页边槽/字体栈细节；补齐字体、强调色、段首缩进等外观偏好。**章节编号开关已提前到 M3d（v0.8.0，[ADR-0029](decisions.md)）**——它修的是「不可关闭的呈现行为」这一实际缺陷，不属 M4 的新外观能力。语法标记显隐与块 trailer 徽记已改归 M3c（v0.7.0，[ADR-0027](decisions.md)）。**「第一次认真设计」已在 M3e（v0.9.0，[ADR-0030](decisions.md)）完成**——M4 不再承担它。**M3f（v0.10.0）插入后本里程碑再次顺延**：M3f 修订的是结构契约（面差为 0 处补线），属设计语言修订，不属 M4 的收口范围。
- **性能**：硬门槛全绿；16ms 帧预算是**目标线**（spec §4.2，记录趋势、不阻断）——**当前无任何 keydown→paint 测量**，见 [debt.md](debt.md)。
- **DoD**：连续一周只使用 Iris（**这是第一次真实个人 dogfood**，M1a–M2 均为 curated 语料验收）；性能报告全绿（含目标线）。
- **说明**：视觉与交互基线在 M1a 前定稿（§1.2），M1–M3 随功能实现，**M3e 做了一次完整的视觉兑现**（面差 / hover / 字号层级 / 浮层纵深 / 侧栏结构 + 质量判据入门禁），**M3f 做了一次结构契约修订**（面差为 0 的相邻区域补 1px 线），M4 只做收口——不再”第一次认真设计”。
- **演示**：一整周的写作与整理记录（dogfood 日志）。
- **状态（2026-12-13 收口）**：M4 以 **v0.11.23** 收口（v0.11.x 补丁序列末端，v0.11.24 不再发布）；DoD 的「连续一周只使用 Iris」为 **PARTIAL**（仅第 1 天），义务转入 M5 的 dogfood 日志；`docs/m4/` 已按维护规则 8 删除，历史见 tag `v0.11.19`–`v0.11.23` 与提交信息（[debt.md](debt.md) §0.18）。

### M5 · 语法体系地基（规模 L · v0.12.0）

- **前置**：M4 已按 §M4 状态收口；方案与施工单已按维护规则 8 删除（历史在 tag `v0.12.0` 与提交信息中）。
- **问题**：Markdown 语法识别散在编辑器 10 个文件、内核 `parser` 与导出 `filter`、外壳 `viewNote` 共十几处；同一文档在一次击键 / 一次导出中被多次全量解析（debt G17）；掩码 / 让位 / 坐标类缺陷反复出现（A39–A48）；视图与属性的语法载体（`iris` 查询块、`type: view` 键集）未登记、无三形态（A53）。
- **契约**：spec v0.50——I10–I14、§2.7.2 语法注册表与语法模型、§2.7 / §2.7.1 构造表加 `id` 列（40 构造 + 2 结构构造 = 42 项）、§2.8 导出 reader 显式化与围栏归一化、§5 呈现方言边界；[ADR-0043](decisions.md) / [ADR-0044](decisions.md)（收口修订：reader 分工、frontmatter 导出策略、I12 迁移期例外）。
- **内核**：注册表 `crates/iris-core/src/syntax/registry.rs`；`ParsedDoc` 增补 `SyntaxModel`（构造 span + 掩码 + 诊断，跨侧 UTF-16 坐标）；导出 filter 消费 IR（一次 parse）；`EXPORT_READER` 显式 pin。
- **外壳**：v0.12.1 起装饰层只读 IR（白名单只减不增）；v0.12.2 呈现正确性（引用式链接 / 自动链接 / 实体 / 表格对齐 / `iris` 块）；v0.12.3 视图只读 IPC 与围栏渲染器注册。
- **门禁**：注册表完备性（构造 ↔ 文档 ↔ 语料 ↔ 导出断言）、禁止自 parse 白名单、语料 v3 双侧断言、GFM 块级子集外部 oracle；**不新增 28 步**，全部挂进既有步骤。
- **DoD**：v0.12.0 导出口径正确且 28 步全绿；v0.12.1 全量视觉基线**零差异**；v0.12.4 语料覆盖与债务清零；每版独立验收。
- **风险**：结构性大改引入不可见回归（影子对拍 + 零差异验收兜底）；导出黄金三件套重拍（人工抽检 PDF / docx）；临时双实现期限一个版本（v0.12.1 清零）。
- **状态（2026-12-13）**：`branch-v0.12.0` **进行中**（S0–S6 完成，S7 起验收与证据）。

### 1.1 跨阶段规则

- **dogfood 前移**：M1a 以 curated acceptance corpus 完成功能/磁盘验证，真实个人 dogfood 明确顺延 M4；M1b/M2/M3 每阶段结束用真实文献/写作任务试用，按“数据丢失、慢、导出坏”三类优先修。M4 的连续一周 dogfood 是总收口，不是第一次。
- **Windows**：路径、快捷键、输入法、换行在代码与测试中保持平台无关；不做无法验证的兼容层堆叠；真机验收仍放 v1.1。唯一例外是窗口 chrome：Windows 采用自绘标题栏（v0.6.2，[ADR-0026](decisions.md)），其平台分支由 `app.about` 的 `platform` 判据驱动（可判定、可用 mock 固定为 macOS 分支做视觉回归），不引入 UA 猜测。
- **插件边界不动**：命令、事件、权限、`ext.<pluginId>` 接缝维持现状；M1–M3 不引入插件运行时。
- **缺陷容忍度**（分四级，验收与夜间按此判定）：
  - **S0 数据真相**（半截文件、静默覆盖、改链写坏正文）——零容忍，阻塞发布；
  - **S1 核心语义**（ID 拆分/合并错乱、反链指错、rename 断链）——必须修，阶段验收门；
  - **S2 常见体验**——排期修，不阻塞下一阶段；
  - **S3 稀有边界**——记录留复现；
  - **S4 纯外观**——记录留复现 / 设计阶段统一处理。**自 v0.9.0 起，视觉层的可感知判据（相邻面对比度、hover 可见度、最小字号、状态不派生自品牌强调色、外壳 1px 结构线的位置）与 S2 同级**——它们已入门禁（`check-design-consistency.sh` 规则 14–18），违反即阻断发布；「设计阶段统一处理」不再适用于这五项（[ADR-0030](decisions.md) 的归属冲突裁定）。第五项自 v0.10.0（[ADR-0033](decisions.md)）起由「外壳零 1px 结构线」改为「**外壳 1px 结构线只允许出现在面差为 0 的相邻区域边界**」——判据收紧而非放宽：白名单之外加线仍阻断发布。
- **文件清单**：M1a 只读列出 vault 内 md 与常见附件；非 md 不进入块索引/全文检索，不承诺预览或外部打开；附件能力在 M3 前按真实需求再评估。

### 1.2 设计轨道（与功能并行，spec §3.5 为边界）

设计稿展示的是**目标态**，不是 M0 当前截图；版本号/命令数/文档数均为示意。

| 时点 | 内容 |
|---|---|
| M1a 编码前 | **6 屏**静态设计稿（主壳 / 编辑器 / ⌘P / 反链面板 / 属性面板 / 设置面板），明确信息密度、栏宽、字体、状态栏、空态、错误态、窄屏降级；**评审通过再进实现** |
| M1a / M1b | 实现设计基线中的布局、字体、间距、状态；装饰与动效不做；徽记/面板先保证清晰与性能 |
| M2 | 设置薄壳（主题深浅/字号/栏宽/关于）与表格界面单独设计（不用通用组件库皮肤） |
| M3c | 编辑器语法呈现：标记显隐、强调类、标准构造清单的排版与染色（走「砚」token，不新增色相；语法标记用 `--text-marker`） |
| M3e | **一次完整的视觉兑现**：面两层 + 墨三档、外壳零结构线、选中由面表达、浮层一级投影、字号六档、侧栏单窗格递归树；质量判据入门禁（[ADR-0030](decisions.md)）。设计稿以 `docs/design/` 的方向稿为准 |
| M3f | **结构契约修订**：面差为 0 的相邻区域（顶栏 / 侧栏 / 状态栏 / 右栏）用 1px `--hairline` 划分；树内父子引导竖线落地；规则 16 由「零结构线」改为白名单判据（[ADR-0033](decisions.md)） |
| M4 | 动效、深色细节、可访问性、截图回归；字体/强调色/段首缩进等外观偏好收口 |

设置面板 IA（应用级偏好，vault schema 不在其中）：M2 外观只含主题深浅、正文字号、正文栏宽，另有关于；**v0.8.0（M3d）新增章节编号开关（默认关）**；字体、强调色、段首缩进 M4 补齐。浮层语言全应用统一为半透明墨色遮罩（⌘K / ⌘P / 冲突对话框 / 设置面板同一 `--overlay`，不做模糊）。

### 1.3 版本与里程碑映射

**版本级别判据见 [AGENTS.md](../AGENTS.md)「版本级别怎么定」**（v0.9.1 起成文）：判据是**改动的性质**、不是规模——
契约面不变即为**补丁**（默认档：修缺陷 / 补门禁 / 对齐契约与实现 / 清理 / 重拍基线 / 文档与工具脚本）；
交付一个 `M*` 里程碑且 spec 有实质修订 + 用户可见新能力面才是**小版本**；破坏性变更才是**大版本**。
新开版本分支时先在本表加一行声明它的级别与所属里程碑，评审者据此核对。

**分支命名**：v0.9.1 起为 `branch-vX.Y.Z`（此前是裸 `vX.Y.Z`，与同名 tag 冲突 → `refname is ambiguous`；
`scripts/check-version.sh` 对旧式裸名硬失败）。下表「分支名」列记的是**当时的实际名字**，历史行不重写。

| 产品版本 | 阶段 | 分支名 |
|---|---|---|
| v0.1.0 | M0（证据 tag `m0-macos`） | 已完成 |
| v0.2.0 | M1a 身份与链接 | `v0.2.0`（已完成，tag 不动） |
| v0.2.1 | M1a 补丁收口（缺陷/证据/文档） | `v0.2.1` |
| v0.2.2 | M1a 主壳补丁（tab/顶栏；已被 v0.2.3 取代） | `v0.2.2` |
| v0.2.3 | M1a 主壳与文件树补丁（overlay/双工具条/folder.create） | `v0.2.3` |
| v0.2.4 | M1a 视觉与交互精修（顶栏/文件树/浮层/窄屏） | `v0.2.4` |
| v0.2.5 | M1a 地基收口（路径身份/写入元数据/会话竞态/严格门禁） | `v0.2.5` |
| v0.2.6 | M1a 自检补丁（mtime 对账/NFC 回退测试） | `v0.2.6` |
| v0.3.0 | M1b 属性、搜索与改链 | `v0.3.0` |
| v0.4.0 | M2 视图 | `v0.4.0`（已合入，tag 保留） |
| v0.4.1 | M2 收口补丁（门禁/契约/看板分组/行创建/单元格写回/视图查询预算） | `v0.4.1` |
| v0.5.0 | M3 长文与导出 | `v0.5.0`（已合入，tag 保留） |
| v0.5.1 | M3 收口补丁（装饰层正确性 / 设计 token 门禁 / 可访问性 / 证据链） | `v0.5.1` |
| v0.5.2 | M3 收口补丁二（门禁死代码 / spec 缺条款 / 证据入库 / 文档漂移 / 主按钮统一） | `v0.5.2` |
| v0.5.3 | M3 收口补丁三（自查：8 脚本证据路径写死 / 证据复现说明 / 基线口径漂移） | `v0.5.3` |
| v0.6.0 | M3b 视觉契约重写（语义色 / elevation / 动效 token / `<Button>` 组件层 / 硬编码收敛 / 选中语言 / 排版契约 / 证据链闭环） | `v0.6.0` |
| v0.6.1 | M3b 热修复（视觉回归 runner 进程泄漏） | `v0.6.1` |
| v0.6.2 | Windows 构建补丁（icon.ico 与 windows-schema 入库，Windows 可 dev；`tauri build` 仍不可用——导出依赖钉住 arm64 macOS Pandoc）+ Windows 顶栏自绘（ADR-0026）；不含 Windows 验收 | `v0.6.2` |
| v0.7.0 | M3c 编辑器语法体系（标记显隐 / 强调契约 / 标准 Markdown 构造清单 / HTML 注释与原生 HTML / GFM 对齐 / 表格单元格内联） | `v0.7.0` |
| v0.7.1 | M3c 收口补丁（frontmatter 折叠 / 让位收窄为实际替换区间 / 围栏折叠 / 单元格子集收口 / 实体完备 / 内核任务列表块 / 门禁历史档案豁免 / spec v0.44） | `v0.7.1` |
| v0.7.2 | M3c 验收档案订正（results.md 两处事实错误订正 + 最终树 perf 复测与长文输入延迟证据入库；不改应用代码） | `v0.7.2` |
| v0.7.3 | M3c 验收档案二次订正（残余表第 3 条「frontmatter 索引标错未实现」实为已实现；`.actual.png` 与围栏内部高亮两条措辞订正；`perf-longform-input.sh` 补脏树守卫与证据 `tree=`/`dirty=`；不改应用代码） | `v0.7.3` |
| v0.7.4 | M3c 验收档案三次订正（E1 视觉基线 `theme_attr` 归档值 light 与入库证据 dark 不符；§2 门禁证据行与 §5 收口动作补全到当前版本与推送状态；不改应用代码） | `v0.7.4` |
| v0.8.0 | M3d 偏好与呈现开关（设置面板新增「章节编号」开关，**默认关**；编辑器 / 交叉引用 / 导出三处同源关闭；只作用于章编号线；spec v0.45 + [ADR-0029](decisions.md)） | `v0.8.0` |
| v0.9.0 | M3e 设计兑现（外壳零 1px 结构线 / 相邻面 ≥1.2:1 / 选中由面表达 / 模态浮层一级投影 / 字号六档最小 12px / 侧栏单窗格递归树 / 质量规则 14–18 入门禁；spec v0.46 + [ADR-0030](decisions.md)） | `v0.9.0`（已合入，tag 保留） |
| v0.9.1 | **补丁**：版本级别判据成文 + 分支名改 `branch-` 前缀（`check-version.sh` 对旧式裸名硬失败 / `check-doc-sync.sh` 规则 5 认新前缀）；顺带订正本表 v0.9.0 行的「字号七档」为六档；**门禁三层化 + CI 触发收敛**（`gates.sh --tier commit\|behavior\|release`，28 步发布层一步不动；CI 改单一执行体 + 变更集路由 + concurrency，视觉回归退出 CI）· **修三处红**（`check-version` 自检被 CI 环境变量污染致版本分支必红 / 视觉回归状态 35 竞态 / nightly 的 dod-q7 期望行数 10→11）· **修四处间距缺陷 + 扫描跳过 AppleDouble 伴生文件**（树行被 column-flex 压扁至 20.5/29px / 文件行缺 caret 占位致层级反向 / 顶栏 `gap: 0` + Windows 控制簇不贴边 / 设置数值列过宽；spec §2.2 扫描口径收窄）；[ADR-0032](decisions.md) | `branch-v0.9.1`（已合入，tag 保留） |
| v0.10.0 | **M3f 区域结构线**：面差为 0 的相邻区域（顶栏底边 / 状态栏顶边 / 侧栏右边 / 右栏左边 / 侧栏视图分区顶边）用 1px `--hairline` 划分 + 树内父子引导竖线（`.kids` 分组）落地 + 规则 16 改白名单判据并堵三个漏洞；spec v0.47 + [ADR-0033](decisions.md) | `branch-v0.10.0`（已合入，tag 保留） |
| v0.10.1 | **补丁 · 纯文档**（零应用代码）：`docs/debt.md` 债台账（34 条 ADR 重估触发逐条判定 + A/B/C 三类 + 门禁盲区）+ 契约与路线图对齐（23 项：基线 60 / 测试 658 / 模块 18 / 字体承诺改期 M4 / `commands.md` 与 IPC 目录 / spec §6 三处缺口）+ 门禁补强（规则 22 纸面层白名单、规则 16 补三盲区、`CHECKED_PROPS` 扩项、自检夹具补齐、doc-sync 规则 7–9、mock↔registry 对拍、接线 `changed-tier --self-test`）+ 流程与合规债（LICENSE / THIRD_PARTY_LICENSES）；[ADR-0034](decisions.md) | `branch-v0.10.1`（已合入，tag 保留） |
| v0.10.2 | **补丁**：命令面板兑现（统一取数 / 剔 6 条死入口 / 命名空间分组 / 危险命令确认 / 34 条描述去内核术语 / `⌘` 写法统一 / 文案收口）+ 能力面入口（顶栏导出与检索、视图落点弹窗、文件行修改时间、筛选框语法提示、状态栏去冗余）+ 纸面层契约违反修复（6 处选中 / 12 处 hover / 4 处零反馈 / 焦点环 / `LEGACY_ALLOW` 6 条收口 / 死 export 清理）+ 动效破口（toast 退场缓动、光标闪烁 token、注释失真）；[ADR-0035](decisions.md) | `branch-v0.10.2`（已合入，tag 保留） |
| v0.11.0 | **M4 收口**（规模 M · 本分支 `branch-v0.11.0`）：设计语言修订（面差判据 / hover 极性 / 焦点环去朱砂 / 壳色 / 数据表格结构线）+ 新能力面（设置面板扩项 / 字体随包 / 删除笔记 / ⌘F / 视图空态 / focusMode）+ 收口（动效 / 深色 / a11y / 截图回归 / CJK / 16ms 帧预算 / dogfood 日志）+ 门禁规则 24–26；契约 spec v0.48 + [ADR-0036](decisions.md) + [ADR-0037](decisions.md) | `branch-v0.11.0`（已合入，未打 tag——无独立 release 证据，见 [debt.md](debt.md) §0.2） |
| v0.11.1 | **补丁**：黄金样例重生成（NotoSerifSC sha256 填入 + 三件套更新）+ blockIds 增量解析（textBlocks LRU 缓存 + syntaxNames 改用 CM6 增量树） | `branch-v0.11.1`（已合入，未打 tag——无独立 release 证据，见 [debt.md](debt.md) §0.2） |
| v0.11.2 | **补丁**：blockIds 收口（buildDecorations 增量树 + C22 trailer 段落修复）+ FileTree 虚拟化（引导线 per-row 装饰 + 窗口化渲染 + scrollIntoView） | `branch-v0.11.2`（已合入，未打 tag——无独立 release 证据，见 [debt.md](debt.md) §0.2） |
| v0.11.3 | **补丁**：ViewPane 表格虚拟化（`<tbody>` spacer `<tr>` 窗口化 + rowRefs 适配） | `branch-v0.11.3`（已合入，未打 tag——无独立 release 证据，见 [debt.md](debt.md) §0.2） |
| v0.11.4 | **补丁**：v0.11.x 审计收口（`d97ba3d...5f7caa0` 架构审计 24 条）——导出依赖守卫 fail-open（铁律 8）+ C22 trailer 与内核同构（铁律 6）+ `doc.delete` 写入闸门（spec I9）+ 字体族名屏内消费 + `--paragraph-indent` 消费 + FileTree 窗口化键盘导航 + 门禁 self-test locale / 证据守卫 / 归档引用 + 台账与状态行订正；契约面不变（`doc.delete` 闸门是兑现已登记承诺，C22 是对齐内核） | `branch-v0.11.4`（已合入，tag 保留） |
| v0.11.5 | **补丁**：`fetch-export-deps.sh` 的 `download()` 断点续传——v0.11.4 收口当天实测，25 MB 随包字体在慢链路（ghfast.top 约 30 KB/s）上必然撞 `--max-time 600`（25 MB / 30 KB/s ≈ 830 s），而旧实现每次尝试前 `rm -f "$tmp"` + `curl --retry 2`（重试 = 从头再来），于是在 20.98/25.1 MB 处超时后归零重来，永远下不完 | `branch-v0.11.5`（已合入，tag 保留） |
| v0.11.6 | **补丁**：commit 层 `cargo clippy` 收窄为 `-p iris-core`（debt G12）——全 workspace clippy 会编译 `iris-app`，而 tauri-codegen 校验 `bundle.resources` 的 `../deps/fonts`，commit 层不拉 deps，任何 commit-only 变更在干净 runner 上必红；铁律 10 称 commit 层「秒级、不含外部依赖」实际不成立 | `branch-v0.11.6`（已合入，tag 保留） |
| v0.11.7 | **补丁 · 性能基线测量补齐**（契约面不变：只建/修测量装置与夹具，不改任何预算阈值、不改内核与外壳的行为语义）：架构审计（4 Critical / 10 Warning / 6 Suggestion）最重的一条是「28 步发布门零性能测量、11 个版本无 perf 证据、两个最接近预算线的指标 8 个版本未测」——索引体积 2.61–2.70×（预算 <3.0×，余量 12%）、20k/500MB 建索引 93.5s。本分支只做测量不做优化：① 修三处会让基线不可信的缺陷（`perf-gui.sh` 的 `--no-prewarm` 死代码、`cold_start_input_ms` 的 +50ms `setTimeout` 偏差、nightly 规模门缺 `--release`）；② `gen-vault.mjs` 从 `scripts/archive/` 移回（它有活调用方 `perf-gui.sh` ← `nightly.yml`，与 archive README 警告的 `disk-full-inner.sh` 同型）+ 重写为真实形状夹具（frontmatter / 正文链接 / 块 ID / 表格 / 公式 / mermaid）；③ 补 spec §4.1 要求但从未测的项（无 `limit` 视图形态、`measure()` 拆 cold 首轮、接线 `view_query_backlinks_*` 死代码、`benches/m0` 的 `index_size` 断言与 hub-note 保存用例）；④ `perf-probe` 构建特性让 release 口径的冷启动 / 内存 / 输入 P95 可测（默认 release 仍零钩子）；⑤ 无头 perf 折进既有「基准可编译」步骤（步骤名与 28 步不变） | `branch-v0.11.7`（已合入，未打 tag） |
| v0.11.8 | **补丁 · 内核冗余清理**（契约面不变：零行为变化，不新增命令、不改数据模型、不改用户可见能力面）：v0.11.7 基线显示 2k 规模用户体验已在预算内（输入 P95 22.0ms / 50ms、冷启动 887ms / 1000ms、内存 149.5MB / 600MB），而审计发现大部分「性能问题」的病根是重复劳动。① 读路径去重：`index_file_with` 复用 `WriteResult` 已有字节/hash/mtime（去掉 `index.rs` 的第 3 次读与第 4 次 blake3）；`reconcile` 的 N+1 改一条查询进 HashMap；`resolve_all_links` 在零变更时跳过；`types_get` 走 `registry_cache`；`commands::registry()` 改 `OnceLock`（每次分发 ~282 次堆分配 → 0）。**`check_expected` 不动**（S1 `expectedHash` 的竞态防护，有 `write.rs:894` 测试锁定）。② 事务与语句：`remove_file` 包事务（1000 文件删除 26s → 亚秒）；热路径改预编译语句（全仓 `prepare_cached` 此前 0 处）；`rebuild` 的 5 条 pre-loop DELETE 包事务。③ 索引调优：`synchronous=NORMAL` / `cache_size` / `mmap_size` / `busy_timeout`（此前只设了 `journal_mode` 与 `foreign_keys`）；`incremental_vacuum`（全仓无 `VACUUM`，索引只增不减）。④ 视图行集：投影前截断（此前投影 20000 行只交付 5000）；排序比较 `&Value` 引用；`needs_backlinks` 门控每行的 NFC / 2× `localtime_r` / 2 个虚字段；缓存键加收窄维度。⑤ 删死函数 `snapshot_from_entries`（0 处引用）；订正 debt C12 的过期项（`view_rows` 并非死函数，15 处引用）。**插件接缝全部不动**：`Actor::Plugin` / `plugins_enabled` / `CommandVisibility` / `commands.md` 分栏 / S1–S12 | `branch-v0.11.8`（已合入，未打 tag） |
| v0.11.9 | **补丁 · 锁分层**（契约面不变：不新增命令、不改数据模型、不改用户可见能力面）：v0.11.8 的基线显示 2k 规模用户体验已在预算内，而架构审计的 Critical 1 是「全应用单把 `Mutex<Session>` + 单线程内核」——25 处 `session.lock()`、28 个 command 全串行，冷开库期间 `doc_read` / `command_list` / `file_list` 全部阻塞（**而 spec §4.1 的冷启动口径本身就要求 `doc.read` 可用，现在结构上做不到**）、一次 `export.pdf` 阻塞全部 IPC、watcher reconcile 期间到达的保存在持锁状态下排队。本版：① 先修 `WatcherHandle::drop` 在 session 锁内 join watcher 线程的死等隐患（拆锁的前置，否则会把隐患放大成死锁）；② 只读命令照 `view_query` 既有范式（`ipc.rs:411-422` 锁内只取 handle）加 `*_parts` 访问器，重活放锁外；③ `doc_read` 只取 root 字符串，不持锁做 `fs::read` + `blake3`；④ `rebuild_index` / `verify_index`（不改 Session 任何字段）移到独占 index handle 的 worker，永不取 session 锁；⑤ `after_write` / `relocate_doc` 的 emit 移到 drop guard 之后；⑥ 毒化处理统一（`let … && let Ok(idx)` 静默跳过 → 显式报错）。**这是朝 architecture §7.1 S11「宿主 API 全异步、长任务不得阻塞内核与 UI」走的前置，不是 S11 本身**——真正的异步 API + 超时 + 取消需单独评估。插件接缝全部不动 | `branch-v0.11.9`（已合入，未打 tag） |
| v0.11.10 | **补丁 · 并行索引**（契约面不变）：20k 建索引 v0.11.7 基线 99.35s → v0.11.8 索引调优后 72.39s，仍是单线程（`iris-core` 无 rayon/tokio）+ 每文件一个事务。本版：① architecture §6.1 并发原语豁免（用 rayon 的前置——第 6 条「每个抽象至少两处使用」会挡住线程池，而它替换的是一把全局锁、是减法）；② `parse_one` 纯函数（读 + blake3 + UTF-8 + `parse_doc` + `properties::parse`，`ParsedDoc`/`Frontmatter` 全 owned、`Send + Sync`） + rayon 并行，写入保持串行（单 SQLite 连接）；③ 按 200 文件/事务分批提交（20k commit → 100）；④ 三个批量 hazard：全局 `refresh_candidate` 推迟到批末、`insert_links` 的 target 解析时序由批末 `resolve_all_links()` 兜底、`old_*` 快照保持 per-doc 顺序；⑤ 「批量 vs 逐文件结果一致」对照测试；⑥ watcher 前缀对账（目录事件保留路径，`read_dir` + `WHERE path LIKE ?||'%'` 做差，一次 `mkdir` 从 O(vault) 变 O(1)）。插件接缝全部不动 | `branch-v0.11.10`（已合入，未打 tag） |
| v0.11.11 | **补丁 · 管线与解析器冗余**（契约面不变：零行为变化，不新增命令、不改数据模型、不改用户可见能力面）：一次导出把同一份文本解析 4 次（`expand_embeds` → `filter_markdown` → `verify_images_materialized` → `collect_resources`，后两次解析的是逐字节相同的输出串），而 `resolve_doc_link` 在两条早退分支之前就 `parse_doc` 目标文档——多数跨文档链接没有 `#^id` fragment，那次解析的结果根本用不到。解析器侧有 3 遍 AST 全量遍历各自 `child.data.borrow().value.clone()`（整棵树的 NodeValue 被深拷贝三遍），`utf16_of` 每个带 ID 的块做 2 次全前缀 UTF-16 扫描，trailer 匹配的内层循环对每个候选重算一次 `source[..].rfind('\n')`。本版只做**不需要新状态**的消除：① `resolve_doc_link` 把 `parse_doc` 挪到两条早退之后；② `expand_embeds` 无替换时把已解析的 `ParsedDoc` 交给 `filter_markdown` / `mermaid_sources`（同时覆盖 `export_assets_get` 走的 `mermaid_sources_in`）；③ `verify_images_materialized` 与 `collect_resources` 共享一次解析；④ `PdfWorld` 持 `&BTreeMap` 而非 `resources.clone()`；⑤ 解析器 3 处 `value.clone()` 改对 `&value` 模式匹配；⑥ `utf16_of` 改单调游标；⑦ trailer 匹配预计算每个候选块的 `line_start`。**明确不做**（附实测理由）：字体 `OnceLock` 缓存（给「导出中途改 `IRIS_FONTS`」留静默用错字体的口子，而 PDF 导出 264ms / 预算 10s）、`resolve_doc_link` / `materialize_one` 的记忆化（为非预算路径加 `RefCell` 状态）、合并 3 个 AST 遍历（去掉 clone 后只剩指针追踪，30k 字约省 100µs vs 保存 p95 16.5ms）、`attach_links` 二分与脚注补扫滑窗（**依赖「`blocks` 按 `start_byte` 有序」，实测为假**：comrak 把脚注定义追加到文档根末尾，`[0, 41, 18]` 非单调，且 13 个 `.md` 语料的脚注定义全在文末、94 例对拍照不到）。验证：commit + behavior（含 2k 无头性能）+ 语料双侧对拍（铁律 6） | `branch-v0.11.11`（已合入，未打 tag） |
| v0.11.12 | **补丁 · 前端冗余**（契约面不变：零行为变化，不新增命令、不改数据模型、不改用户可见能力面）：`autosave.ts` 的 `setStatus` 每次都新建对象并回调 `onStatus`，而 `noteChange` 在每次编辑时都调它——**每个击键触发一次 `App.tsx` 全量重渲染**。本版只做**经视觉回归确认无渲染变化**的消除：① `setStatus` 幂等（状态等价时不分配、不回调）；② `fuzzy.ts` 的 `new Intl.Segmenter` 提到模块级单例（`fuzzyFilter` 每击键对每个候选各构造一次，2 万篇文档 = 2 万次）；③ `htmlBlocks.ts:126-136` 是 `markerHide.ts:176-191` `claimedRanges` 的逐字复制，改为共享同一份并复用其游标判定（此前逐 item 线性扫）；④ `dialect.ts` `maskInlineCode` 无反引号时提前返回（此前每行都 `split("")` + `join("")`，而只有反引号片段内部才写空格）；⑤ `longformViews.ts` 的 `lastView` 在 `marginPlugin.destroy()` 里置 null（当前编辑器卸载后仍持有 EditorView）；⑥ `tableViews.ts` 的 `colWidthCache` 套用同仓既有的有界范式（`ASSET_CACHE_LIMIT = 256` + 超限 clear），此前整个会话只增不减。**明确不做**（附实测理由，见 `docs/m4/evidence/v0.11.12/result.md`）：`memo(FileTree)`（让 `03-editor` 7/8 视口偏离基线）、`treeEntries`/`treeWarnings`/`docPaths` 三个 `useMemo` 与 FileTree 的 10 个 `useCallback`（让 8 个状态偏离基线；两者同源——这些组件按「prop 每次渲染都是新的」写的，稳定化之后子组件 effect/memo 的触发节奏变了，渲染随之偏移，解释不到可以据此重拍 150 张基线的程度）、`longform.ts:46` 的 `split("")` 换 `Uint16Array`（长度不变量承重，验证它要一次 GUI 测量循环，正是本轮推到序列收口的那件事）。验证：commit + behavior + 150 张视觉基线对拍（`node scripts/visual-regression.mjs`，不带 `--update`） | `branch-v0.11.12`（已合入，未打 tag） |
| v0.11.13 | **补丁 · 契约与资产决定 + 序列收口**（契约面不变：不新增命令、不改数据模型、不改用户可见能力面）：① spec §4.1「`.iris/` 索引体积」由单一 `< ×3` 改为**按语料形状分档**（≥10KB/篇 <×3.0 · 1–10KB/篇 <×3.5 · <1KB/篇 <×6.5），口径限定为主库逻辑字节、不含 WAL，并写明小库因固定开销（约 300KB）不适用 ratio——依据是本轮重测的四种形状（scale 2.68× · gen-vault 2k sparse 3.17× · `benches/m0` 5.92× · `dogfood/m3` 6.62×），**没有靠调夹具让它变绿**（真实形状仍是 3.17× > 3.0×，这正是分档的理由）；关闭 debt A0；spec §6 登记。② architecture §7.1 S11 加「未落地」标注（内核 API 至今全同步，v0.11.9 的锁分层是前置不是兑现）。③ `check-boundaries.sh` 加 R6：editor↔shell↔ipc 三条双向 import 断言（`longformViews.ts:28-29`、`ViewPane.tsx:16`、`exportAssets.ts:8`）——**只加断言不拆**（debt C4 的处置是「先加门禁再拆」）。**明确不做**：字体子集化（`deps/fonts/` 两份已是 noto-cjk 上游 `Subset/` 构建，`platforms.md:51` 的表述准确）、`[profile]` 配置（`target/debug` 实测 563M / 2866 文件，原计划「106GB / 551k 文件」的前提不成立）。④ **序列收口验收**：机器空闲时跑 20k 视图 ×2、20k 规模门、GUI ×3、28 步发布门，写唯一一份跨版本 result.md，合入 `main` 并打 annotated tag `v0.11.13` | `branch-v0.11.13`（已合入，tag 保留） |
| v0.11.14 | **补丁 · 发布门自检修复**（契约面不变：零行为变化）：v0.11.13 入库 `gates.txt` 后，`gates.sh --self-test` 的「发布层段名序列与已入库 gates.txt 逐字一致」断言**转红**（31 vs 28）。根因是 v0.11.7 把「基准可编译」步骤的命令换成 `scripts/perf-headless.sh`，而该脚本自己打印 3 个 `=== … ===` 子段标题，与门禁的步骤标题**格式相同**——自检用 `grep '^=== '` 提取期望序列时把它们算成了 3 个额外步骤。v0.11.7 之后没有任何版本入库过 `gates.txt`，自检一直走「跳过段名对拍」分支，所以这个缺陷潜伏了 7 个版本。本版把 `perf-headless.sh` 的 段标题改为 `--- … ---`（无人解析它们，已 grep 确认），**不削弱断言本身**。同时补记 `docs/m4/evidence/v0.11.11/result.md` 缺的「明确不做」一节（3 项理由此前只在 roadmap §1.3 与提交 `0c1f8e5` 里）。验证：28 步发布门（重生成 v0.11.14 的 gates.txt）+ `--self-test` 转绿 | `branch-v0.11.14`（已合入，tag 保留） |
| v0.11.15 | **补丁 · perf 脚本机器负载守卫**（契约面不变：零行为变化）：`scripts/lib/evidence-out.sh` 加两个共享函数——`evidence_loadavg_line`（1/5/15 分钟负载写进证据头，**不拦任何东西**）与 `evidence_guard_machine_idle`（1 分钟负载超过核数一半时拒绝跑，`IRIS_ALLOW_BUSY=1` 显式接受，阈值 `IRIS_PERF_LOAD_MAX` 可调）；`perf-views.sh` / `perf-gui.sh` / `perf-release-blackbox.sh` 全部接线。关闭 debt G14——**此前把这条挂着时给的理由（「没改脚本，因为那会动发布门的命令」）是错的**：门禁唯一调用的 perf 脚本是 `perf-headless.sh`，这三条在 28 步里出现次数为 0，只在注释里被提到。残余如实记录：负载信号有噪声（本机 20k 视图 p95 随起始负载单调但区间重叠），硬阈值只兜底明显饱和；能证伪「回归」的只有同一时刻的 A/B 对照 | `branch-v0.11.15`（已合入，tag 保留） |
| v0.11.16 | **补丁 · 前端数组 memo 化（补 v0.11.12 的缺口）**：v0.11.12 因视觉回归失败砍掉了 3 个 `useMemo` + `memo(FileTree)` + 10 个 `useCallback`，当时只记「解释不到可以据此重拍 150 张基线的程度」——**根因未查明**。本版做了隔离实验并落地能落地的部分：① 落地 `treeWarnings` / `docPaths` 两个 `useMemo`（各自单独上时视觉回归 3/3 全过；`docPaths` 每次渲染省一次 2 万元素的 `.map()`）；② **`treeEntries` 不落地**——实测稳定化 `entries` 单独即可复现（2/3），差异是侧栏某行背景色的**确定性偏移** `rgb(232,228,220)` → `rgb(212,208,201)`（像素数相同，各 7306），`19-hover-selected-view` 4/5 复现、百分比逐字复现；已排除 `rows` 的 memo（去掉后仍 3/4 失败）、JS hover 状态（纯 CSS `:hover`）、脏数据（三个 setter 全是新建对象），**机制未查明**。③ `memo(FileTree)` 与 10 个 `useCallback` 一并搁置——它们必须配合 `entries` 稳定才有效。验证：全套视觉回归 150/150 + 28 步发布门 | `branch-v0.11.16`（已合入，tag 保留） |
| v0.11.17 | **补丁 · 文档订正**（无行为变化）：debt G15 定案「不做」——v0.11.16 之后又做了一轮定位，追加证据「带 `treeEntries` 时同轮连拍的两张截图自己就不一致（1.011%），不带时 4×3 全部逐字节相同；而 DOM / class / 11 行几何签名两种配置逐字相同、几何 600ms 内不变」→ 差异在绘制/合成层，DOM 探针定位不到。**定案不做**：收益是省一次 `fileEntries.filter()`（v0.11.12 之后 App 已很少重渲染），代价是未解释的侧栏重绘，收益与代价不对等。方案 v0.11.12 验收写的「150 张视觉基线重拍」**未做**——那会把未解释的差异固化成「新的正确」 | `branch-v0.11.17`（已合入，tag 保留） |
| v0.11.18 | **补丁 · 文档体系清理**（无行为变化）：删除已收口阶段（M0–M3f）的施工/验收/总结文档与历史证据共 765 个文件（约 165MB，不归档——历史在 git tag 中，见 docs/README 维护规则 8 重写）+ 根 `PLAN-v0.10.1-v0.10.2.md`；`docs/README.md` 阶段表与维护规则按新方针重写；存活文档死链/状态行订正（README / roadmap / platforms / debt / decisions / commands / design/README）；`check-doc-sync.sh` 规则 3（m2 results 合入章节）与规则 4（归档 banner）随档案删除变死代码，连同自检夹具一并移除；规则 27 补「行写进行中但 tag 已存在」拦截（v0.11.17 反向同型复发的堵洞）；自查轮订正删除数口径（765 = git blob 计数，曾误记 771 = 当时 status 行数）与 6 个验收脚本 usage 的证据缺省路径文案 | `branch-v0.11.18`（已合入，tag 保留） |
| v0.11.19 | **补丁 · 前端交互整合**（无数据模型/命令公共语义变化）：三搜索面（⌘P QuickOpen / ⌘⇧F SearchPanel / 侧栏行内筛选）+ ⌘K 面板收敛——统一搜索浮层（文档名 + 全文内容同屏分区，`all:`/`tag:`/`-`/`~` 语法并入文档区；⌘P 打开、⌘⇧F 锚定内容区别名）+ 侧栏假输入框唯一入口；顶栏右簇减负（搜索按钮砍、导出与命令面板移编辑区右缘竖直悬浮按钮列 [⌘K][导出]）+ 红绿灯间距一档；命令面板 11 条砍入隐藏集（关于→设置面板 / 设置→状态栏齿轮 / 保存→自动保存+⌘S / 重命名·移动→文件行 ⋯ 菜单 / 快开·全库检索→统一搜索 / 反链开关→顶栏 / 新建视图→侧栏 / 导出二条→右缘导出按钮）；文件行日期列撤销（让位完整文件名，排序菜单不变）。契约 spec v0.48 §6 登记（补丁不升号）+ [ADR-0038](decisions.md)；视觉基线全量重拍；发布门 28 步全绿零 SKIP + 真机验收（真实 Tauri + WKWebView）证据入库 | `branch-v0.11.19`（已合入，tag 保留） |
| v0.11.20 | **补丁 · 编辑器列表呈现与缩进**（无数据模型 / 命令公共语义 / 内核 / 导出变化）：渲染视图里列表标记隐身时以标记列呈现符号 / 编号（无序 `•`；有序按起始号连续编号并沿用首项分隔符；任务列表以复选框代替符号），嵌套每层追加 1.5em、续行与首行正文对齐；Tab / Shift+Tab（⌘] / ⌘[ 同口径）按 Markdown 列表层级嵌套 / 退层，普通段落加 / 减两个全角空格（两个汉字宽，整段作用）；行首块标记后的全角空格转半角（输入辅助，不是方言扩展）。契约 spec v0.48 §6 登记（补丁不升号）+ [ADR-0039](decisions.md)；其余缺口（表格列对齐、内核保留有序列表信息、列表项块身份对拍、导出黄金样例补列表、表格内 Tab 跳格）登记 debt C29–C33 不做 | `branch-v0.11.20`（已合入，未打 tag——随 v0.11.21 一并合入，无独立 release 证据） |
| v0.11.21 | **补丁 · Markdown 写入安全与源坐标**（无数据模型 / 命令公共语义 / 导出映射变化）：wikilink 保存只剥未闭合 `[[`、保留已闭合原文；表格命名实体统一 HTML5 解码、禁止二次转义；交叉引用/脚注引用改用源切片坐标并按反斜杠奇偶跳过转义；新增双侧 span 语料。spec §3.1/§5/§2.7.1 + [ADR-0040](decisions.md)；P5/完整 wikilink 读取仍不做 | `branch-v0.11.21`（已合入，tag 保留） |
| v0.11.22 | **补丁 · Markdown 语义对拍与导出保真**（无数据模型 / 命令公共语义变化）：comrak 原生 math 块（空行/块级构造/块 ID trailer）、编辑器 math ranges 与 blockIds 对齐；表题注段落起点、跨行行内代码掩码、Rust/TS 命名实体统一；HTML 表子集外构造导出显式失败；m3-dialect.json 过期数字订正。spec §2.7/§2.7.1 + [ADR-0041](decisions.md) | `branch-v0.11.22`（已合入，tag 保留） |
| v0.11.23 | **补丁 · v0.11.22 回归收口**：行内代码未闭合 run 回归、行内公式与 comrak 规则分叉、单行 `$$x$$` 归属基线、HTML 表属性 tokenizer 两侧不一致；只修缺陷 + adversarial tests，不扩能力面 | `branch-v0.11.23`（已合入，tag 保留） |
| v0.12.0 | **M5 语法体系地基**（规模 L）：契约 spec v0.50（I10–I14 / §2.7.2 注册表与 IR / 构造表 id 列 / §2.8 导出 reader / §5 呈现方言边界）+ [ADR-0043](decisions.md) / [ADR-0044](decisions.md)；内核注册表与 IR、导出 reader / 围栏 / 单次解析；编辑器迁移、呈现正确性、视图与属性、符合度看守依次落 v0.12.1–v0.12.4（终点 v0.12.4，**不以进入 v1.0.0 为目标**） | `branch-v0.12.0`（已合入，tag 保留） |
| v0.12.5 | **补丁 · 编辑器块分隔呈现**（契约面不变：数据模型 / 链接语法 / 命令与事件语义 / 内核 / 导出映射零变化）：块之间的空行在渲染视图折叠为零高（`cm-ink-block-gap`），一次 Enter 只表现为一次换行 + 0.75em 段距，与 Word / Obsidian 段间观感一致；**空行可无限叠加**（Enter 在已有空行处不吞键；一串连续空行只折叠第一个，其余逐行可见）；光标/选区进入、源码模式与 `preserveRaw` 时展开；只折叠顶层空行，代码块 / 表格 / 引用 / 列表项内部保持原样。spec §3.5/§3.1 + §6 登记（补丁不升 spec 版本号）+ [ADR-0045](decisions.md)。**编号取 v0.12.5**：v0.12.1–v0.12.4 已由 M5 计划（本表 v0.12.0 行 / spec I11–I12 / [ADR-0043](decisions.md)）预定，本补丁不占用其编号、不改写历史证据 | `branch-v0.12.5`（已合入，tag 保留） |
| v0.12.6 | **补丁 · 开发环境工具链钉版本 + AppleDouble 口径收口**（契约面不变：数据模型 / 链接语法 / 命令与事件语义 / 内核 / 导出映射零变化）：Node 26 / pnpm 12 钉入 `.nvmrc` + `packageManager` + `engine-strict`（单一来源，CI 从硬编码改读 `.nvmrc`）；AppleDouble（`._*`）防线收口——`.gitignore` 补 `._*` / `__MACOSX/`、`reconcile_prefix` 补调 `is_ignored_file_name` 堵住漏索引缺口 + [ADR-0046](decisions.md) | `branch-v0.12.6`（进行中） |
| v1.0.0 | macOS 发布 | `branch-v1.0.0` |

（与 AGENTS.md 版本分支纪律一致：每分支即目标版本；具体号可再议，但 M1 拆两个版本分支保证“每阶段可独立验收”。）

## 2. 发布标准

### v1.0 · macOS

1. 性能预算按 macOS 基准机全部达标，数据留档。
2. 无数据丢失类缺陷；崩溃恢复测试全绿。
3. Obsidian vault 可直接打开；迁移指南与用户手册齐备。
4. 导出保真通过验收文档（docx 与 PDF，含图表、公式、脚注）。
5. 文档体系完整（vision / platforms / spec / architecture / roadmap / decisions / commands / glossary）。
6. 许可协议确定；CI、发布流程、issue 模板就绪。
7. 签名与公证通过。

### v1.1 · Windows

1. WebView2 预检与缺失时的安装指引；NSIS 安装包可用。
2. 未签名导致的首启 SmartScreen 提示写入安装说明。
3. 微软拼音连续输入、候选框定位、组合撤销通过。
4. spec §2.9 路径规范全项通过（大小写、NFC/NFD、保留名、分隔符）。
5. 导出黄金样例（docx / typst 源 / PDF）与 macOS 输出一致。
6. 性能按 Windows 基准机达标。
7. 同一 vault 在 macOS 与 Windows 往返打开，链接与属性零破坏。
8. 窗口 chrome：自绘标题栏的拖拽、双击最大化、8 向拖边缩放、最大化不遮挡任务栏与 1px 描边在真机通过（含 125%/150% DPI）。

## 3. v1 之后（主题，不承诺顺序）

- **1.x 插件运行时**：剪藏、Git、PDF 批注、主题包按需出现。
- **1.x 迁移与互通**：Obsidian / Evernote 导入器；wikilink 批量转换。
- **1.x 同步指南**：Syncthing / Git 的官方工作流文档（仍是文件层方案）。
- **1.x 写入协调**：单实例锁/跨进程写锁按插件与多窗口需求推进；平台原子交换只在真实竞态出现时评估；文件仍是唯一真相（ADR-0003）。
- **1.x 审计归档**：S5 落盘后的保留、检索与插件 actor 归因；审计不写入 vault。
- **2.0 方向评审**：移动端轻壳、AI（本地或自带 key）——须重读 [vision.md](vision.md) 再决定是否值得。
- **不做**：协作、云服务、发布平台。

## 4. 节奏与复盘

- 每月一次复盘：对照里程碑调整规模估算；记录超支原因。
- 每个里程碑结束写一篇 dogfood 日志：真实使用中发现的问题优先于新功能。
- 新需求进入"缺口表"（[architecture.md](architecture.md) §7），而不是当前里程碑。
