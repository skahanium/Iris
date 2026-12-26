---
kind: transient
owner: skahanium
review_when: M6 整体收口时（验收通过并写入结论归宿后删除）
---

# M6-11 · SDK 与插件 API 冻结

本文回答：本阶段做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [plugins.md](../plugins.md)、[spec.md](../spec.md)、[architecture.md](../architecture.md)）；发布门槛（见 [roadmap.md](../roadmap.md) §2）。

## 1. 范围

- SDK 作为插件唯一可导入面：宿主注入的全局 `iris` 对象（`pluginId` / `call` / `on`）+ entry 导出（`activate` / `deactivate` / `invoke`）+ 插件目录内相对 import。
- 公共 API 按 semver 承诺——**自 v0.14.0 起，只对插件 API 面**。
- `apiVersion` 语义冻结。
- 权限清单冻结（新增能力需走版本演进）。

## 2. 依赖

- 前置：M6-8（插件运行时）、**另立决策的前置交付**（[ADR-0064](../decisions.md)）——v1.0.0 不立项（用户裁定，[ADR-0053](../decisions.md) 修正行）。
- 后置：无。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | §3.2 | semver 起点：「自首次对外发布」→「自 v0.14.0 起，仅插件 API 面」+ 反例 |
| plugins.md | 新增冻结清单节；§1、§5 | 冻结清单（SDK 面、可达命令、事件、方法面、权限、manifest、渲染树、`apiVersion`）+ 承诺口径 + `apiVersion` 语义冻结 |
| architecture.md | §7.1 S5 | SDK 与 `apiVersion` 的冻结口径（目标 → 已冻结） |
| AGENTS.md | 版本级别表 | 补：插件 API 冻结（首次承诺）按小版本；冻结后的破坏性 API 变更才按大版本 |
| spec-history.md | — | 新增 v0.53 行（spec 实质修订） |
| decisions.md | — | ADR-0064（前置交付决定）；ADR-0058 / ADR-0053 修正行 |
| glossary.md | SDK | 去掉「绑 v1.0.0 立项」，改为冻结口径 |

## 4. 实施步骤

1. 开档：`branch-v0.14.0`、版本五处 bump、roadmap §1.3 的 v0.14.0 行、ADR-0064 与修正行。
2. 冻结清单与实现逐项一致性核对：命令可见性（23 条公共 → 8 条对插件可达 + 15 条 HostOnly）、事件表、方法面、权限六值、manifest 字段、渲染树形状、`apiVersion` 拒绝规则、loader 受限解析。
3. 契约改动落文档（§3 的七处）。
4. （条件）核对发现实现与契约冲突 → 按缺陷修，独立提交。
5. M6 整体收口：六条判据逐条核对、debt 34 条处置、收口 ADR、删除 `docs/m6/`、四处状态行。
6. 合入与 tag。

## 5. 验收清单

- 冻结清单落 plugins.md，覆盖 §1 的四项范围，每条对应现有测试或登记债项。
- 冻结清单与实现逐项一致（核对记录）。
- spec §3.2 的 semver 起点已改；spec-history v0.53 已登记；`gates --tier commit` 全绿。
- 零新增常驻断言、零新增 doc-check / boundaries 规则、零新增 xtask 子命令、零新增 CI job。
- 不改应用实现（除非核对发现契约冲突）；C46 余项记为已知限制。
- M6 收口：m6/README §1 六条判据逐条通过；`docs/m6/` 整目录删除并声明归宿。

## 6. 不做

- 不预设 v1.0.0、不立项 v1.0.0。
- 不新增断言、规则、子命令、CI job。
- 不引入可 import 的 SDK 模块（冻结现有全局 `iris` 面）。
- 不做内核 async 化（C46 余项记为已知限制）。
- 不改插件运行时实现（除非契约冲突）。

## 7. 结论归宿（收口时填写）

- 契约：plugins.md 冻结清单节、spec §3.2、architecture §7.1 S5、AGENTS 版本级别表、spec-history v0.53、glossary SDK。
- 决策：ADR-0064、ADR-0058 / ADR-0053 修正行。
- 债项：C47、C46 余项、debt 34 条收口核对。
- 删除本文件时在提交信息声明上述归宿。
