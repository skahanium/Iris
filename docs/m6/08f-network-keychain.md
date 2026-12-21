---
kind: transient
owner: skahanium
review_when: M6-8F 收口时（验收通过并写入结论归宿后删除）
---

# M6-8F · 网络与 secure-storage 网关

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、[architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- 单一 HTTPS 网关，按 manifest 域名白名单；重定向逐跳复检。
- boundaries 既有 R5 的 manifest 扫描覆盖 `crates/*/Cargo.toml` 全部成员。
- 为 `iris-plugin-host` 开具名豁免；iris-core、src-tauri 与外壳仍全检。
- 阻断 localhost、私网、link-local 与 DNS rebinding；不走环境代理。
- 大小、时间、次数上限。
- secure-storage 走 OS keychain，按 vault + plugin 隔离，无文件回退。

## 2. 依赖

- 前置：M6-8E。
- 后置：M6-8G。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| — | — | 契约已在 M6-8A 落定，本阶段不改契约文档 |
| crates/xtask/src/boundaries.rs | R5 manifest 扫描 | 为 `iris-plugin-host` 开具名豁免（口径来自 M6-8A 的 ADR）；iris-core、src-tauri 与外壳仍全检 |

## 4. 实施步骤（分提交计划）

1. 网络网关：登记网络客户端依赖并落 R5 具名豁免；HTTPS、域名白名单、重定向逐跳复检、地址与 DNS 校验、上限。
2. secure-storage：OS keychain、vault + plugin 隔离、无文件回退。

上限 2 次提交。

## 5. 验收清单

- 非白名单域名、私网 / localhost / 重定向到内网一律拒绝。
- 密钥不落 vault、不落文件；卸载插件不清其他插件密钥。
- R5 对 iris-core / src-tauri 仍全绿，豁免只覆盖 `iris-plugin-host`。
- 不新增常驻断言。

## 6. 不做

- 不引入 HTTP 客户端到 iris-core；不改核心零网络铁律。
- 不做代理支持。
- 不新增门禁、CI job、xtask 子命令。

## 7. 结论归宿（收口时填写）

- 契约：无（M6-8A 已落）。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
