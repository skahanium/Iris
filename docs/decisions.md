# 决策记录（ADR）

> 只记录对架构或范围产生实质影响、且推翻过先前假设的决策。常规冻结项见 [spec.md](spec.md)，选型理由见 [architecture.md](architecture.md) §5。

## ADR-0001 · 放弃 UOS 20 arm64 与 Linux 承诺

- 日期：2026-11-24
- 状态：接受
- 背景：项目最初把统信 UOS 20（arm64）列为第三目标平台。UOS 基于较老的 Debian 基线，WebView、glibc、输入法与打包链路均不受项目控制；单人 + AI 的维护预算无法覆盖这条长尾。
- 选项：
  - A. 三平台同时支持，UOS 作为 v1.1 门槛
  - B. 架构全平台约束、发布分级，UOS 后置
  - C. 放弃 UOS 与 Linux 承诺，只做 macOS + Windows
- 决定：C。macOS 为 v1 门槛，Windows 为 v1.1 门槛；Linux/UOS 列为社区方向，不作承诺。
- 后果：
  - 正面：外壳回到 Tauri，跨平台风险收敛到两个成熟平台；导出链不再受 Debian 老库约束；CI 与测试矩阵减半。
  - 负面：信创/政企用户不可用；开源受众缩小到 macOS/Windows。
  - 可逆性：内核无头、数据格式为普通 Markdown；若未来需要 Linux 外壳，可在不重写内核的前提下补，但须重估 WebView 与输入法。
- 重估触发：出现明确的信创用户需求，且有人愿意承担 Linux 平台维护。

## ADR-0002 · PDF 导出改用 Typst，删除 LaTeX/TeX

- 日期：2026-11-24
- 状态：接受
- 背景与选项：见 [architecture.md](architecture.md) §5.1 的"PDF：Typst vs LaTeX"；本 ADR 只记录决定与后果。
- 决定：Typst 为唯一 PDF 后端；docx 仍走 Pandoc；删除 LaTeX/TeX 导出。
- 后果：
  - PDF 编译在进程内完成，Markdown→Typst 仍由随包 Pandoc 转换；整体无 TeX 依赖。
  - 版本以 spec §2.8 为准；升级需黄金样例（docx / typst 源 / PDF）。
  - 交叉引用由自有过滤器映射为 Typst 标签；方言第三形态改为导出映射（Typst / docx）。
- 重估触发：Typst 1.0 发布或破坏性升级；真实文档出现无法绕过的 CJK 或表格问题。

## ADR-0003 · 文件仍是唯一真相，事务型存储只用于写入协调

- 日期：2026-11-26
- 状态：接受
- 背景：写入闸门已做到 `expectedHash` + 提交前复检，但检查与 rename 之间仍有极小竞态窗口（TOCTOU）。未来可能有人提出“把文档放进数据库事务里”来彻底解决。
- 选项：
  - A. 继续文件真相；按需增加单实例锁、跨进程写锁或平台原子交换
  - B. 把文档正文迁入 SQLite/事务型存储，以事务解决写入竞态
  - C. 接受当前乐观并发，仅记录残留
- 决定：A 的渐进路线；B 明确拒绝；C 作为当前基线。
- 后果：
  - 文件的 git/Pandoc/AI 可读性与终身可迁移性不变。
  - 彻底消除静默覆盖需要外部编辑器协作或 OS 级原子交换，v1 不作承诺；单写者锁只能消除 Iris 进程之间的竞态，不能约束外部编辑器。
  - “恢复日志/写前日志”可以放在 `.iris/`，但必须可丢弃、可从 vault 重建；不得成为第二份真相。
- 重估触发：插件运行时落地、多窗口/多 vault 开放、共享 vault 出现真实竞态报告。
- 后续修正（M1b S0）：rename → 改链之间的崩溃残留**不**引入 journal——old→new 映射在 rename 之后无法从 vault 重建，属不可再生数据（铁律 1），不在上文“可放在 `.iris/` 的恢复日志”豁免范围内；悬空链接由索引如实呈现，M1b 不自动重放，M2 评估 repair。


## ADR-0004 · R1 回退预案不启用

- 日期：2026-11-29
- 状态：接受
- 背景：M1a S0 曾把“段落级 ID 全域”作为 R1（块拆分/合并仲裁）失败时的回退方案。S0 完成后，块级 Lezer 解析、transactionFilter、共享事务语料与 E1 均通过。
- 决定：R1 回退预案保留为历史风险记录，不再作为实现路线；后续 ID 问题在现行块级模型内修复。
- 后果：数据模型维持块级身份；若未来出现当前模型无法覆盖的编辑器语义，需另立 ADR 重估，而不是静默切回段落级。
- 重估触发：真实使用中出现系统性 ID 错配，且共享语料 + 仲裁修复无法收敛。

## ADR-0005 · 路径身份用 NFC，磁盘原形只用于 IO

- 日期：2026-11-30
- 状态：接受
- 背景：macOS 磁盘可能给出 NFD，Windows 与 git 更常见 NFC。旧实现一边把链接规范化为 NFC，一边用 NFC 直接读盘；磁盘为 NFD 时会出现“树里看得见、链接打不开”。索引对重复 NFC 又用 `LIMIT 1` 静默取第一行，使反链与链接状态不确定。内部符号链接在“创建允许、读取拒绝”之间也自相矛盾。
- 选项：
  - A. 全库强制 NFC 文件名，导入时改名
  - B. NFC 只作身份键，磁盘原形用于 IO；重复 NFC 视为歧义
  - C. 保持原样，按平台分支打补丁
- 决定：B。路径以 NFC 比较与索引；读写使用磁盘原形；同一 NFC 键对应多个真实文件时，相关链接标为悬空并记录扫描警告，禁止静默选一行。扫描、索引、监听、读取、写入一律不跟随符号链接；`doc.create` / `folder.create` 拒绝经过符号链接目录。链接路径段的 `#`、`%` 编码为 `%23`、`%25`，解析侧解码，保证 format/parse 往返。
- 后果：
  - 正面：NFD 文件可正常打开与引用；链接目标确定；不会产生“创建成功但读不开/索引没有”的幽灵文档；含 `#` 的合法文件名可安全链接。
  - 负面：重复 NFC 的 vault 中，相关链接会显式悬空而不是“碰巧可用”；用户需处理重名文件。
  - 可逆性：身份键策略集中在 `path` 与索引层，未来若要迁移可整体替换；但已写出的 `%23` 链接需保持兼容。
- 重估触发：出现必须支持符号链接别名的真实需求；或平台文件系统归一化行为改变导致现有键策略失效。

## ADR-0006 · 原子写保留权限位，ACL/xattr 尽力而为

- 日期：2026-11-30
- 状态：接受
- 背景：原子替换通过“临时文件 + rename”实现，新临时文件默认 mode 会覆盖原文件权限；0600 笔记一次保存后可能变成 0644。macOS 的 ACL/xattr 也会随替换丢失，但跨平台完整复制成本高、语义不一致。
- 选项：
  - A. 只保证内容原子性，不承诺元数据
  - B. Unix mode 必须保留；macOS ACL/xattr 尽力复制；其他平台只承诺 mode
  - C. 所有平台完整复制全部元数据
- 决定：B。写入前记录目标 mode，临时文件设置相同 mode，失败则保存失败；macOS 用 `copyfile` 尽力复制 ACL/xattr，失败记录警告但不阻断保存；非 Unix 平台不承诺 ACL/xattr。
- 后续修正：v0.2.6 的 ADR-0008 明确只复制 `COPYFILE_ACL | COPYFILE_XATTR`，不复制 `COPYFILE_METADATA`，以免旧 mtime 被带到新文件。
- 后果：
  - 正面：私有笔记不会因保存被放宽权限；macOS 常见扩展属性可保留；失败可见。
  - 负面：ACL/xattr 不是硬保证；跨平台行为仍有差异。
  - 可逆性：`write::apply_metadata` 是单一入口，未来可替换为平台专用实现。
