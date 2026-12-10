# v0.11.7 性能基线

> 架构审计（4 Critical / 10 Warning / 6 Suggestion）之后建立的第一份**可复跑**基线。
> 本版本只做测量与口径修正，**不改任何预算阈值、不改内核与外壳行为语义**。
> 原始输出见同目录各 `.txt`；本文件只做汇总与判读，数字一律引自那些文件，不手抄。

**测量机**：Apple M2 / macOS 27.2.1 · rustc 1.94.0 · node v26.15.0 · pnpm 11.3.0
**树**：`head=9795572` / `tree=2fbd54d` / `dirty=no`（证据生成时树干净，见各文件头部）

## 0. 为什么这份基线此前不存在

- 28 步发布门里**没有任何 perf 步骤**；`cargo test` 中 `scale_20k_docs_500mb_budget`、
  `search_2k_p95_budget`、全部 `view_query_*_p50_p95` 都是 `#[ignore]`。
- `benches/m0` 的 `save_30k` / `save_id_2k` 两个 p95 断言因步骤是 `cargo bench --no-run`
  **从未在门禁里执行过**。
- GUI 三项最后入库证据是 **v0.8.0**（`profile=debug`、`prewarmed=yes`）；
  v0.9.0–v0.11.6 共 11 个版本无 perf 证据，而 spec §4.1 写「每次发布记录全部预算数值」。
- `perf-gui.sh` 的 `--no-prewarm` 是**死代码**（主 arg loop 对未知 flag `exit 2`，且循环
  末尾的 `shift` 已把 `"$@"` 清空）→ 证据里的 `prewarmed=yes` 永远是假的。
- `benches/m0` 的 `text_bytes` **没有排除 `.iris`**，把索引自身算进文本体积，ratio 打印成
  0.93，数值无意义。
- nightly 的 `scale_20k_docs_500mb_budget` **没加 `--release`**，跑 debug 口径，比入库的
  release 数字慢一个数量级——同一预算两种口径。
- 性能夹具测的是**最省力的负载**：输入延迟夹具是 1 个文件 / 24k 字符 / 零公式零表格，
  而预算写的是「3 万字、含公式表格」；2k vault 生成器产出的笔记**零 frontmatter / 链接 /
  块 ID / 表格 / 公式 / mermaid**——resolver、properties、parser 的 ID 落点三条最贵的
  路径从未进过夹具。

以上七条已在本版本修掉（见 `scripts/gen-vault.mjs`、`scripts/perf-gui.sh`、
`scripts/perf-headless.sh`、`crates/iris-core/tests/view_perf.rs`、
`crates/iris-core/benches/m0.rs`、`.github/workflows/nightly.yml`）。

## 1. 硬门槛（spec §4.1）——全部达标

| 项 | 预算 | 实测 | 口径 | 证据 |
|---|---|---|---|---|
| 单篇文档输入 P95 | < 50ms | **22.0ms** | release · 3 万字长文（含公式/表格/mermaid/callout/脚注/内联链接） | `perf-gui-release.txt` |
| 搜索首次结果 | < 50ms | FTS p95 **0.70ms** · 多段 p95 **0.93ms** | release · 2k | `perf-headless.txt` |
| 搜索（1–2 标量短查询） | < 100ms | p95 **0.67ms** | release · 2k · LIKE 回退 | `perf-headless.txt` |
| 保存 | < 100ms 落盘 | 30k 长文 p95 **41.0ms** · 带 ID **18.0ms** · **hub 1000 条入链 22.7ms** | release · 2k | `perf-headless.txt` |
| 冷启动 | 2k < 1s 到可输入 | **887ms**（含 +50ms 注入偏差，真值约 837ms） | release · 预热索引 | `perf-gui-release.txt` |
| 视图查询 2k | p95 < 50ms | limit:200 cold 6.3 / p95 4.7ms · 无 limit cold 9.7 / p95 4.0ms · backlinks cold 8.95 / p95 3.1ms · DSL p95 1.24ms | release · 2k | `views-perf.txt` |
| 视图查询 20k（记录线） | p95 < 200ms | limit:200 cold 70.0 / p95 14.1ms · backlinks cold 132.3 / p95 36.8ms · **无 limit cold 115.0 / p95 59.8ms** | release · 20k | `views-perf.txt` |
| 常驻内存（2k） | < 600MB | **149.5MB**（153072 KB） | release · 启动后 0.2s 进程树 RSS | `perf-gui-release.txt` |
| 规模 | 2 万篇 / 500MB | 20000 docs / 515.9MB | release | `scale-20k.txt` |
| 导出 | PDF < 10s · docx < 5s | 本轮未重测（既有 release 证据 264ms / 430ms，余量 20–40×） | — | — |
| **`.iris/` 索引体积** | **< 文本体积 × 3** | **scale 形状 2.70× ✓；真实形状 3.47× ✗** | release | 见 §3 |

**debug 对照**（`perf-gui-debug.txt`，不作判定口径）：cold 1102ms · mem 164MB · P95 21.0ms。
debug 与 release 的输入 P95 只差 1ms，说明该指标由装饰层/DOM 主导而非内核算力。

## 2. 门禁覆盖（v0.11.7 新增）

`scripts/perf-headless.sh` 折进既有「基准可编译」步骤（**步骤名与 28 步总数不变**，
`gates.sh --self-test` 全过：发布层 28 步 · commit ∩ behavior = ∅ · commit 层无可 SKIP 步骤）。
实跑 exit 0、输出零 `^warning:` 行（`run --strict` 断言安全）。覆盖：

