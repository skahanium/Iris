---
kind: transient
owner: skahanium
review_when: 步 4 合入 main 后，或方案体系调整时
---

# 步 4 · 「命令与快捷键」只读页签（v0.16.5）

本文回答：这一步新增哪个页签、数据从哪来、口径怎么写、哪些不做。
本文不回答：设置内搜索（见步 7）；契约条款本体（见 [spec.md](../spec.md)）。

## 1. 目标与结论

新增只读页签「命令与快捷键」，把 `command_list` 的宿主命令按功能域列出，附标题、说明、命令 ID 与快捷键。
页面不执行命令、不改快捷键；数据来自 App 既有的 `listCommands` 结果，不新增 IPC。

## 2. 依据

- `CommandDescriptor` 字段：`id` / `title` / `description` / `visibility` / `origin` / `milestone` / `shortcut` / `when` / `params` / `cancelable` / `long_running`。
- `command_list` 按 `when` 过滤：`hasVault` / `hasIndex` 由后端会话决定，`hasDoc` / `isDirty` 由外壳上下文断言（`crates/iris-core/src/commands.rs::when_satisfied`）。
- **App 的 `commands` state 在三个调用点口径不一致**：挂载时存的是 `listCommands` 的原始结果，`openPalette` 与上下文 effect 存的是 `paletteCommands(...)` 过滤后的结果。设置页不能直接复用这一份，否则清单会先宽后窄、与页面说明对不上。
- `src/shell/commandPaletteModel.ts` 的 `groupCommands` 按命名空间分组（`GROUP_ORDER` 未导出）、内部命令合并为「内部」组；`src/shell/shortcutLabel.ts` 的 `shortcutLabel()` 把 `Cmd+Shift+F` 按平台符号化，命令面板已在用。
- 注册表里只有 6 条命令带 `shortcut`：`app.openVault`、`doc.create`、`doc.openQuickly`、`search.fullText`、`doc.save`、`panel.toggleBacklinks`。⌘K 命令面板与 ⌘⇧F 别名写在 `App.tsx` 的 `bindShortcuts` 里，不在注册表内。

## 3. 范围

- 新页签「命令与快捷键」，nav 键 `nav-commands`。
- App 侧抽一个共用函数，在**三个调用点**（挂载、`openPalette`、上下文 effect）同时写两份 state：`allCommands` 存原始清单供设置页读，`commands` 存 `paletteCommands(...)` 过滤后的清单供命令面板读；不新增 IPC、不改面板可见性策略。
- 页面按 `groupCommands` 分组渲染（复用，不复制 `GROUP_ORDER`）；每条显示 `title`、`description` 与等宽 `id`，有 `shortcut` 时用 `shortcutLabel()` 渲染 `<kbd>`；不显示 `milestone`。
- 页面顶部固定一句说明：清单按当前上下文过滤，未开库、无活动文档或无未保存修改时相应命令不出现；本页只读，不执行命令、不修改快捷键。
- 插件命令（`origin === "plugin"`）不列出，页面注明插件贡献的命令不在此列——与命令面板同口径（插件命令没有参数 schema 与可读说明）。
- 页面不得声称这是「全部快捷键」：需注明命令面板（⌘K）等宿主界面快捷键不在命令注册表内。

## 4. 非目标

- 不做快捷键自定义、冲突检测与录制。
- 不做命令执行、最近使用与收藏（搜索统一放在步 7）。
- 不做参数表单：`params` 只是描述，注册表不生成表单。
- 不改注册表 ID、参数、可见性，不改 `PALETTE_HIDDEN_IDS` 与 `HOST_UI_INTERNAL`。

## 5. 契约与文档登记

1. `docs/spec.md` §3.5 补页签条款（只读、按上下文过滤、不执行）；`docs/spec-history.md` 追加 `v0.67` 一行。
2. `docs/spec.md` 头部指针与 `docs/README.md`、根 `README.md` 的指针同步。
3. `docs/manual.md` 补一句「设置 > 命令与快捷键 可查宿主命令与快捷键」。
4. `docs/commands.md` 不改：命令目录本身没有变化。

## 6. 测试与验收

- `SettingsPanel.test.tsx`：渲染分组标题与条目；有 `shortcut` 时出现 `<kbd>` 且文本等于 `shortcutLabel()` 结果，无 `shortcut` 时不出现空 chip；`origin === "plugin"` 的条目不渲染；页面内不出现可执行按钮。
- `src/shell/__tests__/commandPaletteModel.test.ts` 保持不变（不改隐藏集合）；补一条断言：`groupCommands` 对原始清单仍按命名空间分组。
- `src/__tests__/App.test.tsx`：三个调用点写入的原始清单一致；设置页收到的清单包含 `PALETTE_HIDDEN_IDS` 里的命令，而命令面板仍不列它们。
- 手工：无库时清单明显变短且说明在场；开库并选中文档后条目增多。

## 7. 视觉基线

- 新增状态 `08f-settings-commands`（viewports wide 与 narrow，light；v0.16.4 审视轮已占用 `08d` / `08e`，本步顺延命名）。
- 重拍 `08-settings` 的 4 张（nav 多一项）。
- 重拍 `08b-settings-files`、`08c-settings-index`、`08d-settings-files-startup`、`08e-settings-parse-errors`、`36-settings-plugins`（nav 多一项，所有含设置浮层的状态都受波及）。
- 更新 `docs/design/README.md` 的状态数与基线张数，跑全量 `--threshold 0` 复验。

## 8. 门禁与分支

- 分支：`branch-v0.16.5`（补丁），五处版本号同步，roadmap §1.3 加行。
- 提交层 `gates --tier commit`；合入前 `gates --tier behavior` 与 `verify-merge`。

## 9. 风险与回滚

- 原始清单与面板清单分成两份 state，漏改任一调用点都会让设置页与命令面板口径不一致：三个调用点必须走同一个共用函数。
- 上下文过滤让页面看起来「时多时少」：顶部说明必须在场，否则会被当成缺陷。
- 注册表快捷键与 `bindShortcuts` 的硬编码键可能不一致：本页只渲染注册表值，不推断「实际生效键」。
- 回滚：单步独立分支。

## 10. 完成判据

- 页签只读落地，呈现口径与命令面板一致且说明在场。
- 不新增 IPC、不改命令注册表与面板隐藏集合。
- 单测、集成测试、基线与门禁全绿，文档登记齐备。
