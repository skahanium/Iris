# M1a 施工方案

> 七份独立方案：每份是一个可独立验收的纵向薄片。契约以 [../spec.md](../spec.md) 为准；本目录只讲“怎么施工”，不改契约。
> 前置：6 屏设计基线已评审（[../design/README.md](../design/README.md)）；M1a 只实现其中的 1/2/4 屏，屏 3 作为 M0 回归基准，屏 5/6 属后续阶段。

## 步骤

| 步骤 | 方案 | 目标 | 依赖 | 规模 | 状态 |
|---|---|---|---|---|---|
| S0 | [s0-r1-identity.md](s0-r1-identity.md) | R1 收口：全部文本变化下的 ID 仲裁、无头事务语料、块查询 API、`editor.toggleSource` | M0 S0–S5 | S（1–2 天） | 完成（2026-11-28） |
| S1 | [s1-links-kernel.md](s1-links-kernel.md) | 标准链接/块引用/嵌入解析、resolver、links 表、悬空、`links.changed` | S0 | M（2–3 天） | 完成（2026-11-28） |
| S2 | [s2-link-commands.md](s2-link-commands.md) | `link.insert`、`block.copyLink`、`block.freeze` UI、`[[` 补全、链接显示剥离路径 | S1 | M（2–3 天） | 完成（2026-11-28） |
| S3 | [s3-backlinks.md](s3-backlinks.md) | 反链查询与面板、快照/悬空、`⌘⇧B`、点击跳转 | S2 | M（2 天） | 完成（2026-11-28） |
| S4 | [s4-outline-embeds.md](s4-outline-embeds.md) | 大纲、块引用悬停卡、嵌入只读渲染与退化 | S3 | M（2–3 天） | 完成（2026-11-29） |
| S5 | [s5-file-browser.md](s5-file-browser.md) | 双栏文件浏览器、只读附件清单、非 md 不索引 | S4 | S（1–2 天） | 完成（2026-11-29） |
| S6 | [s6-hardening.md](s6-hardening.md) | 错误矩阵、IME、性能、真实摘录、≥20 链接、验收证据 | S5 | M（3–5 天） | 完成（2026-11-29） |

```text
S0 ──▶ S1 ──▶ S2 ──▶ S3 ──▶ S4 ──▶ S5 ──▶ S6
```

S0 未过，不进入 S1。S5 可以与 S3/S4 的设计准备并行，但必须在 S6 前完成。

## 施工原则

1. **一次只做一步**：上一步 DoD 未过，不开下一步。
2. **纵向薄片**：内核能力 + IPC + 界面 + 测试同步交付；纯内核步骤（如 S1）必须给出可验证的只读接口。
3. **提交纪律**：全部在 `v0.2.0` 版本分支内开发，提交前缀 `m1a/sN:`；不新建主题分支，不把 M1b 工作混入。
4. **契约优先**：改契约先改 `spec.md` 并登记变更；新增命令先登记 `commands.md`。
5. **测试与证据同步**：没有测试或证据的 DoD 不算通过；证据统一放 `docs/m1a/evidence/`。
6. **M1a 不做**：M1b 的 rename/move/改链、属性、FTS；M2 视图；M3 导出；M4 打磨。

## 设计屏映射

| 步骤 | 设计基线屏幕 | 说明 |
|---|---|---|
| S0 | 2 · 编辑器 | 行尾徽记、源码模式；⌘P（屏 3）是 M0 已交付样式，不归 M1a |
| S1 | 无 UI | 纯内核/索引 |
| S2 | 2 · 编辑器 | 链接插入、`[[` 补全、徽记复制 |
| S3 | 4 · 反链面板 + 1 · 主壳 | 右栏反链、三栏布局 |
| S4 | 1 · 主壳 + 2 · 编辑器 | 大纲、悬停卡、嵌入 |
| S5 | 1 · 主壳 | 双栏文件浏览器、附件清单 |
| S6 | 1 / 2 / 4 屏验收 | 屏 3 仅做 M0 回归，不归 M1a；屏 5 属性面板属 M1b；屏 6 设置属 M2 |

## Schema 演进

| 版本 | 变更 | 策略 |
|---|---|---|
| v2 | blocks 增加 `block_id / id_candidate / id_*` | 已随 R1 提交；版本不匹配删库重建 |
| v3 | **当前**：documents 增加 `path_nfc`；新增 `links` 表（target_doc/target_doc_nfc/target_block/kind/raw/snapshot/status） | 已随 S1 提交；索引是可丢弃缓存，不迁移；删库重建 |

任何 schema 变更都只发生在索引层，不得改动 vault 文件。

## 证据口径

- **E1**：真实应用进程 + 真实 vault + 磁盘/索引/审计证据。
- **E2**：内核或会话级测试。
- **E3**：代理、模拟或微基准；不能冒充 E1。
- **S**：环境性 SKIP（如没有可挂载小卷），不计入通过数。
- **marker**：测试构建通过 `test_marker` 写入 `docs/m1a/evidence/*.jsonl` 的一行 JSON；不是生产事件。
- 每份 S 文档的“证据与设计对照”列出本步要产出的 marker、截图、bench 或审计文件。

## 当前状态

**M1a 进行中（2026-11-28）**。

