---
kind: transient
owner: skahanium
review_when: 步 6 合入 main 后，或方案体系调整时
---

# 步 6 · 类型注册表只读查看（v0.16.7）

本文回答：这一步在哪个页签加什么、只读到哪一层、失败态怎么分、哪些不做。
本文不回答：「文件与库」页签的其余分组（见步 2）；契约条款本体（见 [spec.md](../spec.md)）。

## 1. 目标与结论

在「文件与库」页签新增只读分组「类型注册表」，显示 `iris.yaml` 的 `dialect`、类型与属性定义（按声明顺序，含类型、`label` 与 `options`）以及 `warnings`。
只读：Iris 不写 `iris.yaml`（除 `plugins.enabled` 由管理命令写回），页面不提供任何编辑入口。

## 2. 依据

- `typesGet()` 返回 `TypesSnapshot { dialect: number|null, types: Record<string, TypeDef>, warnings: string[] }`；`TypeDef { properties: Record<string, PropDef>, property_order: string[] }`；`PropDef { type, label?, options? }`。类型级没有 `label`，类型名就是键。
- `types_get` 不依赖索引；`iris.yaml` 缺失返回空注册表（不是错误），malformed 返回 `INVALID_REGISTRY`，无库时 `session.vault()?` 直接失败。
- `usePropertiesPanel` 把非 `INVALID_REGISTRY` 的失败一律当成 `types: null` 且 `malformed: false`，属性面板据此显示「类型注册表为空」——设置页不能复用这个判定，必须自己区分空注册表、malformed 与其他失败。
- 属性面板已有 `typesView(types, typesMalformed)` 的呈现口径（`src/shell/PropertiesPanel.tsx`），设置页对齐其文案，不另造一套。
- `docs/manual.md` 已写明 `iris.yaml` 不提供编辑界面、Iris 也不写回它。

## 3. 范围

- 在步 2 落地的「文件与库」页签新增分组「类型注册表」（沿用 nav 键 `nav-files`）。
- App 侧：`settingsOpen` 且已开库时拉一次 `typesGet()`（带序号防覆盖，写法与 `refreshPluginList` 一致），把 `types`、`typesError`、`typesLoaded` 传给面板；面板不 invoke。
- 页面三态：读取中 / 成功（空注册表时一句「此库没有类型注册表」，并说明 `iris.yaml` 缺失或未声明 `types`）/ 失败（`INVALID_REGISTRY` 与其他错误分开文案）。无库时整段不渲染。
- 成功态内容：`dialect`（`null` 显示「未声明」）、每个类型按 `property_order` 列出属性（键、类型、`label` 缺省回退键名、`options` 列出可选值）、`warnings` 逐条展示。

## 4. 非目标

- 不做类型与属性的编辑、新建与删除。
- 不做「按类型筛选笔记」与类型使用统计（需要新查询）。
- 不改 `iris.yaml` 的写回口径，不新增命令与 IPC。

## 5. 契约与文档登记

1. `docs/spec.md` §3.5 补「类型注册表只读查看」条款；`docs/spec-history.md` 追加 `v0.69` 一行。
2. `docs/spec.md` 头部指针与 `docs/README.md`、根 `README.md` 的指针同步。
3. `docs/manual.md` 的 `iris.yaml` 一节补「设置 > 文件与库 > 类型注册表 可只读查看」。
4. `docs/commands.md` 不改：`types_get` 已在只读 IPC 表内。

## 6. 测试与验收

- `SettingsPanel.test.tsx`：三态文案；属性按 `property_order` 顺序渲染；`label` 缺省回退键名；`options` 渲染；`warnings` 渲染；无库不渲染。
- `src/__tests__/App.test.tsx`：打开设置时拉一次 `types_get`，关闭后不再拉；malformed 时面板显示注册表错误而不是「空注册表」。
- 手工：改 `iris.yaml` 后重新打开设置可见新类型；写坏 `iris.yaml` 显示 malformed 提示且不提供任何写入口。

## 7. 视觉基线

- 新增状态 `08h-settings-types`（viewports wide 与 narrow，light；`08f` 已被命令与快捷键状态占用，故顺延命名），滚动到 `[data-settings-group="type-registry"]`。
- 重拍步 2 的 `08b-settings-files` 与 `08d-settings-files-startup`（同页签新增分组）。
- 更新 `docs/design/README.md` 的状态数与基线张数，跑全量 `--threshold 0` 复验。

## 8. 门禁与分支

- 分支：`branch-v0.16.7`（补丁），五处版本号同步，roadmap §1.3 加行。
- 依赖：步 2 必须先合入 main，否则本步没有落点。
- 提交层 `gates --tier commit`；合入前 `gates --tier behavior` 与 `verify-merge`。

## 9. 风险与回滚

- 「空注册表」与「读取失败」必须分开：复用 `usePropertiesPanel` 的判定会把失败显示成空注册表，等于把故障伪装成「没有类型」。
- 类型名与属性名是用户数据：渲染需 `overflow-wrap: anywhere`（与插件 ID 同口径），避免长键撑破布局。
- `property_order` 与 `properties` 是两个来源：顺序必须取 `property_order`，不得按对象键序渲染。
- 回滚：单步独立分支。

## 10. 完成判据

- 只读三态落地，顺序与 `label` 口径与属性面板一致，页面无任何编辑入口。
- 单测、集成测试、基线与门禁全绿，文档登记齐备。