- 重估触发：Windows 发布前需要明确 ACL 承诺；或真实用户报告元数据丢失造成数据/权限问题。

## ADR-0007 · 插件 caller/capability 延后到运行时落地

- 日期：2026-11-30
- 状态：接受
- 背景：当前只有宿主 UI 调用命令，没有第三方插件运行时。若现在引入 caller 身份与 capability 鉴权，只会得到一套没有真实调用方的抽象，并可能把命令层与未来的权限模型锁死。
- 选项：
  - A. 现在实现完整 caller/capability 网关
  - B. 只做参数类型严格校验与文档写入范围收紧，运行时落地时再冻结鉴权契约
  - C. 不做任何约束
- 决定：B。可选参数存在但类型错误一律 `INVALID_PARAMS`；`doc.save`、`doc.create`、`block.freeze`、`doc.reload` 统一文档路径闸门；`link.insert` 目标歧义返回悬空而不是假成功。插件授权契约在 M1b 入口评审，插件运行时实现时落地。
- 后果：
  - 正面：不制造未使用抽象；当前攻击面收敛到宿主调用与参数校验。
  - 负面：插件通道启用前必须补齐 caller/capability；委托写入在插件通道启用前仍记 `Actor::User`。
  - 可逆性：命令表已预留可见性分栏与插件前缀，鉴权可在网关层增量加入。
- 重估触发：插件运行时开工、多窗口/多 vault 开放、或出现非宿主调用者。

## ADR-0008 · 原子写不复制旧文件时间戳

- 日期：2026-11-30
- 状态：接受
- 背景：v0.2.5 为保留 macOS ACL/xattr 使用 `COPYFILE_ACL | COPYFILE_XATTR | COPYFILE_METADATA`。`COPYFILE_METADATA` 同时复制了旧文件的 mtime；保存后新文件仍带旧时间戳。索引对账以 size + mtime 为快速判据，因此“内容变了但字节长度相同”的保存会在重启/重建时被误判为未修改，留下旧索引。
- 选项：
  - A. 保留完整元数据复制，另在 rename 后强制刷新 mtime
  - B. 只复制 ACL/xattr，不复制 stat/时间戳；mode 已单独保留
  - C. 放弃 ACL/xattr，只保留 mode
- 决定：B。`copy_macos_metadata` 只传 `COPYFILE_ACL | COPYFILE_XATTR`；Unix mode 继续通过 `set_permissions` 保留；新文件 mtime 由本次写入自然产生。回归测试 `write_advances_mtime_on_save` 断言保存后 mtime 前进。
- 后果：
  - 正面：保存时间戳语义正确；索引对账不会因同长度保存而漏检；ACL/xattr 能力不变。
  - 负面：不再复制旧文件的创建时间等 stat 元数据；这些本来也不是写入契约的一部分。
  - 可逆性：`copy_macos_metadata` 是单一入口，未来若需保留额外 stat 字段，必须显式排除 mtime。
- 重估触发：出现必须保留旧时间戳的真实需求；或索引对账改为内容 hash 全量校验。

## ADR-0009 · 类型注册表：`iris.yaml` 是身份来源，M1b 只读，`label` 入契约

- 日期：2026-11-30
- 状态：接受
- 背景：M1b 属性读写需要类型注册表（spec §2.5）。三个待决点：① 注册表身份——vault 数据 schema、应用偏好还是索引缓存；② 属性定义形态——是否携带界面显示名（设计屏 5 要求中文标签 + 键名小字）；③ 演化策略——malformed、未知键、版本升级怎么办。
- 选项：
  - A. 注册表进 `.iris/` 数据库，随索引重建生成
  - B. `iris.yaml` 文件为唯一身份；属性定义 `key: <type>` 简写或 `{type,label?,options?}`；M1b 只读；malformed 降级
  - C. 应用级注册表（设置面板管理，不进 vault）
- 决定：B。与 spec §2.5「`types`/`dialect`/`plugins.enabled` 是 vault 数据 schema，随文件迁移」一致：`iris.yaml` 是注册表的唯一身份来源，git 可版本化；`label` 是界面显示名的唯一来源，缺失回退键名；未知键保留不删；malformed 时 vault 照常打开，`types_get` 返回 `INVALID_REGISTRY`，类型化写入禁用并告警；注册表编辑 UI 归 M2，M1b 不写 `iris.yaml`。
- 后果：
  - 正面：注册表随 vault 迁移与版本化；读取/校验路径在 M1b 就能收口；label 契约一次定型，屏 5 可实现。
  - 负面：M1b 不能从界面维护注册表，需手编 YAML；label 表达能力受 YAML 限制（纯文本）。
  - 可逆性：M2 编辑 UI 只是新增写路径（加审计与写回边界），契约形态不变；`.iris/` 中不产生注册表副本。
- 重估触发：M2 注册表编辑 UI 开工；出现跨 vault 注册表共享/继承需求。
- 后续修正（2026-12-01）：注册表编辑 UI 不进 M2——ADR-0013 后移到 M3 评估；M2 维持只读 + 手编 `iris.yaml` 工作流。

## ADR-0010 · FTS5 与文件真相：块行存储、标题走 documents、短查询回退

- 日期：2026-11-30
- 状态：接受
- 背景：全文检索需定 FTS 形态。三个待决点：① 行粒度——按文档一行（正文拼接）还是按块一行；② 文档标题是否进 FTS；③ trigram 对 1–2 字符无索引时的口径。索引必须仍是可丢弃缓存（I1/I2），不得成为第二真相。
- 选项：
  - A. 按文档一行、正文拼接（行数少，但块级 `address`/`ranges` 需命中后二次扫描）
  - B. 按块一行（`doc_id`/`address`/`block_id`/`text`），标题走 `documents.title` 单独匹配，不重复入 FTS
  - C. 外部搜索引擎（Tantivy + jieba）
- 决定：B（tokenizer 沿用 architecture §5 的 FTS5 trigram 选型）。frontmatter 与 Markdown 语法标记不入索引，代码内容入索引；标题命中 `address` 为 `null`；索引可丢弃、损坏从 vault 重建、重建不写任何文件。短查询（1–2 个 Unicode 标量）走 `LIKE` 回退并在结果标 `short_query`：2k 笔记 vault <100ms 为硬门槛，20k 只记录不判缺陷（spec §4.1）。
- 实现修订（2026-12-01，S4）：B 的物理形态收敛为 external-content 单列 `text`（rowid=`blocks.id`），doc/address 通过 `blocks` 关联，不重复存储；`detail=none` 不存位置，换取 20k/500MB 索引体积。代价是 FTS5 不支持 phrase，且 `bm25()` 每次查询扫描 docsize 表（20k 实测 >200ms），因此查询改用 trigram 表上的 `LIKE` 下推 + `instr` 精确复核（`ESCAPE` 会关闭 LIKE 索引优化，故不转义通配符），排序改为有限候选窗口内命中密度；标题仍单独匹配并置顶。语法标记（fence/`$$`/结构前缀）不在结果层产生命中：索引与 content 同源存原文（保证 FTS5 external-content 删除一致），命中判定/snippet 用剥离文本（`resolver::indexable_text`）。
- 后果：
  - 正面：结果天然按块返回（`address`/`ranges` 直出，无需二次扫描）；标题不重复膨胀索引；中文可查、零新增依赖；换形态 = 删库重建，不触碰 vault。
  - 负面：行数约等于块数，索引体积偏大，受 `.iris/` < 文本 ×3 约束（含属性表），20k 实测兜底；短查询退化为全表扫描，性能按独立预算记录，不冒充 FTS 达标。
  - 可逆性：FTS 是纯派生表（schema v5），任何形态调整都是重建问题；文件真相与属性表（v4）不受影响。
- 重估触发：20k 索引体积破 ×3 且裁字段无效；短查询 20k 观测值不可接受；出现正则/模糊/语义搜索需求。

## ADR-0011 · 插件 caller/capability 契约冻结（细化 ADR-0007）

