# M2 分步建设计划：视图与设置（v0.4.0）

> **归档说明**：本文件是 M2 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**S0–S6 完成（2026-12-03）**。DoD 10/10 + git 版本化、E1 成功路径 + 失败注入、性能观测、acceptance/results/evidence 齐备；合入 `main` + tag 见 [results.md](results.md) §5。本文件是 M2 的步骤、决策与验收口径唯一来源；入口见 [README.md](README.md)。
> 分支：`v0.4.0`（从 `main` 新建）· 版本：0.4.0 · 契约：[spec.md](../spec.md)（v0.30）· 命令：[commands.md](../commands.md) · 平台：[platforms.md](../platforms.md)
> 前置：M1b 已收口（v0.3.0 主验收 + v0.3.1 自检补丁）；`v0.3.x` tag 不动。

## 1. 目标与 DoD

M2 把「文件即数据库」从属性推进到**视图**：以 Markdown 笔记为视图定义，用查询取行、用表格/看板呈现，并补齐设置薄壳：

- **设置**：深浅主题、正文字号、正文栏宽、关于；应用级偏好，不写 vault。
- **视图**：`type: view` 笔记解析 + 查询（DSL）；表格（只读 → 单元格编辑/行创建）；看板（`group` 拖拽换列）；侧栏数据库分区。
- **DoD**：复现 10 个代表性查询（类型/评分/状态过滤、多字段排序、分组、反向链接关联）；视图文件可被 git 版本化（diff 可读、合并可解）；设置项重启后保持且不触碰 vault 文件。

## 2. 已定决策

| 议题 | 决定 | 理由 |
|---|---|---|
| 设置面板范围 | M2 只做深浅主题、正文字号、正文栏宽、关于；字体/强调色/段首缩进留 M4 | spec §3.5 与 design README 已分层；防范围蔓延 |
| 偏好落盘 | 应用级 prefs（跨 vault）；不写 `vault/`、不写 `iris.yaml` | spec §2.5 偏好/schema 分界（vault 级偏好已废除） |
| 视图真相 | 视图 = `type: view` 的 Markdown 笔记（真相层）；布局/查询在正文 `iris` 块，说明文字随文 | spec §2.6；可 git 版本化是 DoD |
| DSL 分层交付 | S2 最小集（`= != > < >= <=`、`and`、`sort`、`columns`、`limit`）→ S4 补全 v0.5（`not`/括号、`contains/starts_with/is_empty/is_not_empty/in`） | roadmap「先薄表格、不等查询完全成熟」；golden 10 查询反推最小集 |
| 单元格编辑 | 复用 `property.set`（`expectedHash`/活动缓冲协议/单步撤销），不进 CM6 撤销 | spec §3.3；M1b S2/S3 机制直接复用，零新写路径 |
| 行创建 | `view.addRow` 按视图 `folder` 新建笔记，名字可改；`folder` 未填不允许新建行 | spec §2.6/§3.3 |
| 看板拖拽 | 拖拽换列 = 写回 `group` 指定的分组属性；写后单步撤销 | spec §3.3 |
| 视图本地状态 | 列宽/排序/折叠为本地状态，落 `.iris/`（可丢弃、不进 vault） | spec §2.1（本地状态）/§3.3（排序为视图本地状态） |
| `tag:` 归属 | 文件树 `tag:` 过滤在 M2 交付；与 `tags`（multi_select）字段口径绑定 | spec §3.2（S0 已从 M1b 移出） |
| 10 查询语料先行 | golden JSON 先于实现；S2/S4/S5 按向量分批复现，S6 全量验收 | M1b 语料纪律（金样执行对拍）延续 |
| 注册表编辑 UI | **后移 M3 评估**（ADR-0013）；M2 维持注册表只读 + 手编 `iris.yaml` | 设置面板不承载 schema（设计分界）+ M2 已满；ADR-0009 已修订 |
| 反向链接关联查询 | **扩保留字段**（ADR-0012）：`backlinks`（来源路径列表）+ `backlinks_count`；复用 contains/in/is_empty，可排序高被引 | 不扩图查询语法；数据源 = 既有 links 索引 |
| 视图设计基线 | **S0 已产出屏 7/8**（表格/看板），结论回写 design README；S3/S5 只消费该基线 | 原 mockups 仅 1–6，无视图屏——已补齐 |

## 3. 步骤总表

