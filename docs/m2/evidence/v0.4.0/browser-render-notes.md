# S1 设置面板浏览器渲染校验（E3，非 E1）

> 日期：2026-12-03 · 目的：在 macOS 会话锁屏、无法取得 WindowServer 窗口期间，
> 用真实浏览器引擎补充设置面板的视觉/布局/交互校验。**这不是窗口级 E1**：
> 未使用真实 Tauri 应用窗口、未使用 OS 级键鼠、未使用 `screencapture`。

## 方法

- Vite dev（`http://localhost:5173/`）+ Chrome DevTools 自动化。
- 通过 init script 注入 `window.__TAURI_INTERNALS__` 模拟：
  - `command_list` 返回 `app.about` / `app.openSettings`（及少量占位命令）；
  - `command_execute` 返回 `app.about` 版本/构建与 `app.openSettings` 宿主意图；
  - `plugin:event|listen` / `unlisten` 返回最小桩；
  - `plugin:menu|*` 抛错（应用已容错）。
- 真实 DOM 点击齿轮与设置控件；读取 `getBoundingClientRect`、根元素 token 与
  `localStorage["iris.appearance"]`。

## 结果

- 1200×784 视口：面板 `820×560`，`data-theme=dark`，`--fs-prose=19px`，
  `--content-width=70ch`；localStorage `{schema:1, theme:"dark", fontSize:19,
  contentWidth:70}`。截图 `browser-settings-1200x784.png`。
- 800×560 视口：面板 `768×528`（x=16, y=16），全部控件在视口内；
  内容区 `566×526` 不产生纵向滚动。截图 `browser-settings-800x560.jpg`。
- Esc 关闭浮层；刷新后仍恢复 `dark/19/70`（浏览器 localStorage）。
- 未覆盖：真实 Tauri 命令注册（由 Rust/IPC 测试覆盖）、OS 级键鼠、
  WindowServer 截图、真实应用重启（由 `accept-m2-settings-headless.sh` 覆盖）。

## 窗口级 E1 状态

`scripts/accept-m2-settings.sh` 已就绪；当前 macOS 会话
`CGSSessionScreenIsLocked=1`，`iris-app`/TextEdit 均无法取得窗口。
解锁 Aqua 后复跑该脚本，产物为 `m2-settings-window.png`、
`m2-settings-narrow.png`、markers 与 vault sha256。
