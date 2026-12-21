---
kind: transient
owner: skahanium
review_when: M6-8A 收口时（验收通过并写入结论归宿后删除）
---

# M6-8A · 契约与 crate 边界

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[architecture.md](../architecture.md)、[decisions.md](../decisions.md)）。

## 1. 范围

- 契约先行：spec 新增插件条款域（manifest / apiVersion、权限清单、能力网关、数据位置、插件命令、渲染器 / 插槽 / 事件、安全模式），每条带反例；补 §2.5、§2.7.2、§3.2 反例。
- commands：新增「插件命令」分栏与宿主管理面；不新增公共命令。
- architecture：§7.1 S4 / S5 / S6 / S8 / S10 / S12 落地口径；§7.2 关闭「插件运行时」缺口、改写「内核异步 API」行；模块表加 `iris-plugin-host`。
- §7.1「接缝的三条硬约束」里「长任务命令不对插件开放」一段一并改写（M6-8D 要开放长任务）。零网络边界：iris-core 仍零网络，网络只在插件宿主网关内。
- 门禁口径：网络客户端只出现在 `iris-plugin-host` 的能力网关内；AGENTS 铁律 2 补这一句。
- boundaries 既有 R5 的 manifest 扫描覆盖 `crates/*/Cargo.toml`。具名豁免由 M6-8F 随依赖落地，iris-core、src-tauri 与外壳仍全检。
- 新增 ADR（开工时取下一个空闲编号）：rquickjs `=0.15.0`（loader、parallel）、每插件一线程一运行时、根工作区 crate `iris-plugin-host`。不做 Node 兼容与原生插件。
- 建 crate 骨架并加入 workspace；spec-history v0.52 续写。

## 2. 依赖

- 前置：M6-6、M6-7E。
- 后置：M6-8B。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | 新条款域；§2.5、§2.7.2、§3.2 | 插件 manifest 与权限清单、能力网关、数据位置、插件命令与冲突、渲染器 / 插槽 / 事件、安全模式；每条补反例 |
| commands.md | 插件命令分栏、宿主管理面 | 插件命令以 `<pluginId>.` 前缀；宿主管理命令；不新增公共命令 |
| architecture.md | §2 模块表、§7.1、§7.2 | 加 `iris-plugin-host`；S4 / S5 / S6 / S8 / S10 / S12 落地口径；关闭插件运行时缺口；零网络边界 |
| decisions.md | 新增 ADR（编号开工时取）、索引行 | 运行时选型与 crate 边界；索引「编号 0001–0058」同步 |
| spec-history.md | — | v0.52 行续写（M6-8） |
| AGENTS.md | 铁律 2 | 补「网络客户端只允许出现在 `iris-plugin-host` 的能力网关内」 |

## 4. 实施步骤（分提交计划）

1. 契约：spec、commands、architecture、新 ADR，v0.52 续写。
2. crate 骨架：`iris-plugin-host` 加入 workspace，用 `version.workspace = true`（`xtask version-check` 要求每个成员在 Cargo.lock 里版本一致）。iris-core 不依赖它、仍零网络。

上限 2 次提交。

## 5. 验收清单

- `xtask doc-check`、`gates --tier commit` 通过；ADR 编号、索引与状态合法；`xtask version-check` 通过。
- iris-core 依赖里无 JS 运行时与网络库；`xtask boundaries` 通过。
- 本子阶段不新增常驻断言。

## 6. 不做

- 不实现运行时；不新增公共命令。
- 不做官方市场、签名与自动更新、热重载。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：spec 插件条款域、commands 插件命令分栏、architecture §7.1 / §7.2、新 ADR、spec-history v0.52。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