- 日期：2026-11-30
- 状态：接受
- 背景：ADR-0007 决定「插件授权契约在 M1b 入口评审、运行时落地」。S0 兑现该评审：M1b 仍无插件运行时，但命令表即未来的插件 API 面，若不冻结调用方身份与能力轮廓，实现期容易发明出与未来鉴权冲突的形状。
- 选项：
  - A. 现在实现 caller/capability 网关
  - B. 只冻结契约轮廓（调用方身份、能力声明、委托写入归因），不实现
  - C. 不记录，插件运行时再说
- 决定：B。契约轮廓：① 调用方分宿主（`Actor::User` / `Actor::Editor`）与插件（`pluginId`）两类；② 能力由命令可见性分栏（公共/内部）+ 插件 manifest 声明，插件只能调用公共命令，宿主不受限；③ 委托写入（`link.insert` 首次引用委托 `block.freeze`）在插件通道启用前记 `Actor::User`，启用后随调用方归因；④ M1b 全部命令仍只由宿主调用。本 ADR 只记录，不实现。
- 后果：
  - 正面：命令可见性、错误码、写入闸门（I9 的 `actor` 归因）按此轮廓设计，插件运行时落地时不推翻现有形状；不造半套鉴权。
  - 负面：M1b 无法验证轮廓的可实现性；委托写入归因在插件通道启用前不精确。
  - 可逆性：轮廓是文档约束，无代码耦合；网关可在命令层增量加入（同 ADR-0007）。
- 重估触发：插件运行时开工；出现非宿主调用者；多窗口/多 vault 开放。

## ADR-0012 · 反向链接关联查询：扩展保留字段，不做图查询 DSL

- 日期：2026-12-01
- 状态：接受
- 背景：M2 DoD 要求复现「反向链接关联」类查询（如「哪些笔记引用了本文献」），但 spec §2.6 的 DSL v0.5 字段集（frontmatter 键 + `title/path/created/modified`）没有反链谓词。不裁定则 DoD 缺一项。
- 选项：
  - A. 扩展保留计算字段：`backlinks`（引用来源路径列表）+ `backlinks_count`（数量）
  - B. 用 note_ref 关联视图表达（正向引用近似，语义不对）
  - C. 改 DoD 表述，删去反向链接关联类查询
- 决定：A。保留字段集增补 `backlinks`（`note_refs` 形态的来源路径列表，数据源 = 既有 links 索引的反链）与 `backlinks_count`（number）；`contains/in/is_empty` 等既有算子直接适用，`sort: backlinks_count desc` 可表达「高被引」。数据源为索引（派生可重建），不引入图查询语法。
- 后果：
  - 正面：反链关联查询可表达且与 DSL 现有算子同构；「高被引」排序成为文献库的代表性查询；不扩语法产生第二种查询语言。
  - 负面：字段集从「属性 + 少量虚字段」变为含派生关系字段；`backlinks` 值依赖索引新鲜度（与反链面板同口径）。
  - 可逆性：保留字段是查询层投影，不改真相层格式；删除字段只影响视图查询。
- 重估触发：出现多跳关联/图遍历需求（那属于 M4+ 的查询语言，不塞进 v0.5）。

## ADR-0013 · 注册表编辑 UI 后移（修订 ADR-0009 的 M2 预期）

- 日期：2026-12-01
- 状态：接受
- 背景：ADR-0009 记「注册表编辑 UI 归 M2」，但 roadmap M2 范围（设置薄壳/视图/看板）未列该项；design README 又明确「设置面板只放跨 vault 的应用级偏好；types/dialect/plugins.enabled 属 vault schema，不在设置面板」——注册表编辑不能挂设置面板。
- 选项：
  - A. M2 内为 `iris.yaml` 新造独立编辑面（工作量大，且 M2 已满）
  - B. 后移（M3 评估或 M2 后续补丁），M2 保持注册表只读；手编 `iris.yaml` 是当期工作流
  - C. 挂设置面板（违反设计分界，否决）
- 决定：B。M2 不交付注册表编辑 UI；`iris.yaml` 维持 M1b 的只读/校验/`INVALID_REGISTRY` 降级口径，手编 + 校验提示为当期工作流。ADR-0009 的「归 M2」预期由本 ADR 修订，真正落地时点在 M3 评估（导出/长文阶段顺带评估 schema 编辑）。
- 后果：
  - 正面：M2 范围收敛到视图主线；不违反偏好/schema 分界；无半套编辑器。
  - 负面：注册表变更仍需手编 YAML；malformed 只能靠校验提示修复。
  - 可逆性：M3 可随时补编辑 UI；只读读取契约（types_get）不变。
- 重估触发：M3 评估、或用户手编 `iris.yaml` 出现真实痛点。

## ADR-0014 · 视图本地状态落 `.iris/view_state.json`

- 日期：2026-12-01
- 状态：接受
- 背景：列宽/排序/折叠是视图本地状态（spec §3.3「排序为视图本地状态」），需定存储位置：应用级 prefs（localStorage，跨 vault）还是 vault 内 `.iris/`。
- 选项：
  - A. `.iris/view_state.json`（键 = 视图路径 → 列/排序状态；可丢弃、删 `.iris/` 回默认）
  - B. 应用级 prefs（与 panelWidth 等同处 localStorage）
  - C. 写入视图笔记（会污染真相层，否决）
- 决定：A。列宽/排序/折叠跟随 vault 与视图路径，属 spec §2.1 的「本地状态」；落 `.iris/view_state.json`，删除可重建（铁律 1：可再生数据）。应用级 prefs 继续只管跨 vault 偏好（主题/字号/栏宽等）。
- 后果：
  - 正面：状态与视图同 vault 迁移；`.iris/` 语义不变（索引 + 本地状态）；换机器同步 vault 时不带 UI 状态。
  - 负面：`.iris/` 多一个文件；多窗口同 vault 的状态写入需简单互斥/后写覆盖。
  - 可逆性：文件是纯 JSON 布局状态，随时可迁到 prefs；删除即默认。
- 重估触发：出现跨 vault 共享视图状态的真实需求（迁 prefs）。
- 补记（2026-12-03 · spec v0.29）：S0 时正文承诺「折叠」但冻结格式漏了字段，自检补齐。schema 为 `{version:1, views:{<viewPath>:{columns, sort, collapse:{query:boolean}}}}`；`collapse.query` 持久化查询摘要折叠态（默认折叠，屏 7 基线）。

## ADR-0015 · 视图行字段投影含 `group`，行创建引入 `row_type`

- 日期：2026-12-04
- 状态：接受
- 背景：v0.4.0 验收后复审发现两处 M2 主功能在真实路径不可用，且根因都在冻结契约而非实现细节。其一，`commands.md` 把 `view_query` 的 `fields` 键集冻结为「`columns` ∪ where/sort 涉及字段」，漏了 `group`；实现忠实执行后，仓库自带 fixture `状态看板.md`（`group: status` + `columns: [title, rating]`）返回的行不含 `status`，看板把所有卡片归入「未分组」，把卡片拖回「未分组」又写 `null` 删键，静默丢数据。其二，`view.addRow` 冻结为写入 `type: note`：带 `type` 过滤的视图（spec §2.6 自己的示例就是 `where: type = "source" and …`）里新行**根本不出现在行集**，且 `note` 通常不在 `iris.yaml` 注册表内，按 §2.5「未知类型拒绝类型化写入」导致该行每个单元格编辑都返回 `INVALID_PROPERTY`。验收之所以全绿，是因为 `accept-m2-edit.sh` 在 fixture 里专门注册了 `note` 类型并把 where 写成 `type = "note" or type = "source"`，而唯一看板金样 `q6-status-board` 无 `columns` 子句、走「保留全部字段」分支侥幸通过。
- 选项：
  - A. 只改实现：投影里补 `group`；`view.addRow` 继续写 `type: note`，另加提示让用户手动改类型。
  - B. 放宽 §2.5：允许对未注册类型做类型化写入，使 `type: note` 的新行可编辑。
  - C. 修订契约：投影键集含 `group`；新增视图键 `row_type`（缺省从 where 的 `type =` 唯一候选推导），推导不出则 `INVALID_PARAMS`；`view.addRow` 预填可确定的等值条件并返回 `visible`。
