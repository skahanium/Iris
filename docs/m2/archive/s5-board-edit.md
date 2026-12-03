# M2 S5 · 编辑、看板与视图管理

> **归档说明（v0.4.0）**：本文是 M2 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M2 · 依赖：S3/S4 · 规模：M（4–5 天，roadmap 再扩展） · 状态：**完成（2026-12-03）**；单元格编辑/行创建/看板/数据库分区落地，E1 抽样通过
> 总纲：[plan.md](../plan.md) · 契约：[spec §2.6/§3.3](../../spec.md) · 设计：看板屏（S0 评审产出）

## 1. 目标

把视图从只读推进到可整理：单元格编辑（`property.set` 复用 + 单步撤销）、行创建（`view.addRow`）、看板（`group` 拖拽换列）、视图管理（`view.create` + 侧栏数据库分区）。

## 2. 做与不做

### 做

- 单元格编辑：点击单元格 → 类型控件（八类最小控件）→ `property.set`（活动缓冲协议）+ 单步撤销；写失败就地提示。
- 行创建：`view.addRow`（`folder` 必填才允许）；新笔记名字可改；创建后表格/看板刷新。
- 看板：`layout: board` + `group` 分组渲染；拖拽换列 = 写回分组属性 + 单步撤销；卡片/列视觉（S0 基线）。
- 视图管理：`view.create(folder, name)` 新建视图笔记；侧栏「数据库」分区收纳视图；普通笔记列表隐藏 `type: view`。

### 不做

- 不做批量编辑、公式/rollup；不改 frontmatter 源码编辑器。
- 不做视图联动/跨视图同步（明确不做见 plan §9）。

## 3. 前置条件

- S3 表格可用（渲染/列宽/排序）；S4 的 `group` 解析与 10 查询通过。
- `property.set` 与活动缓冲协议（M1b S2/S3）稳定复用。
- S0 看板/编辑设计基线（卡片/拖拽反馈/撤销提示）已回写。

## 4. 施工步骤

### 4.1 单元格编辑

- 点击单元格 → 按字段类型控件（text/number/date/checkbox/select/multi_select/note_ref(s) 最小集）；Enter/失焦提交、Esc 还原。
- 提交走 `property.set`（`expectedHash`；活动文档重挂缓冲）；写后单步撤销 toast（复用 M1b 机制）；失败保留编辑值。
- 未知属性/坏 frontmatter 行只读（复用属性面板规则）。

### 4.2 行创建

- `view.addRow(viewPath)`：按视图 `folder` 新建笔记（名字可改/自动名 S0 定）；`folder` 未填返回结构化错误。
- 创建后行集刷新、光标/焦点落新行；单步撤销（删除新建笔记？S0 定语义——或提示不可撤销）。

### 4.3 看板

- `layout: board` + `group`（select/multi_select 字段）；列序 = `group` options 声明序，未分组值进尾部「未分组」列（commands 冻结）；组内行序 = 同一排序规则（默认 `path` 升序）；卡片 = 行摘要（屏 8 基线）。
- 拖拽换列 = 写回 `group` 属性（`property.set`）+ 单步撤销；键盘等价操作（移动到列）。
- 窄屏横向滚动/列折叠按基线。

### 4.4 视图管理

- `view.create`：新建 `type: view` 笔记（模板最小 frontmatter + 空 `iris` 块）；命令面板/侧栏入口。
- 侧栏「数据库」分区：视图清单（`views_list`）；普通笔记列表隐藏 `type: view`。
- 演示脚本：评分过滤、状态分组、拖拽换列、新建行（roadmap 演示语）。

### 4.5 测试

