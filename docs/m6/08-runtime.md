---
kind: transient
owner: skahanium
review_when: M6-8 收口时（验收通过并写入结论归宿后删除）
---

# M6-8 · 插件运行时

本文回答：本阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[commands.md](../commands.md)、[architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- manifest 加载：`pluginId`、`apiVersion`、权限清单与入口；`apiVersion` 不匹配即拒绝加载。
- 权限清单默认拒绝：未声明的能力一律拒绝；冲突的 ID 拒绝加载。
- 能力网关：`fs-read`、`fs-write`、`network` 域名白名单、`ui:slot`、`editor:decorate`、`secure-storage`。
- 敏感操作由宿主代理，插件不直接触碰文件系统、网络与密钥存储。
- 插件数据位置（vault）：纯文本 `ext.<pluginId>` 或 `plugins/<id>/`。
- 插件缓存位置：`.iris/plugins/<id>/`，可丢弃、可重建。
- 插件密钥：走宿主 secure-storage，不落 vault。
- 围栏渲染器注册表对插件开放；插件不得新增语法。
- 插件命令注册：`pluginId.` 前缀，只能调用公共命令。
- 事件消费：事件是失效信号，不保证顺序、不重放、不携带完整数据。
- 安全模式：禁用全部插件启动；零插件可完整运行。

## 2. 依赖

- 前置：M6-6（接缝最小闭环）、M6-7（异步 API 与取消点）。
- 后置：M6-11（SDK 与插件 API 冻结）。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | §2.5、§2.7、§2.7.2、§3.2 与新增条款域 | 权限清单、manifest、能力网关、数据位置、插件命令与冲突、事件消费、安全模式；每条补反例 |
| commands.md | 约定与分栏 | 新增「插件命令」分栏；不新增公共命令 |
| architecture.md | §7.1 | 「现在明确不做」清单同步；S5、S8、S10 的落地口径 |
| spec-history.md | — | 登记 v0.52 |

## 4. 实施步骤（分提交计划）

1. 契约先行：spec 新条款域、commands 插件命令分栏、architecture §7.1。
2. manifest 加载与 `apiVersion` 校验；冲突拒绝加载。
3. 权限清单与能力网关：默认拒绝，敏感操作宿主代理。
4. 插件数据位置：vault 纯文本与 `.iris/plugins/<id>/` 缓存分离，密钥走 secure-storage。
5. 围栏渲染器注册表对插件开放。
6. 插件命令注册与公共命令调用校验。
7. 事件消费口径与安全模式。
8. 全量行为门复核。

## 5. 验收清单

- 零插件可完整运行仍成立（architecture §7.1 S12）。
- 未声明能力即拒绝（复用 M6-6 的断言，不新增）。
- 公共命令对插件开放但**不承诺兼容**：semver 起点仍是首次对外发布（未立项）。
- `gates --tier behavior` 全绿；本阶段不新增常驻断言。

## 6. 不做

- 官方市场、签名与自动更新、插件 UI 框架、热重载。
- SDK 与插件 API 冻结（M6-11）。
- 新增公共命令。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：spec 新条款域、commands 插件命令分栏、architecture §7.1、spec-history v0.52。
- 债项：无新增债项；C9、C10、C11 已在 M6-6 关闭。
- 删除本文件时在提交信息声明上述归宿。
