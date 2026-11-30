# M1b 分步建设计划：属性、搜索与改链（v0.3.0）

> 状态：**规划完成，待 S0 契约评审**。本文件是 M1b 的步骤、决策与验收口径唯一来源；入口见 [README.md](README.md)。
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
| frontmatter 写回 | 只替换被编辑顶层键的 span；未编辑键、注释、顺序、未知键保持原字节 | 全量 reserialize 会丢注释/顺序，违反“文件是用户资产” |
| 不支持结构 | 被编辑键含锚点/别名/多行块/自定义 tag 时拒绝写入并给出 `INVALID_FRONTMATTER`；UI 保留原值 | 宁可显式失败，不猜用户 YAML 意图 |
| 类型注册表 | M1b **只读** `iris.yaml`；未知键保留；malformed 只告警并禁用类型化写入 | 注册表编辑 UI 归 M2；M1b 先保证读取与校验可靠 |
| 未知类型 | 笔记 `type` 不在注册表时属性只读展示 + 警告；`property.set` 拒绝类型化写入 | 避免用错误 schema 写坏文件 |
| 属性类型 | `text/number/date/checkbox/select/multi_select/note_ref/note_refs`；date 为 `YYYY-MM-DD`；note_ref 只校验路径安全，允许暂时缺失 | 与 spec §2.5 对齐；允许先写引用后建笔记 |
| FTS 范围 | 同一 `.iris` SQLite 内建 FTS5 trigram；索引块文本 + 文档标题；frontmatter 与 Markdown 语法标记不入索引，代码内容仍入索引 | 中文可查、零外部依赖；属性查询留给 M2 的视图 |
| 短查询 | ≥3 个 Unicode 标量走 FTS5；1–2 个字符走 `LIKE` 回退并在结果上标注“短查询” | trigram 对 <3 字符无索引；不假装 1 字符也满足硬预算 |
| 搜索结果 | 返回 `path/title/address/snippet/ranges`，snippet 为纯文本 + 匹配区间；不返回 HTML | 避免 innerHTML 注入；UI 用 React 渲染 `<mark>` |
| 搜索面板 | ⌘⇧F 复用浮层语言（与 ⌘P 同一焦点/遮罩/键盘规则），结果点击打开文档并定位块 | 搜索是瞬态任务，不占右栏常驻 tab |
| 属性面板 | 右侧栏新增“属性”tab（设计屏 5）；一次只写一个键，写后提供单步撤销提示 | 与现有反链/大纲面板一致；降低写回风险 |
| 改链顺序 | 先 `rename` 文件，再按文件逐个重写链接；中途失败返回 `PARTIAL_REWRITE` + 已完成/失败清单，操作幂等可重试 | 文件系统无跨文件事务；显式部分失败优于静默半成功 |
| 冲突 | rename/move 拒绝大小写/NFC 重名、目标已存在、非 `.md`、symlink 目录；不覆盖 | 复用 v0.2.5 路径身份与写入闸门 |
| 插件授权 | S0 只冻结 caller/capability 契约，不实现插件运行时；M1b 命令仍只由宿主调用 | v0.2.5 已决定不造半套鉴权 |
| 索引 schema | S1 升 v4：`properties` 规范化表；S4 升 v5：FTS5 虚拟表；索引仍是可丢弃缓存 | 两步各自可回滚；为 M2 视图查询留稳定形状 |

## 3. 步骤总表

| 步骤 | 施工文档 | 目标 | 退出条件 | 依赖 |
|---|---|---|---|---|
| S0 | [s0-contract.md](s0-contract.md) | 契约与语料 | spec/commands/ADR/设计屏 5 评审通过；语料文件入库 | M1a v0.2.6 |
| S1 | [s1-properties-read.md](s1-properties-read.md) | 属性读取与类型注册表 | frontmatter/类型解析、schema v4、只读 IPC 与 E2 测试 | S0 |
| S2 | [s2-property-write.md](s2-property-write.md) | `property.set` 写回 | 单键 span 写回、冲突/非法值、注释保留测试 | S1 |
| S3 | [s3-properties-panel.md](s3-properties-panel.md) | 属性面板 | 屏 5 可用；类型化编辑/空值/非法值/窄屏；E1 磁盘 | S1/S2 |
| S4 | [s4-search-fts.md](s4-search-fts.md) | FTS5 与搜索面板 | 2k/20k 查询预算；⌘⇧F、结果定位；E1 | S1 |
| S5 | [s5-rename-rewrite.md](s5-rename-rewrite.md) | rename/move 与改链 | 20 次改名零断链；部分失败可重试；E1 | S1/S4 |
| S6 | [s6-closeout.md](s6-closeout.md) | 收口与验收 | DoD 全过；M1b acceptance/results/evidence；tag v0.3.0 | S0–S5 |

