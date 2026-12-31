---
kind: transient
owner: skahanium
review_when: 步 7 合入 main 后，或方案体系调整时
---

# 步 7 · 设置内搜索与收口（v0.16.8）

本文回答：这一步加什么搜索、怎么保证不改值、收口要做哪些事。
本文不回答：各页签的内容（见步 1 至步 6）；契约条款本体（见 [spec.md](../spec.md)）。

## 1. 目标与结论

在设置面板左侧页签栏底部加一个搜索框（原拟顶部；按几何实测改置，见下），跨页签匹配控件标题与说明，点击结果跳到对应页签并把控件滚入视口。
同一步做收口：七步全量复验、补债务与设计口径订正、删除 `docs/settings/**` 并声明结论归宿。

## 2. 依据

- `.body` 是唯一滚动容器，`.panel` 固定 `min(760px, 100vw - 32px)` 宽、`min(520px, 100vh - 32px)` 高；搜索框会占 `.body` 顶部高度，必须不挤压既有首屏项。
- 几何 marker `settings_geometry` 扫描 `[data-settings-control]` 并输出 `tab`、`panel`、`controls`；搜索框若带 `data-settings-control` 会进 controls 列表，键必须是新的，既有键不得改名。
- `shortcutsPaused` 含 `settingsOpen`，全局快捷键在设置打开时已停用；Modal 自带焦点陷阱。
- 步 1 至步 6 落地后页签与控件数量已多到需要检索（外观、文件与库、索引与维护、命令与快捷键、插件、关于与诊断）。

## 3. 范围

- 搜索框：`type="search"`，`aria-label="搜索设置"`，键 `settings-search`，复用 `SearchIcon`；位置在 `.body` 顶部或 `.nav` 底部，二选一按几何实测决定并写进 spec 条款——实测选 `.nav` 底部：面板外框尺寸与 `.body` 首屏可见项不变。
- 索引：每个页签组件导出一份「可搜索项」清单（标题、说明、页签、控件键），由薄壳汇总；不新增数据源，不扫描 DOM。
- 匹配：大小写不敏感的子串匹配（标题与说明），不做模糊排序；空查询时显示当前页签内容，不渲染结果列表。
- 结果：列表项显示标题、说明摘要与所属页签；点击后切到该页签并 `scrollIntoView` 到对应控件，控件可聚焦时给一次焦点；不改动任何控件的值。
- 键盘：查询非空时 Esc 只清空查询，查询为空时 Esc 才关闭面板；上下键导航结果本轮不做（见 [README.md](README.md) §11）。
- 收口：七步全量复验（`pnpm test`、`gates --tier commit`、`gates --tier behavior`、`verify-merge`、视觉回归 `--threshold 0`）；`docs/debt.md` 按 record 语义追加订正；`docs/design/README.md` 状态数与基线张数最终核对；删除 `docs/settings/**` 并在删除提交声明结论归宿。

## 4. 非目标

- 不做命令面板式键盘导航、结果高亮与排序学习。
- 不做跨应用搜索（不搜命令、不搜文档）。
- 不改任何控件语义，不新增偏好键与 IPC。

## 5. 契约与文档登记

1. `docs/spec.md` §3.5 补「设置内搜索」条款（匹配口径、跳转不改值、Esc 行为）；`docs/spec-history.md` 追加 `v0.70` 一行。
2. `docs/spec.md` 头部指针与 `docs/README.md`、根 `README.md` 的指针同步。
3. `docs/manual.md` 补一句搜索入口。
4. 阶段文档收口：删除 `docs/settings/**`，删除提交声明结论归宿（各步结论已写入 spec、manual 与 roadmap）。

## 6. 测试与验收

- `SettingsPanel.test.tsx`：输入关键字后出现结果列表且不改动任何控件值；点击结果切页签并滚动；空查询不渲染结果；查询非空时 Esc 只清空。
- 单测断言可搜索项清单覆盖全部既有 `data-settings-control` 键，避免清单与控件漂移。
- `src/__tests__/App.test.tsx`：搜索不影响 `settings_geometry` 的既有字段（`tab`、`panel`、`controls` 仍齐备）。
- 手工：搜「字号」跳到外观页签的字号滑杆；搜「索引」跳到索引页签；面板外框尺寸不变。

## 7. 视觉基线

- 重拍全部含设置浮层的状态（`08-settings` 与各页签状态、`36-settings-plugins`、`36b-settings-plugins-empty`；搜索框常驻 nav 底部），并新增 `08i-settings-search`（viewports wide 与 narrow，light，查询「恢复」；原写 `08g` 已被关于状态占用，顺延为 `08i`）。
- 更新 `docs/design/README.md` 的状态数与基线张数，跑 `--threshold 0` 复验。

## 8. 门禁与分支

- 分支：`branch-v0.16.8`（补丁），五处版本号同步，roadmap §1.3 加行。
- 依赖：步 1 至步 6 全部合入 main。
- 提交层 `gates --tier commit`；合入前 `gates --tier behavior` 与 `verify-merge`。

## 9. 风险与回滚

- 搜索框占高度：拟放 `.body` 顶部会挤压首屏；按几何实测改置 `.nav` 底部，面板外框与首屏不变；选择与理由已写入 spec 条款。
- Esc 语义与 Modal 关闭冲突：必须在实现前定好「查询非空只清空」，并写进 spec 条款与单测。
- 可搜索项清单若与控件实现漂移会漏项：清单与控件放在同一文件内导出，并用单测锁住键全覆盖。
- 回滚：单步独立分支；阶段文档删除单独一个提交。

## 10. 完成判据

- 搜索可用且不改值，几何 marker 与既有键不变。
- 七步全量门禁与视觉复验全绿，债务与设计口径订正完成。
- 阶段文档删除并声明归宿。