| 步骤 | 施工文档 | 目标 | 退出条件 | 依赖 |
|---|---|---|---|---|
| S0 | [s0-contract.md](archive/s0-contract.md) | 契约与设计 | spec/commands/ADR/10 查询语料/视图设计评审通过 | M1b v0.3.1 |
| S1 | [s1-settings.md](archive/s1-settings.md) | 设置面板薄壳 | 四项可用、持久化、命令登记；不写 vault | S0 |
| S2 | [s2-view-kernel.md](archive/s2-view-kernel.md) | 视图解析与最小查询 | 最小集与 golden 对拍；只读 IPC | S0 |
| S3 | [s3-table-view.md](archive/s3-table-view.md) | 只读薄表格 | 表格可看可排序；E1 截图/磁盘证据 | S2 |
| S4 | [s4-query-tag.md](archive/s4-query-tag.md) | DSL 全量 + `tag:` | 10 查询全量复现；`tag:` 过滤可用 | S2 |
| S5 | [s5-board-edit.md](archive/s5-board-edit.md) | 编辑/看板/视图管理 | 单元格编辑+行创建+看板拖拽+数据库分区；演示可跑 | S3/S4 |
| S6 | [s6-closeout.md](s6-closeout.md) | 收口与验收 | DoD 全过；acceptance/results/evidence；tag v0.4.0 | S0–S5 |

S0–S5 在同一 `v0.4.0` 分支内按顺序提交；S1 与 S2 无相互依赖、可并行；S4 与 S5 的内核部分可并行，UI 接线按表推进。发现缺陷开 `v0.4.x` 补丁分支，不混入 M3。

## 4. 分步详情

### [S0 · 契约与设计](archive/s0-contract.md)

**交付**

- spec 升 v0.26：§2.6 DSL 最小/全量分层标注；`tag:` 查询口径；§3.5 设置契约细化（偏好读写/错误态）；视图本地状态边界（`.iris`）。
- commands 冻结：`app.openSettings`、`view.create`、`view.addRow`；只读 IPC（视图清单/视图查询，命名 S0 定）；参数/返回/错误。
- ADR：反链关联查询的 DSL 表达；注册表编辑 UI 归属；视图本地状态存储。
- 语料：10 个代表性查询 golden JSON（类型/评分/状态过滤、多字段排序、分组、反向链接关联）+ 反例；设置面板状态语料。
- 设计评审：表格/看板视图屏基线（行高/列宽/排序指示/空态/看板卡片/窄屏）；屏 6 设置评审。

**退出条件**：契约/语料/设计评审通过；不写功能实现。

### [S1 · 设置面板薄壳](archive/s1-settings.md)

**交付**

- `app.openSettings` 登记实现；齿轮入口；半透明墨色遮罩浮层（屏 6）。
- 四项：主题深浅、正文字号、正文栏宽、关于；应用级 prefs 持久化；改后即时生效（token 消费既有机制）。
- 错误态（prefs 读写失败回退默认）；键盘可达；不写 vault。

**退出条件**：四项可用且重启保持；E1 证据（截图 + vault 零写入对账）。

### [S2 · 视图内核](archive/s2-view-kernel.md)

**交付**

- `type: view` 笔记解析：frontmatter（`name/layout/folder`）+ 正文 `iris` 块（DSL 最小子集）；坏语法就地报错不拖垮文档。
- 查询内核：字段（frontmatter 键 + `title/path/created/modified`）+ 最小 where/sort/columns/limit；缺失字段取空值、比较区分大小写、类型不符标错不丢弃（spec §2.6 语义）。
- 只读 IPC：视图清单 + 单视图查询；查询错误结构化返回（供视图顶部展示）。

**退出条件**：最小集与 golden 对拍通过；E2 全绿；不碰 UI。

### [S3 · 只读薄表格](archive/s3-table-view.md)

**交付**

- 打开 `type: view` 笔记 → 表格渲染（列 = columns，行 = 笔记）；说明文字仍可见（视图=笔记）。
- 列宽记忆、排序交互（视图本地状态）、空态/错态/窄屏；键盘可达；样式走「砚」token。
- 行点击跳转笔记（复用既有导航）。

**退出条件**：E1 真实应用打开文献库视图、排序/列宽生效；磁盘/`.iris` 证据。

### [S4 · 查询补全与 `tag:`](archive/s4-query-tag.md)

**交付**

- DSL v0.5 全量：`not`/括号、`contains/starts_with/is_empty/is_not_empty/in`；`group` 子句 S2 已解析/返回（为 S5 看板渲染备好）。
- `tag:` 文件树过滤（口径 S0 冻结）；性能：2k/20k 视图查询预算（S0 定口径）。
- 10 查询 golden 全量复现（含反向链接关联表达）。

**退出条件**：10/10 查询对拍；E3 观测记录（数值预算 S6 复核）+ E1 抽样。

### [S5 · 编辑、看板与视图管理](archive/s5-board-edit.md)

**交付**

