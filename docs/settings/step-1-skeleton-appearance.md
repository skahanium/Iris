---
kind: transient
owner: skahanium
review_when: 步 1 合入 main 后，或方案体系调整时
---

# 步 1 · 设置面板骨架拆分与外观页签重排（v0.16.1）

本文回答：这一步改哪些文件、验收什么、哪些不做。
本文不回答：后续页签的内容（见同目录其余步骤）；契约条款本体（见 [spec.md](../spec.md)）。

## 1. 目标与结论

把 `SettingsPanel` 拆成薄壳加三个页签组件，并把外观页签的分组顺序调整为「主题 / 正文排版 / 启动」，让被滚动遮住的排版项尽量落在首屏。
同时修一处缺陷：清空正文字体或强调色后，内联 CSS 变量没有移除，界面仍显示上一次的值。
本步不改任何设置项的语义、不改偏好键、不新增能力。

## 2. 依据

- `src/shell/SettingsPanel.tsx` 拆分前 583 行，已在债务 C2 的大文件清单里；nav 三页签、body 按页签切换、数据全由 props 注入。
- `src/shell/SettingsPanel.module.css` 的 `.panel` 固定高度、`.body` 滚动、`.group` 只靠间距分组。
- `src/shell/appearance.ts` 的 `applyAppearance` 只在 `fontProse` 与 `accentColor` 非空时 `setProperty`，清空时不 `removeProperty`。
- `docs/spec.md` 第 511 行写「六项」，实现里还有正文字体、强调色、段首缩进；`docs/commands.md` 有两处漂移——命令表第 37 行写「八项」，`app.openSettings` 细节节第 224 行写「设置浮层五项」。

## 3. 范围

- 拆出 `src/shell/settings/SettingsAppearance.tsx`、`SettingsPlugins.tsx`、`SettingsAbout.tsx`；`SettingsPanel.tsx` 只保留 Modal、nav、页签切换、几何 marker 与 props 汇总。
- 外观页签分组顺序调整为「主题 / 正文排版 / 启动」，正文排版内按字号、栏宽、字体、强调色、段首缩进、章节编号排列。
- 修 `applyAppearance`：字体或强调色为空时移除对应内联属性，回落到 token 默认值。
- 保持既有 `data-settings-control` 键、marker 名与 props 形状不变。

## 4. 非目标

- 不加高面板、不改 `.panel` 尺寸、不引入分隔线。
- 不新增设置项、不改偏好键、不动插件页与关于页的内容。
- 不给 nav 加图标（图标留给后续步骤按需添加）。

## 5. 契约与文档登记

1. `docs/spec.md` §3.5「设置面板」条款订正为实际项与分组；`docs/spec-history.md` 追加 `v0.64` 一行。
2. `docs/spec.md` 头部指针改为 `v0.64`，`docs/README.md` 与根 `README.md` 的 spec 指针与当前阶段行同步。
3. `docs/commands.md` 两处订正为与实现一致的项数与分组：命令表第 37 行与 `app.openSettings` 细节节第 224 行；不新增命令行。
4. `docs/manual.md` 的设置说明同步分组。

## 6. 测试与验收

- `src/shell/__tests__/SettingsPanel.test.tsx`：既有断言全部保持；新增「三个分组标题存在」「正文排版六项在同一分组」「启动开关仍在」的断言，键名断言到具体 `data-settings-control`。
- `src/shell/__tests__/appearance.test.ts`：新增「清空字体与强调色后内联属性被移除」的用例。
- 手工：外观页签首屏可见项不少于现状；清空字体后正文回到默认字体。

## 7. 视觉基线

- 重拍 `08-settings` 的 4 张（wide、narrow、large、medium，light）。
- `node scripts/visual-regression.mjs --update --only 08-settings` 后跑 `--threshold 0` 复验。
- `docs/design/README.md` 的状态数与基线张数在重拍后核对。
- 审视补记（v0.16.4）：设置面板共享样式变化会波及 `36-settings-plugins`；后续步骤一律跑全量视觉回归，不以「只点名 08-settings」为准。

## 8. 门禁与分支

- 分支：`branch-v0.16.1`（补丁），五处版本号同步到 `0.16.1`，`docs/roadmap.md` §1.3 加行并写「进行中」。
- 提交层：`cargo run -p xtask -- gates --tier commit`（含 typecheck、lint、design-check、doc-check、version-check）。
- 合入前：`cargo run -p xtask -- gates --tier behavior` 与 `cargo run -p xtask -- verify-merge`。

## 9. 风险与回滚

- 拆文件会改变债务 C2 的实测清单：按 `debt.md` 的 record 语义追加订正行，不改写历史行。
- 几何 marker 依赖 `[data-settings-control]` 扫描：拆组件后需确认 marker 在打开与切页签时仍然触发。
- 回滚：单步独立分支，合入前失败可直接弃用分支。

## 10. 完成判据

- 三个页签组件与薄壳落地，既有键与 marker 不变。
- 清空字体与强调色的残留缺陷有单测覆盖并通过。
- spec、spec-history、指针、手册、commands 描述、基线与门禁全绿。
