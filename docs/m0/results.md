# M0 结果档案（macOS 收口）

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> **历史阶段（M0）**：本目录是 M0 的施工与验收记录，保留用于追溯；当前阶段与契约见 [docs/README.md](../README.md)、[M1a 收口](../m1a/README.md) 与 [M1b 入口](../m1b/README.md)。


> 2026-11-27 · **M0（macOS）完成** · 总验收见 [acceptance.md](acceptance.md)
> 契约依据：[spec §4](../spec.md)、[S5 方案](s5-hardening.md)、[platforms](../platforms.md)
> 机器：Apple Silicon（M 系）· 构建：release（bench、冷启动/P95/内存）/ debug（E1 崩溃与单元脚本）
>
> 证据分级：**E1** 真实应用进程 + 真实 vault + 磁盘哈希 + 应用审计；**E2** 内核/会话级；**E3** 模拟/代理；**S** 环境性 SKIP。只有 E1 能满足应用级 DoD；S 不计入通过。

## 1. 性能基线（2026-11-27 复测）

| # | 项 | 预算/口径 | 实测 | 判定 |
|---|---|---|---|---|
| 1a | 2k 扫描 | 记录项 | **19.2ms** | E2 记录 |
| 1b | 2k 首次索引（含 10 篇长文） | 记录项；首开不计入冷启动预算 | **280.5ms** | E2 记录 |
| 1c | 冷启动 2k → 可输入 | <1s（spec §4） | **620ms**（release，已有索引，测试钩子自动输入） | ✅ E1 |
| 2 | 30k 文档保存（写入+索引） | <100ms | **p50 12.5ms / p95 19.1ms / max 19.1ms**（10） | ✅ E2 release |
| 3 | 30k 击键到下一帧 | <50ms 输入延迟；16ms 帧预算 | **P95 17.0ms**（release 60 samples）；DevTools 会话 debug **P95 10ms**（81 samples） | ✅ 预算内；帧预算 M4 打磨 |
| 4 | 2k ⌘P 首结果 | <50ms | **26ms**（50 条，中文查询 `分类10`）；唯一查询 17–22ms | ✅ E1 UI |
| 5 | ⌘P 评分微基准 | <50ms | **24–32ms**（debug 2k 全量评分） | E3 微基准 |
| 6 | 常驻内存（2k） | <600MB | **117,424KB ≈ 115MB**（release 进程树 RSS） | ✅ E1 |
| 7 | `.iris` 体积 | <文本 ×3 | 逻辑文本约 1.48MB；`.iris` 约 2.6MB ≈ **1.8×** | ✅ |

注：30k 保存口径为 SaveCoordinator 请求到 `doc.save` 返回（`write_doc` + `index_file`）；旧“100ms 写入侧/1MB 写”口径已撤销。

## 2. 崩溃注入

| 套件 | 结果 | 等级 |
|---|---|---|
| `crash-write.sh` ×50 | **50/50；真实写入 168 次；无半截文件；3600s 临时清理边界正确；索引每轮可重建** | E2 |
| `crash-app.sh` 模式 B ×10 | 会话栈保存中 kill -9，文件完整、索引可重建；不产生应用审计 | E2 |
| `crash-app-e1.sh` 模式 A ×10 | 真实应用自动打开→编辑→⌘S→再编辑→kill -9；文件完整、审计 begin/commit、hash/pid、索引重建全部通过 | **E1** |
| 关窗保存中 kill -9 | 脏文档 ⌘W 后延迟保存窗口内 kill；审计仅 `begin`、`A.md` 保持 seed hash、无临时文件；重开 `index_ready`，审计每行完整 JSON | **E1** |

E1 脚本同时校验：commit hash ∈ {seed, new}、pid 属于本轮、vault 内无审计文件、审计行无半截。测试隔离修复：启动前清理同名 `iris-app`，避免 System Events 发给手工验收实例。

## 3. 路径与错误矩阵

`paths.rs` 8/8；`error_matrix.rs` **10 passed + 1 ignored（磁盘满显式运行通过）**。

