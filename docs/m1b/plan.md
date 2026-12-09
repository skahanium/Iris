# M1b 分步建设计划：属性、搜索与改链（v0.3.0）

> **归档说明**：本文件是 M1b 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**S0–S6 完成，M1b（macOS）技术验收通过；DoD 真实文献为 PARTIAL/curated**。本文件是 M1b 的步骤、决策与验收口径唯一来源；入口见 [README.md](README.md)。
> 分支：`v0.3.0`（从 `main` 新建）· 版本：0.3.0 · 契约：[spec.md](../spec.md) · 命令：[commands.md](../commands.md) · 平台：[platforms.md](../platforms.md)
> 前置：M1a 已收口到 v0.2.6；v0.2.0–v0.2.6 tag 不动。

## 1. 目标与 DoD

M1b 把 vault 从“可链接的 Markdown”推进到“可查询、可整理的知识库”：

- **属性**：frontmatter 可读、可校验、可安全写回；类型注册表来自 `iris.yaml`。
- **搜索**：SQLite FTS5 全文检索，⌘⇧F 搜索面板；首次结果 <50ms。
- **改链**：文件重命名/移动后全库链接存活；失败显式、可重试。
- **DoD**：≥100 条真实文献带属性（若只有人工构造语料，标 PARTIAL/curated，不冒充真实 dogfood）；同一文件重命名 20 次无断链；`property.set` 与命令目录一致；搜索与属性均有 E1 磁盘/界面证据。

## 2. 已定决策

