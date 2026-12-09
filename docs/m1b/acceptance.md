# M1b macOS 验收档案（v0.3.0）

> **归档说明**：本文件是 M1b 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 日期：2026-12-01 · 结论：**M1b（macOS）技术验收通过**；DoD 的“100 条真实文献”为 **PARTIAL / curated**（120 条人工语料）；release 端到端冷启动为 **PARTIAL**；真实个人 dogfood 顺延 M4；Windows 未实测。验收后自检修复走 **v0.3.1** 补丁分支（见 §5.7–9），不动 v0.3.0 tag。
> 机器：Apple Silicon（M 系，16GB）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟
> 基线：`v0.3.0` 版本分支（S0–S6）· 契约：[spec](../spec.md)（v0.24）· [commands](../commands.md) · [platforms](../platforms.md)

本表是 M1b **唯一**的 pass/fail/证据矩阵；性能数字、残余项与 M1c/M2 输入只在 [results.md](results.md) 维护。步骤施工文档已归档到 [archive/](archive/)。

## 1. 验收矩阵

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | 契约冻结：spec §2.4/§2.5/§3.1/§4.1、commands 五命令、ADR 0009–0011 | PASS | [archive/s0-contract.md](archive/s0-contract.md)、spec 变更记录 v0.23/v0.24 |
| S0-2 | rename/search/frontmatter 语料与 golden | PASS | `crates/iris-core/tests/fixtures/rename/`、`tests/m1b_corpus.rs` 4/4 |
| S1-1 | 八类属性 + 类型注册表（label/options/property_order） | PASS | `properties.rs`/`property_set.rs` 集成 11+11；`types_get` 命令测试 |
| S1-2 | 坏 frontmatter/未知类型/malformed registry 不拖垮 vault | PASS | `s1_*` 单测；`types_get_malformed_registry_is_invalid_registry` |
| S1-3 | 2k 单文档属性读取目标线 16ms（观测） | PASS | `m1b-properties-perf.txt`：p50 116µs / p95 125µs |
| S2-1 | `property.set` 单键写回：注释/顺序/行尾保留，坏 YAML 拒绝 | PASS | `property_set.rs` 11/11；`golden_write_cases_from_corpus` |
| S2-2 | 非法值/未声明属性/select option/text 换行拒绝，不落盘 | PASS | `rejects_unsupported_bad_frontmatter_newline_and_types`；E1 非法年份无 `property_set` |
| S2-3 | 值类型/null 删除/空值保留/type 引导 | PASS | `property_set_*`；属性 E1 `property_set`/`property_undo` 断言 |
| S2-4 | 活动文档自写：ensureSaved → 写 → readDoc/attachDoc | PASS | `property_buffer_synced` marker；App 单测写回锁定编辑器 |
| S3-1 | 属性面板载入/四类编辑/撤销/类型引导/窄屏 | PASS | `accept-m1b-properties.sh`；`m1b-properties-*.png` |
| S3-2 | 面板展示顺序 = `property_order`；只读行不可删 | PASS | `PropertiesPanel.test.tsx`；S3 E1 |
| S3-3 | 写失败/非法值就地提示且面板不关闭 | PASS | `property_error`/无 `property_set`；App 测试“写回失败显示错误 toast” |
| S4-1 | FTS5 块索引/增量/重建/坏文档清理 | PASS | `tests/search.rs` 8/8（含 rebuild/incremental、FTS 清理） |
| S4-2 | ⌘⇧F：FTS、多段、短查询、标题命中、定位、零写入 | PASS | `accept-m1b-search.sh`；`m1b-search-markers.jsonl`/截图 |
| S4-3 | 2k/20k ≥3 标量 P95 <50ms | PASS | `m1b-search-perf.txt`：2k p95 0.74ms、20k p95 2.80ms（长）/2.91ms（多段） |
| S4-4 | 1–2 标量 2k <100ms；20k 只记录并标 `short_query` | PASS | 2k short p95 0.64ms；20k short 872ms（记录） |
| S4-5 | 20k 索引体积 <文本 ×3 | PASS | 1.392GB / 516MB = **2.70×** |
| S5-1 | 20 次连续 rename 零断链；块引用/嵌入/显示文本/快照保留 | PASS | `accept-m1b-rename.sh`；`m1b-rename-*.md`/markers |
| S5-2 | move 跨目录：入链改写 + 被移文档出链/图片重定基 | PASS | 同上 E1 `notes/gamma.md → gamma.md` |
| S5-3 | 部分失败清单、PARTIAL_REWRITE、进程内重试幂等 | PASS | `rename.rs` 集成 8/8（含权限失败注入与重试） |
| S5-4 | 冲突/非法名/NFC/大小写-only；失败不覆盖 | PASS | `rename.rs`（case/NFC/weird/errors）；E1 DOC_EXISTS 不落盘 |
| S5-5 | 打开标签路径同步；活动文档重挂 | PASS | E1 `doc_reattached` 21 次；App S5 测试标签 remap |
| S6-1 | DoD：≥100 条文献带属性 | **PARTIAL / curated** | `dogfood/m1b/` 120 条 + `accept-m1b-dod.sh`；真实个人文献未积累 |
| S6-2 | curated 规模：索引/属性面板/搜索 limit | PASS | `m1b-dod-summary.txt`：121 docs（含 README）、lit-000 9 字段、搜索 50 条 |
| S6-3 | 20 次 rename 在 120 条语料上零断链 | PASS | `tests/m1b_dod.rs`（docs=120/renames=20） |
| S6-4 | E1 全跑：属性/搜索/改链/错误 | PASS | 三个 `accept-m1b-*.sh` 本次复跑通过；rename E1 含 DOC_EXISTS |
| S6-5 | 性能门禁：GUI strict + search strict + 属性读取 | PASS | `m1b-perf-gui.txt`（921ms/128MB/22ms）、`m1b-search-perf.txt`、`m1b-properties-perf.txt` |
| S6-6 | 文档同步：acceptance/results/evidence/roadmap/spec/README | PASS | 本档案 + [results](results.md) + [evidence](evidence/README.md) |
| S6-7 | 版本/门禁：0.3.0 三处同步；fmt/clippy/test、typecheck/lint/test/build | PASS | `check-version.sh 0.3.0`、`check-boundaries.sh`；见 §2 |
| S6-8 | 合入 `main` 并打 annotated tag `v0.3.0` | PASS | 合并提交与 tag（见 results §4） |

