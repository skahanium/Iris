# M1a 收口入口（v0.2.6）

> **归档说明**：本文件是 M1a 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**M1a（macOS）技术验收通过，v0.2.6 自检补丁**。
> 基线：`v0.2.0`–`v0.2.5` tag 保持不动；v0.2.1 做缺陷/证据/文档收口，v0.2.2 主壳被 v0.2.3 取代，v0.2.3 修正 titlebar/文件树，v0.2.4 精修顶栏/文件树/浮层/窄屏，v0.2.5 收口路径身份/写入元数据/会话竞态/严格门禁，v0.2.6 修复 mtime 对账风险并补回归测试。
> 验收：[acceptance.md](acceptance.md)（唯一 pass/fail/证据矩阵）· 性能与残余：[results.md](results.md)
> 契约：[spec.md](../spec.md) · 命令：[commands.md](../commands.md) · 平台：[platforms.md](../platforms.md)

## 1. 交付摘要

| 步骤 | 交付 | 归档施工记录 |
|---|---|---|
| S0 | R1 块身份仲裁、无头事务语料、`block.get`、源码模式 | [S0](archive/s0-r1-identity.md) |
| S1 | 标准链接/块引用/嵌入解析、resolver、links 表、悬空 | [S1](archive/s1-links-kernel.md) |
| S2 | `link.insert`、`block.copyLink`、`block.freeze`、`[[` 补全 | [S2](archive/s2-link-commands.md) |
| S3 | 反链面板、分组/当前块/悬空、跨文档定位 | [S3](archive/s3-backlinks.md) |
| S4 | 大纲、悬停卡（目标/快照/来源）、只读嵌入、缺失附件 | [S4](archive/s4-outline-embeds.md) |
| S5 | 双栏文件浏览器、只读附件清单、2k 响应 | [S5](archive/s5-file-browser.md) |
| S6 | 错误矩阵、IME、demo 语料、崩溃/ENOSPC、性能证据 | [S6](archive/s6-hardening.md) |

施工文档已归档为历史记录，**不作为当前契约**；任何冲突以 [spec.md](../spec.md) 为准。

## 2. v0.2.1–v0.2.6 修了什么

- 悬停卡“来源”改用真实 `source_doc/source_block`，不再把目标当来源。
- 文件树首次异步清单展开、刷新不重置折叠、附件路径条随选择清除、无效当前目录回退。
- 错误矩阵可断言：`doc_save_error`、`doc_readonly`、`index_status.parse_errors`、`invalid_links` 占位。
- 只读目录保存失败、非法名只读、目标改名快照保留、路径逃逸可见占位，均有 E1 证据。
- `[[` 补全在组合态不误触发（A5 真实键入 `[[` 并断言无 `completion_opened`）。
- 2k 索引状态竞态修复：打开 vault 后主动刷新索引状态，E3 解析错误可观测。
- **v0.2.2 主壳（已被取代）**：文档标签与文件菜单入口保留；布局在 v0.2.3 重做。
- **v0.2.3 主壳/文件树**：titlebar overlay 与红绿灯同层；侧栏无 vault header；文件夹/文件双工具条、文件夹标题、单线分隔；`folder.create` 与空目录可见；见 [acceptance §5](acceptance.md#5-v023-主壳与文件树补充验收)。
- **v0.2.4 视觉/交互精修**：顶栏 38px 与 168×30 标签、红绿灯居中；文件树去胶囊/28px 行/键盘 tree-listbox；浮层统一焦点陷阱与 `aria-modal`；880px 右栏自动收起；左右栏可调宽；见 [acceptance §6](acceptance.md#6-v024-视觉与交互精修验收)。
- **v0.2.5 地基收口**：NFC 身份键/磁盘原形 IO、重复 NFC 悬空、symlink 全链路不跟随、`#`/`%` 链接往返、写入保留 mode 与 macOS ACL/xattr；文档会话 epoch 与面板查询隔离；偏好校验与 ErrorBoundary；`perf-gui.sh --strict` 与 20k/500MB 实测；见 [acceptance §7](acceptance.md#7-v025-地基收口验收)。
- **v0.2.6 自检补丁**：macOS 原子写不再复制旧 mtime（只复制 ACL/xattr），避免同字节长度保存被索引对账误判；补 `doc_exists` 无索引 NFC 回退测试；见 [acceptance §8](acceptance.md#8-v026-自检补丁验收)。
- dogfood 如实降级为 **curated acceptance corpus / demo**；真实个人 dogfood 顺延 M4。

## 3. 结论口径

- **功能与错误处理**：PASS（S0–S6，见 acceptance）。
- **性能**：v0.2.5 `perf-gui.sh --strict` 三项通过（冷启动 900ms、内存 128MB、输入 P95 23ms）；20k/500MB 规模门禁通过；v0.2.6 未改变热路径，沿用该基线。release 端到端脚本已提供，但本机 AX 探针未能稳定取得编辑器焦点，**release 冷启动硬门槛标 PARTIAL**，不以 debug 数字冒充。
- **dogfood**：S6-1/S6-2 为 **PARTIAL / demo**（人工构造语料，真实验证了应用与磁盘行为，不证明长期真实写作）。
- 已知摩擦与 M1b 输入见 [results.md](results.md) §6。

## 4. 证据

- 证据目录：[evidence/](evidence/)；manifest 与版本约定见 [evidence/README.md](evidence/README.md)。
- v0.2.0–v0.2.5 证据保持原样；v0.2.3 主壳/文件树证据在 `evidence/v0.2.3/`，v0.2.4 视觉精修证据在 `evidence/v0.2.4/`，v0.2.5 地基收口证据在 `evidence/v0.2.5/`；v0.2.6 为自检补丁，不新增 E1，新增崩溃 E2 证据 `evidence/v0.2.6/m1a-crash-session.txt`。
- 可复跑脚本：`scripts/accept-s4.sh`、`accept-s5.sh`、`accept-s6-errors.sh`、`accept-s6-ime.sh`、`accept-s6-dogfood.sh`、`accept-shell-tabs.sh`、`accept-shell-tree.sh`、`crash-app.sh`、`disk-full-check.sh`、`perf-gui.sh`、`perf-release-blackbox.sh`。

## 5. 下一步

M1b 从 [docs/m1b/README.md](../m1b/README.md) 开始；M1a 不再扩范围。
