---
kind: transient
owner: skahanium
review_when: M6-8G 收口时（验收通过并写入结论归宿后删除）
---

# M6-8G · 声明式 UI 与事件

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 围栏渲染器：异步沙箱调用、有界声明式树、先校验后宿主渲染、错误态、迟到结果丢弃。
- 现有外壳加载器只准入两个内建项（`src/editor/fenceRenderers.ts` 与 `fenceRenderers.test.ts`）。插件渲染器走同一条准入路径，ID 落在 `<pluginId>.` 之下；不带前缀的不进入注册表。
- 插槽仅宿主命名（首个 = 状态栏项）；`editor:decorate` 只限围栏。
- 事件：manifest 订阅、最小失效载荷、有界邮箱合并 / 丢弃、不阻塞内核。

## 2. 依赖

- 前置：M6-8F。
- 后置：M6-8H。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| `plugins.md` | §1 | 补声明字段形状（`renderers[]` 五字段、`slots[]` 的 `label` / `icon`）；`requires` ⊆ `permissions`；`slots` ⇒ `ui:slot` |
| `plugins.md` | §6 / §7 | 声明式树 schema 与上限、渲染器调用面与错误码、插槽贡献与调用面、事件投递语义与 `iris.on` |
| `commands.md` | 只读 IPC | 新增 `plugin_render` / `plugin_slot_activate`；`plugin_admission` 扩声明 |
| `spec-history.md` | v0.52 行尾追加 | 记录 M6-8G 契约补条款 |

## 4. 实施步骤（分提交计划）

1. 契约与类型面：plugins.md / commands.md 补条款，manifest 校验收紧，`PluginAdmission` 扩声明，渲染树类型与校验器。
2. 围栏渲染器：异步调用、声明式树校验、宿主渲染、错误态与迟到结果丢弃。
3. 插槽与事件：宿主命名；状态栏项首个；订阅、邮箱合并 / 丢弃、不阻塞内核。
4. 收口：architecture / README / m6 README 回填，删除本文。

上限 4 次提交（契约缺口需先补，见 §3）。

## 5. 验收清单

- 未通过校验的树不渲染；迟到结果丢弃；错误显式呈现。
- 事件洪泛下有界、不阻塞内核；M6-6 的两条外壳断言仍成立，不新增常驻断言。

## 6. 不做

- 不做任意 DOM / CSS 注入；不做插件新语法。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：无（M6-8A 已落）。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