- 决定：C。`fields` 键集 = `columns` ∪ where ∪ sort ∪ **`group`**（`group` 是看板分组的必要输入，不是可选展示列）。行类型由视图显式声明（`row_type`）或从 where 推导，**绝不创建类型未注册、因而不可编辑的行**；无法确定时显式失败。`view.addRow` 返回 `visible`，界面在 `false` 时提示并提供打开入口——`where` 的范围条件（`rating >= 4`）无法自动满足，隐藏这个事实只会让用户以为功能坏了。
- 后果：
  - 正面：看板分组与单元格编辑在真实路径可用；`view_query` 返回 `folder`/`row_type` 后前端能正确禁用「新建行」（消除 `ViewPane` 里的死代码）；`visible` 把「新建行不一定可见」变成显式契约而非意外。
  - 负面：`row_type` 是新增视图键，既有手写视图缺省走 where 推导，推导失败时 `view.addRow` 由「成功但不可用」变为「显式报错」——这是有意的行为变更，需要在迁移说明里写清；`fields` 键集扩大使无 `columns` 的视图响应体略增。
  - 可逆性：投影键集是查询层投影，`row_type` 是可选键，删除只影响新建行与看板分组；不改真相层格式。
- 重估触发：出现「一个视图混合多种行类型」的真实需求（那时 `row_type` 应升级为映射或按 where 分支）；或看板需要按多个字段分组。

## ADR-0016 · 导出过滤器：内核预处理 + 自有过滤器，不引入 pandoc-crossref

- 日期：2026-12-04
- 状态：接受
- 背景：spec §2.7 的题注/交叉引用采用 pandoc-crossref **记法**，但过滤器实现路线未定：① 引入 pandoc-crossref 二进制（记法原生支持，docx/Typst 映射现成）；② 内核预处理（comrak AST）+ 自有过滤器生成目标 Markdown/Typst，Pandoc 只做 docx 与 Markdown→Typst 两段转换；③ Pandoc Lua filter（随包脚本，依赖 Pandoc 运行时行为）。
- 选项：
  - A. 随包 pandoc-crossref 二进制（版本需与 Pandoc 3.14 严格配对）
  - B. 内核预处理 + 自有过滤器（Rust 侧完成锚点/剥离/展开/callout/交叉引用映射，编号取解析层计数）
  - C. Pandoc Lua filter
- 决定：B。过滤器语义在内核一次定义（与编辑器渲染共享 S1 的解析层计数，铁律 6 的一致性顺带成立）；Pandoc 只承担格式转换，不承担语义；不引入 pandoc-crossref 二进制（依赖最小化，架构 §5「依赖最小化」）。docx 交叉引用域、Typst label 由自有过滤器映射。
- 后果：
  - 正面：依赖面收敛为「随包 Pandoc + 内嵌 typst crate」两个锁定件；过滤器可单测、可对拍黄金样例；编号在编辑器与导出天然一致。
  - 负面：pandoc-crossref 的记法兼容性由我们自己保证（语法面已冻结在 spec §2.7，负担可控）；Lua filter 生态的经验用不上。
  - 可逆性：过滤器是纯函数式转换（Markdown/AST → 目标源），无状态；若未来确需 pandoc-crossref，可在过滤器层替换而不改契约。
- 重估触发：黄金样例出现记法映射无法覆盖的期刊模板需求；或 Pandoc 侧出现必须用 Lua filter 才能触达的内部结构。

## ADR-0017 · 表格组件（R3）保底触发口径

- 日期：2026-12-04
- 状态：接受
- 背景：R3（表格组件 HTML 往返手感差）是 M3 最大不确定项，architecture §9 给出保底方案（只读渲染 + 源码编辑），但「什么算手感不成立」没有可执行判据，S5 spike 结束时容易各执一词。
- 选项：
  - A. 不定判据，S5 结束时主观评审
  - B. 冻结客观失败判据（丢合并/IME 破坏/撤销污染）+ 一条主观收敛时限
  - C. 直接走保底，不做全量组件
- 决定：B。**客观判据**（任一命中即保底，不再投入全量）：① 合并/拆分往返丢数据（20 次随机合并/拆分后合并结构不一致）；② IME 组合输入破坏表结构或丢字；③ 表格内撤销污染正文（撤销跨出表格写坏其他字节）；④ 升格/降格违反「合并不丢」（spec §2.7）。**主观判据**：spike 交付后评审认为基础编辑（选中/录入/行列增删）不可接受，且 2 人日内无法收敛 → 保底。保底 = 只读渲染 + 源码编辑，导出保真不受影响。
- 后果：
  - 正面：S5 有了可执行的止损点；保底不再是「失败」而是合法交付形态；DoD（导出保真）与编辑手感解耦。
  - 负面：判据覆盖不了所有手感问题（如视觉密度），主观判据仍占一席。
  - 可逆性：全量与保底共享同一磁盘形态（GFM/HTML table），后补全量不迁移数据。
- 重估触发：真实长文 dogfood 中表格使用频率显著超出预期（说明保底不够用）；或 CM6 表格生态出现可复用的成熟方案。

## ADR-0018 · 视图/看板导出呈现：退化形态，行集不静态渲染

- 日期：2026-12-04
- 状态：接受
- 背景：M2 results §4 把「表格/看板的导出呈现」留给 M3 定。视图是 `type: view` 笔记（说明文字 + `iris` 查询块），导出时行集是查询结果（派生数据），是否渲染为静态表需要裁定。
- 选项：
  - A. 退化形态：说明文字照常，`iris` 块导出为代码块；行集不渲染
  - B. 行集快照：导出时执行查询并渲染为静态表格/列表
  - C. 视图笔记不导出（整篇跳过）
- 决定：A。与「未知围栏退化为代码块」同一哲学（spec §2.7 S7 条）：`iris` 块是代码块，退化形态即自身；行集是可重建的派生数据，冻结进导出物会造成「文档与真相漂移」（vault 里查询已变、导出物还是旧表）。B 记入 architecture 缺口表，按真实需求（写报告要贴结果表）再评估。
- 后果：
  - 正面：导出物与真相层语义一致；过滤器不需要查询执行权限；零新增范围。
  - 负面：写报告要贴「查询结果表」时用户需手动复制（真实需求出现时再评 B）。
  - 可逆性：A 是最小行为；升级到 B 只在导出层增加渲染，不改数据模型。
- 重估触发：S6 全链路彩排或真实写作中出现「报告需要贴视图结果」的实际需求。

## ADR-0019 · 注册表编辑 UI 后移 M4+（消费 ADR-0013 的 M3 重估点）

- 日期：2026-12-04
- 状态：接受
- 背景：ADR-0013 把注册表编辑 UI 的重估时点定在 M3。S0 的真实长文 dogfood（[痛点清单](m3/evidence/v0.5.0/s0-dogfood-painlog.md)）写完整篇综述，`iris.yaml` 一次写定（report/source/term 三类型）后未再修改，未出现手编阻塞痛点。
- 选项：
  - A. 仍排期薄壳（防患未然）
  - B. 后移 M4+，维持手编 + `INVALID_REGISTRY` 校验提示工作流
  - C. 彻底删除该需求
- 决定：B。判据是「真实阻塞痛点」（plan §2 既定），本次未命中；M3 主线是导出，不为想象需求设计。ADR-0013 的重估点由本 ADR 消费并关闭；ADR-0009 的「归 M2」预期早已由 0013 修订，至此彻底落到 M4+。
- 后果：
  - 正面：M3 范围保持导出主线；注册表契约（`iris.yaml` 形态/`types_get`）不动，未来补 UI 只是新增写路径。
  - 负面：用户改类型仍需手编 YAML（有校验提示兜底）。
  - 可逆性：UI 可随时补；只读契约不变。
- 重估触发：真实使用中手编 `iris.yaml` 出现阻塞痛点（改类型/加字段频率高、malformed 难修复），或 M4 dogfood 提出。

