# M1b S3 · 属性面板

> 所属：M1b · 依赖：S1/S2 · 规模：M（3–4 天） · 状态：未开工
> 总纲：[plan.md](plan.md) · 设计：[屏 5](../design/mockups/5-properties.html)、[design README](../design/README.md)

## 1. 目标

把属性读取与写回变成可用界面：右侧栏新增“属性”tab，按类型渲染字段，编辑一次写一个键；空值、非法值、未知类型和窄屏都有明确状态。

## 2. 做与不做

### 做

- 右侧栏“属性”tab（屏 5）；空态、加载、错误、只读状态。
- 八类控件：text/number/date/checkbox/select/multi_select/note_ref(s)。
- `properties_get` 读取；`property.set` 单键写回；写后单步撤销提示。
- 窄屏右栏收起/堆叠；键盘可达；样式走「砚」token。
- E1：真实应用改属性，磁盘保留注释/顺序；非法值不落盘。

### 不做

- 不做注册表编辑、公式属性、rollup、批量编辑。
- 不做 frontmatter 源码编辑器。
- 不改编辑器内联属性渲染（属性面板是唯一入口）。

## 3. 前置条件

- S1 只读 IPC 与 TS 绑定可用；S2 `property.set` 通过 E2。
- 设计屏 5 评审结论已回写 design README。
- 右侧栏现有 tab（反链/大纲）与浮层语言不重写。

## 4. 施工步骤

### 4.1 面板结构

- `PanelTab` 增加 `properties`；右侧栏 tab 顺序：反链 / 大纲 / 属性。
- 文档切换/关闭时清空旧属性，防止上一篇字段写进新文档（复用 `usePanelQueries` 的 epoch/guard 思路）。
- 空态：“这篇笔记还没有信息字段”；坏 frontmatter：“无法读取属性” + 原文件只读提示；未知类型：只读 + 警告。

### 4.2 类型控件

- text：单行输入；number：数字输入 + 非法提示；date：`YYYY-MM-DD` 输入/日期选择。
- checkbox：开关；select：下拉；multi_select：多选列表（无彩色标签云，发丝描边）。
- note_ref/note_refs：路径输入 + 候选（复用文档清单）；允许暂时缺失，标“未找到”。
- 一次只提交一个键；编辑中不自动写盘；失焦/Enter 提交，Esc 还原。
- 未知属性：只读展示；不提供“猜类型”写入。

### 4.3 写回与撤销

- 提交调用 `property.set`，携带当前文档 hash；冲突时提示重新载入，不覆盖。
- 成功后用返回值刷新本地值；索引由后端更新。
- 单步撤销：toast“已写入属性 · 撤销”，调用 `property.set` 写回旧值；撤销失败明确提示，不谎报。
- 写入失败保留编辑值并显示错误，不关闭面板。

### 4.4 交互与视觉

- 字段行高 28–32px；标签与键名层级按屏 5；窄屏右栏收起后不挤压正文。
- 焦点环、键盘 tab 顺序、`aria-label`；只读状态用 `aria-disabled` 而非隐藏。
- 不引入组件库皮肤；颜色/间距只消费 `tokens.css`。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E1 | 真实应用改 text/number/select/multi_select；磁盘 frontmatter 注释/顺序保留 |
| 错误 | 非法值、未知属性、坏 frontmatter、冲突均有可见状态，磁盘不变 |
| 撤销 | 单步撤销成功写回旧值；失败可见 |
| 键盘/窄屏 | 焦点可达；880px 右栏收起；无横向滚动 |
| 测试 | 组件测试 + App 集成；E1 脚本 `accept-m1b-properties.sh` |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：字段多导致面板拥挤；类型控件各自为政。
- **缓解**：先交付八类最小控件，统一行布局与错误位；设计屏 5 评审先行。
- **退出**：属性面板可独立完成一次真实属性编辑，S4/S5 不需要再改属性写回。
