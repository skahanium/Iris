---
kind: transient
owner: skahanium
review_when: M6-8B 收口时（验收通过并写入结论归宿后删除）
---

# M6-8B · manifest、启用与授权

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[commands.md](../commands.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- `plugins/<id>/manifest.json` 静态校验：id 反向域名、`apiVersion` 恒为 1、entry、权限枚举。
- commands / renderers / slots / events 声明同样校验。
- 校验 → 原子准入；任一错误整插件拒绝；冲突 ID 拒绝加载。
- `iris.yaml` 的 `plugins.enabled` 可审计。
- 授权存宿主 app data（不进 vault、不进 `.iris`），键为 vault 身份 + pluginId + 能力；effective = manifest ∩ grant ∩ enabled。
- 围栏加载器的准入快照与内核结论同源（debt C9 尾句）：外壳不再自建快照。
- 撤权在下一次网关调用前生效；禁用 / 撤权取消未提交在途；无热重载。

## 2. 依赖

- 前置：M6-8A。
- 后置：M6-8C。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| — | — | 契约已在 M6-8A 落定，本阶段不改契约文档 |

## 4. 实施步骤（分提交计划）

1. manifest 解析与静态校验；原子准入与冲突拒绝。
2. 启用状态读 `iris.yaml`；授权存储（app data）；effective 计算。
3. 撤权与禁用：下一次网关调用前生效，取消未提交在途；无热重载。

上限 3 次提交。

## 5. 验收清单

- 未声明能力、`apiVersion` 不匹配、ID 冲突：整插件拒绝。
- 撤权后下一次网关调用即拒绝；禁用取消在途；外壳围栏加载器与内核结论一致。
- `gates --tier commit` 通过；不新增常驻断言。

## 6. 不做

- 不做热重载。
- 不做市场、签名。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：无（M6-8A 已落）。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
