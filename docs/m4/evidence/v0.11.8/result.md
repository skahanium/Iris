# v0.11.8 内核冗余清理 · 结果与对照

> 对照 [v0.11.7 基线](../v0.11.7/baseline.md)。本版本**零行为变化**：不新增命令、不改数据
> 模型、不改任何预算阈值、不改用户可见能力面。原始输出见同目录各 `.txt`。

**测量机**：Apple M2 / macOS 27.2.1 · rustc 1.94.0 · node v26.15.0 · pnpm 11.3.0
**树**：`head=6a5a19c`（v0.11.8）vs `head=17bd083`（v0.11.7）

## 0. 口径声明（重要）

**冷启动数字必须用同一协议对比。** 该指标被「二进制 OS 页缓存冷热」主导：v0.11.8 首次运行
1156ms、稳定后 616–632ms；v0.11.7 的入库基线 887ms 也是单次首跑。因此本文件用**同协议重测**
的 v0.11.7（`perf-gui-release-v0.11.7-same-protocol.txt`，3 次取稳定）作对照，而不是拿单次
首跑互比——那会报出虚假的 -26%。

---

## 1. 门内 2k 无头（`gates.sh --tier behavior` 的「基准可编译」步骤）

| 指标 | v0.11.7 | v0.11.8 | 变化 |
|---|---|---|---|
| `index_2k_cold`（3000 docs，含 links） | 1.297s | **1.064s** | **-18%** |
| `scan_2k` | 31.0ms | 30.3ms | -2% |
| `save_30k` p95 | 19.4ms | **16.9ms** | **-13%** |
| `save_id_2k` p95 | 17.0ms | 16.2ms | -5% |
| `save_hub_1000_inbound` p95 | 20.8ms | 21.8ms | +5%（10 样本噪声） |
| `search_2k` p95 long / short / mixed | 0.70 / 0.67 / 0.93ms | 0.78 / 0.69 / 1.12ms | +11% / +3% / +20%（40 样本噪声） |

搜索三项略升在噪声范围内（40 样本、亚毫秒量级）；`prepare_cached` 对**单次**查询多一次缓存
查找，收益在循环内（见 §3 的 20k 建索引）而非单发查询。

## 2. 视图查询（`perf-views.sh --full`）

| 用例 | v0.11.7 p95 | v0.11.8 p95 | 变化 |
|---|---|---|---|
| `view_query_2k`（limit:200） | 1.03ms | **0.64ms** | **-38%** |
| `view_query_no_limit_2k` | 3.72ms | **2.46ms** | **-34%** |
| `view_query_backlinks_2k` | 3.09ms | **1.82ms** | **-41%** |
| `view_query_full_dsl_2k` | 1.24ms | **0.61ms** | **-51%** |
| `tag_filter_2k` | 15.31ms | 15.56ms | +2% |
| `view_query_20k`（limit:200） | 14.07ms | **6.22ms** | **-56%** |
| `view_query_backlinks_20k` | 36.85ms | **19.55ms** | **-47%** |
| `view_query_no_limit_20k` | 59.81ms | **20.53ms** | **-66%** |

cold 轮：`view_query_2k` 6.32 → 4.27ms（-32%）、`view_query_no_limit_2k` 9.70 → 5.85ms（-40%）。
`tag_filter_2k` 不变是预期的——它量的是 `file_list` + `tags_by_path`，本版没碰那条路径。

## 3. 20k / 500MB 规模门（`scale_20k_docs_500mb_budget`，release）

| 指标 | v0.11.7 | v0.11.8 | 变化 |
|---|---|---|---|
| **`index_20k`（建索引）** | **99.35s** | **72.39s** | **-27%** |
| `search_20k` p95 long | 3.20ms | 2.64ms | -17% |
| `search_20k` p95 mixed | 3.46ms | 2.75ms | -21% |
| `search_20k` short（记录不判缺陷） | 931.9ms | 970.3ms | +4% |
| `scan_20k` | 197ms | 211ms | +7%（噪声） |
| `index_size_20k` ratio | 2.70 | 2.71 | +0.4% |

距离 v0.11.10（并行 parse + 批量提交）的 20–30s 目标仍有空间。

## 4. GUI 三项（release · perf-probe · 预热索引 · warm binary）

| 指标 | v0.11.7（同协议） | v0.11.8 | 变化 | 预算 |
|---|---|---|---|---|
| 冷启动到可输入 | 730ms | **624ms** | **-14.5%** | < 1000ms ✓ |
| 常驻内存（启动后 0.2s 进程树 RSS） | 153.5 MB | 158.0 MB | +2.9% | < 600MB ✓ |
| 输入 P95（3 万字含公式/表格/mermaid） | 21–22ms | 21ms | 持平 | < 50ms ✓ |

