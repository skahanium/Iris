---
kind: transient
owner: skahanium
review_when: 步 2 合入 main 后，或方案体系调整时
---

# 步 2 · 「文件与库」页签（v0.16.2）

本文回答：这一步新增哪个页签、接线哪些既有状态、验收什么、哪些不做。
本文不回答：索引与命令页签（见步 3 与步 4）；契约条款本体（见 [spec.md](../spec.md)）。

## 1. 目标与结论

新增「文件与库」页签，把布局宽度、最近打开与启动偏好三组既有能力放到界面上。
三组都只读既有状态或调用既有函数，不新增偏好键、不新增命令。

## 2. 依据

- `src/App.tsx` 的 `sidebarWidth` 与 `panelWidth`（`loadNumberPref`，默认 272 与 264，范围来自 `src/shell/breakpoints.ts`），变更时由既有 effect 写回 `saveNumberPref`。
- `src/shell/recentVaults.ts` 的 `loadRecentVaults`、`forgetVault`、`recentLabel`，上限 5 条；`App.tsx` 已有 `setRecentVaults(forgetVault(path))` 的移除接线。
- 启动偏好 `iris.autoOpenLastVault`（`src/shell/prefs.ts`）与 `changeAutoOpenLastVault`。

## 3. 范围

- 新页签「文件与库」，nav 键 `nav-files`。
- 布局分组：侧栏宽度与右栏宽度的当前值（只读展示）加「恢复默认」按钮，按钮调用 `setSidebarWidth(272)` 与 `setPanelWidth(264)`，写回由既有 effect 完成；无库时整段不渲染。
- 最近打开分组：名称加相对时间，不显示路径（与扉页口径一致）；逐条移除复用 `forgetVault`；「清空全部」循环 `forgetVault` 后 `setRecentVaults`，带确认弹窗。
- 启动分组：自动打开上次的库开关迁入本页，键 `auto-open-last-vault` 与 marker `settings_auto_open_last_vault` 不变；外观页签移除该分组。

## 4. 非目标

- 文件树与视图分区自持的偏好（视图分区高度与折叠、树排序、展开、当前文件夹）不纳入，需要 `FileTree` 暴露重置入口。
- 不显示绝对路径，不做置顶或排序。
- 不新增偏好键，不新增命令。

## 5. 契约与文档登记

1. `docs/spec.md` §3.5「设置面板」条款补页签与项；`docs/spec-history.md` 追加 `v0.65` 一行。
2. `docs/spec.md` 头部指针与 `docs/README.md`、根 `README.md` 的指针同步。
3. `docs/manual.md` §2.1 的启动说明与设置说明同步。
4. `docs/commands.md` 不改（无新命令）。

## 6. 测试与验收

- `SettingsPanel.test.tsx`：新页签四态（无库、有库无最近、有库有最近、清空确认），断言具体 `data-settings-control` 键与回调。
- `src/__tests__/App.test.tsx`：清空全部后扉页最近列表为空；恢复默认宽度后 `iris.sidebarWidth` 与 `iris.panelWidth` 写回默认值。
- 手工：无库时布局段不渲染；移除与清空后重启不再出现。

## 7. 视觉基线

- 新增状态 `08b-settings-files`（viewports wide 与 narrow，light，ready 指向 `[data-settings-control="nav-files"]`）。
- 重拍 `08-settings` 的 4 张（启动分组移走）。
- 重拍 `36-settings-plugins` 的 2 张（nav 与共享样式变化波及所有含设置浮层的状态；v0.16.4 审视轮补拍）。
- 更新 `docs/design/README.md` 的状态数与基线张数，跑 `--threshold 0` 复验。

## 8. 门禁与分支

- 分支：`branch-v0.16.2`（补丁），五处版本号同步，roadmap §1.3 加行。
- 提交层 `gates --tier commit`；合入前 `gates --tier behavior` 与 `verify-merge`。

## 9. 风险与回滚

- 移动启动开关会动既有单测与 `08-settings` 基线，需同步更新断言。
- `localStorage` 不可用时移除与清空静默失败，与既有口径一致，页面不给假成功提示。
- 清空全部需确认弹窗，复用现有 `dialogConfirm`。

## 10. 完成判据

- 页签落地，布局、最近库、启动三组可用且无死控件。
- 单测、集成测试、基线与门禁全绿，文档登记齐备。