| 议题 | 决定 | 理由 |
|---|---|---|
| frontmatter 写回 | 只替换被编辑顶层键的 span；未编辑键、注释、顺序、未知键保持原字节；插入覆盖 `---` 与 `...` 两种闭合符 | 全量 reserialize 会丢注释/顺序，违反“文件是用户资产” |
| 不支持结构 | 被编辑键含锚点/别名/多行块/自定义 tag 时拒绝写入并给出 `INVALID_FRONTMATTER`；UI 保留原值 | 宁可显式失败，不猜用户 YAML 意图 |
| 活动缓冲自写 | `property.set` / `links.rewrite` 改到活动文档时：先 `ensureSaved` → 写 → `readDoc` → `attachDoc` 重挂缓冲与协调器 hash；CM6 撤销栈重置，属性提供单步撤销，改链只提供部分失败重试 | 复用 `block.freeze` 的既有模式；禁止旧缓冲回滚新字节 |
| 类型注册表 | M1b **只读** `iris.yaml`；属性定义支持 `key: text` 简写或 `{type,label?,options?}`；未知键保留；malformed 只告警并禁用类型化写入 | 注册表编辑 UI 归 M2；`label` 是中文显示标签的唯一来源，缺失时回退键名 |
| 未知类型 | 笔记 `type` 不在注册表时属性只读展示 + 警告；`property.set` 拒绝类型化写入；`type` 键本身豁免“已声明属性”检查，值必须是注册表类型（注册表为空时只读提示） | 避免用错误 schema 写坏文件；同时允许从零选择类型 |
| 属性类型 | `text/number/date/checkbox/select/multi_select/note_ref/note_refs`；date 为 `YYYY-MM-DD`；text 拒绝换行；note_ref 为 vault 内安全路径（NFC 归一、不带 `%` 编码），允许暂时缺失 | 与 spec §2.5 对齐；单行输入不产生多行 YAML |
| 属性面板 | 右侧栏 tab 顺序 `大纲 / 反链 / 属性`；无类型时先选类型，已类型笔记也可更换类型；注册表字段按 `property_order` 展示并以空行占位，支持“添加字段”和显式“删除字段”；空输入提交 `""`，删除提交 `null`；rating 用 number 输入，星级控件留 M4 评估 | 与现状/屏 5 对齐；从零整理笔记必须有入口 |
| FTS 范围 | 同一 `.iris` SQLite 内建 FTS5 trigram；**按块一行**（doc/address/block_id/text）；标题匹配走 `documents.title`，不重复进 FTS | 返回可按块定位；避免标题重复导致索引膨胀 |
| 短查询 | ≥3 个 Unicode 标量走 FTS5；1–2 个字符走 `LIKE` 回退并标“短查询”；2k 短查询硬门槛 <100ms，20k 只记录不判缺陷 | trigram 对 <3 字符无索引；把排除写进 spec §4.1，避免字面 FAIL |
| 搜索结果 | 固定 `{path,title,address:string|null,snippet,ranges,score,short_query}`；`ranges` 为 UTF-16 半开区间 `[start,end)`，相对 `snippet`；snippet 纯文本，不返回 HTML | 与项目偏移口径一致；UI 用 React 渲染 `<mark>` |
| 搜索面板 | ⌘⇧F 复用浮层语言（与 ⌘P 同一焦点/遮罩/键盘规则），结果点击打开文档并定位块；UI 用只读 IPC，插件用公共命令，二者共享同一实现 | 搜索是瞬态任务，不占右栏常驻 tab；避免双入口分叉 |
| 搜索预算 | ≥3 字符在 2k 与 20k 均为首次结果 <50ms 硬门槛；短查询按上行单独预算；独立 `perf-search.sh --strict`，不混入 GUI strict | 明确规模与查询长度，避免 S6 扯皮 |
| 改链顺序 | 先 `rename` 文件，再按文件逐个重写链接；`doc.rename`/`doc.move` 返回成功 + `partial/rewritten/failed`，内部 `links.rewrite` 可返回 `PARTIAL_REWRITE` | 文件已改名就是成功；部分失败必须显式但不误导为改名失败 |
| 出链重定基 | `doc.move` 跨目录时，被移文档自身相对出链（含图片/附件目标）按原目标重定基到新目录；`doc.rename` 不换目录，出链不动 | 换目录后相对基变化，不 rebase 会把出链写断；S0 语料已含该向量 |
| 冲突 | rename/move 拒绝目标已存在、非 `.md`、symlink 目录、NFC 重名；大小写-only 重命名排除源文件自身，必要时用临时名两步完成；不覆盖 | 允许 `foo.md → Foo.md`，同时保证不产生两个仅大小写不同的文件 |
| 崩溃残留 | 不引入跨文件 journal：进程在 rename 与改链之间崩溃时可能留下悬空链接，索引可见但 M1b 不自动重放；M2 评估 repair/journal | 铁律 1 不允许把 `.iris` 当第二真相；先如实记录残余 |
| `tag:` 归属 | S0 把 spec §3.2 的 `tag:` 从 M1b 移到 M2（视图/属性查询）；M1b 只交付文件名 `all:` 与 ⌘⇧F 全文搜索 | 避免契约承诺无人交付；tag 过滤属于属性查询 |
| 插件授权 | S0 冻结 caller/capability 契约（ADR-0011 是 ADR-0007 的细化，不是平行新决策），不实现插件运行时；M1b 命令仍只由宿主调用 | v0.2.5 已决定不造半套鉴权 |
| 索引 schema | S1 升 v4：`properties` 规范化表；S4 升 v5：FTS5 块表；索引仍是可丢弃缓存 | 两步各自可回滚；为 M2 视图查询留稳定形状 |

## 3. 步骤总表

| 步骤 | 施工文档 | 目标 | 退出条件 | 依赖 |
|---|---|---|---|---|
| S0 | [s0-contract.md](archive/s0-contract.md) | 契约与语料 | spec/commands/ADR/设计屏 5 评审通过；语料文件入库 | M1a v0.2.6 |
| S1 | [s1-properties-read.md](archive/s1-properties-read.md) | 属性读取与类型注册表 | frontmatter/类型解析、schema v4、只读 IPC 与 E2 测试 | S0 |
| S2 | [s2-property-write.md](archive/s2-property-write.md) | `property.set` 写回 | 单键 span 写回、冲突/非法值、注释保留测试 | S1 |
| S3 | [s3-properties-panel.md](archive/s3-properties-panel.md) | 属性面板 | 屏 5 可用；类型化编辑/空值/非法值/窄屏；E1 磁盘 | S1/S2 |
| S4 | [s4-search-fts.md](archive/s4-search-fts.md) | FTS5 与搜索面板 | 2k/20k 查询预算；⌘⇧F、结果定位；E1 | S1 |
| S5 | [s5-rename-rewrite.md](archive/s5-rename-rewrite.md) | rename/move 与改链 | 20 次改名零断链；部分失败可重试；E1 | S1 |
| S6 | [s6-closeout.md](archive/s6-closeout.md) | 收口与验收 | DoD 全过；M1b acceptance/results/evidence；tag v0.3.0 | S0–S5 |

