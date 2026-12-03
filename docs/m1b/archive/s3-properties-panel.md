# M1b S3 · 属性面板

> **归档说明（v0.3.1）**：本文是 M1b 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M1b · 依赖：S1/S2 · 规模：M（3–4 天） · 状态：**S3 实现与 E1 完成，待评审确认**
> 总纲：[plan.md](../plan.md) · 设计：[屏 5](../../design/mockups/5-properties.html)、[design README](../../design/README.md)

## 1. 目标

把属性读取与写回变成可用界面：右侧栏新增“属性”tab，按类型渲染字段，编辑一次写一个键；空值、非法值、未知类型和窄屏都有明确状态。

## 2. 做与不做

### 做

- 右侧栏“属性”tab（屏 5）；空态、加载、错误、只读状态。
- 无类型笔记先选注册表类型；已类型笔记通过类型选择器更换类型；注册表字段按 `property_order` 展示，支持空行占位、添加/删除字段。
- 八类控件：text/number/date/checkbox/select/multi_select/note_ref(s)；rating 用 number 输入。
- `properties_get` 读取；`property.set` 单键写回；写后单步撤销提示。
- 窄屏右栏自动收起（不做堆叠）；键盘可达；样式走「砚」token。
- E1：真实应用改属性，磁盘保留注释/顺序；非法值不落盘。

### 不做

- 不做注册表编辑、公式属性、rollup、批量编辑。
- 不做 frontmatter 源码编辑器。
- 不改编辑器内联属性渲染（属性面板是唯一入口）。

## 3. 前置条件

- S1 只读 IPC 与 TS 绑定可用；S2 `property.set` 通过 E2。
- 设计屏 5 评审结论已回写 design README。
- 右侧栏现有 tab（大纲/反链）与浮层语言不重写；属性 tab 追加在最后。

## 4. 施工步骤

### 4.1 面板结构

- `PanelTab` 增加 `properties`；右侧栏 tab 顺序：大纲 / 反链 / 属性（与现状、spec §3.2 对齐）。
- 文档切换/关闭时清空旧属性，防止上一篇字段写进新文档（复用 `usePanelQueries` 的 epoch/guard 思路）。
- 无 `type`：显示类型选择器（来自 `types_get`）；选中后写 `type` 键，再显示该类型字段。
- 注册表字段即使未赋值也显示空行；空态：“这篇笔记还没有信息字段，点此添加”；提供“添加字段”菜单列出未赋值字段。
- 每个已赋值字段有“删除字段”操作，提交 `null`；空输入提交 `""`，两者语义不同。
- 坏 frontmatter：“无法读取属性” + 原文件只读提示；未知类型：只读 + 警告；注册表为空/缺失：提示编辑 `iris.yaml`。

### 4.2 类型控件

- text：单行输入，拒绝换行；number：数字输入 + 非法提示；rating 也是 number（星级控件留 M4）。
- date：`YYYY-MM-DD` 输入/日期选择；checkbox：开关；select：下拉。
- multi_select：多选列表（无彩色标签云，发丝描边）；note_ref/note_refs：路径输入 + 候选（复用文档清单），允许暂时缺失并标“未找到”。
- 字段标签：`iris.yaml` 的 `label`，缺失回退键名；键名以小字附注。
- 一次只提交一个键；编辑中不自动写盘；失焦/Enter 提交，Esc 还原。
- 未知属性：只读展示；不提供“猜类型”写入。

### 4.3 写回与撤销

- 提交调用 `property.set`，携带当前文档 hash；冲突时提示重新载入，不覆盖。
- 成功后用返回值刷新本地值；索引由后端更新。
- 单步撤销：toast“已写入属性 · 撤销”，调用 `property.set` 写回旧值；撤销失败明确提示，不谎报。
- 写入失败保留编辑值并显示错误，不关闭面板。

### 4.4 交互与视觉

- 字段行高 28–32px；标签与键名层级按屏 5；≤880px 右栏自动收起，不挤压正文；M1b 不做堆叠布局。
- 焦点环、键盘 tab 顺序、`aria-label`；只读状态用 `aria-disabled` 而非隐藏。
- 不引入组件库皮肤；颜色/间距只消费 `tokens.css`。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E1 | 真实应用改 text/number/select/multi_select；磁盘 frontmatter 注释/顺序保留 |
| 从零 | 无 `type` 笔记选择类型 → 写入 `type` → 注册表字段出现并可编辑 |
| 字段 | 空行占位、添加字段、删除字段（提交 null）均可用；label/键名显示正确 |
| 缓冲 | 活动文档写属性后编辑器/协调器 hash 同步，自动保存不回滚 |
| 错误 | 非法值、未知属性、坏 frontmatter、冲突均有可见状态，磁盘不变 |
| 撤销 | 单步撤销成功写回旧值；失败可见 |
| 键盘/窄屏 | 焦点可达；880px 右栏收起；无横向滚动 |
| 测试 | 组件测试 + App 集成；E1 脚本 `accept-m1b-properties.sh` |
| 证据 | `docs/m1b/evidence/v0.3.0/`：markers、面板/编辑/非法值/类型引导/窄屏截图、最终磁盘 frontmatter |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：字段多导致面板拥挤；类型控件各自为政。
- **缓解**：先交付八类最小控件，统一行布局与错误位；设计屏 5 评审先行。
- **退出**：属性面板可独立完成一次真实属性编辑，S4/S5 不需要再改属性写回。
