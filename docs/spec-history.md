---
kind: record
owner: skahanium
review_when: 契约版本登记时（每版本一行，ADR-0056）
---

# spec 变更记录

本文回答：spec 每一版改了什么（日期 / 版本 / 摘要）。
本文不回答：契约条款本身（见 [spec.md](spec.md)）；详细理由链（见 [decisions.md](decisions.md) 与 git 提交信息）。

> 每版本一行（[ADR-0056](decisions.md)）：只记「哪一版改了什么」。详细理由链在 ADR 或 git 提交信息里。
> 补丁沿用 v0.9.1 先例不升 spec 版本号时，归入当时生效的 spec 版本行。

| 日期 | 版本 | 变更 |
|---|---|---|
| 2026-11-24 | v0.1 | 初始冻结：数据模型、方言、技术架构、设计语言、范围 |
| 2026-11-24 | v0.2 | 拆分为文档体系；新增不变量、身份生命周期表、命令契约、失效状态、导出契约、兼容性、性能测量方法 |
| 2026-11-24 | v0.3 | 插件接缝：I9 写入闸门、保留命名空间、围栏渲染器、命令公共/内部分层 |
| 2026-11-24 | v0.4 | 平台底线与跨平台路径规范；脚注范围冻结；导出改为 Typst（PDF）+ Pandoc（docx） |
| 2026-11-24 | v0.5 | 审查补洞：写入/撤销/外部修改契约、DSL 细化、看板 group、导出映射列、版本与分发 |
| 2026-11-25 | v0.6 | 复审补洞：块引用跨文档导出降级、章节编号细则、ID 字面量转义、版本单一来源 |
| 2026-11-25 | v0.7 | 命令可见性口径、事件契约、块类型与地址措辞、frontmatter 定界、行尾与 BOM 规则 |
| 2026-11-26 | v0.8 | 写入协调边界：I9 乐观并发、单写者/原子交换为强化、排除数据库取代文件真相 |
| 2026-11-26 | v0.9 | 外部删除/移动失效契约；内部宿主 UI 命令；性能口径固定 |
| 2026-11-27 | v0.10 | 性能预算改双层：硬门槛 + 目标线；回归 >10% 仅适用硬门槛 |
| 2026-11-27 | v0.11 | 偏好/分界：一切偏好应用级；`types`/`dialect`/`plugins.enabled` 分界 |
| 2026-11-27 | v0.12 | 文件清单只读边界；主题化契约；M2 设置分层与 M4 扩展 |
| 2026-11-27 | v0.13 | 块 ID 落点：文本块行尾、非文本块 trailer；trailer 不进入正文/搜索 |
| 2026-11-28 | v0.14 | R1 身份收口：Setext 标题 ID 落点；块分隔与合并的 Enter/Backspace 语义 |
| 2026-11-29 | v0.15 | Phase A 收口：ID 分隔允许空白；trailer 精确为行首 `^id`；`[[` 瞬态剥离 |
| 2026-11-29 | v0.16 | Phase B/C 收口：冻结冲突重分配、Enter 有选区替换为块分隔、IME 宽限期 |
| 2026-11-30 | v0.17 | 缺失附件占位 + 路径；链接路径逃逸不跳转 |
| 2026-11-30 | v0.18 | 文档标签契约、`+` 走 `doc.create`、侧栏/面板开关与打开 vault 入口 |
| 2026-11-30 | v0.19 | titlebar overlay 与红绿灯同层、文件树工具条、`folder.create`、`FileEntry.mtime_ms` |
| 2026-11-30 | v0.20 | 视觉/交互精修：顶栏 38px、24px 命中区、窄屏与左右栏调宽记忆 |
| 2026-11-30 | v0.21 | 地基收口：NFC 身份键、symlink 不跟随、链接路径编码、写入保留 mode/ACL/xattr |
| 2026-11-30 | v0.22 | 自检补丁：原子写不复制旧 mtime；保存后 mtime 必须推进 |
| 2026-11-30 | v0.23 | M1b 改链语义（部分失败/幂等/crash 残留）、`doc.rename`/`doc.move` 成功 + `partial` |
| 2026-12-01 | v0.24 | `types_get` 增 `property_order`；属性面板按声明顺序展示 |
| 2026-12-01 | v0.25 | 搜索匹配口径 ASCII 大小写不敏感、`limit` 上限 50、全量命中标记 |
| 2026-12-01 | v0.26 | DSL 保留字段增 `backlinks`/`backlinks_count`；无 `sort` 默认 path 升序 |
| 2026-12-02 | v0.27 | DSL 最小集/全量分层；`title` 取值；`path/created/modified` 不可写 |
| 2026-12-03 | v0.28 | `.iris/view_state.json` schema、列宽 60–800 钳制、坏文件回默认 |
| 2026-12-03 | v0.29 | M2 S0–S3 自检修复：字段名语法、空串语义、查询错误/警告分级 |
| 2026-12-03 | v0.30 | M2 S4 交付：DSL v0.5 全量落地（布尔/括号/集合算子/列表 literal） |
| 2026-12-04 | v0.31 | 行字段投影补 `group`；新视图键 `row_type` 与 `view.addRow` 语义 |
| 2026-12-04 | v0.32 | frontmatter `note_ref` 入链；callout 封闭清单；图/表/章三线独立计数 |
| 2026-12-04 | v0.33 | M3 S1 澄清：H1–H3 默认全部计数；图/表计数前提写死；标题 canonical |
| 2026-12-04 | v0.34 | M3 S2 导出映射：显示编号写入产物；锚点与内链由解析层给出 |
| 2026-12-05 | v0.35 | M3 自检修复：导出读取边界、图片预物化、脚注重复引用同号不重复 |
| 2026-12-05 | v0.36 | M3 自检二轮：标题块与文档元数据、引用式图片物化、dialect 解析失败 fail-closed |
| 2026-12-05 | v0.37 | §3.5 新增紧凑档（≤520px 左栏自动收起、工具条换行、状态栏隐藏库名） |
| 2026-12-05 | v0.38 | M3 S5 表格组件语义：HTML table 子集口径、span、空 `<tr>`、结构损坏 |
| 2026-12-06 | v0.39 | 脚注定义块折叠为「注 N」徽记；装饰层渲染状态三态 |
| 2026-12-06 | v0.40 | 补 v0.39 正文缺失条款；表格组件细则订正 |
| 2026-12-06 | v0.41 | M3b 视觉契约重写：语义色、三层墨、选中语言、主题取值三值、光标与当前行 |
| 2026-12-07 | v0.42 | v0.6.2 Windows 顶栏自绘（双形态顶栏） |
| 2026-12-07 | v0.43 | §3.1 标记显隐口径：标记清单、严格 overlap 判据、源码模式与 `preserveRaw` |
| 2026-12-08 | v0.44 | M3c 收口：覆盖标记补 `~~`/任务列表/自动链接尖括号；实体解码显示；`--text-marker` 专用 |
| 2026-12-08 | v0.45 | M3d 偏好与呈现开关：章节编号默认关等应用级偏好 |
| 2026-12-08 | v0.46 | M3e 设计兑现：外壳内部无 1px 结构线、三层「面」、字体栈、选中语言 |
| 2026-12-09 | v0.47 | M3f 区域结构线：面差为 0 的相邻区域用 1px 结构线；区域线必须与相邻面直接相邻 |
| 2026-12-10 | v0.48 | M4 设计语言修订：三层「面」、设置面板扩项、字体栈、壳色/面差判据 |
| 2026-12-13 | v0.49 | M5 语法体系地基：I10–I14、构造表 `id` 列、语法注册表与 IR 契约 |
| 2026-12-13 | v0.50 | M5.5 批次（v0.12.0–v0.12.21）：IR 单入口、块分隔、双侧语料、A 类清零、门禁重构（ADR-0054–0057）。2026-12-20 文档治理：§1–§5 一句一事重写、去行内版本注释、硬条款补反例，条款与数值不变；M4「20k 视图查询转硬门槛」括注删除，改由 debt G25 登记 |
| 2026-12-20 | v0.51 | M6-1 解析次数与生产环：§4.1 新增「单文档解析次数不超过 1」硬门槛；architecture §4 补四条管线入口与单向依赖。M6-3 GFM 符合度：§2.7.1 补已知差异、§2.7.2 围栏 info 匹配口径（mermaid 前缀、iris 全等） |
| 2026-12-21 | v0.52 | M6-7 长任务取消与超时：§3.2 新增「长任务命令的取消与超时」条款与反例（`runId` 关联、`command_cancel` 只取消自己发起的运行、终态 `CANCELLED` / `TIMED_OUT`、已过提交点返回 `accepted: false`、不留半截产物、不改动既有索引）。M6-8 插件条款域：新增 [plugins.md](plugins.md) 承载插件的身份与 manifest、启用与授权、能力网关、数据位置、命令、UI、运行时与安全模式条款（每条配反例）；§2.5 补 `plugins.enabled` 写回例外与 `plugins/` 扫描排除，§3.2 补插件条款指针。M6-8 复核（v0.13.3，条款不变、写明口径）：plugins.md §4 写明文档命令不得作用于 `plugins/`、目录名不分大小写；§5 写命令的前置条件按「改写 / 删除带 `expectedHash`、创建类 must-not-exist」写明。M6-8 复核后续（v0.13.3，条款不变、写明口径）：`doc.save` 升为公共命令（条件写带 `expectedHash`，`when` 为 HasVault）；`view.addRow` 读视图笔记再建行，要求 `fs-read` + `fs-write`；`CommandDescriptor.origin` 标明来源（host / plugin），插件命令不进 ⌘K（`command_list` 仍含它们）；插件长任务与宿主共用 `RunRegistry`（`runId` 可经 `command_cancel` 取消）；激活接线落地（开库与启停触发激活 / 停用），安全模式的启动标志 `--safe-mode` 落地。M6-8E 文件网关（v0.13.3）：plugins.md §3 新增「方法面」条款（`fs.*` / `ext.*` / `data.*` / `cache.*` 的方法名、各自能力、路径与值口径、写前提与错误口径），§4 写明 `file_list` / `fs.list` 不含顶层 `plugins/`，§10 补已落地段；复核补口径（条款不变、写明边界）：`fs.list` 的 `folder` 与 `file_list` 逐字同口径（省略 = 全库含子目录、`""` = 根层），ext 候选文本落盘前须按 `ext.get` 的同一套解析无损读回（无法原样读回的值 `INVALID_PROPERTY` 且不写盘），目标键重复出现与 unsupported 同为 `INVALID_FRONTMATTER`，commands.md 的 `file_list` 行同步登记不含顶层 `plugins/`。M6-8F 网络与 secure-storage 网关（v0.13.3）：plugins.md §1 manifest 新增 `networkAllow` 字段（精确域名上限；非空但未声明 `network` 权限即整插件拒绝，声明 `network` 而白名单为空则无任何可访问域名），§3 方法面新增 `net.fetch` 与 `secrets.get|set|delete|list` 五条并写明 network 的可执行口径（仅 https 与 443、仅 HTTP/1.1、无代理 / 压缩 / cookie、DNS 一次解析全量校验并钉住地址、重定向逐跳复检 ≤5 跳、地址策略与各项上限）与 secure-storage 口径（值只存 OS keychain、按 vault + plugin 隔离、无文件回退、键名索引不含值、停用不清密钥），§3 新增「网关错误码」条款，§9 的 R5 具名豁免清单指向 ADR-0062 |。M6-8G 声明式 UI 与事件（v0.13.3，契约先行补条款）：plugins.md §1 补声明字段形状（`renderers[]` 五字段、`slots[]` 的 `label` / `icon`，`requires` 必须 ⊆ `permissions` 且含 `editor:decorate`，`slots[]` 非空须有 `ui:slot`），§6 新增声明式树 schema 与上限（17 个 tag 白名单、属性白名单与 `colspan`/`rowspan` 1–16、深度 ≤8 / 节点 ≤512 / 单文本 ≤8 KiB / 整树 JSON ≤256 KiB / 每节点属性 ≤4 / 单属性值 ≤256 B / 子节点 ≤64，超限不截断）、渲染器调用面 `plugin_render`（现场准入 + `requires` 全部授权 + `render` 方法 3 s + 每插件并发 ≤2 + `RENDER_TREE_INVALID` / `RENDER_TOO_LARGE` / `RENDER_TIMEOUT` / `RENDER_ERROR` / `RENDER_BUSY` / `RENDER_UNAVAILABLE`）、插槽贡献 `{contributionId, slot, label, icon?}` 与 `plugin_slot_activate`（5 s，同插槽按 `pluginId` 再 `contributionId` 升序，点击不写 vault，错误码 `SLOT_ACTIVATE_TIMEOUT` / `SLOT_ACTIVATE_ERROR` / `SLOT_UNAVAILABLE`）、事件投递语义（按事件名合并「最新 + 合并计数」、邮箱上限 = 已订阅事件名数、入队不执行插件代码、停用清空不重放）与 `iris.on(eventName, handler)`（须 manifest 声明、`{name, payload, coalesced}`、单次 1 s 期限、抛错 / 超时只计数），§7 的 `iris` 全局补 `iris.on`，§10 补已落地段；commands.md 只读 IPC 表新增 `plugin_render` / `plugin_slot_activate` 并扩 `plugin_admission` 为带声明快照。M6-9 测量装置（v0.13.4，条款不变、只订正载体事实）：§4.1「发布门外人工验收」改为 GUI 三项与帧预算由 `xtask perf --gui` 手动驱动并留档（opt-in、不进发布门、不进 CI、仍无自动门），预算与口径数值不变。v0.13.4 之后（main 直提，文档订正）：§4.1 三处载体事实订正——「release 口径」改为 `xtask perf` 内部以 release 跑、自身不接受 `--release`；behavior 层清单删去已并入 `pnpm test` 的 blockIds 800 块墙钟；「回归规则」改为硬门槛回归 >10% 由人工对比证据判定（`--compare` 只记录 `drift_over_10pct`、不判失败），自动阻断无实现（debt G27）；`.iris/` 索引体积的 WAL 残余改引 debt C49。预算、阈值与口径数值不变。 |
| 2026-12-26 | v0.53 | M6-11 插件 API 冻结：§3.2 的 semver 起点由「首次对外发布」改为「自 v0.14.0 起，仅插件 API 面」（插件可达的公共命令、`iris.call` 方法面、事件、权限清单、manifest 字段、渲染树形状、`apiVersion` 语义；冻结清单见 plugins.md §11）；其余面仍按 0.x 惯例。不新增数据模型条款。 |
| 2026-12-26 | v0.54 | Markdown 语法与排版体系系统整治（v0.15.0，ADR-0066–0068）：§2.7.1 段内单换行导出保留真实换行、自动链接边界（前缀仅小写 `http://` / `https://` / `www.`，域名至少两段且末两段不得含 `_`）与 embed 排除、任务列表可点击；§2.8 EXPORT_READER 换代（`-autolink_bare_uris`、`+hard_line_breaks`，裸链由 IR 窄重写、列表打断按 IR 校正）；§3.1 Enter/Shift+Enter、`editor.normalizeParagraphs`、Backspace/空行、范围选区不展开标记、粘贴与任务勾选（`commands.md` 登记计划中命令 `editor.normalizeParagraphs` / `doc.saveAsset`）；§3.5 全块级块底距 0.75em、跨选不展开折叠空行；§2.4/§2.7.2/§4.2 快照 CJK、IR 结构投影与消费面、FTS 软换行归一；§1 I10 口径澄清（注册表为构造定义唯一来源、双侧共享语料对拍同一 IR）。 |
| 2026-12-27 | v0.55 | v0.15.0 阶段 2（换行、块分隔、跨选与排版重塑）落地时的条款订正（ADR-0066 修正）：§3.5「块分隔」把折叠范围由「仅顶层块之间」扩为「块之间的分隔空行」——容器（引用块 / 列表项，含 loose list）内部的分隔行（只剩引用前缀的行与项间空行）同样折叠，容器内段距因此等于块底距 0.75em、不叠加整行行高；代码块 / 表格 / HTML 块 / 公式块 / mermaid / 插件围栏内部的空行仍不折叠（是内容）。§3.1「范围选区不展开沿途标记」与 §3.5「列表」条在实现层补齐口径：拖拽进行中一律不展开，拖拽结束后仅当整个选区完整落在单个行内结构区间内（含端点）才按需展开；列表标记列对非空选区不撤回。 |
| 2026-12-27 | v0.56 | v0.15.0 阶段 3（粘贴与任务勾选）落地时的说明性订正（语义不变）：§3.1 删去 `doc.saveAsset` 的「计划中，v0.15.0」标注（已在 `commands.md` 注册为内部命令，`when` = HasDoc）；粘贴与任务勾选按原口径实现——HTML 清洗为 CommonMark / GFM（丢弃脚本 / 样式 / 属性，链接仅安全协议）、图片经写入闸门原子落盘 `assets/` 后插入标准链接（失败显式提示且不插入坏链接）、复选框点击原地切换并进入撤销栈与自动保存。 |
| 2026-12-27 | v0.57 | v0.15.0 阶段 4（单轨化与门禁收口）落地时的契约订正：§2.7.2 明文清理悬空 allowlist 承诺（除 §2.7.1 明文已知差异外逐字段精确相等，不设 allowlist），补「语料与冻结断言」条款（30+ 中文边界语料覆盖清单、`diagnostics` 纳入双侧对拍、`tests/frozen/zh-boundary.json` 不受 `IRIS_UPDATE_*` 覆盖）；§2.8 补「导出门禁」条款（filter → 真实 Pandoc 3.14 → Typst / docx 实际产物断言）。 |
| 2026-12-29 | v0.58 | v0.15.2 步骤 01（新建视图 / 新建行的反馈）落地时的条款订正：§3.2「视图分区」的「新建视图」入口在无选中文件夹时不再禁用，改为点击弹出落点选择（列出库内现有文件夹，选完在所选目录创建），并补反例「未选文件夹时入口禁用且点击无任何反馈」；[commands.md](commands.md) 的 `view.create` 入口条同步。「新建行」在缺 `folder` / `row_type` 时仍按 ADR-0015 保持禁用，口径不变。 |
| 2026-12-29 | v0.59 | v0.15.2 步骤 03（解析失败提示 / debt C51）落地时的条款订正：§2.6 新增「被排除的笔记必须在视图内可见」——`view_query` 返回因解析失败而未入集的笔记数（`excluded_parse_errors`），视图须在顶部提示该计数并给出查看解析错误的入口，计数为 0 时不得显示提示条，并补反例「笔记解析失败被排除出行集，视图内没有任何提示」；[commands.md](commands.md) 的 `view_query` 返回结构同步加该字段并写明口径（`documents.parse_status = 'error'`，与 `index_errors` 同谓词同源；全库口径，不做视图内收窄）。「frontmatter 无法解析的笔记不进行集」这条口径不变。 |
| 2026-12-29 | v0.60 | v0.15.2 步骤 05（新建视图模板）落地时的说明性订正：§2.6 新增「新建视图的模板正文是说明性内容」——`view.create` 写出的笔记仍是 `type: view` frontmatter + 唯一一个 `iris` 块（磁盘形态不变，空 `iris` 块仍合法），块内给示例查询（须带 `limit` 或窄 `columns`，不得新建即全库扫描），块后给一句「改查询」的引导（渲染为视图说明），并补反例「模板只写 `columns: [title]` 的空壳」；[commands.md](commands.md) 的 `view.create` 返回与语义同步。命令的参数与错误码不变。 |