S0–S5 在同一 `v0.3.0` 分支内按顺序提交；S4 与 S5 互不依赖，可在 S3 前并行做内核，但 UI 接线按表推进。发现缺陷开 `v0.3.x` 补丁分支，不混入 M1c/M2。

## 4. 分步详情

### [S0 · 契约与语料](archive/s0-contract.md)

**交付**

- spec 更新并登记 v0.23：§2.4 改链语义；§2.5 属性/label/类型注册表/frontmatter 写回边界；§3.1 活动缓冲自写；§3.2 `tag:` 移 M2；§4.1 FTS 规模/短查询；§4.2 属性读取目标线。
- commands 评审并冻结参数：`property.set`、`doc.rename`、`doc.move`、`links.rewrite`、`search.fullText`；补只读 IPC `properties_get`、`types_get`、`search_full_text`；注明 UI 用 IPC、插件用命令。
- ADR：类型注册表身份与迁移（含 label）；FTS5 与文件真相一致性（块行/contentless 形态）；插件 caller/capability 契约（ADR-0011 细化 ADR-0007，不实现）。
- 语料：frontmatter（注释/顺序/锚点/多行/坏 YAML/`...` 闭合）、八类属性、rename（同目录/跨目录/同文档块引用/相对路径/大小写/NFC）、搜索（中英混排/1–3 字符）。
- 设计屏 5 评审：tab 顺序 `大纲/反链/属性`、字段密度、类型控件、label、添加/删除字段、rating 数值输入、空值/非法值、窄屏右栏收起（不做堆叠）。

**退出条件**：spec/commands/ADR 评审通过；语料文件与 golden JSON 入库；不写功能实现。

### [S1 · 属性读取与类型注册表](archive/s1-properties-read.md)

**交付**

- 新 `metadata`/`properties` 内核模块：严格 YAML 子集解析、顶层键 span、八类值归一化；frontmatter 未闭合沿用现有 `frontmatter_error`。
- `iris.yaml` 读取：`dialect/types/plugins.enabled`，未知键保留；属性定义支持 `key: text` 与 `{type,label?,options?}`；label 缺失回退键名。
- schema v4：`properties(doc_id,key,type,value_json,ordinal)` + 必要索引；`documents` 不复制属性正文；新键 ordinal 追加到末尾。
- 只读 IPC：`properties_get(doc)` 固定返回 `{doc,type,properties:[{key,type,value}],warnings}`（不含 raw）；`types_get()` 返回注册表快照或错误。
- 测试：八类值、注释/顺序读回、坏 YAML 隔离、NFD 文档；2k 单文档属性读取只记录并对照 16ms 目标线，不引用不存在的硬门槛。

**退出条件**：E2 全绿；只读 IPC 有 Rust/TS 绑定；不改任何 vault 文件。

### [S2 · `property.set` 写回](archive/s2-property-write.md)

**交付**

- 单键 span 写回器：只替换目标键值；缺失键在闭合 `---` 或 `...` 前插入；保留 CRLF/LF；text 值含换行拒绝。
- `property.set`：`doc/key/value/expectedHash`；按类型注册表校验；`type` 键豁免“已声明属性”，值须为注册表类型；未知类型/非法值/坏 frontmatter 拒绝；通过 `write_doc` 保留 mode/mtime 语义。
- 活动文档：先 `ensureSaved`，写后 `readDoc` → `attachDoc` 重挂缓冲与协调器 hash；CM6 撤销栈重置，面板用单步撤销提示补偿。
- 冲突：`expectedHash` 不匹配返回 `WRITE_CONFLICT`；写后同步索引与 `properties_get`。
- 空值语义：`null` 删除该顶层键；空字符串/空列表保留为空值。测试覆盖注释/顺序保留、八类往返、锚点/多行拒绝、`...` 闭合、并发外部修改。

