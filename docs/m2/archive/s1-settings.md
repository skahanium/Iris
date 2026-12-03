# M2 S1 · 设置面板薄壳

> **归档说明（v0.4.0）**：本文是 M2 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M2 · 依赖：S0 · 规模：S（≤3 天，roadmap 第零步） · 状态：**完成（2026-12-03）**：窗口级 E1 通过（真实键鼠/截图/重启/vault 零写入），无窗口降级 E1 与浏览器渲染 E3 亦通过
> 总纲：[plan.md](../plan.md) · 设计：[屏 6](../../design/mockups/6-settings.html)、[design README](../../design/README.md)

## 1. 目标

交付设置面板薄壳：齿轮入口 + 深浅主题、正文字号、正文栏宽、关于；应用级偏好即时生效且不写 vault。本步独立于视图，先把「砚」的可调性交出去。

## 2. 做与不做

### 做

- `app.openSettings` 命令登记实现；齿轮入口 + ⌘K 命令面板可达。
- 四项：主题深浅（浅/深）、正文字号、正文栏宽、关于（版本/构建）。
- 应用级 prefs 持久化；改后即时生效（token/布局既有机制）；失败回退默认并提示。
- 半透明墨色遮罩浮层（浮层语言统一）；键盘可达、Esc 关闭；≤880px 窄屏不溢出。

### 不做

- 不做字体、强调色、段首缩进（M4）；不做完整主题包。
- 不做注册表编辑 UI（归属 S0 裁决，本步不实现）。
- 不写 vault/`iris.yaml`；不做 vault 级偏好。

## 3. 前置条件

- S0 的 spec §3.5/偏好契约、屏 6 评审结论已回写。
- prefs 读写基础（`src/shell/prefs.ts`）与 token 机制可用。
- 当前分支 `v0.4.0`，版本 0.4.0。

## 4. 施工步骤

### 4.1 入口与浮层

- `app.openSettings` 执行返回宿主意图；外壳渲染设置浮层（半透明墨色遮罩，无模糊）。
- 齿轮入口在既有 chrome（顶栏/菜单，S0 评审定位置）；命令面板列出（内部命令，M2 薄壳兑现登记语义）。

### 4.2 四项

- 深浅：浅/深枚举，改后切换主题 token；默认浅。
- 正文字号：数值（范围 S0 语料定，如 15–21px），改后正文即时重排。
- 正文栏宽：数值（ch，范围 S0 语料定，如 48–96ch），改后栏宽即时生效。
- 关于：版本（`CARGO_PKG_VERSION`）、构建信息（只读）。

### 4.3 持久化与错误态

- 应用级 prefs 写盘；重启后保持（E1 断言）。
- 读失败回退默认值并提示；写失败提示且不崩溃；取值越界钳制到合法范围。
- 全程零 vault 写入（E1 对账 `.md`/`iris.yaml` hash 不变）。

### 4.4 交互与视觉

- 浮层语言与 ⌘K/⌘P/冲突框一致；字段行高/焦点环走「砚」token；不引入组件库皮肤。
- 键盘：Tab 顺序、Enter 应用、Esc 关闭；`aria-label`。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E1 | 真实应用改四项即时生效；重启后保持；vault 零写入对账 |
| 命令 | `app.openSettings` 参数/返回与 commands.md 一致；命令面板可达 |
| 错误 | prefs 读写失败回退默认且提示可见；取值越界钳制 |
| 键盘/窄屏 | 焦点可达；Esc 关闭；≤880px 不溢出 |
| 测试 | 组件测试 + App 集成；E1 脚本 `accept-m2-settings.sh` |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：范围蔓延（加字体/颜色）；主题切换破坏「砚」对比度。
- **缓解**：四项锁死；深浅切换只换 token 预设，对比度 ≥4.5:1 沿用 M1a 基线复核。
- **退出**：四项可用且持久；S2–S5 不再碰设置。

## 7. 实施记录（2026-12-02）

**代码**

