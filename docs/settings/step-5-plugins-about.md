---
kind: transient
owner: skahanium
review_when: 步 5 合入 main 后，或方案体系调整时
---

# 步 5 · 插件空态指引与「关于与诊断」（v0.16.6）

本文回答：这一步增强哪两个既有页签、复用哪些既有数据与函数、验收什么、哪些不做。
本文不回答：索引与命令页签（见步 3 与步 4）；契约条款本体（见 [spec.md](../spec.md)）。

## 1. 目标与结论

插件页签补空态指引与「重新读取插件列表」；关于页签扩为「关于与诊断」，补库信息、插件摘要与「清除界面偏好并重载」。
全部复用既有数据与函数（`pluginList`、`safeMode`、`vault`、`clearUiPrefs`），不新增 IPC、不新增偏好键。

## 2. 依据

- 插件页空态现在只有一句「此 vault 没有插件。」；插件位于 vault 内 `plugins/<id>/manifest.json`，启用状态在 vault 根 `iris.yaml` 的 `plugins.enabled`（[plugins.md](../plugins.md) §1、§2），宿主不提供安装、卸载与市场。
- `refreshPluginList()` 已存在（带序号防覆盖、`hasVault` 短路与错误态），现在只在 `settingsOpen` 变化时触发。
- `clearUiPrefs()`（`src/shell/prefs.ts`）清掉所有 `iris.` 前缀键：外观、最近库、启动开关、侧栏与右栏宽度、文件树与视图分区偏好；唯一调用点是 `src/shell/AppErrorBoundary.tsx` 的「清除界面偏好并重载」。
- 关于页现在只有名称、版本与构建·平台（`app.about` 的 `{name, version, build, platform}`，`build` 不含机器信息）。

## 3. 范围

- 插件页空态：把「此 vault 没有插件。」扩成指引——插件放在 vault 的 `plugins/<id>/`（清单 `manifest.json`），启用状态在 vault 根 `iris.yaml` 的 `plugins.enabled`，零插件时 Iris 完整可用，本页不做安装与卸载；并加「重新读取插件列表」按钮（键 `plugin-refresh`），回调走 `refreshPluginList`。
- 关于页改名「关于与诊断」，新增只读分组：库名与文档数（`vault.name` 与 `vault.docs.length`，无库时显示「未打开库」）、已发现插件数与已准入数、安全模式状态（`safeMode.active` 与 `nextLaunch`）、本机界面偏好项数（由 `App.tsx` 按 `iris.` 前缀枚举 `localStorage` 后注入，与 `clearUiPrefs` 同一口径；面板不直接读 `localStorage`）。
- 新增「清除界面偏好并重载」按钮（键 `clear-ui-prefs`）：先弹确认，文案写明会清除外观、最近库、启动开关、布局宽度、文件树与视图分区偏好，且不修改库与文档；确认后 `clearUiPrefs()` 加 `window.location.reload()`，与错误边界同一做法。
- 既有 `data-settings-control` 键、marker 与 props 语义不变；新增键逐一登记。

## 4. 非目标

- 不做插件安装、卸载、重载与市场，不显示 manifest 元数据（显示名、版本、作者、描述）。
- 不显示应用数据目录、缓存目录、导出依赖版本、字体加载状态与运行环境细节（OS、Tauri、WebView 版本）。
- 不做按单项或按分类恢复默认：现有能力只有整体清除 `iris.*`。
- 不在关于页重复索引明细（那在步 3 的页签）。

## 5. 契约与文档登记

1. `docs/spec.md` §3.5 把「关于」条款扩为「关于与诊断」，写清只读项与清除动作的边界；`docs/spec-history.md` 追加 `v0.68` 一行。
2. `docs/spec.md` 头部指针与 `docs/README.md`、根 `README.md` 的指针同步。
3. `docs/manual.md` 的插件与安全模式一节补「重新读取插件列表」与空态指引，并补「清除界面偏好并重载」的位置与后果。
4. `docs/commands.md` 不改：四条插件管理命令语义不变，`clearUiPrefs` 不是命令。

## 6. 测试与验收

- `SettingsPanel.test.tsx`：空态指引文案与「重新读取」按钮回调；关于页四类只读信息；清除按钮只调注入回调（确认、冲刷保存与重载在 App）；无库时库信息显示「未打开库」；读取中 / 失败 / 不可读的显式文案。
- `src/__tests__/App.test.tsx`：确认后 `iris.*` 键被清空且触发重载（用可注入的重载或断言回调）。
- 手工：清除后重启回到默认外观与扉页，最近库为空。

## 7. 视觉基线

- 重拍 `36-settings-plugins` 的 2 张（新增「重新读取插件列表」按钮；空态另见新状态）。
- 重拍 `08-settings` 的 4 张与其余含设置浮层的状态（`08b`–`08f`；nav 的「关于」改名「关于与诊断」波及全部设置状态）。
- 新增 `08g-settings-about`（viewports wide 与 narrow，light；`08e` 已被解析错误状态占用）与 `36b-settings-plugins-empty`（`no-plugins` 模式，wide 与 narrow，light）。
- 更新 `docs/design/README.md` 的状态数与基线张数，跑全量 `--threshold 0` 复验。

## 8. 门禁与分支

- 分支：`branch-v0.16.6`（补丁），五处版本号同步，roadmap §1.3 加行。
- 提交层 `gates --tier commit`；合入前 `gates --tier behavior` 与 `verify-merge`。

## 9. 风险与回滚

- 「清除界面偏好并重载」与「重新读取插件列表」是新增可达动作，评审可能改判版本级别（见 [README.md](README.md) §8）；文案必须写清范围，不能只写「重置设置」。
- `window.location.reload()` 会丢弃未保存的编辑：回调由 App 注入，App 侧先走 `ensureSaved()` 再清除重载，确认文案同时提示「请先保存当前文档」。
- 界面偏好项数的枚举发生在 `App.tsx`（薄壳口径），与 `clearUiPrefs` 同前缀同口径；`localStorage` 不可用时注入「无法读取」而不是 0。
- 回滚：单步独立分支。

## 10. 完成判据

- 空态指引与重新读取可用；关于与诊断的只读项与清除动作落地且文案准确。
- 单测、集成测试、基线与门禁全绿，文档登记齐备。
