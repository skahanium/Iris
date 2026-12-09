# M0 施工方案

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> **历史阶段（M0）**：本目录是 M0 的施工与验收记录，保留用于追溯；当前阶段与契约见 [docs/README.md](../README.md)、[M1a 收口](../m1a/README.md) 与 [M1b 入口](../m1b/README.md)。


> 六份独立方案：每份是一个可独立验收的纵向薄片。契约以 [../spec.md](../spec.md) 为准；本目录只讲"怎么施工"，不改契约。

## 步骤

| 步骤 | 方案 | 目标 | 依赖 | 规模 |
|---|---|---|---|---|
| S0 | [s0-scaffold.md](s0-scaffold.md) | 可启动的空壳 + 命令注册表 + CI | 无 | 0.5–1 天 |
| S1 | [s1-vault-tree.md](s1-vault-tree.md) | 打开文件夹、文件树、只读打开 | S0 | 1–2 天 |
| S2 | [s2-edit-save.md](s2-edit-save.md) | 编辑、原子保存、写入闸门、冲突 | S1 | 2–3 天 |
| S3 | [s3-index.md](s3-index.md) | 监听、解析、文档/块地址索引、重建 | S2 | 2–3 天 |
| S4 | [s4-commands.md](s4-commands.md) | ⌘P / ⌘K、状态栏、全命令化 | S3 | 1–2 天 |
| S5 | [s5-hardening.md](s5-hardening.md) | 崩溃/路径/性能测试、dogfood | S4 | 3–5 天 |

合计约 10–15 个工作日，外加 3 天连续使用。

## 施工原则

1. **一次只做一步**；上一步 DoD 未过，不开下一步。
2. **纵向薄片**：内核能力 + IPC + 界面 + 测试同步交付，不按层横切。
3. **一步一分支 / 一组提交**；提交信息 `m0/sN: <摘要>`。
4. **契约优先**：改契约先改 [spec](../spec.md) 并登记；新增命令先登记 [commands](../commands.md)（AGENTS 规则 3、9）。
5. **测试与功能同步**；没有测试的 DoD 不算通过。
6. **M0 不做**：块 ID、反链、属性、视图、全文检索、导出、标签页。

## 共用技术约定

- 仓库：Cargo workspace（`crates/iris-core`、`src-tauri`）+ pnpm 前端。
- IPC 类型唯一来源：`src-tauri/src/ipc.rs`，由 `ts-rs` 导出到 `src/ipc/bindings/`；前端只在 `src/ipc/` 里 `invoke`。
- 命令总线：单一 Tauri 命令 `command_execute { id, params }`；只读接口可直连 `vault_open` / `doc_read` / `doc_list`。
- 错误信封：`{ code, message, details? }`；错误码随各步定义。
- 路径在 IPC 边界使用 vault 相对路径；显示与冲突检测用 NFC，IO 用原始字符串。
- 零网络：不引入任何 HTTP 客户端、遥测、更新检查。

## 当前状态

**M0（macOS）完成（2026-11-27）**。S0–S5 全部通过：自动门禁全绿；S3 外部修改/树刷新/.iris 重建、S4 2k ⌘P/⌘K/中文输入法、S5 E1 崩溃/审计/关窗强杀/20MB/磁盘满/release 性能均有证据。

- 总验收：[acceptance.md](acceptance.md)
- 结果与债务：[results.md](results.md)
- 后置：Windows 全部实测 → v1.1；连续一周 dogfood → M4；`reconcile` size+mtime 作为 S3 设计限制交 M1 评估；DevTools Timeline 逐帧 P95 未取得，已用真实击键→rAF 互证并注明口径。
