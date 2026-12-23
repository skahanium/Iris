---
kind: transient
owner: skahanium
review_when: M6-8E 收口时（验收通过并写入结论归宿后删除）
---

# M6-8E · 文件网关与数据位置

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- fs-read：vault 文档、列表、搜索、链接、插件自有数据。
- fs-write：公共写命令、`ext.<pluginId>` 命名空间、`plugins/<id>/data/`。
- 缓存 `.iris/plugins/<id>/` 可丢弃、可重建。
- 插件数据不进扫描、索引、搜索、链接与改链。
- 文件访问一律宿主代理；插件不触文件系统。
- `.iris/plugins/<id>/` 路径若在 `index/mod.rs`、`view_state.rs`、`write.rs` 之外构造，需在 boundaries 既有 R9 白名单登记写入面。

## 2. 依赖

- 前置：M6-8D。
- 后置：M6-8F。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| [plugins.md](../plugins.md) | §3 能力网关 | 新增「方法面（`iris.call` 方法名）」小表：每方法的能力、参数、返回与路径 / 值 / 写前提 / 错误口径；未知方法不是公共命令 |
| [plugins.md](../plugins.md) | §4 数据位置、§10 分期 | 写明 `file_list`（与 `fs.list`）不含顶层 `plugins/`，删去「由实现阶段决定」；§10 补文件网关已落地段 |
| [spec-history.md](../spec-history.md) | v0.52 行 | 追加 M6-8E 交付说明 |
| [decisions.md](../decisions.md) | 索引与 ADR-0061 | 记录网关落点（`iris-core::plugin::gateway`）、方法面冻结、不新增锁 / 数据位置 |

## 4. 实施步骤（分提交计划）

1. fs-read 网关：文档、列表、搜索、链接、自有数据。
2. fs-write 网关：写命令、`ext.<pluginId>`、`plugins/<id>/data/`。
3. 缓存位置与隔离：`.iris/plugins/<id>/`；排除扫描 / 索引 / 搜索 / 链接 / 改链。

上限 3 次提交。

## 5. 验收清单

- 插件写入只落两处数据位置；缓存不进真相层。
- 插件数据不出现在搜索、链接、改链结果。
- 越界路径与符号链接被拒；不新增常驻断言。

## 6. 不做

- 不新增数据位置；不改磁盘契约。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：[plugins.md](../plugins.md) §3 新增的「方法面」条款（方法名、能力、路径、写前提与错误口径）、§4 的 `file_list` 口径；[ADR-0061](../decisions.md) 记录网关落点与方法面冻结。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