## ADR-0020 · 导出引擎留在 iris-core，typst 依赖由 `export-pdf` 特性门控（完整拆 crate 后移）

- 日期：2026-12-05
- 状态：接受（自检修复）
- 背景：M3 S2 把 typst/typst-pdf/typst-assets/typst-layout（`=0.15.1`）直接加进 `iris-core`，传递引入 typst-html/svg/realize、hayro-syntax 等未用组件，`typst-assets` 还把约 19MB 字体 `include_bytes` 进二进制。评审指出这与「文本内核」的定位冲突（编译时间、二进制体积、依赖面）。
- 选项：
  - A. 立即拆出 `iris-export` crate（内核不含排版引擎）
  - B. 维持现状，只记缺口
  - C. typst 依赖由 cargo 特性门控（默认开），完整拆 crate 后移
- 决定：C。理由：拆 crate 需要把 `session.export_doc` / `export_assets_get` 与 `commands.rs` 的导出臂一并搬出内核（session 依赖 export，export 依赖 parser/path/error，直接搬会成环），属于跨模块重构，应在 S6/S7 或 M4 作为独立步骤做；特性门控是零风险、可验证的中间态：`cargo build --no-default-features` 得到不含排版引擎的纯文本内核（285 单测全绿），默认构建行为不变。
- 后果：
  - 正面：内核可选「无排版引擎」形态；`export.pdf` 在未启用特性时返回显式 `EXPORT_DEPENDENCY`（不静默降级）；PDF 相关测试按特性门控。
  - 负面：仍是同一 crate，模块边界没有物理隔离；`export` 模块仍可访问 parser/path（这是它能安全读盘的前提）。
  - 可逆性：拆 crate 时特性门控可直接删除。
- 重估触发：内核编译时间/体积成为开发或发布瓶颈；或需要独立发布「无导出版」内核（CLI/移动端）；届时按 `iris-export` 拆出并把 session 的导出编排上移到外壳或独立 facade。

## ADR-0021 · 视觉基线重建分两段：v0.5.0 修缺陷、v0.6.0 改契约（含 520px 紧凑档的 spec-first 例外）

- 日期：2026-12-05
- 状态：接受
- 背景：2026-12-05 的前端审计认定「砚」设计语言只兑现了外壳底色，排版/层级/控件/动效均未落地，根因是视觉基线自 v0.2.4（2026-11-30）后冻结、纯外观被 roadmap §1.1 定为最低缺陷等级 S4。修复方案定为两段：v0.5.0（M3 S3.5）只做「实现与已写契约冲突」与「明确 bug」，v0.6.0（M3b）承接需要改 spec §3.5 的部分（语义色、elevation、动效 token、共享组件层、排版契约兑现）。**S3.5 的准入判据因此写成「不新增 token、不新增动效能力、不改 spec §3.5 任何条款」。**
  但 A2-16 的 520px 紧凑档与该判据冲突：左栏下限 160 + 正文下限 360 = 520px，窗口更窄时三栏**必然横向溢出**，而 spec §3.5 的「窄屏与调宽」只写了 ≤880px 一档，未覆盖此情况。`docs/spec.md:11` 规定「本文未覆盖的情况：先补本文，再写实现」。
- 选项：
  - A. 严格守 S3.5 判据：520px 断点推迟到 v0.6.0，v0.5.0 不动 spec
  - B. 先补 spec §3.5 紧凑档条款（v0.37）再实现，偏离 S3.5 判据的字面
  - C. 实现 520px 但不写 spec（既违反 S3.5 判据，也违反 `docs/spec.md:11` 与铁律 3）
- 决定：B。理由：S3.5 的「不改 spec §3.5」是**本次修复方案自定的收口规则**，目的是把需要改契约的工作集中到 v0.6.0 以便一次性评审；而 `docs/spec.md:11` 与铁律 3 是**仓库既有规则**，且 B 只**新增**一条未覆盖情况的条款，不改动 §3.5 任何既有条款（顶栏 38px、标签 168×30、≤880px 右栏收起、17px/1.8/68ch、120–200ms ease-out、反模式红线等全部原样保留）。自定规则让位于仓库规则，且不产生契约改动面的扩大。选 A 会把一个已定位的横向溢出缺陷留到下一个版本；选 C 会制造「实现与契约不一致」，按 `docs/README.md:46` 属缺陷。
- 后果：
  - 正面：<520px 的横向溢出在 v0.5.0 内修掉；spec 保持「实现与契约一致」；`check-doc-sync` 的四份契约文档同步口径不变（只升版本号，v0.36 → v0.37）。
  - 负面：S3.5 的准入判据出现一处例外，后续步骤若照抄「v0.5.0 不改 spec」会漏掉这一条；spec 版本在 M3 中途多升一次（v0.36 → v0.37），`docs/m3/plan.md` 的契约行需同步。
  - 可逆性：条款与实现都是新增，可整体回退（删 §3.5 紧凑档条款 + 删 `@media (max-width: 520px)` 与 `compact` 逻辑）；回退后 <520px 恢复横向溢出，需同时记为已知缺陷。
- 重估触发：v0.6.0（M3b）重写 §3.5 视觉契约时，把紧凑档与 ≤880px 窄屏档合并为一节「响应式分档」，并评估是否需要第三档（<400px）；或真实用户报告 <520px 仍有可用性问题。

## ADR-0022 · 插图显示走 Tauri asset 协议，scope 按附件目录动态放行

- 日期：2026-12-06
- 状态：接受（S7 收口自检）
- 背景：S4 的图题注渲染用 `asset_url` 返回绝对路径，前端再经 `convertFileSrc` 转 asset URL 显示插图。M3 收口前真实应用实测：所有插图都落「〔插图不可用〕」——Tauri 的 asset 协议默认未启用（`protocol-asset` 特性未开、`assetProtocol` 未配置），`convertFileSrc` 生成的 `asset://` 请求必然失败；S4 的 E1 截图没有一张落在插图上，因此该缺口直到 S7 的 DoD 报告截图才暴露。
- 选项：
  - A. `asset_url` 直接返回图片 data URL（内核读文件 + base64）：实现最小，但大图会放大 IPC/DOM 内存，且把二进制塞进路径语义里；
  - B. 启用 asset 协议并给静态宽 scope（如 `**`）：实现简单，但 WebView 获得任意文件读取能力，违背最小授权；
  - C. 启用 asset 协议，静态 scope 为空，`asset_url` 在返回路径前只把该附件所在目录加入运行时 scope
- 决定：C。路径已由 `resolve_read_target` 做过 vault 边界/符号链接校验；`asset_url` 只放行该附件的父目录（递归），其他路径仍不可读。CSP 已允许 `asset:`，无需放宽脚本/连接来源。
- 后果：
  - 正面：真实应用插图正常显示（S7 E1 截图与人工抽检）；不需要 data URL 的内存放大；scope 最小化到实际被请求的附件目录；
  - 负面：scope 在会话内按目录累积（同一 vault 的附件目录通常很少）；asset 协议启用后发布二进制包含该协议实现（Tauri 内置，无新增依赖）；
  - 可逆性：移除 `protocol-asset` 特性与 `assetProtocol` 配置、把 `asset_url` 改回 data URL 或自定义协议即可；前端 `resolveAsset` 已兼容 `data:`/`http(s):`/`asset:` 三种形态。
- 重估触发：出现需要把附件显示限制到单文件的场景（当前按目录放行）；或 Tauri asset 协议在 Windows 上行为不一致（v1.1 实测时复核）。

## ADR-0023 · v0.5.1 收口：把 S3.5 的硬纪律变成门禁

