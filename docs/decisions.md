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
