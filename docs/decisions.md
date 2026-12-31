---
kind: record
owner: skahanium
review_when: 新增决策、决策被取代或重估触发条件成立时
---

# 决策记录（ADR）

> 本文回答：哪些假设被推翻过、决定了什么、依据的现行文本在哪、什么条件下重估。
> 本文不回答：现行契约条款（见 [spec.md](spec.md)、[architecture.md](architecture.md)）；技术债（见 [debt.md](debt.md)）。

## 读法与状态

- 每条 ADR 是一个自足单元：**决定 / 现行文本 / 重估触发 / 状态**（可选第五行 **修正**：只追加，不改写原决定）。决定只给结论，推理链在 git 历史（`git show <tag>:docs/decisions.md`）。
- 状态只有四种：`接受`（决定仍有效）· `已兑现`（已落进现行文本，条目只作溯源）· `已被取代`（必须写 `取代：ADR-xxxx`）· `撤回`（决定被撤销且无替代）。
- `重估触发` 写可观测的条件与最近一次判定；条件成立即重估该条，不静默沿用。
- 编号是永久锚点：合并 / 移出时在下方索引声明（**已折叠** 或 **已删除**）；**只有零引用的编号才删除**。
- 流程 / 版本纪律的现行文本在 [AGENTS.md](../AGENTS.md)，不在此处复述。历史上「决定」为空的 6 条（ADR-0037、0042–0044、0047、0048）已按现行契约补写。补写依据见提交 `96a143f`。

## 索引