**退出条件**：E2 + 写盘 hash/mode 测试；任何失败不产生半截 frontmatter。

### [S3 · 属性面板](archive/s3-properties-panel.md)

**交付**

- 右栏 tab 顺序 `大纲/反链/属性`；无类型笔记先选注册表类型，已类型笔记通过类型选择器更换；注册表字段按 `property_order` 展示。
- 注册表字段以空行占位，支持“添加字段”和显式“删除字段”；label 来自 `iris.yaml`，缺失回退键名。
- 八类控件：text/number/date/checkbox/select/multi_select/note_ref(s)；rating 用 number 输入，星级控件留 M4。
- 空输入提交 `""`，删除字段提交 `null`；非法值就地提示；未知类型/坏注册表只读 + 警告；空态“这篇笔记还没有信息字段，点此添加”。
- 写后单步撤销提示（写回旧值；撤销失败不谎报成功）。
- 窄屏右栏自动收起（M1b 不做堆叠）；键盘可达；不引入组件库皮肤。
- E1：真实应用改属性 → 磁盘 frontmatter 保留注释/顺序；坏值不落盘。

**退出条件**：屏 5 E1 截图与磁盘证据；`property.set` 命令目录/面板一致。

### [S4 · FTS5 与搜索面板](archive/s4-search-fts.md)

**交付**

- schema v5 FTS5 trigram：**按块一行**（external-content 仅 `text`，rowid=`blocks.id`；doc/address 由 `blocks` 关联）；标题匹配走 `documents.title`，不重复进 FTS；保存/监听/重建增量维护。
- `search_full_text(query, limit?)` 只读 IPC + `search.fullText` 公共命令，共享同一实现；固定返回 `{path,title,address,snippet,ranges,score,short_query}`，ranges 为相对 snippet 的 UTF-16 半开区间。
- 查询：≥3 标量用 FTS5；1–2 标量 `LIKE` 回退并标注；特殊字符转义；标题加权；结果去重/排序。
- ⌘⇧F 浮层：输入、结果列表、键盘上下/Enter、空态/错误态；点击打开文档并定位块。
- 性能：≥3 字符在 2k/20k 首次结果 <50ms；短查询 2k <100ms 硬门槛、20k 只记录；索引体积 <文本 ×3；独立 `perf-search.sh --strict`。

**退出条件**：E3 预算 + E1 搜索/定位证据；FTS 重建不修改 vault。

### [S5 · rename/move 与 `links.rewrite`](archive/s5-rename-rewrite.md)

**交付**

- `doc.rename(path,newName)`、`doc.move(path,newFolder)`：校验/冲突/原子 rename；大小写-only 允许（排除源自身，必要时临时名两步）；保留 mode/xattr；更新打开会话与索引。
- `links.rewrite(oldPath,newPath)`：按解析后的目标匹配，只改 destination span；保留显示文本、快照、fragment、`{.embed}`；同文档 `#^id` 不动。
- 部分失败：`doc.rename`/`doc.move` 成功返回 `{path,partial,rewritten,failed}`；内部 `links.rewrite` 返回 `PARTIAL_REWRITE`；重试幂等。
- 活动文档：被改链波及的活动文档先 `ensureSaved`，写后 `readDoc` → `attachDoc` 重挂；其他打开标签更新路径/从磁盘重读。
- 崩溃残留：不引入 journal；rename 与改链之间崩溃可能留下悬空链接，M1b 不自动重放，M2 评估 repair。
- 测试：20 次改名零断链、相对路径/跨目录/同文档块引用/大小写/NFC、外部改名仍按悬空处理。
- E1：文件树/命令面板触发 rename/move，磁盘链接全部存活。

**退出条件**：20 次改名 E1；失败注入不产生坏链接；路径身份规则复用 v0.2.5。

### [S6 · 收口与验收](archive/s6-closeout.md)

**交付**

- `docs/m1b/acceptance.md`（唯一 pass/fail 矩阵）与 `results.md`（性能/残余）；证据 `docs/m1b/evidence/v0.3.0/`。
- 100 条真实文献属性语料（S3 起用面板开始积累，S6 只验收；不足则标 PARTIAL/curated）；搜索、属性、改链 E1 全跑；性能 strict/规模门禁。
- 文档同步：M1b README/roadmap/platforms/README；spec 版本与决策记录。
- 版本 0.3.0 三处同步；`check-version.sh 0.3.0`、`check-boundaries.sh`。
- 验收通过后合入 `main`，打 annotated tag `v0.3.0`。