- `cargo bench --bench m0`（真跑——`save_30k` / `save_id_2k` / `save_hub_1000_inbound`
  三个 p95 断言此前因 `--no-run` 从未在门禁里执行过）
- 2k `view_perf` 五项（含新增无 limit 与接线的 backlinks）
- `search_2k_p95_budget`

**门外**（跑数分钟或需显示会话，进 behavior 层会让 CI 不可用）：20k 三项
（`perf-views.sh --full`）、`scale_20k_docs_500mb_budget`、GUI 三项（`perf-gui.sh`）。

## 3. 唯一超预算项：索引体积

`.iris/` < 文本体积 × 3 **此前只对「25KB/篇 + 零链接」这一最有利的形状测过**。
同一预算在四种形状下实测：

| 语料 | docs | 字节/篇 | blocks | links | ratio | 预算 |
|---|---|---|---|---|---|---|
| scale 形状（`index.rs:3423-3441`） | 200 | 25,791 | 77,000 | 0 | **2.65** | ✓ |
| `dogfood/m3` 真实语料 | 12 | 10,010 | 240 | 28 | **2.93** | 边缘 |
| **gen-vault sparse 2k（真实形状）** | 2,000 | 1,095 | 15,405 | 3,204 | **3.47**（live 3.16） | **✗** |
| gen-vault dense 2k | 2,000 | 1,177 | 15,545 | 7,463 | **3.51** | ✗ |
| `benches/m0` 语料 | 3,000 | 212 | ~16,000 | ~3,000 | **13.11**（含 WAL）/ **5.90**（live） | ✗ |

**驱动项是「字节/篇」与「块/KB」，不是链接密度**——sparse 与 dense 两档链接数差 2.3 倍，
ratio 只差 0.04。每篇的 `documents` / `properties` / `links` / `note_ref_links` 开销摊在
1.1KB 的文档上，比摊在 25.8KB 上低效一个数量级；`blocks` 表的 14 个定长列（`start_byte`
/ `end_byte` / `start_utf16` / `end_utf16` / `heading_index` / `ordinal` / `level` / 4 个
`id_*` / `doc_id` / rowid）每行约 86 字节，与块文本（约 84 字节）相当。

**索引只增不减**：全仓无 `VACUUM`（`rebuild` / `remove_file` 只 `DELETE` 行，
`index.rs:526-532` 只在 schema 不匹配时 DROP 表）。`benches/m0` 连续保存同一篇 30k 文档
约 30 次后 `freelist_count=53/968`（5.5% 空闲），`.iris/` 合计 8.32MB 而主库活数据只有
3.75MB——**其余是 WAL 与空闲页**。vault 缩小后 `.iris/` 永久停在峰值体积。

记入 [debt.md](../../debt.md) A0（契约违反型·待修）。**不要靠调夹具让它变绿**——那正是
本条要防的。修法候选：① 按形状分档放宽预算 ② 降 `blocks` 表定长列开销 ③ FTS 换非
trigram ④ `rebuild`/`reconcile` 末尾跑 `PRAGMA incremental_vacuum`。

## 4. 已知偏差（比较时勿忽略）

- **`cold_start_input_ms` 含 +50ms 系统性偏差**：`src/App.tsx:3093` 的 `setTimeout(..., 50)`
  在 `input_accepted` 之前（`selectDoc` 的 navLock 在 `onReady` 之后才归 idle）。跨版本口径
  一致，但不要当绝对值。
- **内存是启动后 0.2s 的进程树 RSS**，不是稳态值——此刻缓存尚冷。
- **`keystroke_p95` 是 keydown→rAF（输入延迟），不是 spec §4.2 的 16ms 帧预算
  （keydown→paint）**。后者全仓仍零采样，两者按 spec §4.2 禁止互相替代。本轮**不**补它。
- **`scale_20k` 的 20k 建索引 99.35s** 与 v0.3.0 入库的 93.5s 基本一致（+6%）——
  8 个版本里这条路径没有变快。它是单线程（`iris-core` 无 rayon/tokio）且全程持
  session + index 两把锁。
- **20k 短查询 931.9ms**（记录不判缺陷，spec §4.1）。`ORDER BY` 击败 `LIMIT` 早终止
  （查询计划 `USE TEMP B-TREE FOR ORDER BY`）。
- **release 黑盒（`perf-release-blackbox.sh`）第 4 次 PARTIAL**：`probe_rc=2` /
  `window_ms=-1.0`。根因已诊断并写入 `release-cold-PARTIAL.txt`——Swift 探针是独立可执行
  文件，macOS 辅助功能授权按可执行文件授予，而脚本每次把探针编译到全新 mktemp 路径，
  授权无法持久。**不是脚本或应用缺陷**。在此之前 release 冷启动以 `perf-gui.sh` 的
  `IRIS_PERF_PROFILE=release` 为准。

## 5. 复跑

```bash
# 门内（behavior 层，含本基线的 2k 无头部分）
bash scripts/gates.sh --tier behavior

# 门外 2k + 20k 视图 / 搜索 / 保存 / 索引体积
bash scripts/perf-views.sh --full --out <目录>
cargo test --release -p iris-core --lib scale_20k_docs_500mb_budget -- --ignored --nocapture

# GUI 三项（release 口径走 perf-probe 特性）
IRIS_PERF_PROFILE=release bash scripts/perf-gui.sh --strict --out <目录>
bash scripts/perf-gui.sh --strict --out <目录>          # debug 对照

# 夹具（确定性：两次生成逐字节相同）
node scripts/gen-vault.mjs <目录> --links sparse        # 真实形状（缺省）
node scripts/gen-vault.mjs <目录> --links dense         # 链接密度敏感度
```