- 日期：2026-12-06
- 状态：接受（v0.5.1 收口补丁）
- 背景：S4–S7 审视确认「门禁全绿，但绿门禁盖在坏功能上」。贯穿根因是 S3.5 建立的三条硬纪律（三态约定、`--muted` 不当正文、可交互热区 24×24）加设计 token 纪律**都没有门禁**，只靠人工评审把关——于是 S4（figure 状态、quote 标签色、脚注热区）、S5（`--danger` 死 token、表格无 hover/cursor）、S6（`--muted` 回归、ExportDialog 零 token）各自复发一次。证据方法论另有一个系统性盲区：`data-longform-state` 计数无法区分「渲染成功」与「已落定但失败」，这个盲区让插图全链路故障（asset 协议未启用，全显示「〔插图不可用〕」）在三步验收全绿的情况下存活了三个阶段，直到 S7 一次人工看图才发现（ADR-0022 背景节自述）。
- 选项：
  - A. 只修缺陷，不动门禁——治标，下一个里程碑会再复发；
  - B. 加门禁但先 warn + 白名单基线，存量分批清——分支 diff 小、风险低，但门禁在存量清完前不构成实际约束；
  - C. 加门禁并**立即硬失败**，同一分支内清完全部存量（129 处）。
- 决定：C。`scripts/check-design-consistency.sh` 增四条规则（字面量字号/圆角/间距、未定义 token、`--muted` 作文字色、热区 ≥24×24），并先把它的 `--self-test` 从「只建夹具、无条件 `exit 0`」改成真跑主体 + 9 条断言（1 正 8 负）——**不先修假自检，新增规则也会带假自检**。同时把三态约定落成 spec §3.5 条款与 E1 断言（`figure_error=0`）。
- 后果：
  - 正面：S3.5 的纪律从「评审记忆」变成「门禁」；存量 129 → 0；自检 9 条断言可证每条规则真的会 FAIL。
  - 负面：本分支 diff 显著变大（86 条声明改写 + 视觉基线重建）；token 阶梯外间距按「就近吸附、并列取大」收敛，视觉上有 ±2px 变化。
  - 可逆性：四条规则各自独立，可逐条从 `check-design-consistency.sh` 移除；token 化改动可按文件回退。
  - 规则边界：热区规则只拦三类（显式声明 <24px 的尺寸 / 上标类标记 / 已知图标按钮清单），行与 tab 这类高度来自 `--row-h` 等父级约定的容器不静态判——初版把它们全判为违规，约 50 处误报。
- 重估触发：`docs/design/README.md` 的 v0.6.0「共享组件层 `<Button>`」落地后，主按钮语义与热区规则可收敛到组件层，届时本 ADR 的「已知图标按钮清单」可由组件契约替代。

## ADR-0024 · mermaid `htmlLabels` 退回编辑器侧，导出侧改写保留

- 日期：2026-12-06
- 状态：接受（v0.5.1 收口补丁）
- 背景：`e95ec19`（S6）给 mermaid 加了 `flowchart: { htmlLabels: false }`，提交信息称「标签走 SVG `<text>` 而非 foreignObject」「编辑器渲染不变」。实测两者都不成立：同一张 flowchart 在 true / false 两种模式下节点标签都是 32×24 / 27.92×24 的**正尺寸** foreignObject，该开关只移除了 0×0 的 `labelBkg`、并把根 SVG 的 `height` 从 `0` 改成 `54`——那 1px 几何变化正是 23/24/25 三个视觉基线转红的原因（基线最后更新于 S5 的 `1173d1b`，早于 S6 的 `e95ec19`）。
- 选项：
  - A. 退回该开关，只保留导出侧 `sanitizeMermaidSvgForExport`；
  - B. 保留开关并 `--update` 重生成 3 个基线；
  - C. 编辑器与导出各持一份 mermaid 配置（`renderMermaidSvg` 按用途切换）。
- 决定：A。导出侧 Typst 对 foreignObject 出告警的问题由 `sanitizeMermaidSvgForExport` 解决（改写为 `text`/`tspan`，含 0×0 的退化分支，并有 `exportAssets.test.ts` 三项单测护航），不需要在编辑器侧关标签——关标签既没达到提交信息声称的效果，又引入了未被察觉的编辑器几何变化。`htmlLabels` 仍留在 `PROTECTED_DIRECTIVE_KEYS`：图内 init 指令不得改写它（开/关都会让编辑器几何漂移）。
- 后果：
  - 正面：23/24/25 三个基线自动恢复绿（无需 `--update`）；编辑器渲染与 S5 基线一致；导出侧行为不变。
  - 负面：`e95ec19` 的提交信息与实测不符，历史提交不重写，只在本 ADR 记明反证。
  - 可逆性：把 `flowchart: { htmlLabels: false }` 加回 `ensureInit` 即可（代价是 1px 位移与基线重生成）。
  - 验证：位移特征检测显示正文区变化中仅 15.7% 可由「1px 下移」解释（修复前该比例为主导）。
- 重估触发：mermaid 升级后 `htmlLabels` 的语义变化；或导出侧出现 sanitize 无法处理的新 foreignObject 形态。

## ADR-0025 · v0.6.0 视觉契约重写：契约层先行，M4 只做实现层收口

- 日期：2026-12-06
- 状态：接受（v0.6.0 / M3b）
- 背景：v0.5.1–v0.5.3 三个补丁把「门禁存在但打不中」修了一轮（假自检 → 死代码 → 拒绝面漏一类路径），但**门禁只能守住已写下的契约**。前端审计认定「砚」设计语言只兑现了外壳底色，排版/层级/控件/动效均未落地，根因是视觉基线自 v0.2.4（2026-11-30）后冻结、纯外观被 roadmap §1.1 定为最低缺陷。实测契约层的空洞：语义色由 `--accent` 兼 danger/warning（约 24 个规则块、40+ 处声明）；elevation 只有 2 个 ad-hoc token 且菜单用错级别、拖拽抬起零阴影；动效无退场 token、左栏收起走 `display: none` 不可过渡；选中语言 5 种；硬编码 `1px solid var(--hairline)` 71 处、选中左线 11 处、`28px` 15 处、`line-height` 23 处（八档）、`font-weight` 32 处；排版契约 8 类全未实现，其中代码块/引用/列表/hr 连 mockup 基线都没有。
- 选项：
  - A. 直接进 M4（v0.9.0）——M4 的范围是「动效收口、深色主题、可访问性、截图回归」，全是**实现层**；在未定契约上做，返工不可避免。
  - B. 先做 v0.6.0（M3b）契约层重写，M4 保持 v0.9.0 只做实现层收口。
  - C. 把契约层塞进 M4——M4 的 DoD 是「连续一周只使用 Iris」的真实 dogfood，契约未定时 dogfood 发现的视觉问题没有判据。
- 决定：B。**v0.6.0 = 契约层（token + spec §3.5 条款），M4 = 实现层全量收口。** 与 [ADR-0021](decisions.md) 的两段划分一致（v0.5.0 修缺陷、v0.6.0 改契约），本 ADR 把它升为阶段边界。
- 后果：
  - 正面：M4 的动效/深色/可访问性有契约可依；dogfood 发现的视觉问题有判据；硬编码收敛与选中语言统一在契约层一次做完。
  - 负面：v0.6.0 自身不含新功能，DoD 是「契约与实现一致」而非用户可见能力；需要额外一轮视觉基线重建（v0.5.2 已把基线扩到 32 状态 / 42 张；v0.6.0 会大面积改像素。注：v0.5.2 声称的「零容差可复现」经 S2 实测不成立，见 results.md §3 第 15 行）。
  - 可逆性：spec §3.5 的每条修订独立可回退；token 新增可逐个移除（`check-design-consistency.sh` 规则 8 会拦「定义但零消费」的死 token，回退时须同步删 token）。
- 归属冲突裁定（本 ADR 的直接产物）：
  - `docs/m3/acceptance.md` §6「v0.5.1 明确不做」把「共享 `<Button>` 组件层」列为留 M4，与 `docs/design/README.md` 的「v0.6.0 待办」和 [ADR-0023](decisions.md) 的重估触发（都指向 v0.6.0）冲突。**裁定：`<Button>` 归 v0.6.0**——它收编的是 token 与语义，属契约层；M4 只做组件层之内的实现收口。`acceptance.md` §6 是 v0.5.1 的历史记录，按纪律不改写历史，由本 ADR 记明裁定。
  - `docs/roadmap.md` §1.2 把「动效收口」放在 M4，与 `design/README.md` 的 v0.6.0 待办（含动效 token）冲突。**裁定：动效 token 语言与退场/过渡契约归 v0.6.0；M4 做「减少动态效果」的全量落地与真机验收。**