S0–S5 在同一 `v0.3.0` 分支内按顺序提交；S4 与 S5 可在 S3 前并行做内核，但 UI 接线按表推进。发现缺陷开 `v0.3.x` 补丁分支，不混入 M1c/M2。

## 4. 分步详情

### [S0 · 契约与语料](s0-contract.md)

**交付**

- spec 更新并登记 v0.23：§2.4 改链语义、§2.5 属性/frontmatter 写回边界、§4.1 FTS 口径与短查询规则。
- commands 评审并冻结参数：`property.set`、`doc.rename`、`doc.move`、`links.rewrite`、`search.fullText`；补只读 IPC `properties_get`、`types_get`、`search_full_text`。
- ADR：类型注册表身份与迁移；FTS5 与文件真相一致性；插件 caller/capability 契约（仅记录，不实现）。
- 语料：frontmatter（注释/顺序/锚点/多行/坏 YAML）、八类属性、rename（同目录/跨目录/同文档块引用/相对路径/大小写/NFC）、搜索（中英混排/1–3 字符）。
- 设计屏 5 评审：字段密度、类型控件、空值/非法值、窄屏堆叠。

**退出条件**：spec/commands/ADR 评审通过；语料文件与 golden JSON 入库；不写功能实现。

### [S1 · 属性读取与类型注册表](s1-properties-read.md)

**交付**

- 新 `metadata`/`properties` 内核模块：严格 YAML 子集解析、顶层键 span、八类值归一化；frontmatter 未闭合沿用现有 `frontmatter_error`。
- `iris.yaml` 读取：`dialect/types/plugins.enabled`，未知键保留；类型定义校验（select options、multi_select 等）。
- schema v4：`properties(doc_id,key,type,value_json,ordinal)` + 必要索引；`documents` 不复制属性正文。
- 只读 IPC：`properties_get(doc)`、`types_get()`；索引不可用/坏 frontmatter 的显式状态。
- 测试：八类值、注释/顺序读回、坏 YAML 隔离、NFD 文档、2k 属性读取预算。

**退出条件**：E2 全绿；只读 IPC 有 Rust/TS 绑定；不改任何 vault 文件。

### [S2 · `property.set` 写回](s2-property-write.md)

**交付**

- 单键 span 写回器：只替换目标键值；缺失键在闭合 `---` 前插入；保留 CRLF/LF。
- `property.set`：`doc/key/value/expectedHash`；按类型注册表校验；未知类型/非法值/坏 frontmatter 拒绝；通过 `write_doc` 保留 mode/mtime 语义。
- 冲突：`expectedHash` 不匹配返回 `WRITE_CONFLICT`；写后同步索引与 `properties_get`。
- 空值语义：`null` 删除该顶层键；空字符串/空列表保留为空值。测试覆盖注释/顺序保留、八类往返、锚点/多行拒绝、并发外部修改。

**退出条件**：E2 + 写盘 hash/mode 测试；任何失败不产生半截 frontmatter。

### [S3 · 属性面板](s3-properties-panel.md)

**交付**

- 右栏“属性”tab（设计屏 5）；字段按类型渲染：text/number/date/checkbox/select/multi_select/note_ref(s)。
- 编辑一次一个键；非法值就地提示；未知类型/坏注册表只读 + 警告；空态“这篇笔记还没有信息字段”。
- 写后单步撤销提示（写回旧值；撤销失败不谎报成功）。
- 窄屏右栏收起/堆叠；键盘可达；不引入组件库皮肤。
- E1：真实应用改属性 → 磁盘 frontmatter 保留注释/顺序；坏值不落盘。