- 编号 0001–0070。**已删除**（零引用，编号在此声明，不再出现在正文）：ADR-0013、ADR-0019、ADR-0024、ADR-0031。`doc-check:ignore`（D3 对已声明断号的豁免）
- **合并**：ADR-0008 → ADR-0006；ADR-0011 → ADR-0007；ADR-0025、ADR-0035 → ADR-0021。
- **流程类已被取代**（现行文本在 [AGENTS.md](../AGENTS.md)）：ADR-0032、ADR-0034 → ADR-0054。
- **并入契约文本**：ADR-0002 → [architecture.md](architecture.md) §5；ADR-0004 → [spec.md](spec.md) §2.3；ADR-0005 → [spec.md](spec.md) §2.9；ADR-0010 → [architecture.md](architecture.md) §5。
- **版本收口记录**（已兑现，细节在 git 历史）：ADR-0023、ADR-0028、ADR-0042、ADR-0047。
- **已折叠**（内容已被上面三行完整覆盖，正文不再保留条目；编号仍是有效锚点）：ADR-0008、ADR-0011、ADR-0023、ADR-0025、ADR-0028、ADR-0032、ADR-0035、ADR-0042、ADR-0047。
### ADR-0001 · 放弃 UOS 20 arm64 与 Linux 承诺
- 决定：只做 macOS + Windows：macOS 是 v1 门槛，Windows 是 v1.1 门槛；Linux / UOS 只列为社区方向，不作承诺。
- 现行文本：[platforms.md](platforms.md) §1；[AGENTS.md](../AGENTS.md) 铁律 7
- 重估触发：出现信创用户需求，且有人愿承担 Linux 维护（未触发）
- 状态：接受
- 修正：原写「macOS 是 v1 门槛，Windows 是 v1.1 门槛」，已被 ADR-0053 取代（发布门槛未立项、不绑定版本号）；平台范围部分仍有效。
### ADR-0002 · PDF 导出改用 Typst，删除 LaTeX/TeX
- 决定：已并入契约文本：Typst 是唯一 PDF 后端，docx 仍走 Pandoc，不提供 LaTeX / TeX 导出。
- 现行文本：[architecture.md](architecture.md) §5 导出 · PDF
- 重估触发：见 [architecture.md](architecture.md) §5「重估触发」列
- 状态：已兑现
### ADR-0003 · 文件仍是唯一真相，事务型存储只用于写入协调
- 决定：文件是唯一真相：拒绝把正文迁入 SQLite 事务型存储；用乐观并发 + 写入闸门（`actor` + `expectedHash`）协调写入，必要时再加单实例锁或平台原子交换。rename → 改链的崩溃残留不引入 journal（不可再生），悬空链接如实呈现。
- 现行文本：[spec.md](spec.md) §1 I1/I2；§2.1
- 重估触发：插件运行时落地；多窗口 / 多 vault；共享 vault 出现真实竞态报告（未触发）
- 状态：接受
### ADR-0004 · R1 回退预案不启用
- 决定：R1 回退预案（段落级 ID 全域）不启用，块级身份是唯一模型；后续 ID 问题在现行模型内修复。
- 现行文本：[spec.md](spec.md) §2.3；[architecture.md](architecture.md) §9 R1
- 重估触发：系统性 ID 错配且共享语料 + 仲裁修复无法收敛（未触发）
- 状态：已兑现
### ADR-0005 · 路径身份用 NFC，磁盘原形只用于 IO
- 决定：路径以 NFC 比较与索引，读写使用磁盘原形；同一 NFC 键对应多个文件时相关链接悬空并记录扫描警告，禁止静默选一行；扫描 / 索引 / 监听 / 读写一律不跟随符号链接。
- 现行文本：[spec.md](spec.md) §2.9
- 重估触发：必须支持符号链接别名；平台归一化行为改变（未触发）
- 状态：已兑现
### ADR-0006 · 原子写保留权限位与元数据：mode 保留、ACL/xattr 尽力、不复制时间戳
- 决定：原子写必须保留 Unix mode（临时文件设相同 mode，失败则保存失败）；macOS 用 `copyfile` 尽力复制 ACL / xattr，失败只记警告。只复制 `COPYFILE_ACL | COPYFILE_XATTR`，不复制旧时间戳（新文件 mtime 由本次写入产生）。非 Unix 平台不承诺 ACL / xattr。
- 现行文本：[spec.md](spec.md) §2.9「写入元数据」「写入时间戳」
- 重估触发：Windows 发布前需 ACL 承诺；元数据丢失报告（未触发）
- 状态：接受
### ADR-0007 · 插件 caller/capability：参数校验与写入范围先收口，鉴权契约延后
- 决定：先收口能机械判定的部分：可选参数类型错误一律 `INVALID_PARAMS`；`doc.save` / `doc.create` / `block.freeze` / `doc.reload` 共用文档路径闸门；`link.insert` 目标歧义返回悬空。插件调用方与能力契约只冻结轮廓（宿主 / 插件两类调用方、按命令可见性分栏的能力、委托写入归因），不实现；运行时落地时再冻结鉴权。
- 现行文本：[commands.md](commands.md)「约定」；[spec.md](spec.md) §2.5、§2.9
- 重估触发：插件运行时开工；出现非宿主调用者；多窗口（未触发）
- 状态：接受
### ADR-0009 · 类型注册表：`iris.yaml` 是身份来源，`label` 入契约
- 决定：`iris.yaml` 是类型注册表的唯一身份来源（`key: <type>` 或 `{type,label?,options?}`）；`label` 是界面显示名唯一来源，缺失回退键名；未知键保留不删。malformed 时 vault 照常打开、`types_get` 返回 `INVALID_REGISTRY`、类型化写入禁用并告警。
- 现行文本：[spec.md](spec.md) §2.5
- 重估触发：需要跨 vault 共享 / 继承注册表；需要注册表编辑 UI（未触发）
- 状态：已兑现
### ADR-0010 · FTS5 与文件真相：块行存储、标题走 documents、短查询回退
- 决定：全文索引按块一行；标题走 `documents.title` 单独匹配；frontmatter 与语法标记不入索引，代码内容入索引；短查询（1–2 个 Unicode 标量）走 `LIKE` 回退并标 `short_query`；索引是可丢弃的派生表。
- 现行文本：[architecture.md](architecture.md) §5 全文检索；[spec.md](spec.md) §4.2 检索口径
- 重估触发：20k 索引体积破 ×3 且裁字段无效；短查询 20k 不可接受；出现正则 / 模糊 / 语义搜索需求（未触发）
- 状态：已兑现
### ADR-0012 · 反向链接关联查询：扩展保留字段，不做图查询 DSL
- 决定：保留字段集增补 `backlinks`（来源路径列表）与 `backlinks_count`（数量），数据源是既有 links 索引；既有算子直接适用，`sort: backlinks_count desc` 可表达高被引。不引入图查询 DSL。
- 现行文本：[spec.md](spec.md) §2.6
- 重估触发：多跳关联 / 图遍历需求（未触发）
- 状态：接受
### ADR-0014 · 视图本地状态落 `.iris/view_state.json`
- 决定：视图的列宽 / 排序 / 折叠是本地状态，落 `.iris/view_state.json`（键为视图路径）；可丢弃，删 `.iris/` 回默认，不写 vault、不写视图笔记。
- 现行文本：[spec.md](spec.md) §2.6「视图本地状态」
- 重估触发：跨 vault 共享视图状态（未触发）
- 状态：接受
### ADR-0015 · 视图行字段投影含 `group`，行创建引入 `row_type`
- 决定：视图行字段投影键集含 `group`；新增视图键 `row_type`（缺省从 `where` 的 `type =` 唯一候选推导，推导不出返回 `INVALID_PARAMS`，不得创建类型未注册的行）；`view.addRow` 返回 `visible`。
- 现行文本：[spec.md](spec.md) §2.6
- 重估触发：一视图混合多行类型；多看板分组字段（未触发）
- 状态：接受
### ADR-0016 · 导出过滤器：内核预处理 + 自有过滤器，不引入 pandoc-crossref
- 决定：导出语义在内核一次定义：内核预处理 + 自有过滤器完成锚点、剥离、展开、callout 与交叉引用映射，编号取解析层计数；Pandoc 只做格式转换。不引入 pandoc-crossref。
- 现行文本：[spec.md](spec.md) §2.8；[architecture.md](architecture.md) §2 导出
- 重估触发：期刊模板记法；必须用 Lua filter（未触发）
- 状态：接受
### ADR-0017 · 表格组件（R3）保底触发口径
- 决定：表格组件（R3）的保底触发是客观失败判据：合并 / 拆分往返丢数据、IME 组合输入破坏表结构或丢字、表格内撤销污染正文、升格 / 降格违反「合并不丢」。命中任一即退回保底（只读渲染 + 源码编辑，导出保真不受影响）。
- 现行文本：[spec.md](spec.md) §2.7「表格升格/降格」
- 重估触发：长文表格频率超预期；CM6 表格成熟方案（未触发）
- 状态：接受
### ADR-0018 · 视图/看板导出呈现：退化形态，行集不静态渲染
- 决定：视图 / 看板导出取退化形态：说明文字照常，`iris` 查询块导出为代码块，行集不静态渲染（行集是可重建的派生数据）。
- 现行文本：[spec.md](spec.md) §2.8「视图笔记导出」
- 重估触发：报告需要贴视图结果（未触发）
- 状态：接受
### ADR-0020 · 导出引擎留在 iris-core，typst 依赖由 `export-pdf` 特性门控
- 决定：导出引擎留在 iris-core，typst 依赖由 `export-pdf` 特性门控（默认开）；完整拆 crate 后移。
- 现行文本：[commands.md](commands.md) `export.pdf` 说明；[architecture.md](architecture.md) §5 导出 · PDF
- 重估触发：编译时间 / 体积瓶颈；需要独立发布无导出版内核（未触发）
- 状态：接受
### ADR-0021 · 视觉契约演进节奏：契约层先行（v0.6.0），实现层后收（M4）
- 决定：视觉契约按「契约层 → 实现层」两段推进：先在 spec §3.5 改契约（v0.6.0），再在后续版本做实现收口；为已定位的 <520px 横向溢出开一次 spec-first 例外，先补紧凑档条款再实现。0.10.x 只修「契约已写、实现未达标」项，设计语言修订统一推后。
- 现行文本：[spec.md](spec.md) §3.5「响应式分档」
- 重估触发：真实用户报告 <520px 仍有可用性问题；需要新增响应式档位（如 <400px）（未触发）
- 状态：已兑现
### ADR-0022 · 插图显示走 Tauri asset 协议，scope 按附件目录动态放行
- 决定：插图走 Tauri asset 协议：静态 scope 为空，`asset_url` 在返回路径前只把该附件所在目录加入运行时 scope（递归）；路径先经 `resolve_read_target` 做 vault 边界与符号链接校验。
- 现行文本：[commands.md](commands.md) `asset_url`
- 重估触发：附件显示限单文件；Windows asset 行为不一致（未触发）
- 状态：接受
### ADR-0026 · Windows 顶栏自绘：应用 chrome 拥有顶边
- 决定：Windows 自绘标题栏（`decorations: false`）：应用 chrome 拥有顶边，窗口控制按钮画进顶栏；去掉原生菜单栏，打开文件夹入口并入顶栏。缩放与最大化复用 tao 能力，不做 Snap Layout。平台判据用 `app.about` 的 `platform`，不用 userAgent。
- 现行文本：[spec.md](spec.md) §3.2「窗口顶栏」；[platforms.md](platforms.md) §2
- 重估触发：Windows 真机 8 向缩放 / 最大化异常（未触发）
- 状态：接受
### ADR-0027 · 语法标记显隐与 Markdown 语法体系从 M4 拆出：新建 v0.7.0（M3c），契约先行
- 决定：把「语法标记显隐与 Markdown 语法体系」从 M4 拆出为 v0.7.0（M3c），契约先行：先 ADR 与 spec 条款，再实现。只把 `@lezer/markdown` 提为直接依赖并锁版本，不引 `@codemirror/language-data`。
- 现行文本：[spec.md](spec.md) §3.1、§2.7.1
- 重估触发：spec §3.1 / §3.5 条款在实现中不可实现；用户报告语法呈现问题（未触发）
- 状态：已兑现
### ADR-0029 · v0.8.0 章节编号改为应用级偏好（默认关）
- 决定：章节编号改为应用级偏好（默认关）：解析层继续计数，编辑器呈现与导出按同一偏好决定是否使用；导出新增可选参数 `numbering?: boolean`（缺省 false）。只作用于章编号线，图 / 表题注与交叉引用不受影响；不做 frontmatter 文档级覆盖。
- 现行文本：[spec.md](spec.md) §2.7「章节编号」、§2.8、§3.5
- 重估触发：需要整篇文档级章节编号开关；关闭态与 `{-}` 分歧（未触发）
- 状态：已兑现
### ADR-0030 · v0.9.0「砚」设计兑现：结构靠面不靠线、选中靠面不靠色、浮层拿回一级投影
- 决定：「砚」设计兑现：结构靠面不靠线（相邻面对比度 ≥1.2:1）、选中靠 `--raised` 面不靠朱砂、模态浮层拿回一级投影；朱砂只用于可跳转引用与当前块左槽线。第三档墨（`--muted`）只给图标与装饰。侧栏两窗格合并为单窗格递归树。
- 现行文本：[spec.md](spec.md) §3.5
- 重估触发：用户报告外壳零结构线在高密度视图失去结构感；需要第三种字体栈（未触发）
- 状态：已兑现
### ADR-0033 · 区域结构线：面差为 0 的相邻区域用 1px 线划分
- 决定：外壳内部只在面差为 0 的相邻区域之间画 1px 结构线（顶栏底边、状态栏顶边、侧栏右边、右栏左边、侧栏视图分区顶边），线一律用 `--hairline`；已有面差处不再加线。树内父子引导竖线画在 `.kids::before`。
- 现行文本：[spec.md](spec.md) §3.5「结构」
- 重估触发：决定为数据表格单开一类结构线（未触发）
- 状态：接受
- 修正：原写「树内父子引导竖线画在 `.kids::before`」，实现形态已改为 per-row 线段（spec §3.5）；本条决定只约束「面差为 0 的相邻区域之间画 1px 线」。
### ADR-0034 · v0.10.x 补丁口径：纸面层可感知判据 + 债台账 + 流程偏离
- 决定：并入 ADR-0032：v0.10.x 只修「契约已写、实现未达标」项；纸面层可感知判据（规则 22）与债台账按补丁交付。
- 现行文本：[ADR-0032](decisions.md)
- 重估触发：随 [ADR-0032](decisions.md)
- 状态：已被取代
- 取代：ADR-0054
### ADR-0036 · M4 设计语言修订：面差判据 / hover 极性 / 焦点环 / 壳色 / 数据表格结构线
- 决定：M4 设计语言修订：面差判据加 `paper↔raised`；hover 极性改压暗；焦点环改用 `--focus-color`（不派生自强调色）；壳色提亮；数据表格加列分隔线。
- 现行文本：[spec.md](spec.md) §3.5
- 重估触发：用户报告：压暗 hover 不够明显、第三层面在深色下失衡、数据表格列线在窄屏太密（未触发）
- 状态：接受
### ADR-0037 · M4 新能力面契约：删除笔记 / ⌘F / 视图空态 / editor.focusMode
- 决定：M4 新能力面：物理删除笔记（`doc.delete`，确认对话框）、⌘F 文档内查找、视图空态引导、`editor.focusMode` 命令。
- 现行文本：[spec.md](spec.md) §2.6、§3.2；[commands.md](commands.md)
- 重估触发：用户报告：删除需要撤销、⌘F 与 ⌘⇧F 语义分界混淆、视图空态引导入口不够醒目（未触发）
- 状态：接受
### ADR-0038 · 搜索与顶栏入口整合：三搜索面合一 / 顶栏右簇拆分 / 命令面板精简 / 文件行日期列撤销
- 决定：搜索入口整合：统一搜索浮层（文档区 + 内容区同屏）收编 ⌘P / ⌘⇧F / 侧栏筛选；侧栏留唯一搜索入口（假输入框）；顶栏右簇拆分，导出与命令面板移到编辑区右缘悬浮按钮列；命令面板精简；文件行日期列撤销。
- 现行文本：[spec.md](spec.md) §3.2；[commands.md](commands.md)
- 重估触发：用户报告：同屏两区结果互相挤压、怀念边输边筛树、命令面板砍项出现高频手发、文件行无日期影响「最近改了什么」的感知（未触发）
- 状态：接受
### ADR-0039 · 列表呈现与缩进：渲染显示符号 / 编号 + Tab / Shift+Tab + 行首全角空格输入辅助
- 决定：列表呈现与缩进：渲染视图以标记列呈现列表标记（无序 `•`、有序连续编号、任务复选框）；Tab / Shift+Tab 走列表缩进，非列表段落行首加减两个全角空格；行首块标记后的全角空格替换为半角空格作为输入辅助。不新增命令，磁盘形态与导出映射不变。
- 现行文本：[spec.md](spec.md) §3.1
- 重估触发：用户报告：全角空格输入辅助被抱怨、Tab 吞掉造成键盘可达性问题、需要中文序号列表、有序列表需要保留源序号（未触发）
- 状态：接受
### ADR-0040 · Wikilink 写入策略：保留原文，转换归迁移命令
- 决定：已闭合的 `[[wikilink]]` 保留原文，只剥未闭合补全触发符；读取识别与转换归迁移命令（[debt.md](debt.md) C34）。
- 现行文本：[spec.md](spec.md) §5
- 重估触发：迁移命令开工；用户要求立即读取 / 转换 wikilink（未触发）
- 状态：接受
### ADR-0041 · Math 块边界与 HTML 表导出门禁
- 决定：Math 块边界按「独占一个段落且整行仅一个 `$$x$$` 展示式也是 Math 块」；表题注按单行段落同口径收紧编辑器；HTML 表导出对子集外构造显式失败，不静默丢内容。
- 现行文本：[spec.md](spec.md) §2.7
- 重估触发：用户需要 `<caption>` 保真时扩展 HCell / 表模型；comrak math 行为升级时重跑语料（未触发）
- 状态：接受
### ADR-0043 · M5 语法体系地基：注册表 + 语法模型 + 双侧一致 + 门禁看守
- 决定：M5 语法体系地基：新增不变量 I10–I14；语法注册表（40 个构造 + 2 个结构构造）是构造识别与导出的唯一来源；`ParsedDoc` 增补 `syntax`（构造 span + 掩码 + 诊断，跨侧 UTF-16 坐标）；呈现层只读 IR；导出显式 `EXPORT_READER`；视图 / 属性接入注册表与只读 IPC `view_note_model`；符合度看守由双侧语料承担（外部 oracle 的降级见 ADR-0051）。
- 现行文本：[spec.md](spec.md) §1 I10–I14；§2.7.2
- 重估触发：IR 重建 3 万字 P95 > 8ms 或输入延迟硬门槛回归；lezer / comrak 大版本改变语法树形状且语料无法消化；需要行内全量 oracle 或第二套解析引擎（未触发）
- 状态：接受
### ADR-0044 · v0.12.0 收口修订：导出 reader 分工、frontmatter 导出策略与 I12 迁移期例外
- 决定：v0.12.0 收口修订：`EXPORT_READER` 加回 `+autolink_bare_uris`（reader 负责裸自动链接，过滤器只重写 `www.` 开头者并转义）；过滤器跳过被整块替换覆盖的 span；frontmatter 保持透传给 reader，解析出错时剥离该区间；I12 迁移期例外按「接入 IR 的版本」计；双侧语料只写 UTF-16 坐标。
- 现行文本：[spec.md](spec.md) §2.7.2、§2.8
- 重估触发：Pandoc 升级改变 `autolink_bare_uris` 边界口径（尤其 CJK 标点）；编辑器 `www.` 呈现与导出口径分叉；frontmatter 严格子集扩展到能覆盖坏 YAML（未触发）
- 状态：接受
- 修正（v0.15.0）：`EXPORT_READER` 换代——不再开启 `+autolink_bare_uris`（全部裸自动链接由过滤器按 IR 的 `autolink` span 窄重写）、启用 `+hard_line_breaks`；其余（frontmatter 透传、跳过整块替换 span、I12 与双侧坐标口径）不变（[ADR-0067](decisions.md)）。
### ADR-0045 · 块分隔的呈现：保留空行、渲染折叠（拒绝 Enter 单换行）
- 决定：块分隔保留 `\n\n`，渲染视图把顶层块间第一个空行折叠为零高；光标 / 选区进入、源码模式与 `preserveRaw` 时展开。空行可无限叠加，其余空行逐行可见。
- 现行文本：[spec.md](spec.md) §3.5「块分隔」
- 重估触发：用户要求导出保留段内手动断行；出现依赖空行可见 / 可点击的工作流；真机或视觉回归发现折叠造成光标 / 滚动异常（未触发）
- 状态：已兑现
- 修正（v0.15.0）：非空选区跨越折叠空行时不再展开（保持零高）；仅折叠光标意外落入该行、源码模式或 `preserveRaw` 展开。其余（保留 `\n\n`、首空行折叠、空行可叠加）不变（[ADR-0066](decisions.md)）。
### ADR-0046 · 开发环境钉版本 + AppleDouble 口径收口
- 决定：开发环境钉版本：`.nvmrc`（Node 26）、`.npmrc` 的 `engine-strict=true`、`package.json` 的 `packageManager: pnpm@12.26.0`，CI 读 `.nvmrc`。AppleDouble 防线：`.gitignore` 补 `._*` 与 `__MACOSX/`，`reconcile_prefix` 复用 `is_ignored_file_name`。
- 现行文本：[AGENTS.md](../AGENTS.md) 技术约定；[spec.md](spec.md) §2.2
- 重估触发：pnpm / Node 升级节奏加快导致 `packageManager` 频繁冲突；`__MACOSX` 目录在 `file_list` 中造成实际困扰（未触发）
- 状态：接受
### ADR-0048 · 编辑器 IR 单解析入口与 R7 换代
- 决定：新增唯一 TS IR 构建器 `editor/ir.ts`（只有它可调用原文解析入口）；R7 改为两条断言：旧装饰层白名单只减不增并在 v0.12.9 清零；除构建器外生产代码不得出现解析调用。I11 明确「唯一允许解析原文的是 IR 构建器，装饰层零 parse」。
- 现行文本：[spec.md](spec.md) §2.7.2 I11；[architecture.md](architecture.md) §7.2 R7
- 重估触发：TS IR 与 Rust 无法在语料上对齐；视觉回归无法解释；需要第二解析入口（未触发）
- 状态：接受
- 修正（v0.15.0）：R7 在解析入口之外增加消费面断言——除 `editor/ir.ts` 与 `editor/editorModel.ts` 外生产代码不得访问 `.tree`；I11 的现行口径见 spec §2.7.2「呈现只读」（[ADR-0068](decisions.md)）。
### ADR-0049 · 长任务执行与索引锁边界
- 决定：执行策略归 `CommandDescriptor`（`long_running`），`ipc.rs` 只按元数据分派；长任务不得进入 `&mut Session` 路径，改吃 `parts` 锁外执行；`rebuild` 按批释放 index 锁；`open_vault` 的索引对账移出 session 锁；写路径逐步改 parts。不拆 Session、不引连接池；S11 的完整异步 API + 超时 + 取消仍不承诺，`cancelable` 保持 false。
- 修正（v0.13.3 M6-7，只追加）：长任务的预算超时、取消令牌与 `runId` 已交付，六条长任务命令（`export.docx` / `export.pdf` / `export.typst` / `index.rebuild` / `index.verify` / `app.openVault`）`cancelable: true`；上段末句「超时 + 取消仍不承诺，`cancelable` 保持 false」不再有效。仍有效的是锁边界、`long_running` 分派与 `parts` 锁外执行；未兑现的是内核签名 async 化（留 M6-8）。
- 现行文本：[architecture.md](architecture.md) §2；§7.1 S11
- 重估触发：多窗口 / 插件 / 真实取消需求出现（**已触发**——M6-7 已按此交付）；锁测试证明批间一致性无法保持（未触发）
- 状态：接受
### ADR-0050 · GPU 利用边界：合成层卫生优先，WebGL/WebGPU 按场景引入
- 决定：GPU 利用分三层：P0 测量与基线；P1 合成层卫生（`contain` / `content-visibility` 精准使用、去 layout / paint 过渡、保持零全局 `will-change`）；P2 仅在真实业务立项时评估 WebGL / WebGPU。不做 WebGL/WebGPU 编辑器、不做着色器 / 弹跳动效、不做 `backdrop-filter` / vibrancy、不在发布版用 `--disable-gpu`。
- 现行文本：[architecture.md](architecture.md) §3「渲染 / GPU 边界」；[spec.md](spec.md) §4.1
- 重估触发：图谱 / 大图 / PDF 预览业务立项；真实 GPU 渲染收益被证明（未触发）
- 状态：接受
### ADR-0051 · GFM 外部符合度 oracle 降级为延后项
- 决定：GFM 外部符合度 oracle 降级为延后项：不伪造覆盖报告，现有固定夹具 + 注册表完备性门禁 + 双侧 IR 对拍继续承担看守。
- 现行文本：[spec.md](spec.md) §2.7.2；[debt.md](debt.md) A54
- 重估触发：出现第二维护者；出现 GFM 升级争议（lezer / comrak 行为差异无法由固定夹具判定）（未触发）
- 状态：接受
### ADR-0052 · 块分隔光标不落入 + 空白文档关闭即销毁
- 决定：块分隔行上的折叠光标由纯选择集事务守卫（`EditorState.transactionFilter`）推到行进方向的边界，不改文档；非空选区不动。空白文档关闭时，按「默认名 + 磁盘仅 ASCII 空白」销毁，复用 `doc.delete`。
- 现行文本：[spec.md](spec.md) §3.5「块分隔」；§3.2「关闭时销毁空白文档」
- 重估触发：需要把光标停在块分隔空行上；真机仍见两条竖线；用户反馈空白文档被误删（未触发）
- 状态：接受
### ADR-0053 · v1.0.0 与阶段序列解耦：发布门槛改为独立立项
- 决定：v1.0.0 / v1.1 是未立项的发布门槛，与阶段序列无推导关系；立项须另立 ADR 并独立验收。roadmap §2 的必要条件是非充分、非进度清单。文档不得把阶段进度绑定到 v1.0.0。
- 现行文本：[AGENTS.md](../AGENTS.md) 铁律 11；[roadmap.md](roadmap.md) §2
- 重估触发：用户决定立项 v1.0.0 / v1.1；出现对外分发硬需求（签名与公证、安装包分发、许可决定）；第二维护者加入需要 semver 承诺（未触发）
- 状态：接受
- 修正（v0.14.0）：**用户裁定长期不立项 v1.0.0 / v1.1**（2026-12-26）。M6-11 因此不走「v1.0.0 立项」前置，改为另立 ADR-0064 前置交付；0.x 序列继续建设。v1.0.0 / v1.1 仍为未立项的发布门槛，本次裁定不改变本条的其余内容。
### ADR-0054 · 门禁与证据机制重构：删载体、留判据
- 决定：门禁与证据机制重构：判据迁入 `crates/xtask`（唯一入口 `cargo run -p xtask -- <cmd>`），旧 shell / Python 脚本在双跑对拍后删除；门禁三层为 commit / behavior / release；删步数断言、步骤名快照、证据目录推导、历史路径白名单、负载守卫；保留 `--out` 证据写入、脏树守卫、SKIP fail-closed。
- 现行文本：[AGENTS.md](../AGENTS.md) 铁律 10；`crates/xtask`
- 重估触发：`crates/xtask` 行数超过它替代的脚本 + Python 行数；xtask 成为需频繁修改的业务逻辑（未触发）
- 状态：接受
### ADR-0055 · PDF 导出黄金口径：删除 pypdf 对拍，保留 Typst 源与 docx 黄金
- 决定：删除 pypdf 对拍与 `fixture.pdf.txt`，保留 Typst 源与 docx 两件黄金；PDF 的编译成功、非空与字体嵌入由导出流水线测试覆盖。铁律 8 同步修订：PDF 文本抽取不作为黄金判据。
- 现行文本：[AGENTS.md](../AGENTS.md) 铁律 8
- 重估触发：需要验证 PDF 版式（字体嵌入、分页、断行）的回归；PDF 文本内容出现用户可见错乱（未触发）
- 状态：接受
### ADR-0056 · spec §6 变更记录压缩为每版本一行
- 决定：spec §6 变更记录压为每版本一行（日期 / 版本 / 摘要，摘要不超过两句）；详细理由写进 ADR 或提交信息。维护规则 3 同步；版本级别判据不变。
- 现行文本：[spec-history.md](spec-history.md)；[docs/README.md](README.md) 维护规则 3
- 重估触发：spec-history.md 再次超过 30 行（未触发）
- 状态：接受
- 修正：变更记录已从 spec §6 迁出为独立记录类文档 docs/spec-history.md；「每版本一行」与「理由链在 ADR / 提交信息」的约束不变。
### ADR-0057 · GUI / E1 与 GUI 性能门禁的处置
- 决定：删除 GUI 性能脚本载体（`perf-gui.sh` / `perf-release-blackbox.sh` / `perf-headless.sh`），判据留在测试与 spec §4.1；不设 GUI 性能自动门，发布前显式人工验收。视觉回归保留 `scripts/visual-regression*.mjs` + 154 张基线，不进 CI，由 release 层调用。
- 现行文本：[spec.md](spec.md) §4.1；`scripts/visual-regression`
- 重估触发：出现可稳定在 CI runner 上复现的 GUI 性能判据（未触发）
- 状态：接受
- 修正：M6-9（v0.13.4）起 GUI 测量装置以 `xtask perf --gui` 回归——opt-in、不进发布门、不进 CI、仍无自动门；`perf-gui.sh` / `perf-release-blackbox.sh` / `perf-headless.sh` 等已删载体不恢复。决定本身（不设 GUI 性能自动门、发布前显式人工验收）不变；spec §4.1 的「不再有脚本载体」一句随之订正为「由 `xtask perf --gui` 手动驱动并留档」。
### ADR-0058 · M6 立项：十二阶段与依赖
- 决定：M6 立项为十二阶段，编号 M6-0 至 M6-11。依赖顺序：M6-1 是 M6-2、M6-3、M6-4、M6-5、M6-6、M6-9 的前置；M6-2 是 M6-7 的前置；M6-4 是 M6-5 的前置；M6-6 与 M6-7 是 M6-8 的前置；M6-8 与 v1.0.0 立项是 M6-11 的前置。版本级别：M6-1、M6-2、M6-3 与 M6-7、M6-8 为小版本（spec 实质修订）；M6-4、M6-5、M6-6、M6-9、M6-10 为补丁；M6-11 为大版本（判据含插件 API）。semver 口径：公共命令对插件开放但不承诺兼容，起点仍是首次对外发布（未立项）。不做：官方市场、签名与自动更新、插件 UI 框架、热重载、磁盘契约变更、新增公共命令。M6 收口不构成 v1.0.0 准入。
- 现行文本：[roadmap.md](roadmap.md) §1.2 与 §1.3；[architecture.md](architecture.md) §4、§7.1 与 §7.2；阶段规划 `docs/m6/README.md`（已按维护规则 8 删除，`git show 0915884:docs/m6/README.md` 检出）
- 重估触发：某一阶段超出提交上限两倍仍无法收口；M6-3 全部改为「声明不支持」使 v0.13.0 失去小版本判据；第三个真实插件需求早于 M6-8 出现；v1.0.0 立项（触发 M6-11）（未触发）
- 状态：接受
- 修正：M6-7、M6-8 各拆为子阶段（M6-7A–E、M6-8A–H），组级提交上限 6、8 作废，改为每子阶段不超过 3 次；前置链改为 M6-7A→…→M6-7E，M6-8A 前置 M6-7E；版本级别、v0.13.3 一次合入与 tag、契约归宿不变。阶段划分见 `docs/m6/README.md`（已按维护规则 8 删除，`git show 0915884:docs/m6/README.md` 检出）。
- 修正（v0.14.0）：M6-11 的前置由「M6-8 与 v1.0.0 立项」改为「M6-8 与另立决策的前置交付」（ADR-0064）；M6-11 的版本级别由「大版本（判据含插件 API）」改为**小版本**——本次是首次承诺兼容（新增承诺面），不是破坏性变更；冻结之后的破坏性插件 API 变更才按大版本判据。semver 口径由「不承诺兼容、起点是首次对外发布」改为「自 v0.14.0 起，仅插件 API 面按 semver」（ADR-0064）；重估触发里的「v1.0.0 立项（触发 M6-11）」随用户裁定失效。M6 十二阶段至此全部收口。
### ADR-0059 · 插件运行时选型与宿主 crate 边界
- 决定：插件运行时用 `rquickjs =0.15.0`，启用 `loader` 与 `parallel` 特性（版本与特性名已对 crates.io 核实，0.15.0 为当前最新稳定版）；每插件一线程一运行时，插件之间不共享运行时；插件宿主是根工作区 crate `iris-plugin-host`（`version.workspace = true`），`iris-core` 不依赖它、保持零网络与零 JS 运行时，`src-tauri` 对它的依赖在运行时落地（M6-8C）时引入；网络客户端依赖只允许出现在 `iris-plugin-host` 的能力网关内，`xtask boundaries` 的 R5 manifest 扫描覆盖 `crates/*/Cargo.toml` 全部成员，为 `iris-plugin-host` 开具名豁免的口径由本 ADR 记录、由 M6-8F 随依赖落地，`iris-core`、`src-tauri` 与外壳仍全检；M6-8 交付的是插件宿主侧的全异步与超时，内核 `Session` 签名 async 化不在 M6-8 范围（debt C46 余项保留）；不做 Node 兼容、原生插件、热重载、官方市场、签名与自动更新。
- 现行文本：[plugins.md](plugins.md) §7 与 §9；[architecture.md](architecture.md) §2、§7.1 与 §7.2；[AGENTS.md](../AGENTS.md) 铁律 2；[commands.md](commands.md) 插件命令节；延续 ADR-0007 的插件 caller / capability 轮廓与 ADR-0058 的 M6 立项口径
- 重估触发：rquickjs 0.15.0 的版本或 `loader` / `parallel` 特性名与实际不符；M6-8B 冻结鉴权模型时复核本 ADR 的能力网关口径；`iris-core` 出现对 `iris-plugin-host` 的依赖（未触发）
- 状态：接受
### ADR-0060 · M6-8 复核后续：来源字段、长任务登记、激活接线与安全模式启动标志
- 决定：`CommandDescriptor` 加 `origin`（`host` / `plugin`）显式标明来源，外壳据此把插件命令挡在 ⌘K 外而保留 `command_list`；`doc.save` 升为公共命令（`when` 为 HasVault，带 `expectedHash` 条件写）；`view.addRow` 读后写，要求 `fs-read` + `fs-write`；插件长任务与宿主共用 `RunRegistry`（`runId` 随事件发出、`command_cancel` 可取消，撤权 / 禁用 / 停用仍按插件取消）；激活接线落地（开库成功锁释放后按 `plugins.enabled` + 准入激活、启停触发激活 / 停用、切库先停用旧库实例、激活失败只告警）；安全模式先落启动标志 `--safe-mode` / `IRIS_SAFE_MODE=1`，不改写启用状态，设置页与其两个入口（「下次以安全模式启动」「立即卸载全部」）留 M6-8H。
- 现行文本：[commands.md](commands.md) 插件命令节；[plugins.md](plugins.md) §5、§8、§10；[architecture.md](architecture.md) §7.1、§7.2
- 重估触发：插件命令出现参数 schema 与可读说明（面板展示策略可改）；设置页提交后复评安全模式的三个入口是否齐备；`RunRegistry` 语义扩展到非命令来源（未触发）
- 状态：接受
### ADR-0061 · M6-8E 文件网关落点：`iris-core::plugin::gateway` 与固定方法面
- 决定：文件网关落 `iris-core` 的 `plugin::gateway`（不新增顶层模块、不新增依赖、不进 `iris-plugin-host`）：`fs.*` / `ext.*` / `data.*` / `cache.*` 是 `iris.call` 的固定方法面，**不是公共命令、不进命令注册表**，由宿主 `KernelHostApi::dispatch` 在查注册表前按方法名分支；每次调用现场准入（`plugin::admit`）并按方法要求 `fs-read` / `fs-write`，缺能力在路径校验与 IO 之前拒绝。`fs.*` / `ext.*` 用 vault 相对路径，`data.*` 相对 `plugins/<id>/data/`，`cache.*` 相对 `.iris/plugins/<id>/`（插件不能寻址他人）；`ext.<pluginId>` 只写自己的键、经 `Session` 的插件写路径（`Actor::Plugin`）走 `after_write` 进索引，data / cache 原样存取且不进索引，缓存仍可丢弃、可重建；不新增锁、数据位置、磁盘契约、`CoreError` 变体或门禁规则。
- 现行文本：[plugins.md](plugins.md) §3「方法面」、§4、§10；[architecture.md](architecture.md) §2 的 `plugin` 行与 §7.1
- 重估触发：出现第二个不得由方法名分派、必须进命令注册表的文件类入口；网络 / secure-storage 网关落地时复评网关落点是否仍应同在 `iris-core`（**已触发**：结论是**不**——network 因零网络铁律落 `iris-plugin-host`、secure-storage 因 OS 集成落 `src-tauri`，见 ADR-0062）
- 状态：接受
### ADR-0062 · M6-8F 网络与 secure-storage 网关落点：方法面、`networkAllow` 与 R5 具名豁免清单
- 决定：network 网关落 `iris-plugin-host` 的 `net` 模块（`iris-core` 零网络铁律与 R5 禁 `std::net` / `hyper`，故**不**与文件网关同在 `iris-core`；`iris-plugin-host` 不依赖 `iris-core`，准入身份与域名白名单由宿主以 `NetContext` 传入，能力与白名单都不得由插件或请求参数伪造）；secure-storage 网关落 `src-tauri`（OS keychain 集成在宿主侧，R5 不禁 keychain）。方法面固定为 `net.fetch` 与 `secrets.get|set|delete|list`——**不是公共命令、不进命令注册表**，由 `KernelHostApi` 在查注册表前按方法名分支，未知方法仍 `INVALID_COMMAND`；每次调用现场准入并按方法要求 `network` / `secure-storage`，缺能力在 URL / 键校验与 IO 之前拒绝。manifest 新增 `networkAllow`（精确域名上限：非空但未声明 `network` 权限即整插件拒绝；声明 `network` 而白名单为空则无任何可访问域名）。network 的可执行口径（仅 https 与 443、仅 HTTP/1.1、不读环境代理、无压缩、无 cookie jar、证书按 OS 信任库且不提供跳过开关、DNS 一次解析全量校验并把已校验地址钉住给连接、重定向跟随并逐跳复检 ≤5 跳、地址策略与各项上限）与 secure-storage 口径（值只存 OS keychain、service `iris.vault.<vault 身份>` + account `<pluginId>/<key>`、无文件回退、宿主 app data 只存**键名索引**且不含值、停用不清密钥、`purge_plugin` / `purge_vault` 只删自己的条目、`secrets.*` 不要求 vault 可写）写入契约；新增网关错误码（`NETWORK_DENIED` + `details.reason`、`NETWORK_TIMEOUT`、`NETWORK_TOO_LARGE`、`NETWORK_ERROR`、`RATE_LIMITED`、`SECRET_NOT_FOUND`、`SECRET_TOO_LARGE`、`SECRET_INVALID_KEY`、`SECRET_LIMIT_REACHED`、`KEYCHAIN_UNAVAILABLE`）。R5 manifest 扫描的具名豁免**清单**为且仅为 `crates/iris-plugin-host/Cargo.toml`（`iris-core`、`src-tauri`、根 manifest 与源码符号扫描仍全检）；不新增门禁规则、CI job、xtask 子命令。
- 现行文本：[plugins.md](plugins.md) §1、§3、§9、§10；[architecture.md](architecture.md) §2、§7.1；[spec-history.md](spec-history.md) v0.52；`docs/m6/README.md` M6-8F 行（已按维护规则 8 删除）
- 重估触发：出现 per-host 授权粒度需求（域名白名单需与授权存储交叉）；插件需要二进制 / 流式响应体、HTTP/2 或代理；`secrets.list` 依赖的键名索引被判定为不可接受的宿主状态；`iris-plugin-host` 出现对 `iris-core` 的依赖（未触发）
- 状态：接受
### ADR-0063 · 项目许可：维持专有，开源许可的选择挂发布门槛立项
- 决定：Iris 项目自身的许可维持**专有**（`LICENSE` 为版权声明 + All rights reserved），不在 0.x 阶段选择开源许可；开源许可（MIT / Apache-2.0 / 其他）的选择归**发布门槛立项**时一并决定，不由阶段序列推导。本决定不改变随包第三方组件的分发义务（Pandoc GPL-2.0-or-later、Noto 字体 OFL-1.1、typst Apache-2.0，见 [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md)）。
- 现行文本：[LICENSE](../LICENSE)；[THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md) §3；[release-process.md](release-process.md) §7
- 重估触发：发布门槛立项（ADR-0053）；版权持有人决定对外开源；对外分发出现必须选择许可的硬需求（应用商店、包管理器上架）。最近一次判定：M6-10（v0.13.5），维持专有。
- 状态：接受
### ADR-0064 · M6-11 前置交付：插件 API 在 0.x 冻结，semver 自 v0.14.0 起只对插件 API 面
- 决定：不立项 v1.0.0（用户裁定长期不立项，ADR-0053 修正行），M6-11 另立决策前置交付。版本 **v0.14.0（小版本）**：本次是**首次承诺兼容**（此前明写「不承诺兼容」），是新增承诺面而非破坏性变更，故不按大版本判据；冻结之后的任何破坏性插件 API 变更才按大版本处理（AGENTS 版本级别表同步）。**semver 自 v0.14.0 起，只对插件 API 面**（插件可达的公共命令、`iris.call` 方法面、事件、权限清单、manifest 字段、渲染树形状、`apiVersion` 语义）；其余面仍按 0.x 惯例，不承诺稳定。SDK 面 = 宿主注入的全局 `iris` 对象（`pluginId` / `call` / `on`）+ entry 导出（`activate` / `deactivate` / `invoke`）+ 插件目录内相对 import（裸模块名一律拒绝）；**不改实现**。`apiVersion` 恒为 `1`，其他值整插件拒绝；演进规则：新增能力走 `apiVersion` 递增或新权限名 + 版本演进，不为冻结面新增无版本的能力。冻结清单落 [plugins.md](plugins.md)（插件契约权威），每条对应现有测试或登记债项——按用户裁定**不新增常驻断言、不新增 doc-check / boundaries 规则**。C46 余项（内核 `Session` 同步签名）记为已知限制：插件不可见。
- 现行文本：[plugins.md](plugins.md) 冻结清单节；[spec.md](spec.md) §3.2；[architecture.md](architecture.md) §7.1 S5；[AGENTS.md](../AGENTS.md) 版本级别表；[spec-history.md](spec-history.md) v0.53
- 重估触发：出现必须破坏已冻结插件 API 的需求（转大版本并另立 ADR）；第二维护者加入；发布门槛立项（ADR-0053）。最近一次判定：M6-11（v0.14.0），按小版本前置交付。
- 状态：接受
### ADR-0065 · M6 收口：六条判据核对、债项处置、常驻断言留档
- 决定：M6（M6-0 至 M6-11）于 v0.14.0 收口，`docs/m6/` 按维护规则 8 整目录删除。六条成功判据逐条核对：① 十二个阶段验收清单全部通过、结论归宿写入契约 / ADR / debt；② 收口时 debt 开放 44 条，M6 相关 33 条（未列入 M6 范围的 11 条：与 M6 无关的延后债 A71、A74、A75、B39、B42、B45 与「不做、接受」类 C30、C33、C35、C36、C37，按原 M6 计划的排除项），逐条核到「已修 / 明确降级 / 仍登记加理由」——C25 补了理由；③ 零新增 doc-check / boundaries 规则、零新增 CI job、零新增 xtask 子命令（M6 期间门禁面改动全部是既有规则的登记与范围修订：R5 具名豁免、R6 / R7 / R9 白名单、doc-check 收集器锚点前缀），常驻断言恰好 5 条；④ 数据模型、块身份、链接语法、方言、视图格式五项磁盘契约零变更；M6-8A 在 §2.5 新增的插件磁盘面（`plugins.enabled` 写回例外、`plugins/` 顶层目录不参与扫描）属插件条款域，v0.52 已登记；契约面改动全部先落文档并登记 spec-history（v0.51 / v0.52 / v0.53）；⑤ 插件体系交付到「运行时可用、公共命令对插件开放」，M6-11 冻结后插件可达的 8 条自 v0.14.0 起按 semver 兼容（原判据措辞由 ADR-0064 更新）；⑥ 阶段文档删除并声明归宿。
- 现行文本：[roadmap.md](roadmap.md) §1.1–§1.3、§2；[spec-history.md](spec-history.md) v0.51–v0.53；[architecture.md](architecture.md) §7.1；[plugins.md](plugins.md) §11；[debt.md](debt.md) 各条
- 常驻断言留档（m6/README §7 删除后的唯一留档，合计 5 条）：① M6-1 解析次数 1 条——`crates/iris-core/tests/export_single_parse.rs::open_save_export_parse_source_once`（open / save / export 对同一源文档各解析不超过 1 次）；②③ M6-6 接缝 2 条——`crates/iris-core/src/commands.rs::plugin_capability_gate_is_checked_before_any_effect`（未授权 / 非公共 / 未登记 / 未启用一律在副作用前拒绝，授权写入带 `Actor::Plugin` 过闸门）与 `zero_plugin_host_flow_remains_complete`（零插件下宿主完整流程不依赖插件策略）；外壳侧对应 `fenceRenderers.test.ts` 的「未获批能力或未启用时不进入注册表」与「零插件贡献时宿主加载器仍只准入两个内建项」；理由是 S4 默认拒绝与 S12 零插件可用的可执行形式；④⑤ M6-7 取消点 2 条——`crates/iris-core/src/session.rs::long_tasks_time_out_before_commit_without_side_effects` 与 `long_tasks_cancel_before_commit_without_side_effects`；理由是 spec §3.2「提交点前被抢占终态不得留下副作用」在四条长任务（`index.rebuild` / `index.verify` / `export.*` / `app.openVault`）上的可执行形式。其余（分类表完备性、写契约不被绕过、配置状态、命名空间与来源）属普通单元测试，不占预算。
- 归档注记：`0915884` 的 `docs/m6/README.md` 进度段未随 M6-11 完成与 ADR-0064 更新（仍写「M6-11 进行中」与「待 v1.0.0 立项」）；以本 ADR、[roadmap.md](roadmap.md) §1.3 与 [ADR-0064](decisions.md) 为准。该文件已按维护规则 8 删除，不在 HEAD。
- 重估触发：M7 或下一阶段立项（须另立 ADR）；发布门槛立项（ADR-0053）；已冻结插件 API 出现破坏性变更需求（转 ADR-0064 的大版本路径）
- 状态：接受
### ADR-0066 · v0.15.0 Markdown 语法与排版体系系统整治：换行、块分隔、选区与交互
- 决定：v0.15.0（小版本）系统整治 Markdown 语法与排版体系，不背历史债务、以产品素质与长期质量为判据。产品拍板四项：①段内单换行（`soft_break`）在编辑器与导出产物中都保留为真实换行（导出 reader 启用 `+hard_line_breaks`，不合并为空格）；②`Enter` 写块分隔、`Shift+Enter` 写段内换行，新增显式可撤销命令 `editor.normalizeParagraphs`（只把顶层普通段落内的软换行转为空行）；③顶层规范块分隔空行在非空选区跨过时保持零高不展开（仅折叠光标落入、源码模式、`preserveRaw` 展开）；④富文本转 Markdown 与图片落盘 `assets/` 的粘贴、任务列表复选框点击切换一并纳入本次交付。同时统一全块级块底距 0.75em、空行仅认 ASCII 空格与制表符、块首 Backspace 逐空行删除并保护全角空格正文、范围拖选不展开沿途标记与不撤回列表标记列。
- 现行文本：[spec.md](spec.md) §2.7.1、§3.1、§3.5；[commands.md](commands.md) `editor.normalizeParagraphs`、`doc.saveAsset` 与宿主 UI 行为；[design/README.md](design/README.md)「已定决策」；[manual.md](manual.md) §3.1
- 修正（v0.15.0 阶段 2）：块分隔折叠范围由「仅顶层块之间」扩为「块之间的分隔空行」——引用块 / 列表项（含 loose list）内部的分隔行同样折叠，容器内段距因此等于块底距 0.75em；代码块 / 表格 / HTML 块 / 公式块 / mermaid / 插件围栏内部的空行仍不折叠（是内容）。现行文本见 [spec.md](spec.md) §3.5「块分隔」（v0.55）。
- 重估触发：真实使用中发现跨选 / 换行体验回退；用户要求调整块分隔视觉或导出段内换行口径；性能硬门槛回归（未触发）
- 状态：接受
### ADR-0067 · Markdown 解析、导出与检索的中文一致性
- 决定：以 IR 为唯一语义来源统一前端、内核、检索与导出：独占段落的自动链接永不判为 embed；裸链接在空白、CJK 字符与中文全角标点处终止（Rust comrak 后处理与前端 Lezer 同表）；EXPORT_READER 换代——移除 +autolink_bare_uris、启用 +hard_line_breaks，全部裸自动链接由过滤器按 IR 的 autolink span 窄重写，列表打断按 IR 块边界在过滤器中校正；FTS 入库与查询统一 CJK 软换行 / 空白归一化，块快照按 CJK 感知拼接；单波浪线只认 ~~x~~、block_id 的 inline / trailer 放置如实入 IR、frontmatter 按 body_offset 切分后解析、引用内表格对齐按容器前缀校正、未引用脚注与列表内 Setext 两侧对齐。
- 现行文本：[spec.md](spec.md) §2.4、§2.7.1、§2.7.2、§2.8、§4.2
- 重估触发：Pandoc 升级改变 hard_line_breaks 或列表打断语义；CJK 裸链边界与用户预期冲突；检索归一化造成误命中（未触发）
- 状态：接受
### ADR-0068 · 编辑器 IR 单轨化、I11 消费面与语料门禁升级
- 决定：I10 口径澄清：语法注册表是构造集合、三形态、写盘策略与语料的唯一来源，内核与编辑器两套识别实现都以同一份共享语料对拍出同一 IR（不再声称两侧共用同一份识别代码）。编辑器语法模型单轨化：IR 增加结构投影（块边界、容器前缀、列表层级、围栏开闭行、表格对齐、链接 span 等），typography / markerHide / listIndent / linkDisplay / blockScan 退出直接读取 Lezer 树并只消费 IR；R7 门禁由「只锁解析入口」升级为「除 editor/ir.ts 与 editor/editorModel.ts 外禁止访问 .tree」；补齐中文与边界共享语料（至少 30 条）并把 diagnostics 纳入双侧对拍；导出门禁增加 filter → Pandoc 3.14 → Typst/docx 实际产物断言；恢复可执行的 allowlist 机制或明文清理其承诺。
- 现行文本：[spec.md](spec.md) §1（I10–I14）、§2.7.2（呈现只读、双侧一致、语料与冻结断言）、§2.8（导出门禁）；[architecture.md](architecture.md) §7.2 R7；[spec-history.md](spec-history.md) v0.57
- 修正（v0.15.0 阶段 4）：单轨化落地——新增 `editor/structure.ts` 统一 IR 结构投影，`editorModel` 只暴露 `projection`；R7 消费面断言已升级（`.tree` 仅允许 `editor/ir.ts` 与 `editor/editorModel.ts`）；共享语料扩至 65 篇（含 49 篇中文 / 边界语料与 2 篇非空诊断），建立不受 `IRIS_UPDATE_*` 覆盖的人工冻结断言集 `tests/frozen/zh-boundary.json`；导出门禁补齐中文边界语料的 filter → 真实 Pandoc 3.14 → Typst / docx 实际产物断言；spec §2.7.2 悬空 allowlist 承诺明文清理（除 §2.7.1 明文已知差异外须逐字段精确相等，不设 allowlist）。
- 重估触发：IR 结构投影重建 3 万字 P95 > 8ms 或输入延迟硬门槛回归；装饰层迁移无法消解现有断言；需要引入第二解析入口（未触发）
- 状态：接受
### ADR-0069 · v0.15.2 维持补丁级别：视图与注释呈现改进的维护者裁定
- 决定：v0.15.2 维持**补丁**级别（0.15.1 → 0.15.2，不升 0.16.0、不改版本分支名、不补里程碑声明）。本分支含 spec 订正 v0.58–v0.62 与 `view_query` 新增只读字段 `excluded_parse_errors`，形式上超出 AGENTS 版本级别表「补丁：契约面不变」的判据；维护者裁定按补丁接收：改动性质是视图 / 注释呈现与缺陷修复（新建视图 / 新建行的死控件、解析失败静默排除 C51、视图分区折叠与高度、表格 / 看板呈现打磨、注释徽记改造），不新增命令、事件、磁盘格式或插件 API 面，不交付 roadmap 里程碑或新的设计语言。本裁定是一次性例外，不改写 AGENTS 的通用判据，后续版本仍按原判据核对；[roadmap.md](roadmap.md) §1.3 的 v0.15.2 行如实登记范围与「补丁」。
- 现行文本：[roadmap.md](roadmap.md) §1.3；[spec-history.md](spec-history.md) v0.58–v0.62；[commands.md](commands.md) `view_query` / `view.create`；[AGENTS.md](../AGENTS.md) 版本级别表
- 重估触发：维护者改判 v0.15.2 的版本级别或发布流程要求版本号与级别严格一一对应时（未触发）
- 状态：接受
### ADR-0070 · 首屏采用单栏纸面「扉页」，启动默认恢复上次的库
- 决定：未打开库时用单栏纸面「扉页」取代工作台空壳，不采用双栏库选择器，不引入同步远程库；不设独立的「新建库」按钮或新内核命令，文案说明可直接选空文件夹作为新库。最近库保持应用级缓存（上限 5 条），只显示名称与相对时间、**不显示路径**，行尾「⋯」菜单提供「从列表移除」；同名库按路径区分。启动时默认自动打开上次的库，设置面板可关闭；成功不弹成功 toast，失败停在扉页并给可操作提示（`VAULT_NOT_FOUND` 不显示路径）。深色标识页片用 `--ink` 保持反相。
- 现行文本：[spec.md](spec.md) §3.2、§3.5；[manual.md](manual.md) §2.1；[design/README.md](design/README.md)「已定决策」
- 重估触发：最近库条目增多需要独立管理面；用户要求显示路径；出现同步 / 远程库需求；需要命令级「新建库」能力（未触发）
- 状态：接受