- 组件：单元格控件/撤销、行创建、看板拖拽、数据库分区。
- E2：`property.set` 复用路径、`view.addRow`/`view.create` 命令返回。
- E1：`accept-m2-edit.sh`（编辑/撤销/行创建/拖拽换列 + 磁盘/`.iris` 证据）。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E1 | 单元格编辑/撤销、行创建、看板拖拽换列真实应用通过；磁盘/`.iris` 证据 |
| 命令 | `view.create`/`view.addRow` 参数/返回与 commands.md 一致 |
| 撤销 | 单元格/拖拽写回均可单步撤销；失败可见 |
| 演示 | 评分过滤、状态分组、拖拽换列、新建行可跑 |
| 测试 | 组件 + E2 + `accept-m2-edit.sh` |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：单元格编辑与 CM6/视图撤销纠缠；看板拖拽写回竞态。
- **缓解**：一律走 `property.set` 协议（活动缓冲重挂）；拖拽写回用 `expectedHash` 冲突提示。
- **退出**：演示脚本可跑；S6 只收口不再改交互。

## 7. 实施记录（2026-12-03）

**代码**

- **命令与内核**：`session.view_create`（最小 frontmatter `type/name/layout: table/folder` + 空 `iris` 块）与 `session.view_add_row`（`folder` 必填、自动名 `未命名-YYYYMMDD-HHmmss`、内容 `type: note` 入行集）；`commands.rs` 注册 `view.create`/`view.addRow`（Public，when=HasVault）并冻结返回 `{rel_path, hash}`。
- **单元格编辑**：`CellEditor.tsx`（八类最小控件，复用 `properties.ts` 的 `textToValue/validateText/isDirtyValue`）；ViewPane 首列（身份列）点击打开笔记、其余可编辑列点击进编辑；Enter/失焦提交、Esc 还原；写回走 `syncPropertyWrite`（property.set 活动缓冲协议）+ 单步撤销 toast；写失败保留草稿。
- **看板**：`BoardPane.tsx`——列序 = `group` options 声明序 + 尾部「未分组」（空列显示「拖到此处」）；卡片 = 标题 + 元信息（屏 8 密度）；拖拽/键盘 ←/→ 换列 = 写回 `group` 属性；220px 固定列宽、≤880px 横向滚动。
- **视图管理**：FileTree「数据库」分区（视图清单 + ＋ 新建视图）；普通笔记列表隐藏 `type: view`；`view.create` 默认落 `library/`、创建后打开并可手改 frontmatter。

**测试与证据**

- Rust：`view_create_and_add_row_commands`（模板/重名/空参/无 folder/非视图）全过；workspace 356 全绿。
- 前端：ViewPane 新增单元格编辑（首列打开/编辑提交/Esc）、新建行、看板键盘换列 4 项；App 集成测试改走数据库分区；332 全绿。
- E1 抽样（`scripts/accept-m2-edit.sh`，真实应用进程 + 真实 IPC/磁盘）：`view.addRow` → `library/未命名-*`，`property.set title=新建文献` 磁盘 frontmatter 已写入。证据 `docs/m2/evidence/v0.4.0/m2-s5-e1-sample.txt`、`m2-s5-markers.jsonl`（降级 E1：无键鼠/拖拽截图，与 S1/S4 headless 同口径；组件交互由 vitest 覆盖）。
- 门禁：fmt/clippy -D warnings、typecheck/lint/test/build、check-version/boundaries 全过。

**交互裁定**

- 首列（身份列，通常 title）点击 = 打开笔记（保留 S3「行点击跳转」与设计基线）；其余注册表属性列点击 = 进编辑。title 的直接编辑走属性面板。
- 新建行内容为 `type: note` 最小 frontmatter（保证入行集）；字段值由单元格编辑/属性面板补全。
- 看板拖拽的键盘等价 = 卡片聚焦后 ←/→ 换列（屏 8 基线）。
- **演示脚本覆盖**（roadmap 演示语）：评分过滤/状态分组 = 金样 q2/q6（S4 全量对拍）；拖拽换列 = 看板键盘换列测试（onMoveRow 写回 group）；新建行 = `accept-m2-edit.sh`（E1）。四条演示语均有可执行证据。
