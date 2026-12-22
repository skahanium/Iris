---
kind: transient
owner: skahanium
review_when: M6-8D 收口时（验收通过并写入结论归宿后删除）
---

# M6-8D · 插件命令、公共命令开放与写入 Actor

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [commands.md](../commands.md)、[architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 插件命令以 `<pluginId>.` 前缀在加载后并入注册表；只返回数据；插件间不可互调。
- 公共命令按能力开放：读走 fs-read；写命令走 fs-write 且带 `expectedHash` 与 `Actor::Plugin`；导出读 + 写。
- 无 UI 上下文也可用；UI 上下文命令仍宿主专属。
- 改写 `commands.rs` 的 `plugin_exposure` 硬约束（`long_running` 命令不登记给插件）与 `every_public_command_is_classified_for_plugins` 断言。
- 插件长任务走锁外分派 + 超时 + 取消；现 `execute_for_plugin` 在 session 锁内同步执行。
- 公共命令可达性逐条补齐（现仅 `search.fullText`、`doc.delete` 两条 `Allowed`）。
- 导出等长任务对插件开放，受超时与取消约束。

## 2. 依赖

- 前置：M6-8C。
- 后置：M6-8E。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| — | — | 契约已在 M6-8A 落定（含插件命令调用公共命令的 Actor 与 `expectedHash` 口径），本阶段不改契约文档 |

## 4. 实施步骤（分提交计划）

1. 命令命名空间：`<pluginId>.` 前缀并入注册表；插件间隔离。
2. 公共命令开放：按能力与写入 Actor 分发；`expectedHash` 前置条件。
3. 无 UI 上下文路径可用；UI 上下文命令仍宿主专属。

上限 2 次提交。

## 5. 验收清单

- 插件写入带 `Actor::Plugin` 与 `expectedHash` 过闸门；越权命令被拒。
- 插件间不能互调；无 UI 上下文的公共命令可用。
- 分类表断言按新口径更新；开放的长任务命令仍受超时与取消约束。
- 不新增常驻断言。

## 6. 不做

- 不新增公共命令；不开放 UI 上下文命令给插件。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：无（M6-8A 已落，含 commands 插件命令分栏）。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
