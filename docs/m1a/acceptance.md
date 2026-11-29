# M1a macOS 验收档案

> 日期：2026-11-29 · 结论：**M1a（macOS）通过** · 代码基线：本提交（tag `v0.2.0`）
> 机器：Apple Silicon（M 系，16GB）· macOS · 构建：debug（E1 应用级验收）/ bench（内核性能）
> 契约：[spec](../spec.md)（v0.16）· [commands](../commands.md) · [platforms](../platforms.md) · [S0](s0-r1-identity.md)–[S6](s6-hardening.md)

本档案只记录**实际执行过**的验收。Windows 实测后置 v1.1；连续 dogfood 后置 M4；M1b/M2/M3 范围见 [roadmap](../roadmap.md)。

## 1. 验收矩阵

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | R1 无头事务语料 30 例（拆分/合并/撤销/粘贴/跨行/多行） | **PASS** | `tests/corpus/block-id-transactions.json` × `blockIds.test.ts` × Rust `corpus.rs` 双端 |
| S0-2 | 拆分留前块 ID、合并保前删后 | **PASS** | 语料 + CM6 事务测试 + `m1a-s0-r1-disk.txt` |
| S0-3 | 冻结幂等、重复/非法永不 effective | **PASS** | `freeze_*`、`block_ids_are_indexed_and_duplicates_demoted_then_restored` |
| S0-4 | 光标不入 ID、源码模式可见 | **PASS** | atomicRanges 测试 + `m1a-s0-normal/source.png` |
| S0-5 | 除 block.freeze 外无写入 | **PASS** | `external_id_removal_is_not_repaired`、写路径审计 |
| S0-6 | block_get 双查询一致 | **PASS** | `block_get_by_address_and_id_agree` + E1 marker |
| S1-1 | 五类链接入库（doc/block/同文档/embed/附件排除） | **PASS** | golden `tests/fixtures/links/` + `indexes_five_link_kinds_*` |
| S1-2 | 路径逃逸拒绝（../、绝对、盘符、反斜杠、symlink） | **PASS** | `resolver::*`、`paths.rs` 8/8、symlink 测试 |
| S1-3 | 外部目标修改 1s 内状态更新 | **PASS** | `external_target_change_updates_links_within_one_second`；E1 241/237ms |
| S1-4 | 双 rebuild 行集一致且文件 hash 不变 | **PASS** | `rebuild_links_are_stable_and_do_not_touch_files` |
| S1-5 | 坏链接不拖垮他文件 | **PASS** | `external_and_attachment_links_are_ignored_and_bad_link_isolated` |
| S1-6 | 2k 带链接首索引记录 | **PASS** | `m1a-s1-links-perf.txt` 555ms（预算内） |
| S2-1 | 链接/块引用落盘标准 Markdown | **PASS** | E1 磁盘 `m1a-s2-disk.txt`（`[lit](lit.md)`、`[关键段落](lit.md#^l1t1t)`） |
| S2-2 | `[[` 不落盘 wikilink（瞬态内容过滤） | **PASS** | sanitizer 测试 + E1 全程磁盘无 `[[` |
| S2-3 | 首次引用经 freeze 写全库唯一 ID | **PASS** | E1 `^a7u98`/`gwm30` 等，marker 与磁盘一致 |
| S2-4 | copyLink/徽记复制标准块引用 | **PASS** | E1 剪贴板校验 + 单测 |
| S2-5 | 链接插入只产生当前编辑事务；跨文件仅 freeze | **PASS** | 写路径审计 + 保存失败保留原文测试 |
| S2-6 | 命令目录/注册表/面板一致 | **PASS** | 面板 11+ 条命令 E1；commands.md 登记 |
| S3-1 | ≥20 条真实链接/反链往返 | **PASS** | E1 21→22 条（`m1a-s3-backlinks.jsonl`） |
| S3-2 | 块引用反链定位到具体块 | **PASS** | `backlink_located` offset=9（`#1/¶2`） |
| S3-3 | 目标编辑不刷新历史快照 | **PASS** | E1 快照逐条相等 + `index` 断言 |
| S3-4 | 悬空不丢快照、可找回 | **PASS** | `m1a-s3-dangling.png`、悬空删除后转 dangling |
| S3-5 | 面板 1s 内刷新不打断编辑 | **PASS** | `backlinks_loaded ms=122`（含 120ms 防抖） |
| S3-6 | 设计屏 4 核心结构一致 | **PASS** | `m1a-s3-panel*.png`、窄屏 880px 收起 |
| S4-1 | 大纲与标题树一致 | **PASS** | `outline_lists_*` + E1 `outline_probe` |
| S4-2 | 30k 定位准确 | **PASS** | `outline_offsets_are_exact_in_30k_doc`（60 标题逐一）+ E1 `outline_located` |
| S4-3 | 嵌入只读且不写入 | **PASS** | 文档字节断言 + E1 SHA256 零写入 |
| S4-4 | 缺失目标/附件显示快照/占位 | **PASS** | `missing_assets_*` + `m1a-s4-missing/err-*.png` |
| S4-5 | 性能记录 | **PASS** | outline 30k 查询 398µs（`m1a-s4-perf.txt`） |
| S4-6 | 设计屏 1/2 结构一致 | **PASS** | `m1a-s4-outline*.png`、`m1a-s4-hover.png`、`m1a-s4-embed.png` |
| S5-1 | 附件进浏览器不增 docs/blocks | **PASS** | `attachments_do_not_enter_documents_or_blocks` + E1 对照（`m1a-s5-disk.txt`） |
| S5-2 | 2k 文档 + 附件可响应 | **PASS** | E1 `files_refreshed ms=264`（2000 md + 100 附件） |
| S5-3 | 路径逃逸不列出 | **PASS** | `file_list_skips_symlinks_and_never_escalates` + E1 `evil.png` 不列 |
| S5-4 | 外部变化 1s 内刷新 | **PASS** | E1 外部删除附件 1s 内清单 2→1；watcher 附件事件测试 |
| S5-5 | 不产生任何写入 | **PASS** | E1 SHA256 前后一致 |
| S5-6 | 设计屏 1 结构一致 | **PASS** | `m1a-s5-normal/attachment/narrow/2k.png`（双栏/徽标/收起） |
| S6-1 | 真实摘录工作流（dogfood，非 fixture） | **PASS** | `accept-s6-dogfood.sh`：29 条真实链接/反链、现场冻结+`[[`插入→30 条、快照不刷新、点击定位（`m1a-s6-dogfood.jsonl`、`m1a-s6-note/backlinks/after-insert.png`） |
| S6-2 | ≥20 条真实链接/反链往返 | **PASS** | dogfood/m1a 摘录库：29→30 条（块/嵌入/文档三类，全 ok） |
| S6-3 | 无数据丢失/半截写入 | **PASS** | `crash-write.sh` 50/50；`crash-app-e1.sh` 5/5（审计 begin/commit）；`disk-full-check.sh` ENOSPC 显式通过；全部 E1 零写入校验 |
| S6-4 | 错误矩阵有用户可见状态 | **PASS** | `accept-s6-errors.sh` 八场景（悬空/缺失附件/解析失败/索引不可用/只读/非法名/目标改名/路径逃逸）截图 `m1a-s6-err-*.png`；恢复路径清单 `m1a-s6-errors.txt` |
| S6-5 | IME 回归（组合态不误触、拆分/合并不回退） | **PASS** | `accept-s6-ime.sh` A1–A4 + 真实拼音组合态截图 `m1a-s6-ime-composing.png`（候选窗实拍） |
| S6-6 | 性能硬门槛全绿、新操作有记录 | **PASS** | 见 §3；冷启动 985ms（<1s）、保存 p95 14.2ms、索引 0.92×；规模 2 万篇/484MB 实测（spec §4.1） |
| S6-7 | 验收矩阵每行有证据 | **PASS** | 本表证据列全部可追溯至 `evidence/` 或测试名 |
| S6-8 | main..v0.2.0 无临时钩子 | **PASS** | diff 审计：61 文件，唯一 console 输出在 IRIS_PERF 门控测试内；测试钩子 debug-only（Phase D 收口） |