## 2. 自动门禁与回归（2026-12-01）

```text
cargo fmt --check                                      通过
cargo clippy --workspace --all-targets -- -D warnings   零告警
cargo test --workspace                                 293 passed / 6 ignored
pnpm typecheck                                         通过
pnpm lint                                              通过
pnpm test                                              35 文件 / 286 passed + 1 skipped
pnpm build                                             通过
check-version.sh 0.3.0                                 三处同步
check-boundaries.sh                                    通过
git diff --check                                       通过

E1 本次复跑：accept-m1b-properties.sh、accept-m1b-search.sh、
accept-m1b-rename.sh（20 次 rename + move + DOC_EXISTS）、accept-m1b-dod.sh
```

## 3. 性能与降级

- 详见 [results.md §1](results.md#1-性能基线2026-12-01)。
- **GUI strict**：debug 2k 冷启动→可输入 921ms（<1s）、进程树 RSS 130,688KB（<600MB）、击键 P95 22ms（<50ms）。本机并发负载下重复运行曾观测 1010–1319ms；基准机复跑以 strict 脚本为准。
- **搜索 strict**：2k/20k P95 与短查询全部按 spec §4.1 通过；20k 短查询仅记录。
- **属性读取**：2k p95 125µs（目标线 16ms）；20k 17.6µs。

## 4. 降级口径

| 项 | 口径 |
|---|---|
| 100 条真实文献 DoD | **PARTIAL / curated**：仓库只有人工构造 120 条语料；真实个人文献积累与 dogfood 顺延 M4 |
| release 冷启动 | PARTIAL：沿用 M1a 口径，debug strict 不冒充 release 端到端 |
| 引用式链接定义 | S5 边界：`[ref]: path` 不生成行内 destination span，不改写；Iris 自身只生成行内链接 |
| 20k 短查询 | 只记录（872ms），不判缺陷；结果标 `short_query` |
| Windows | v1.1 真机验收，不在 M1b 承诺 |

## 5. 处置过的问题

1. **FTS `detail=none` 无 phrase / bm25 全表扫描**：改为 trigram LIKE 下推 + instr 复核，标题置顶 + 候选内命中密度排序；20k P95 从 215ms 降到 2.8ms。
2. **20k 索引体积 3.24×**：去掉 FTS `optimize`（合并段抬高文件高水位），稀疏块 ID 改部分索引，降至 2.70×。
3. **rebuild 二次分词**：`delete-all` 后由 index_file 写入，不再全量 replay。
4. **短查询路径**：1–2 标量统一 LIKE 转义扫描，保持 `short_query` 口径。
5. **rename 引用式链接**：明确不做，写入 S5 边界，不伪装全量改链。
6. **GUI strict 冷启动波动**：本机并发负载下 921–1319ms；保留观测与基准机复跑要求，不把单次 debug 数字冒充 release。
7. **S0 金样向量空转**：`fixtures/rename` 的 12 条 rename_cases 与 `fixtures/search` 的 13 条查询向量此前只做引用完整性、未被任何测试执行。已在 `m1b_corpus.rs` 增加金样执行对拍（真实 rename/move/search，逐条断言改写字节、错误码与命中）；并修正 `rename-nfc-collision` 向量——`newName` 是同目录语义，原向量把 notes/ 下的文件改名到根目录名不会冲突。
8. **snippet 定位 panic 隐患**：`text_snippet` 曾按 `to_lowercase()` 字节坐标切原文（case 映射可改变字节数，极端查询下越界 panic）。改为字符级 ASCII 折叠定位（与 SQLite `lower()`/`LIKE` 同口径），窗口内**全部**命中都产出 ranges；大小写口径写入 spec §4.1/commands（ASCII 不敏感，Unicode 等价形不折叠），`limit` 上限 50 一并写死。
9. **语法标记产生假命中**：代码块 fence（` ```rust `）等 Markdown 语法标记曾能命中检索（违反 spec §4.1 意图），金样负例 `fence-not-indexed` 抓出。抽出 `resolver::indexable_text`（剥离 fence/`$$`/ATX/列表/引用前缀与 Setext 下划线，保留 `^id` 徽记）作为命中判定/snippet/评分的同源文本；物理索引保持与 `blocks.text` 原文同源（FTS5 external-content 删除一致性，且不增体积——曾试过 `search_text` 双列，20k 体积约 +1× 文本、冲破 ×3 门禁，弃用）。契约口径精确化为「语法标记不产生命中」。