- `crates/iris-core/src/commands.rs`：登记并实现 `app.openSettings`（内部、无 `when`、无参数，返回 `{action:"openSettings"}`）；`app.about` 增补 `build`/`platform` 供「关于」只读展示。
- `src/App.tsx`：齿轮/命令面板共用 `openSettings()`（执行命令后渲染浮层）；外观状态加载、即时应用、写失败回退默认并提示；测试钩子输出 `appearance_loaded/effective`、`settings_opened/changed/closed`。
- `src/shell/appearance.ts`：应用级偏好 `iris.appearance`（schema 1）；范围 15–21px / 48–96ch；读失败/坏数据回退默认并返回提示；写失败返回提示；只写 localStorage，不写 vault。
- `src/shell/SettingsPanel.tsx` + `.module.css`：屏 6 浮层（外观/关于两栏），四项锁死；共享 `Modal` 的遮罩/焦点陷阱/Esc；≤720px 收窄左列、内容滚动。
- `src/design/tokens.css`、`src/editor/DocEditor.tsx`、`src/App.module.css`：新增 `--content-width`，正文改为消费 `--fs-prose` / `--content-width`；深浅只换 token 预设。

**测试**

- Rust：`app.openSettings` 注册/执行/无 vault 可用/`app.about` 字段；IPC `filter_available` 与命令分发。
- 前端：`appearance.test.ts` 7 项（默认/钳制/坏数据/读失败/写失败/补丁/apply）；`SettingsPanel.test.tsx` 6 项（四项、补丁、边界禁用、关于、错误 alert、Esc）；`App.test.tsx` 3 项（齿轮打开+三项即时生效+持久化、关于、写失败回退默认）。
- S（无窗口降级，**不计入 E1**；证据分级已自检修正）：`scripts/accept-m2-settings-headless.sh` 用真实应用进程 + 真实 WebView，走同一 `updateAppearance` 路径驱动 `dark/19/70`，验证 `settings_changed` → `settings_effective`、杀进程重启后 `appearance_loaded` 仍为 `dark/19/70`、vault md/`iris.yaml` sha256 前后一致。证据 `docs/m2/evidence/v0.4.0/m2-settings-headless-*`；plan §5 规定环境性 SKIP 记 S 且不得计入通过，窗口级 E1 以下一条为准。
- E1（窗口级，已通过，2026-12-03）：`scripts/accept-m2-settings.sh` 在解锁的 Aqua 会话中执行。初始 `light/21/72` → 真实键鼠改为 `dark/19/74`；Esc 关闭；杀进程重启后 `appearance_loaded` 仍为 `dark/19/74`；800×560 窗口 `settings_geometry` 的 panel/8 个控件全部在视口内；vault `a.md`/`b.md`/`iris.yaml` sha256 前后一致；截图非纯色（320KB / 198KB）。证据：`docs/m2/evidence/v0.4.0/m2-settings-window.png`、`m2-settings-narrow.png`、`m2-settings-markers.jsonl`、`m2-settings-summary.txt`、`m2-settings-vault-{before,after}.sha256`。
- E3（浏览器渲染，非 E1）：真实 Chrome 引擎 + 模拟 Tauri IPC，真实 DOM 点击四项；1200×784 面板 `820×560`，800×560 面板 `768×528` 且全部控件在视口内、无纵向滚动，Esc 关闭、刷新保持 `dark/19/70`。截图与说明见 `docs/m2/evidence/v0.4.0/browser-settings-1200x784.png`、`browser-settings-800x560.jpg`、`browser-render-notes.md`。该证据不替代窗口级 E1。

## 8. 自检修复（2026-12-03 · spec v0.29）

- **schema 写而必验**：`loadAppearance` 校验 `schema` 字段——未来版本回退默认并提示「偏好版本过新」，非法 schema 按损坏处理；缺省（旧数据）按已知字段归一化。
- **语料共享**：`appearance.test.ts` 与 Rust `m2_corpus.rs` 共读 `tests/corpus/m2-settings.json`，断言字号/栏宽/主题/默认值与实现常量一致，消除边界漂移（补 s0 §3.4「Rust/TS 共享同一语料」缺口）。
- **证据分级**：headless 摘要 `ok=E1-degraded` 改记 `ok=S`（plan §5：环境性 SKIP 不得计入通过）；窗口级 E1 不受影响。