内存 +2.9% 来自 SQLite 页缓存（`cache_size` 2MB → 64MB）与语句缓存（16 → 128 条）——两者都是
**上限**而非预留，且 158MB 仍是 600MB 预算的 26%。

## 5. 索引体积（真实 2k 语料，`scripts/gen-vault.mjs`）

| 语料 | v0.11.7 | v0.11.8 | 预算 < 3.0× |
|---|---|---|---|
| 真实形状 sparse（缺省） | 3.47×（freelist 165/1859） | **3.17×**（freelist 0） | **仍超** |
| 真实形状 dense | 3.51×（freelist 0） | 3.52×（freelist 0） | 超 |

**「索引只增不减」缺陷已修**：`auto_vacuum` 迁到 INCREMENTAL，`incremental_vacuum` 真正回收
（实测删 200/600 篇后重开：freelist 0、pages 725→662、文件 2,969,600→2,711,552）。

`debt.md` **A0 仍开着**：3.17× > 3.0×。按计划留给 v0.11.13 决定预算口径（推荐按形状分档），
**没有靠调夹具让它变绿**。

---

## 6. 本版改了什么（全部零行为变化）

| # | 改动 | 收益落点 |
|---|---|---|
| 1 | SQLite PRAGMA：`synchronous` FULL→NORMAL、`cache_size` 2MB→64MB、`mmap_size` 0→256MB、`busy_timeout` 0→5s | 每次 commit 少一次 fsync（52µs→12µs）；全表扫走页缓存 |
| 2 | `incremental_vacuum` + `auto_vacuum` 迁移 | 索引随 vault 缩小而缩小 |
| 3 | `commands::registry()` → `OnceLock`（每次分发 ~282 次堆分配 → 0） | 每次命令分发 |
| 4 | `reconcile` 的 N+1 → 一次全表读 + 内存比对 | 20k：120ms → ~2ms |
| 5 | `resolve_all_links` 零变更时跳过 | 每次开库（2k/1 万条 ≈ 280ms） |
| 6 | 保存路径：`index_file_with` 复用已有字节与 hash | 每次保存少一次整文件读 + 一次整文件 blake3 |
| 7 | `remove_file` / `rebuild` 前置清空包事务 | 1000 文件删除 26s → 亚秒 |
| 8 | 全量 `prepare_cached`（41 处）+ 语句缓存容量 128 | 20k 建索引 -27% |
| 9 | 视图：投影前截断 / 排序比引用 / 虚字段门控 / 收窄查询进缓存 | 20k 视图 p95 -47%~-66% |
| 10 | 删死函数 `snapshot_from_entries`；订正 debt C12 过期项 | — |

**插件接缝全部未动**：`check_expected`（S1 `expectedHash` 的竞态防护，有 `write.rs:894` 锁定）
一字未改；`Actor::Plugin` / `Registry.plugins_enabled` / `CommandVisibility` / `commands.md`
分栏 / S1–S12 均未触碰；未新增绕过命令注册表的写路径。

## 7. 验证

```
gates.sh --self-test   28 步活断言全过（发布层 28 步 · commit ∩ behavior = ∅ · commit 层无可 SKIP）
gates.sh --tier commit   18 步  failed=0 skipped=0
gates.sh --tier behavior  9 步  failed=0 skipped=1（黄金样例对拍：pypdf 不可用，既有环境条件）
cargo fmt --check / clippy --workspace --all-targets -D warnings   零告警
iris-core 全量测试   无 FAILED
```

新增测试 `narrowed_view_rows_cache_is_coherent`（收窄路径此前**零覆盖**，而本版改了它的缓存
一致性）。变异验证：注入「不清缓存 + 键去 generation」双重变异 → 测试变红并报出陈旧行
（left: 4 / right: 3），确认它真能抓住陈旧缓存。

## 8. 一处计划偏离（如实记录）

计划里的「`types_get` 走 `Indexer::registry_cache`」**未做**。实测 `properties_get`（含
`load_registry`）p50 40.3µs / p95 48.0µs，对 16ms 目标线是 0.3%；而路由到 `registry_for` 需要
`&mut Indexer`，即给 `types_get` / `view_query_with` 这些**当前不持 index 锁**的路径加锁竞争
——用热路径上的争用换非门槛指标上的 ~20µs 是负收益。

## 9. 复跑

```bash
bash scripts/gates.sh --tier behavior              # 含门内 2k 无头
bash scripts/perf-views.sh --full --out <目录>
cargo test --release -p iris-core --lib scale_20k_docs_500mb_budget -- --ignored --nocapture
IRIS_PERF_PROFILE=release bash scripts/perf-gui.sh --out <目录>   # 跑 3 次取稳定
node scripts/gen-vault.mjs <目录> --links sparse && \
  ./target/debug/examples/write_loop --open-once <目录>           # 索引体积
```
