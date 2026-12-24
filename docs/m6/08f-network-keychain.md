---
kind: transient
owner: skahanium
review_when: M6-8F 收口时（验收通过并写入结论归宿后删除）
---

# M6-8F · 网络与 secure-storage 网关

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [plugins.md](../plugins.md)、[spec.md](../spec.md)、[architecture.md](../architecture.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- `net.fetch`：单一 HTTPS 网关，按 manifest `networkAllow` 的**精确域名**放行；仅 https 与 443、仅 HTTP/1.1；不读环境代理、无压缩、无 cookie jar。
- DNS 一次解析、**全量**校验返回地址并把已校验地址**钉住**给连接（阻断 localhost / 私网 / link-local / CGNAT / 映射地址与 DNS rebinding）；重定向**跟随并逐跳复检**（≤5 跳）。
- 大小 / 时间 / 次数上限：URL ≤2048 B、请求体 ≤1 MiB、响应体 ≤8 MiB、请求头 ≤32 个（单值 ≤8 KiB、总 ≤32 KiB）、响应头 ≤64 个（总 ≤64 KiB）、连接 ≤5 s、总 ≤15 s、并发 ≤4、令牌桶 60 次/分钟（突发 10）；响应体仅 UTF-8 文本。
- `secrets.get|set|delete|list`：OS keychain（macOS Keychain / Windows Credential Manager；Linux 不作承诺），service `iris.vault.<vault 身份>` + account `<pluginId>/<key>` 按 vault + plugin 隔离；**无文件回退**（值永不落文件），宿主 app data 只存**键名索引**（不含值）；停用不清密钥，卸载清理走宿主函数 `purge_plugin` / `purge_vault`。
- 为 `iris-plugin-host` 开 R5 具名豁免（清单见 ADR-0062）；iris-core、src-tauri 与外壳仍全检。

## 2. 依赖

- 前置：M6-8E。
- 后置：M6-8G。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| plugins.md | §1 | manifest 新增 `networkAllow`（精确域名上限；非空但未声明 `network` 权限即整插件拒绝；声明 `network` 而白名单为空则无任何可访问域名） |
| plugins.md | §3 | 方法面表新增 `net.fetch` 与 `secrets.get|set|delete|list`；network 与 secure-storage 条款改写为可执行口径（含各项上限与地址策略）；新增「网关错误码」条款 |
| plugins.md | §9 | R5 具名豁免清单指向 ADR-0062（只覆盖 `crates/iris-plugin-host/Cargo.toml`） |
| plugins.md | §10 | 收口时补「已落地部分」段落 |
| spec-history.md | v0.52 行尾 | 追加 M6-8F（manifest 新字段 = 契约实质修订，仍在 v0.13.3 内，不 bump） |
| decisions.md | 索引 + ADR-0062 | 网关落点、方法面、`networkAllow`、错误码、R5 豁免清单；ADR-0061 的重估触发改判为「已触发」 |
| architecture.md | §2、§7.1 | 收口时补 plugin-host 的 network 网关与 src-tauri 的 keychain 网关、M6-8F 落地状态 |
| crates/xtask/src/boundaries.rs | R5 manifest 扫描 | 具名豁免清单 + 正/负夹具 |

## 4. 实施步骤（分提交计划）

1. 契约与准入身份：plugins.md §1/§3/§9、spec-history、ADR-0062 与索引、本文改写；iris-core 的 manifest `networkAllow` 校验与 `PluginAccess::network_allow` + 单测。
2. 网络网关：`iris-plugin-host` 的 `net` 模块（纯策略 + `Transport` / `Resolver` 抽象 + `NetGateway`）、依赖（reqwest 0.13 `default-features = false` + rustls、tokio）与 `Cargo.lock`、xtask R5 具名豁免与夹具、`KernelHostApi` 的 `net.*` 分支 / 取消 / 期限 + 测试。
3. secure-storage 与收口：`src-tauri` 的 `secrets` 模块（keyring + 键名索引）、`secrets.*` 分支 + 测试；architecture / README / m6 README 收口、删除本文并声明归宿。

上限 3 次提交（原定 2 次：契约修订 + 两个网关 + 门禁豁免超出 2 次的粒度；ADR-0058 每子阶段上限为 3）。

## 5. 验收清单

- 非白名单域名、非 https、非 443 端口、私网 / localhost / link-local / CGNAT / 映射地址、重定向到内网或跳出白名单、超 5 跳一律 `NETWORK_DENIED`（带 `details.reason`）；连接目标恒为已校验地址。
- 响应体超限 `NETWORK_TOO_LARGE`（无半截）、非 UTF-8 `UNSUPPORTED_ENCODING`、超时 `NETWORK_TIMEOUT`、并发 / 速率超限 `RATE_LIMITED`、撤权 / 禁用 / 停用时在途 `CANCELLED`。
- 未声明 / 未授权 `network` 或 `secure-storage` → `capability_not_granted` 且零副作用（无请求、无 keychain 访问、无文件）。
- 密钥值不落 vault、不落 `.iris`、不落任何文件；跨 vault / 跨插件读不到；卸载清理只删自己的条目；keychain 不可用 → `KEYCHAIN_UNAVAILABLE`。
- 网关方法不在 `command_list`；未知方法仍 `INVALID_COMMAND`。
- R5 对 iris-core / src-tauri / 根 manifest 仍全绿，豁免只覆盖 `crates/iris-plugin-host/Cargo.toml`；`cargo test -p xtask` 夹具正/负全绿。
- 不新增常驻断言、门禁规则、CI job、xtask 子命令。

## 6. 不做

- 不引入 HTTP 客户端到 iris-core；不改核心零网络铁律。
- 不做代理、HTTP/2、压缩、cookie jar、缓存、二进制 / 流式 / 分块下载、WebSocket、上传文件。
- 不做 per-host 授权粒度、manifest 之外的动态白名单、跨插件共享密钥、密钥导入导出 / 轮换、审计日志落盘。
- 不做 network / secrets 的 UI 与设置页、卸载清理 UI（08H；本阶段只提供宿主函数）；不做 Linux keychain。
- 不新增门禁、CI job、xtask 子命令；不 bump 版本号。

## 7. 结论归宿（收口时填写）

- 契约：plugins.md §1、§3、§9、§10；spec-history v0.52；ADR-0062（decisions.md）。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