| 场景 | 结果 |
|---|---|
| 只读 vault 首次打开 | ✅ 打开成功；索引 `unavailable`；保存失败、原文件不变 |
| 反斜杠/冒号/保留名 | ✅ 可扫描读取；写入 `INVALID_PATH`/`INVALID_NAME` |
| `.iris` 为 symlink | ✅ 降级 unavailable；vault 外无 index 文件 |
| 非 UTF-8 文档 | ✅ 单文件标错，其他正常 |
| 20MB 单文件 | ✅ 精确 20,971,520 字节；`large_doc_prompt` 363ms；B.md 同时入库 |
| 磁盘满（8MB HFS+） | ✅ 真实 ENOSPC：1KB 成功、16MB 失败、原文件 hash 不变、临时文件清理 |
| 索引损坏 | ✅ 自动重建，文件 hash 零变化 |
| 目录 rename | ✅ 全量对账；旧路径移除、新路径入库、树刷新 |
| 解析失败 | ✅ 标错、其余正常 |

## 4. S3/S4 人工矩阵

- **S3**：`accept-s3.sh` 六项全过；marker 见 `evidence/m0-s3-*.jsonl`。干净自动重载、脏冲突、当前删除、创建/删除树刷新、目录 rename、`.iris` 重建均 1s 级。
- **S4**：2k vault（2001 docs / 11102 blocks）；⌘P 中文 26ms；⌘K 7 条命令并实际执行新建/保存/重载/重建；状态栏 `2001 篇 · 11102 块 · 就绪 · 解析错误 0 · 已保存 · 7 条命令`；中文输入法组合 `fenlei`→`分类`，方向键/Enter/Esc 不误触。
- **修复**：详见 [acceptance §2](acceptance.md)。

## 5. 审计落盘

- 单元/应用级：`audit_records_write_actor_hash_and_keeps_vault_clean`；E1 10/10 每轮 begin/commit；关窗强杀 begin-only。
- 字段：`timestamp` 顶层；`fields.{op,actor,vault,path,hash,pid}`；begin 无 hash，commit 有 hash。
- 保留期：30 天轮转清理单测；应用日志目录失败不回退当前目录；审计绝不写 vault。

## 6. DevTools 口径

- Safari「开发 > Iris」在本机 WebKit/Tauri 组合下显示 disabled，无法作为远程检查器附加。
- 通过应用内右键 **Inspect Element** 成功打开 Web Inspector，并录制窗口视频；console 可执行。
- 未取得 Safari Timeline 导出；P95 采用真实 CUA 击键 → 下一帧采样：debug 81 样本 **P50 4ms / P95 10ms / max 11ms**；release 60 样本 **P95 17ms**。
- 证据：`evidence/m0-devtools-p95.png`、`m0-keyboard-recording.mov`、`m0-s5-devtools-stats.txt`。这是**降级口径**，不声称 DevTools Timeline 逐帧 P95。

## 7. 已知问题与后置

| # | 问题 | 处置 |
|---|---|---|
| 1 | DevTools Timeline 逐帧 P95 未取得 | 已用真实击键→rAF 互证；口径限制登记，不阻塞 M0 |
| 2 | release 击键 P95 17ms 略高于 16ms 帧预算 | 输入延迟预算（50ms）通过；帧预算留 M4 打磨 |
| 3 | Windows 路径/输入法/WebView2 未实测 | **v1.1** 真机验收 |
| 4 | 连续多日 dogfood | **M4**；M0 已有一次真实使用 + E1 |
| 5 | `reconcile` 仅 size+mtime | 接受为 S3 设计限制；M1 评估增量 hash |
| 6 | 512KB 磁盘满镜像 | 环境拒绝；8MB 小卷真实 ENOSPC 通过 |
| 7 | 目录 rename 全量对账 | 大 vault 一次性扫描；必要时后续子树优化 |

## 8. 结论

M0（macOS）通过。自动门禁全绿，S3/S4 人工矩阵完成，E1 崩溃/审计、关窗强杀、20MB、磁盘满、性能与内存均有证据。剩余项均已明确平台/里程碑归属，不阻塞 M1。