- S0：**完成**。R1 全量仲裁成立（块级 Lezer 解析、transactionFilter、撤销/粘贴/跨行删除），`block_get` / `block_get_by_id` 就绪，`editor.toggleSource` 与源码模式落地；Setext ID 落点与 Enter/Backspace 块分隔已登记 spec v0.14 §2.3/§3.1。E1 证据见 [s0-r1-identity.md](s0-r1-identity.md) §7/§10，可复跑 `scripts/accept-s0.sh`。
- S1：**完成**。链接/块引用/同文档引用/嵌入解析、resolver（相对路径/NFC/逃逸）、schema v3 links 表与悬空状态、`links_for_source`/`backlinks_for`、`links.changed` 已落地；E1 见 [s1-links-kernel.md](s1-links-kernel.md) §7/§10，可复跑 `scripts/accept-s1.sh`。
- S2：**完成**。`link.insert`/`block.copyLink`、`block.freeze` 光标块 UI、`[[` 文档/块补全、链接显示两态、徽记点击复制已落地；`[[` 瞬态经保存前内容过滤，磁盘无 wikilink。E1 见 [s2-link-commands.md](s2-link-commands.md) §7/§10，可复跑 `scripts/accept-s2.sh`。
- S3：**完成**。右侧反链面板（分组/当前块朱砂线/悬空/空态/索引错误）、`⌘⇧B`、`links.changed` 120ms 防抖刷新、点击反链跨文档定位已落地；E1 21→22 条反链、122ms 刷新、目标编辑快照不变。证据见 [s3-backlinks.md](s3-backlinks.md) §7/§10，可复跑 `scripts/accept-m1a-s3.sh`。
- Phase A 停线修复：**完成**。`[[` 瞬态改为保存前内容过滤（不再因光标位置丢字/落盘）；非文本 trailer 支持单换行且 math/HTML/脚注/表格统一识别；embed 判定剥离行尾 ID；`links.changed` 补旧目标。spec 升至 v0.15；E1 见 [m1a-phase-a.jsonl](evidence/m1a-phase-a.jsonl) 与 [m1a-phase-a-disk.txt](evidence/m1a-phase-a-disk.txt)，可复跑 `scripts/accept-phase-a.sh`。
- Phase B/C 修复：**完成**。LCS 超限按索引配对保留 ID；正文悬空链接显示“目标已删除”；重复 ID 冻结重分配；Enter 选区/补全 pending 与 IME 终态收口；P2 项（`#^id`、角度转义、symlink 幽灵、debug-only 测试钩子、快照 token、2k 候选预算）落地。E1 见 [m1a-phase-bc.jsonl](evidence/m1a-phase-bc.jsonl)、[m1a-phase-bc-disk.txt](evidence/m1a-phase-bc-disk.txt)、[m1a-phase-bc-perf.txt](evidence/m1a-phase-bc-perf.txt)。
- Phase D 收尾（2026-11-29）：sanitize 嵌套触发符泄漏与代码区闭合符缺陷修复（保存不再损坏代码内容、不再漏 `[[`）；freeze 非文本冲突 trailer 与冲突幂等补测；600 替换落块断言与选区夹回测试；30k 含 `[[` 的 sanitize 性能证据（p50 3.5ms / p95 13.7ms，预算 50ms）；roadmap/commands 过时表述订正；语法显隐与 trailer 徽记归属定为 M4。证据见 [m1a-phase-d-perf.txt](evidence/m1a-phase-d-perf.txt)。
- S4：**完成**。右栏大纲 tab（层级/折叠/当前标题/点击定位）、块引用 `［引：］` 与悬停卡（目标/快照/来源）、独占段落嵌入只读卡片与悬空退化（含目标外部删除动态退化）、缺失附件占位框、索引不可用保留原文、`outline`/`missing_assets` 只读查询已落地；E1 见 [s4-outline-embeds.md](s4-outline-embeds.md) §7.1/§11，可复跑 `scripts/accept-s4.sh`。
- S5：**完成**。双栏文件浏览器（文件夹树 + 当前文件夹清单/格式徽标）、`file_list` 只读查询、附件只列不算索引、侧栏调宽/收起、`docs.changed` 驱动清单刷新（附件变化不触发索引解析）已落地；E1 见 [s5-file-browser.md](s5-file-browser.md) §7.1/§11，可复跑 `scripts/accept-s5.sh`。
- S6：**完成**。dogfood 真实摘录（29→30 条真实链接/反链、现场冻结+补全插入）、错误矩阵八场景、IME 组合态回归、性能硬门槛全绿（冷启动 985ms/保存 p95 14.2ms/索引 0.92×/规模 2 万篇·484MB）、崩溃/审计/ENOSPC 回归通过；[acceptance.md](acceptance.md) 与 [results.md](results.md) 已生成，合并 main 并打 tag `v0.2.0`。

- 非文本块 trailer ID 在普通模式仍以原文显示；trailer 徽记与语法显隐归 M4 编辑器打磨（S6 不做，见 roadmap M4 范围）。
- 普通模式的 Markdown 语法标记显隐仍是 M0 现状；S0 只收口 ID 徽记/源码模式，屏 2 的语法显隐留后续编辑器打磨。
- 文件清单是只读展示，不做附件预览或外部打开。
- 设计稿是目标态，不是 M0 当前截图。

## 收口条件

S6 通过后：

1. 生成 `docs/m1a/acceptance.md` 与 `docs/m1a/results.md`；
2. 验收矩阵每行有证据；M1a 的三条 DoD 全部满足；
3. 按 AGENTS 纪律合并 `main`，打 annotated tag `v0.2.0`；
4. 把 M1b 输入写入 `results.md`，不在 M1a 顺手扩展。