- 重估触发：若 v0.6.0 完成后 M4 的实现层收口发现某条 §3.5 条款不可实现，须回到本 ADR 修订该条款，而不是在实现里绕过（spec §0「与本文冲突的实现是缺陷」）。

## ADR-0026 · Windows 顶栏自绘：应用 chrome 拥有顶边（v0.6.2）

- 日期：2026-12-07
- 状态：接受（v0.6.2）
- 背景：Windows 上实测叠了三层横栏——原生标题栏、原生菜单栏（文件/Edit/Window/Help）、应用自己的 TopBar。根因：`titleBarStyle` / `hiddenTitle` / `trafficLightPosition` 是 macOS 专属（`tauri-utils` 的 config 注释与 `tauri-runtime-wry` 的读取/setter 全在 `#[cfg(target_os = "macos")]` 内）；`src/shell/appMenu.ts` 无条件 `setAsAppMenu()`；`TopBar.module.css` 为红绿灯留的 `--traffic-lights-w: 78px` 在 Windows 是死白边。三层叠加与 spec §3.2「不存在第二条正文顶栏」冲突。
- 选项：
  - A. Windows 自绘标题栏（`decorations: false`）：应用 chrome 拥有顶边，窗口控制按钮画进 TopBar；去掉原生菜单栏，打开文件夹入口并入 TopBar。
  - B. 保留原生标题栏，去掉原生菜单栏，TopBar 降级为标签栏：零窗口管理风险，但与 macOS 视觉不一致。
  - C. 引入 `tauri-plugin-decorum`：省掉缩放与 Snap Layout 的坑，但新增第三方插件运行时，与 [ADR-0007](decisions.md) / [ADR-0011](decisions.md)「M1–M3 不引入插件运行时」和 architecture 的「依赖最小化」相悖。
- 决定：A，不引入插件。缩放与最大化修正复用 tao 已内置的能力（`shadow: false` 换 8 向拖边缩放；无边框 `WM_NCCALCSIZE` 已按 `rcWork` 修正，不会盖住任务栏）。菜单：Windows 不 `setAsAppMenu()`，入口并入 TopBar。平台判据用 `app.about` 的 `platform`（`windows-x86_64` / `macos-aarch64` / 视觉回归 mock 的 `darwin`），不用 `navigator.userAgent`——保证视觉回归稳定停在 macOS 分支、55 张基线不重拍。**Snap Layout 不做**（见「实现修订」）。
- 后果：
  - 正面：Windows 只剩一条顶栏，与 spec §3.2 一致；macOS 路径零改动（视觉基线不重拍）；无第三方插件运行时。
  - 负面：`shadow: false` 失去 1px 边与 Win11 圆角（由前端 1px 发丝描边补偿，圆角暂缺）；无 Snap Layout（Win11 布局菜单缺失，窗口控制仍可用拖拽缩放与系统快捷键）；`decorations: false` 与窗口控制按钮必须同一提交落地。
  - 可逆性：删除 `src-tauri/tauri.windows.conf.json` 与 capabilities 的两条窗口权限即可回到原生标题栏；前端分支由 `data-platform` 单点控制。
- 实现修订（v0.6.2）：**Snap Layout 放弃**。实测：鼠标在网页上方时 `WM_NCHITTEST` 落在 WebView2 的 `Chrome_RenderWidgetHostHWND` 上，该窗口属于另一线程——`SetWindowSubclass` 在它上面返回 `false`；同批可子类化的 `WRY_WEBVIEW` / `Chrome_WidgetWin_0` 与父窗口都收不到命中测试。两条路（只装父窗口；父窗口 + 全部子窗口）都无法返回 `HTMAXBUTTON`，故不引入命中测试子类与矩形上报 IPC，最大化按钮保持普通 DOM 按钮（前端 `toggleMaximize` + CSS hover）。
- 重估触发：若 v1.1 真机验收发现 8 向缩放或最大化行为异常，须回到本 ADR 修订，而不是在实现里绕过（spec §0「与本文冲突的实现是缺陷」）；若 WebView2 未来提供可命中测试的窗口或 Tauri 改为合成承载，可重估 Snap Layout。

## ADR-0027 · 语法标记显隐与 Markdown 语法体系从 M4 拆出：新建 v0.7.0（M3c），契约先行

- 日期：2026-12-07
- 状态：接受（v0.7.0 / M3c）
- 背景：spec §3.1「标记显隐」自始就是既有条款（标题的 `#`、强调符、链接语法、表格源码；离开即隐身；源码模式全部可见），但 [ADR-0025](decisions.md) 把 v0.6.0 定为「契约层」、M4 定为「实现层全量收口」，标记显隐因此被归入实现层并推到 M4（roadmap §M4 范围、m3/acceptance §9「明确不做」、design/README 三处）。v0.6.2 收口时实测（2026-12-07）：
  - 标准 Markdown 标记**永不隐藏**，只被染成 `--text-secondary`（`typography.ts` 把 `tags.processingInstruction` 映射到 `cm-ink-tok-comment`）；
  - 强调（strong / em）有实现（`cm-ink-strong` / `cm-ink-em`）但 §3.5 八类里没有「强调」，样式**无契约**；
  - HTML 注释与原生 HTML 的显示口径在全部文档中**零覆盖**，且不在 M4 推迟清单里（无排期）；
  - 编辑器 `markdown()` 裸调 → CommonMark 基座：无 GFM 删除线 / 任务列表，围栏代码块无内部高亮；
  - 表格单元格内联语法未验证（architecture §7.2 缺口表、m3/results §3 第 4 行）；
  - 测试与视觉基线对强调 / 注释**零覆盖**（无任何测试装 `typography` / `inkHighlighting`；55 张基线的 mock 文档零 `**` / `*` / `<!--`），门禁全绿也发现不了。

  这是核心写作体验而非打磨项：M4 的 DoD 是「连续一周真实个人 dogfood」，而 dogfood 的判据依赖编辑器呈现正确。
- 选项：
  - A. 维持 M4（v0.9.0）——与 ADR-0025 一致，但把核心语法呈现留到最后一轮，且 M4 的 DoD（dogfood）会在呈现缺口上做判断。
  - B. 塞进 v0.6.2——v0.6.2 的门禁与 E1 证据已绑定发布树（`head=035dd63`），追加提交会使证据失效需重跑；且违反「不同目标版本的工作不混在同一分支」。
  - C. 新建 v0.7.0（M3c），契约先行（先 ADR + spec 条款，再实现），M4 范围相应缩减。
- 决定：C。**v0.7.0 = M3c · 编辑器语法体系**；顺序固定为「ADR → spec 条款 → 文档同步 → 实现 → 测试与基线」。M4 保留动效收口、深色主题、可访问性、截图回归、CJK / 页边槽 / 字体栈、字体 / 强调色 / 段首缩进、16ms 帧预算发布门与连续一周 dogfood；**语法标记显隐从 M4 移除**。「块 trailer 徽记」在 v0.7.0 复核——`blockIds.ts` 已用 `Decoration.replace` + `atomicRanges` 实现行尾 ID 徽记，确认完整后一并从 M4 关闭。依赖口径：只把 `@lezer/markdown` 提为直接依赖并锁版本（`typography.ts` 记录过 isolated 下非直接依赖不可解析的坑），**不引** `@codemirror/language-data`；围栏高亮只接仓库已装语言包。
- 归属冲突裁定：
  - `docs/m3/acceptance.md` §9「v0.6.0 明确不做（留 M4 / v0.9.0）」列了「语法标记显隐（标题 `#` / 强调符 / 代码围栏）」，与本 ADR 冲突。**裁定：该项改归 v0.7.0**；`acceptance.md` §9 是 v0.6.0 的历史记录，按 `docs/README.md` 维护规则 8 不改写历史，由本 ADR 记明裁定（同 ADR-0025 对 §6 的处理）。
  - `docs/m1a/acceptance.md`、`docs/m1a/results.md`、`docs/m1a/archive/*`、`docs/m3/archive/*` 中「语法标记显隐留 M4」的表述同属历史记录，不改写。
  - `docs/roadmap.md` §M4 范围、§1.2 M4 行、§1.3 映射表，与 `docs/design/README.md` 的三处 M4 待办、`docs/m3/results.md` §4 M4 输入、`docs/architecture.md` §7.2 缺口表的时点，是活文档，随本 ADR 同步改为 v0.7.0。