## 2. 验收过程中发现并处置的问题

1. **dogfood 相对路径笔误（摘录内容层）**：摘录笔记以 `文献/…` 而非 `../文献/…` 书写，全部判悬空——产品行为正确（相对路径以源文档目录为基，spec §2.4），修正摘录内容后全 ok。这也顺带验证了悬空检测的真实性。
2. **E1 自动化输入（工具层）**：System Events `keystroke` 对 CJK 不可靠；改用 CGEvent `keyboardSetUnicodeString` 注入真实键事件（`scripts/accept-s6-dogfood.sh` 的 `itype` 辅助）。中文查询/补全输入不再依赖输入法。
3. **索引不可用错误文案重复**：面板显示「索引不可用：索引不可用：索引不可用：…」（错误 message 嵌套拼接）。可见状态正确、不阻塞；登记为打磨项（M1b 收口）。
4. **release 构建无法使用测试钩子**（预期内）：Phase D 起测试钩子仅 debug 构建生效，`perf-gui.sh` 的 release 路径无标记可采；S6 冷启动以 debug 实测（985ms，仍在硬门槛内），release 基线沿用 M0 的 620ms。测量口径已在 results.md 标注。

## 3. 性能（本轮实测，2026-11-29）

| 项 | 预算 | 实测 | 判定 |
|---|---|---|---|
| 2k 冷启动 → 可输入 | <1s（spec §4.1） | **985ms**（debug E1，含自动输入验证）；release 基线 620ms（M0） | ✅ |
| 30k 保存（写入+索引） | <100ms | **p50 10.9ms / p95 14.2ms**（10） | ✅ |
| 30k 击键→下一帧 | <50ms 输入；16ms 帧（M4） | **P95 22ms**（debug 100 样本） | ✅ 预算内；帧预算 M4 |
| freeze / link.insert 写路径 | 记录 | p50 5.7ms / p95 7.1ms | 记录 |
| links_for_source（2k） | 记录 | p50 10.8µs / p95 11.5µs | 记录 |
| backlinks_for（2k） | 记录 | p50 8.8µs / p95 9.3µs | 记录 |
| file_list（2k+附件） | 记录 | p50 15.5ms / p95 15.8ms；E1 全链路 264ms | 记录 |
| outline | 记录 | p50 79.5µs / p95 95.3µs | 记录 |
| 2k 扫描 / 首索引 | 记录 | 19.7ms / 590.9ms（含 links） | 记录 |
| 常驻内存（2k） | <600MB | **130MB**（debug 进程树 RSS） | ✅ |
| 规模：2 万篇 vault | 2 万篇 / 500MB（spec §4.1） | **20,000 篇 / 484MB**：扫描 1.8s、冷索引 82.4s、outline 52µs、links 32µs | ✅ E2 |
| `.iris` 体积（20k/484MB） | <文本 ×3 | **0.69×** | ✅ |
| `.iris` 体积 | <文本 ×3 | **0.92×**（文本 7.16MB / 索引 6.60MB） | ✅ |

## 4. 自动门禁（2026-11-29）

```text
check-version.sh      版本一致：0.2.0
check-boundaries.sh   边界检查通过
cargo test            7 套件全绿（179 lib + 21 集成 + 9 app …）
cargo clippy          零告警
tsc --noEmit          通过
vitest                21 文件 192+1 全绿
```

## 5. 降级口径与未尽项

| # | 项 | 说明 |
|---|---|---|
| 1 | DevTools Timeline 逐帧 P95 | 沿用 M0 口径限制：击键→rAF 真实采样互证，无 Timeline JSON |
| 2 | release 冷启动复测 | 测试钩子 debug-only（Phase D 硬化）；S6 用 debug 实测 985ms 达标，release 引 M0 620ms 基线 |
| 3 | Windows | v1.1 真机验收（platforms.md） |
