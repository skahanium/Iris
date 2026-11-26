# M0 结果档案（S5）

> 2026-11-26 · 修复后重测 · 契约依据：[spec §4](../spec.md)、[s5 方案](s5-hardening.md)、[platforms](../platforms.md)
> 机器：Apple Silicon（M 系）· 构建：release（bench）/ debug（单元与脚本）
>
> 证据分级：**E1** 真实应用进程 + 真实 vault + 磁盘哈希 + 应用审计；**E2** 内核/会话级；**E3** 模拟/代理；**S** 环境性 SKIP。只有 E1 能满足应用级 DoD；S 不计入通过。

## 1. 性能基线

测量命令：`cargo bench -p iris-core --bench m0`（release）。

| # | 项 | 预算/口径 | 实测 | 判定 |
|---|---|---|---|---|
| 1a | 2k 扫描 | 记录项 | **20.3ms** | E2 记录 |
| 1b | 2k 首次索引（含 10 篇长文） | 记录项；首次索引不计入冷启动预算 | **287.1ms** | E2 记录；`Session::open_vault` 仍同步，首开非后台 |
| 1c | 冷启动 2k → 可输入 | <1s（spec §4） | **未测**（需 GUI 计时到 `editor_ready/input_accepted`） | 待补 E1；不得写“达标” |
| 2 | 30k 文档保存（写入 + 索引） | <100ms | **p50 10.2ms / p95 13.0ms / max 13.0ms** | ✅ E2 release |
| 3 | 30k 击键到绘制 P95 | <16ms（spec §4） | **未测** | 债 #1；需 DevTools 人工测量 |
| 4 | ⌘P 2k 合成路径评分 | <50ms | **约 24–32ms**（`pnpm test` debug） | 评分微基准，不是首结果延迟；真实 vault 另测 |
| 5 | 常驻内存（2k） | <600MB | **未测** | 需按进程树统计，债 |
| 6 | `.iris` 体积 | <文本 ×3 | 逻辑文本 1,479,620B；`.iris` 约 2.6MB ≈ **1.8×** | ✅ <3×；“0.23×”旧口径（du 分配块/11MB）作废 |

注：30k 保存口径为 SaveCoordinator 发出请求到 `doc.save` 返回（`write_doc` + `index_file`）。旧结果把 100ms 改写成“写入侧”并引用 1MB 写，已撤销。

## 2. 崩溃注入

| 套件 | 结果 | 等级 |
|---|---|---|
| `crash-write.sh` ×50 | **50/50 通过；真实写入 203 次；无半截文件；生产 3600s 清理边界正确；索引每轮可重建** | E2 |
| `crash-app.sh` 模式 B ×10（本轮验证） | 会话栈保存中 kill -9，文件完整、索引可重建；不产生应用审计 | E2 |
| `crash-app.sh` 模式 A ×10 | **未执行**：旧 osascript 校验可零编辑通过且审计目录为空；已改为无 `IRIS_TEST_HOOK=1` 时 exit 77，不再伪造通过 | S / 待 E1 |
| 关闭窗口强杀 | 未实测；普通关窗冲刷由 S2 测试覆盖，不等于进程级强杀 | 债 |

## 3. 路径规范

`crates/iris-core/tests/paths.rs` 8/8 通过，但覆盖仍不完整：item7 在 APFS 拒绝非 UTF-8 文件名时只断言“扫描不崩溃”，不验证 warning；item6 只测 `normalize_nfc` 字符串；反斜杠/冒号文件、symlink 索引、目录 rename 的新回归在 `error_matrix.rs`/`watcher` 测试中。

## 4. 错误矩阵

`crates/iris-core/tests/error_matrix.rs`：**10 passed + 1 ignored（磁盘满需 hdiutil）**。

| 场景 | 结果 |
|---|---|
| 只读 vault 首次打开 | ✅ 打开成功；索引 `unavailable`；保存失败、原文件不变（新增回归） |
| 反斜杠文件名 | ✅ vault 可打开/读取/索引；写入仍 `INVALID_PATH`（新增回归） |
| `.iris` 为 symlink | ✅ 降级 unavailable；vault 外无 index 文件（新增回归） |
| 非 UTF-8 文档 | ✅ 单文件标错，其他正常 |
| 20MB 单文件 | ✅ 精确 20,971,520 字节；可读取，不阻塞其他文件；App 对 >10MiB 显示提示 |
| 索引损坏 | ✅ 自动重建，文件 hash 零变化 |
| 解析失败 | ✅ 标错、其余正常 |
| 外部改名 | ✅ 打开中旧路径 `DOC_NOT_FOUND`；目录 rename 触发全量对账（新增测试） |
| 磁盘满（小卷） | **未执行**：当前环境 hdiutil 被禁止，脚本 exit 77；不得写“同源语义通过” |

## 5. 审计落盘

- 单元级：`audit_records_write_actor_hash_and_keeps_vault_clean` 通过；审计层已限制 target `iris_core::write` + DEBUG；失败初始化不再静默 return。
- 应用级：**未取得 E1 产物**；旧 results 的“模式 A 审计逐行可解析”撤销。模式 B 不产生审计。
- 字段：`timestamp` 顶层；`fields.{op,actor,vault,path,hash,pid}`；begin 无 hash，commit 有 hash。
- 保留期/截断边界：单测待补；应用日志目录失败不再回退到当前目录。

## 6. CI 与门禁

- CI：fmt / clippy / workspace test / `pnpm test` / build / Tauri debug / boundaries / `crash-write ROUNDS=10` / `cargo bench --no-run`。
- 应用级崩溃、disk-full、release perf、审计 e2e 需要 GUI/VM/nightly；普通 CI 的 SKIP 不计入通过。
- 本轮 `pnpm test` 已修绿；边界脚本已修绿。

## 7. 已知问题与债务

| # | 问题 | 处置 |
|---|---|---|
| 1 | 30k 击键 P95 未测 | 人工 DevTools 补测；不得写“全绿” |
| 2 | 冷启动“到可输入”未按 GUI 口径测 | 补 `editor_ready/input_accepted` 计时 |
| 3 | 应用级模式 A/审计 e2e 未完成 | 需要 debug 测试钩子或人工 E1；当前显式 SKIP |
| 4 | disk-full 需可挂载小卷的 macOS VM | 保留 exit 77；发布门 `--require-disk-full` |
| 5 | 目录 rename/need_rescan 已改为全量对账；大 vault 会有一次性扫描延迟 | 状态栏索引中；后续可子树优化 |
| 6 | Windows 路径分隔符/Ctrl 快捷键未实机验证 | v1.1 前补 Windows CI/真机 |
| 7 | 连续多日 dogfood 已移 M4 | M0 仅一次真实使用冒烟 |
| 8 | 同一 vault 重开时旧/新 watcher 安装之间有短暂双监听窗口 | 事件 epoch/旧库隔离避免写坏；后续可先停旧再安装 |
| 9 | `reconcile` 仍按 size+mtime 判断变化，不主动 hash 全库 | 保持 S3 设计（冷启动预算）；保留 mtime 的极端外部修改留 M1 评估 |

## 8. M0 验收状态

- 代码层：S3/S4 P0/P1 修复完成；S5 自动证据部分完成。
- 未完成：E1 应用级崩溃/审计、P95、冷启动 GUI 口径、disk-full VM。
- **M0 仍为“未完成”**；不开 M1。M4 保留一周 dogfood。