- 单元格编辑：点击单元格 → 类型控件（复用八类最小控件）→ `property.set` + 单步撤销；写失败就地提示。
- 行创建：`view.addRow`（`folder` 必填）；名字可改。
- 看板：`layout: board` + `group` 拖拽换列（写回分组属性 + 单步撤销）；卡片/列视觉。
- 视图管理：`view.create` 命令 + 侧栏「数据库」分区收纳视图；普通笔记列表隐藏 `type: view`。

**退出条件**：演示脚本可跑（评分过滤、状态分组、拖拽换列、新建行）；E1 证据。

### [S6 · 收口与验收](s6-closeout.md)

**交付**

- `docs/m2/acceptance.md`（唯一 pass/fail 矩阵）与 `results.md`；证据 `docs/m2/evidence/v0.4.0/`。
- DoD：10 查询复现证据；视图文件 git 版本化验证（提交/diff/合并样例）。
- 文档同步：README/roadmap/platforms/spec/decisions；步骤文档归档 `docs/m2/archive/`。
- 版本 0.4.0 三处同步；`check-version.sh 0.4.0`、`check-boundaries.sh`；合入 `main` + annotated tag。

**退出条件**：DoD 全过；已知残余显式记录；M3 入口接续。

## 5. 验收与证据

| 级别 | 用途 |
|---|---|
| E1 | 真实应用 + vault + 磁盘/审计：设置持久化、表格排序、单元格编辑、行创建、看板拖拽、`tag:` 过滤 |
| E2 | 内核/会话：视图解析/查询/DSL/错误态/`property.set` 复用 |
| E3 | bench/模拟：2k/20k 视图查询、`tag:` 过滤、设置即时生效 |
| S | 环境性 SKIP；不得计入通过 |

- 所有 DoD 必须有 E1 或显式降级理由；release 与 dogfood 不冒充。
- 10 查询复现以 golden 金样对拍为准（延续 M1b `m1b_corpus` 纪律）；视图文件 git 版本化用真实 `git` 操作取证。
- M2 证据只写 `docs/m2/evidence/v0.4.0/`，不覆盖 M1b 的 `docs/m1b/evidence/`。

## 6. 门禁与工具

- Rust：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- 前端：`pnpm typecheck`、`pnpm lint`、`pnpm test`、`pnpm build`。
- 版本/边界：`bash scripts/check-version.sh 0.4.0`、`bash scripts/check-boundaries.sh`。
- 性能：沿用 `perf-gui.sh --strict`；视图查询/`tag:` 用 E3 显式 bench（输出 `docs/m2/evidence/v0.4.0/`，禁止覆盖 M1a/M1b 证据）。
- 规模：夜间 2k/20k 继续；M2 新增视图查询预算。
- 每个写入类步骤都要有失败注入（prefs 写失败、`property.set` 冲突、`view.addRow` 无 folder、看板写回失败）。

## 7. 风险与回退

| 风险 | 影响 | 缓解 |
|---|---|---|
| 表格/看板无设计稿 | 返工、对着两个真相 | S0 先评审视图屏基线；S3/S5 只消费评审结论 |
| DSL 范围失控 | 查询实现拖期 | 最小集先交付；10 查询 golden 反推必需算子；全量在 S4 |
| 反链关联查询无契约 | DoD 缺一项 | ADR-0012 已裁定扩保留字段并登记 spec §2.6 |
| 视图查询性能 | 2k/20k 视图打开慢 | 查询走索引层（properties/documents 预计算）；E3 预算先行 |
| 单元格编辑与 CM6 撤销纠缠 | 编辑回滚正文 | 一律走 `property.set`（活动缓冲协议），视图撤销独立单步 |
| 设置面板范围蔓延 | 薄壳变全量 | 锁死四项；字体/强调色/缩进明确 M4 |
| `.iris` 本地状态膨胀 | 违反铁律 1 | 只存可丢弃布局状态；删除 `.iris/` 可重建 |

回退：视图查询不达标时保留只读最小集并记录；看板可退化为按 `group` 分组的只读列；`tag:` 不达标时保留文件名过滤并注明。

## 8. 分支与版本

- 当前分支 `v0.4.0`，版本 0.4.0；M2 的 S0–S6 都在此分支。
- 缺陷修复开 `v0.4.x` 补丁分支；不把 M3 工作混入。
- 验收通过后在 `main` 的合并提交打 annotated tag `v0.4.0`；旧 tag 不动。

## 9. 明确不做

- 导出（M3）；插件运行时（1.x）；真实个人 dogfood（M4）；Windows 实测（v1.1）。
- 字体、强调色、段首缩进的设置项（M4）；深浅以外的完整主题包。
- 布局 DSL 扩展（gallery/list）；公式属性、rollup（spec §2.5）；跨视图同步/联动。
- vault 级偏好；数据库后端替代文件真相；视图文件的加密/权限。