- 后果：
  - 正面：核心语法呈现有独立版本与验收门；契约缺口（强调类、标准 Markdown 构造清单、HTML 注释 / 原生 HTML、单元格内联子集）先补 spec 再实现，符合 spec §0「本文未覆盖的情况：先补本文」与铁律 3 / 4；测试与视觉基线补齐后，此类问题不再静默通过全绿门禁。
  - 负面：v0.7.0 会大面积改变正文像素，55 张 macOS 视觉基线需重拍（`visual-baseline-win32/` 同步失效，Windows 验收仍在 v1.1）；M4 范围缩小但版本号不变（v0.9.0）；新增 `@lezer/markdown` 直接依赖，须满足 architecture §6「依赖最小化 / 每个抽象至少两处使用」——本 ADR 记为引入理由：GFM 基座与标记显隐装饰层共用同一棵语法树，两处使用。
  - 可逆性：spec 条款逐条可回退（§6 登记）；标记显隐装饰层是独立扩展，可整体移除回到「标记常显」；GFM 基座可退回 `markdown()` 裸调（代价是删除线 / 任务列表失去样式）。
- 重估触发：若 v0.7.0 发现某条 §3.1 / §3.5 条款不可实现，须回到本 ADR 修订该条款，而不是在实现里绕过（spec §0）；若 M4 的真实 dogfood 暴露语法呈现问题，按版本纪律开 `v0.7.x` 补丁分支，不回填 M4。

## ADR-0028 · v0.7.1 收口：门禁历史档案豁免、spec v0.43 自相矛盾收口与 frontmatter 呈现

- 日期：2026-12-08
- 状态：接受（v0.7.1 / M3c 收口补丁）
- 背景：v0.7.0（M3c）合入后经审查与自查，确认「机械门禁全绿 ≠ 契约验收」：
  - frontmatter 的 `---` 被标记显隐层当 `HorizontalRule` / `SetextHeading` 隐藏，YAML 首行被套 H2（v0.6.2 起 YAML 就被当正文排版，v0.7.0 把定界符也藏了）；编辑器侧完全没有 frontmatter 概念，而内核 `parser.rs::split_frontmatter` 单独剥离。
  - 让位规则 claim 了 7 个 dialect 数组的**整段**，而各层实际替换的区间窄得多（callout 只替换每行 `> ` 前缀与首行 `[!type]`；链接只替换 `[` 与 `](目标)`，label 是 `cm-link-text` mark），导致 callout 正文 / 链接 label / 页边注里的标记永不隐身；页边注与悬停预览更是 `textContent = 原始源码切片`，完全没有内联渲染。
  - `ensureSyntaxTree(state, doc.length, 50)` 超时后回退到部分树，而两个 StateField 只在 docChanged / 模式切换 / 选区变化时重建，后台解析完成不触发重扫 → 长文档静默失效。
  - 验收链未闭环：无 M3c acceptance/results；README / roadmap 状态滞后；spec §6 的 v0.43 行仍写「本版本只改契约，不改实现」；perf 只在终端跑过、无证据文件；视觉与 E1 未覆盖新语法（构造被追加到 mock 文档末尾，没有任何状态滚到那里）。
  - spec v0.43 自身四处自相矛盾：实体「可见 vs 解码」、让位把 callout 当整块 widget、原子性对 HR / entity / autolink 不一致、标记清单漏 `~~`、`--text-marker` 无判据。
  - 自查另发现两处：内核 `parser.rs` 无 `NodeValue::TaskItem` 分支（任务列表项不产生任何 Block，无块 ID / 无 FTS）；`dialect.ts` 剥 BOM 后判 frontmatter，而内核 `parse_doc` **不剥** BOM（`parser.rs:2326-2333` 锁定）→ 两侧判定相反（铁律 6 漂移）。
- 选项：
  - A. 直接在 v0.7.0 上追加提交并重打 tag——违反「版本号只在对应版本分支上提升」与「合入打 tag 后删同名分支」，且 tag 不可变。
  - B. 只修 P1（frontmatter / 让位 / 长文档），把验收链与 P2/P3 留给 M4——M3c 的 DoD 要求「测试与视觉基线覆盖强调、注释与标记显隐」，不补证据等于再次以「门禁全绿」冒充验收。
  - C. 从 `main` 开 `v0.7.1` 补丁分支，按「门禁 → spec → 实现 → 证据 → 验收」顺序收口全部发现项。
- 决定：C。**v0.7.1 = M3c 收口补丁**，顺序固定为「先改门禁 → 再改 spec（v0.44）→ 实现 → 测试 / 语料 / 视觉 / E1 / perf 证据 → `docs/m3c/` 验收闭环 → 最终门禁绑定发布树」。
- 归属冲突裁定：
  - `check-doc-sync.sh` 规则 6a 曾把 `docs/m3/acceptance.md` 这类**历史验收档案**纳入「必须指向当前 spec」的作用域，与 `docs/README.md` 维护规则 8「历史不重写」冲突；v0.7.0 为过门禁改写了该文件的版本号。**裁定：门禁作用域改为跟随「当前里程碑」单一变量（`CURRENT_MILESTONE_DIR`），历史里程碑档案一律豁免；v0.7.0 改写的版本号已还原为 v0.42。** 同 ADR-0025 的处理：不改写历史，由本 ADR 记明裁定。
  - 「让位规则」的归属：v0.43 的契约文本把 callout 写成「已被 widget 替换的区间」，与 `longformViews.ts:8`「callout 卡片用行装饰绘制（不是块替换）」冲突。**裁定：以实现事实为准收窄契约**——只对其它层**当前实际替换**的区间让位。
  - 实体口径：v0.43 同时写了「实体保持可见」与「实体解码为字符」。**裁定：统一为「解码为字符」，转义符保持可见**（WYSIWYM；隐藏转义会让 `\*` 与 `*` 无法区分）。
  - frontmatter 呈现归属：**归 M3c（v0.7.1）**——折叠为徽记并纳入 §2.7.1 构造清单；编辑器侧的 frontmatter 区间判定必须与内核 `split_frontmatter` / `body_offset` 同口径（含「内核不剥 BOM」这一条）。
- 后果：
  - 正面：契约与实现重新一致；历史档案不再被门禁拖到当前版本；frontmatter / 让位 / 长文档 / 单元格 / 实体 / 语法统一六类缺陷有明确验收项；M3c 首次有 acceptance / results 与 perf 证据。
  - 负面：视觉基线会再次大面积变化（frontmatter 折叠 + 让位收窄），需重拍并零容差复验；`--text-marker` 改为字面色值后与 `--text-secondary` 的对比度由 1.2x 提到 1.66–1.73:1，源码模式下标记更醒目；内核补 `TaskItem` 分支会改变块提取（任务列表项从「无块」变为「有块 + 块 ID」）。
  - 可逆性：门禁作用域是单一变量，改回 `docs/m3` 即可；spec v0.44 的每条修订独立可回退（§6 登记）；frontmatter 折叠组件是独立 StateField，可整体移除回到「原文可见」。
- 重估触发：若 M4 的真实 dogfood 暴露语法呈现问题，按版本纪律开 `v0.7.x` 补丁分支；若发现某条 v0.44 条款不可实现，回本 ADR 修订该条款而不是在实现里绕过（spec §0）。