**退出条件**：屏 5 E1 截图与磁盘证据；`property.set` 命令目录/面板一致。

### [S4 · FTS5 与搜索面板](s4-search-fts.md)

**交付**

- schema v5 FTS5 trigram：块文本 + 文档标题；保存/监听/重建时增量维护；损坏可从 vault 重建。
- `search_full_text(query, limit?)` 只读 IPC + `search.fullText` 公共命令；返回 `path/title/address/snippet/ranges/score`。
- 查询：≥3 标量用 FTS5；1–2 标量 `LIKE` 回退并标注；特殊字符转义；标题加权；结果去重/排序。
- ⌘⇧F 浮层：输入、结果列表、键盘上下/Enter、空态/错误态；点击打开文档并定位块。
- 性能：2k/20k 首次结果 <50ms（≥3 字符）；索引体积仍 <文本 ×3；短查询单独记录。

**退出条件**：E3 预算 + E1 搜索/定位证据；FTS 重建不修改 vault。

### [S5 · rename/move 与 `links.rewrite`](s5-rename-rewrite.md)

**交付**

- `doc.rename(path,newName)`、`doc.move(path,newFolder)`：校验/冲突/原子 rename；保留 mode/xattr；更新打开会话与索引。
- `links.rewrite(oldPath,newPath)`：按解析后的目标匹配，只改 destination span；保留显示文本、快照、fragment、`{.embed}`；同文档 `#^id` 不动。
- 部分失败：`PARTIAL_REWRITE` 返回 `rewritten/failed`；重试幂等；索引/反链最终一致。
- 测试：20 次改名零断链、相对路径/跨目录/同文档块引用/大小写/NFC、外部改名仍按悬空处理。
- E1：文件树/命令面板触发 rename/move，磁盘链接全部存活。

**退出条件**：20 次改名 E1；失败注入不产生坏链接；路径身份规则复用 v0.2.5。

### [S6 · 收口与验收](s6-closeout.md)

**交付**

- `docs/m1b/acceptance.md`（唯一 pass/fail 矩阵）与 `results.md`（性能/残余）；证据 `docs/m1b/evidence/v0.3.0/`。
- 100 条真实文献属性语料；搜索、属性、改链 E1 全跑；性能 strict/规模门禁。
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
- 搜索预算按 spec §4.1；1–2 字符查询标注为回退，不冒充 FTS 达标。
- M1b 证据只写 `docs/m1b/evidence/v0.3.0/`，不覆盖 M1a 的 `docs/m1a/evidence/`。

## 6. 门禁与工具

- Rust：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- 前端：`pnpm typecheck`、`pnpm lint`、`pnpm test`、`pnpm build`。
- 版本/边界：`bash scripts/check-version.sh 0.3.0`、`bash scripts/check-boundaries.sh`。
- 性能：`perf-gui.sh` 在 S6 支持输出目录参数或新建 M1b 脚本，禁止覆盖 M1a 证据；FTS 用显式 bench。
- 规模：夜间继续跑 20k/500MB；M1b 新增 FTS 查询预算。
- 每个写入类步骤都要有失败注入（hash 冲突、只读、坏 frontmatter、部分改链）。

## 7. 风险与回退

| 风险 | 影响 | 缓解 |
|---|---|---|
| YAML 锚点/多行/注释写回 | 写坏用户 frontmatter | 只改顶层键 span；不支持结构显式拒绝；语料覆盖 |
| 1–2 字符中文查询 | 50ms 预算不达标 | LIKE 回退 + 标注；S0 冻结口径；必要时限制结果数 |
| FTS 索引体积 | 超文本 ×3 | 只索引块文本+标题；20k 实测；超预算裁字段/优化 |
| 多文件改链中断 | 半改写 | 显式 `PARTIAL_REWRITE` + 幂等重试；不静默成功 |
| 属性面板密度/窄屏 | 不可用 | 屏 5 评审；字段行 28–32px；右栏收起/堆叠 |
| 类型注册表 malformed | 属性不可写 | 告警 + 只读；保留原文件；M2 再做注册表编辑 |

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
