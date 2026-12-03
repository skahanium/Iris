# M2 S0 · 契约与设计

> **归档说明（v0.4.0）**：本文是 M2 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M2 · 依赖：M1b v0.3.1 · 规模：S（2–3 天） · 状态：**完成（2026-12-02）**；S0–S3 自检后契约修订见 spec v0.29（字段名 Unicode / 警告分级 / `collapse.query` / 错误码入册）
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md) · 命令：[commands.md](../../commands.md)
> 设计依据：[设计屏 6](../../design/mockups/6-settings.html)、[design README](../../design/README.md)

## 1. 目标

在写任何 M2 功能代码前，把设置、视图、查询的契约、命令参数、ADR、10 查询语料和**视图设计基线**冻结。S0 结束时，S1–S5 只按文档施工，不临时决定数据语义。

## 2. 做与不做

### 做

- spec 升 v0.26：§2.6 DSL 最小/全量分层；`tag:` 查询口径；§3.5 设置契约细化；视图本地状态边界；§6 变更记录。
- commands 冻结：`app.openSettings`、`view.create`、`view.addRow`、只读 IPC（视图清单/视图查询）。
- ADR：反链关联查询表达；注册表编辑 UI 归属；视图本地状态存储。
- 语料：10 个代表性查询 golden JSON + 反例；设置面板状态语料。
- 设计评审：表格/看板视图屏基线（**mockups 缺视图屏，必须补**）；屏 6 设置评审。

### 不做

- 不写设置/视图/查询实现；不改前端面板；不动命令注册表代码。
- 不做注册表编辑 UI 实现（只裁决归属）。

## 3. 施工步骤

### 3.1 spec

- §2.6：标注 DSL 最小集（S2）与全量（S4）的交付分层；`group` 解析归 S2（仅解析/返回，渲染归 S5）；反链关联查询的字段/表达（按 3.3 裁决登记）。
- `tag:` 口径：与 `tags`（multi_select）字段的关系、是否匹配任意 multi_select 键、大小写/子串语义。
- §3.5/偏好：设置四项的读写语义、prefs 失败回退默认、关于面板内容（版本/构建）。
- 视图本地状态：列宽/排序/折叠落 `.iris`，删除可重建；不写 vault。
- §6：登记 v0.26；与 v0.25 的差异逐条可追溯。

### 3.2 commands 与只读 IPC

- `app.openSettings`：宿主 UI 意图（内部），登记进命令面板（M2 薄壳兑现）。
- `view.create(folder, name)` / `view.addRow(viewPath)`：公共命令；`folder` 必填约束与返回。
- 只读 IPC：视图清单（含 `type: view` 文档）、单视图查询结果（行/列/错误）；参数/返回/错误冻结；UI 用 IPC、插件用命令。
- 事件：沿用 `doc.changed`/`docs.changed`；如需视图刷新事件先在 spec 说明。

### 3.3 ADR

- ADR-0012：反链关联查询的 DSL 表达（扩保留字段 vs note_ref 关联视图 vs 改 DoD 表述）。
- ADR-0013：注册表编辑 UI 归属（S1 设置壳内 or 后移 M2+ 并更新 ADR-0009）。
- ADR-0014：视图本地状态存储（`.iris` 布局表 vs prefs 键）。

### 3.4 语料

- `crates/iris-core/tests/fixtures/views/`：视图笔记（table/board、好语法/坏语法）+ expected JSON。
- 10 个代表性查询 golden（`tests/corpus/m2-queries.json`）：类型/评分/状态过滤、多字段排序、分组、反向链接关联；每条含查询源与期望行序。
- 设置状态语料：四项的取值边界（字号/栏宽范围、主题枚举）。
- Rust/TS 共享同一语料，金样执行对拍（延续 `m1b_corpus` 模式）。

### 3.5 设计评审

- **表格视图**：行高、列宽/拖拽、排序指示、字段标签层级（复用 label/键名规则）、单元格态、空态/错态、窄屏、键盘。
- **看板**：列/卡片密度、拖拽反馈、分组列头、窄屏横向滚动。
- **屏 6 设置**：四项密度、错误态、浮层语言（半透明墨色遮罩）。
- 结论回写 [design/README.md](../../design/README.md)；视图屏并入 mockups（新增或修订屏 1/2）；不在 S0 写组件。

## 4. 验收

| 项 | 通过条件 |
|---|---|
| spec | v0.26 评审通过，§6 有登记 |
| commands | 三命令 + 只读 IPC 参数/返回/错误冻结 |
| ADR | 0012–0014 接受或明确否决 |
| 语料 | 10 查询 golden 入库、可执行；视图 fixtures 入库 |
| 设计 | 表格/看板/设置评审结论回写；实现边界明确 |
| 门禁 | `check-version.sh 0.4.0`、`check-boundaries.sh`、`git diff --check` |

S0 不产生 E1 证据；它产生后续步骤的契约与测试输入。

## 5. 风险与退出

- **风险**：设计缺口（无视图屏）拖住 S3/S5；10 查询语料与 DSL v0.5 能力不对齐。
- **缓解**：设计评审前置；语料先写、每条标 DSL 可表达性，缺口即 ADR-0012 的输入。
- **退出**：上述验收全过；S1/S2 可以只依赖文档和语料开工。