**退出条件**：DoD 全过；已知残余显式记录；M1c/M2 入口接续。

## 5. 验收与证据

| 级别 | 用途 |
|---|---|
| E1 | 真实应用 + vault + 磁盘/审计：属性写回、搜索定位、rename 20 次、坏值/冲突 |
| E2 | 内核/会话：frontmatter/类型/属性表/改链/部分失败 |
| E3 | bench/模拟：2k/20k FTS、属性读取、索引体积 |
| S | 环境性 SKIP；不得计入通过 |

- 所有 DoD 必须有 E1 或显式降级理由；release 冷启动与真实 dogfood 不冒充。
- 搜索预算按 spec §4.1：≥3 字符 2k/20k <50ms；1–2 字符 2k <100ms、20k 记录，结果标 `short_query`。
- M1b 证据只写 `docs/m1b/evidence/v0.3.0/`，不覆盖 M1a 的 `docs/m1a/evidence/`。

## 6. 门禁与工具

- Rust：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- 前端：`pnpm typecheck`、`pnpm lint`、`pnpm test`、`pnpm build`。
- 版本/边界：`bash scripts/check-version.sh 0.3.0`、`bash scripts/check-boundaries.sh`。
- 性能：`perf-gui.sh --strict` 保持冷启动/内存/输入；新增 `perf-search.sh --strict` 断言 FTS 2k/20k 与短查询；两者都输出 M1b 证据目录，禁止覆盖 M1a。
- 规模：夜间继续跑 20k/500MB；M1b 新增 FTS 查询与属性读取记录。
- 每个写入类步骤都要有失败注入（hash 冲突、只读、坏 frontmatter、部分改链）。

## 7. 风险与回退

| 风险 | 影响 | 缓解 |
|---|---|---|
| YAML 锚点/多行/注释写回 | 写坏用户 frontmatter | 只改顶层键 span；不支持结构显式拒绝；语料覆盖 |
| 活动缓冲回滚自写 | 属性/改链被自动保存冲掉 | 写前 ensureSaved，写后 readDoc/attachDoc；CM6 撤销栈取舍写明 |
| 1–2 字符中文查询 | 无法走 FTS，全表扫描 | LIKE 回退 + 短查询预算（2k <100ms，20k 记录）；S0 写进 spec |
| FTS 索引体积 | 超文本 ×3 | 块行只索引正文；标题走 documents；20k 实测；超预算裁字段/优化 |
| 多文件改链中断 | 半改写/悬空 | `doc.rename` 返回 partial + 幂等重试；崩溃残留写入 results，不伪造自动恢复 |
| 属性面板密度/窄屏 | 不可用 | 屏 5 评审；字段行 28–32px；右栏 ≤880px 收起，不做堆叠 |
| 类型注册表 malformed | 属性不可写 | 告警 + 只读；保留原文件；M2 再做注册表编辑 |
| label/添加字段缺失 | 无法从零整理笔记 | 注册表 label + 类型选择 + 空行占位/添加/删除字段进 S0 评审 |

回退：FTS 不达标时保留 ⌘P 代理并记录；属性写回不支持的结构退化为只读；rename 部分失败可重试，不引入数据库事务。

## 8. 分支与版本

- 当前分支 `v0.3.0`，版本 0.3.0；M1b 的 S0–S6 都在此分支。
- 缺陷修复开 `v0.3.x` 补丁分支；不把 M1c/M2 工作混入。
- 验收通过后在 `main` 的合并提交打 annotated tag `v0.3.0`；旧 tag 不动。

## 9. 明确不做

- 视图 DSL/看板/设置面板（M2）；导出（M3）；附件预览/外部打开；插件运行时。
- 属性注册表编辑 UI、公式属性、rollup、属性批量编辑。
- 完整 frontmatter 源码编辑器；只做单键安全写回。
- 用数据库替代文件真相；用全文索引替代属性查询。
