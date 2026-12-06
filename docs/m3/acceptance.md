# M3 macOS 验收档案（v0.5.0）

> 日期：2026-12-06 · 结论：**M3（macOS）技术验收通过**；DoD 真实报告（`dogfood/m3/report-final.md`）导出 docx 与 PDF，人工抽检逐项通过、无手工修补；黄金样例三件套全绿；导出预算达标；真实个人 dogfood 仍顺延 M4（roadmap §1.1），Windows 未实测（platforms 承诺 v1.1）。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟。
> 基线：`v0.5.0` 版本分支（S0–S7）· 契约：[spec](../spec.md)（v0.38）· [commands](../commands.md) · [platforms](../platforms.md)
> 证据：`docs/m3/evidence/v0.5.0/`（门禁原始输出 [gates.txt](evidence/v0.5.0/gates.txt)；不覆盖 M1a/M1b/M2 证据）。

本表是 M3 **唯一**的 pass/fail/证据矩阵；性能数字、残余项与 M4 输入只在 [results.md](results.md) 维护。步骤施工文档已归档到 [archive/](archive/)，S7 收口记录见 [s7-closeout.md](s7-closeout.md)。

## 1. 验收矩阵

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | 真实材料长文 dogfood（≥1 万字）与痛点清单 P-01…P-12 | PASS（真实材料写作练习；未走 GUI，边界如实标注） | [s0-dogfood-painlog.md](evidence/v0.5.0/s0-dogfood-painlog.md)；`dogfood/m3/注意力机制研究进展综述.md`（10,018 字） |
| S0-2 | 契约冻结：spec v0.32（§2.4 note_ref 入链 / §2.7 五扩展 / §2.8 导出）；commands `export.*` 与事件；ADR-0016–0019 | PASS | spec §6 v0.32；[commands](../commands.md) M3 冻结节；[decisions](../decisions.md) ADR-0016–0019 |
| S0-3 | 方言三形态语料 + 导出 fixture + 设计屏 9/10 评审 | PASS | `tests/corpus/m3-dialect.json`（19 例 × 四形态）；`tests/golden/m3-export/`；`docs/design/mockups/9-*`、`10-*`；design README M3 节 |
| S0-4 | fixture feature-complete、自包含资产、目录口径 | PASS | `tests/golden/m3-export/README.md`；`m3_corpus.rs` `export_fixture_*` |
| S1-1 | 五扩展解析/计数/退化（图/表/章/交叉引用/callout/脚注/表格/公式/绘图） | PASS | `parser.rs` 方言层单测；`m3_corpus.rs`；`dialect.test.ts` |
| S1-2 | Rust/TS 共享一致性语料（19 四形态 + 94 结构例） | PASS | `tests/corpus/m3-dialect.json`、`m3-dialect-structure.json`；`m3_corpus.rs` 与 TS 镜像同 JSON |
| S1-3 | dialect 只读：`SUPPORTED_DIALECT`、`VaultInfo` 告警、`ensure_writable`、坏 dialect fail-closed | PASS | `tests/dialect_readonly.rs` 7 例；spec §2.7 v0.36 |
| S1-4 | note_ref/note_refs 改链/反链/部分失败显式/状态通知 | PASS | `tests/note_ref_links.rs` 8 例；`tests/rename.rs`；spec §2.4 v0.32/v0.35 |
| S2-1 | 版本 pin（Pandoc 3.14 / typst 0.15.1）+ 随包校验 + 可执行修复指引 | PASS | `scripts/export-pins.json`、`fetch-export-deps.sh`；`export_pipeline.rs`（缺失/版本不符 → `EXPORT_DEPENDENCY`）；S7 E1 段 E/F |
| S2-2 | 过滤器：锚点/剥离、嵌入展开、callout、题注/交叉引用、HTML 合并表、mermaid | PASS | `export_filter.rs` 18 项；黄金三件套；S7 报告导出 |
| S2-3 | `export.docx/pdf/typst` 内核、`export.progress/done`、vault 零写入、失败不落半截 | PASS | `session.export_doc`；E1 `export_ui_done`；S7 段 A/B 与 vault sha256 |
| S2-4 | 黄金样例三件套 + 文本层 diff（现场 PDF vs 入库 PDF） | PASS | `accept-m3-export.sh`；[m3-s7-golden.txt](evidence/v0.5.0/m3-s7-golden.txt)；[gates.txt](evidence/v0.5.0/gates.txt) |
| S2-5 | 导出预算：3 万字 + 20 图，release，docx <5s / PDF <10s | PASS | [export-budget.txt](evidence/v0.5.0/export-budget.txt)（docx 174ms / PDF 181ms）；S7 复测 [export-budget-s7.txt](evidence/v0.5.0/export-budget-s7.txt)（194/198ms） |
| S3-1 | KaTeX 行内/块级懒渲染、源码模式、失败原文提示 | PASS | `longform.test.ts`、`longformDecor.test.ts`；[m3-render-summary.txt](evidence/v0.5.0/m3-render-summary.txt) |
| S3-2 | Mermaid 本地渲染、未知围栏退化、渲染失败显式 | PASS | `renderMermaid.test.ts`；`accept-m3-render.sh`（math/mermaid 各 1 失败态） |
| S3-3 | 导出 SVG 预渲染通道 + 缺失/非法资源显式失败 | PASS | `exportAssets.test.ts` 9 项；S7 段 D（mermaid 失败无产物）；S7 自检修正标签居中/墨色 |
| S3-4 | 3 万字输入延迟不回归（spec §4.1 P95 <50ms） | PASS（debug 口径；release 构建受本机 proc-macro dylib 阻塞，记录在案） | [longform-input-latency-s7.txt](evidence/v0.5.0/longform-input-latency-s7.txt)：body p95 max 24ms、formula 25ms |
| S3.5-1 | A0 解阻 + A1/A2 契约合规与明确 bug 清零 | PASS | spec v0.37；`scripts/visual-regression.mjs`；[gates-s3-5.txt](evidence/v0.5.0/gates-s3-5.txt) |
| S3.5-2 | 视觉回归基线，确定性两轮 | PASS（S4/S5 后 26 状态 / 36 张基线图；**v0.5.1 扩到 29 状态 / 39 张**，含导出浮层三态） | [visual-baseline/vb-summary.txt](evidence/v0.5.0/visual-baseline/vb-summary.txt)；S4/S5 文档记录 |
| S3.5-3 | 局部错误边界、门禁全绿 | PASS | `AppErrorBoundary.test.tsx`；S3.5 门禁记录 |
| S4-1 | callout/图题注/表题注/交叉引用/脚注渲染（宽屏） | PASS | [m3-s4-summary.txt](evidence/v0.5.0/m3-s4-summary.txt)：callout 2 / figure 1 / table_caption 1 / crossref 5 / footnote_marker 3 / margin_note 2 |
| S4-2 | 窄屏（≤880px）退化为文末脚注 | PASS | [m3-s4-summary.txt](evidence/v0.5.0/m3-s4-summary.txt)：margin_note 0 / footnote_end 1；[m3-s4-narrow.png](evidence/v0.5.0/m3-s4-narrow.png) |
| S4-3 | 标记显隐、样式走「砚」token、视觉回归 | PASS | `longformViews.test.ts` 18 项；S4 视觉基线状态 23–25 |
| S5-1 | R3 spike 四判据（随机往返/IME/撤销/合并不丢） | PASS | [s5-table-component.md](archive/s5-table-component.md) §7；ADR-0017 |
| S5-2 | 全量表格组件：合并往返、升格/降格、编辑、撤销、列宽 | PASS | `tableGrid.test.ts` 23 项、`tableViews.test.ts` 14 项、`tableCorpus.test.ts`；`m3_table_corpus` |
| S5-3 | E1 往返与磁盘对账、视觉基线 26 | PASS | [m3-s5-summary.txt](evidence/v0.5.0/m3-s5-summary.txt)：table_widget 2 / table_broken 1；只 `render.md` 变更 |
| S6-1 | 导出命令/浮层三态/进度/失败态（键盘可达） | PASS | `ExportDialog.test.tsx`；[m3-s6-form.png](evidence/v0.5.0/m3-s6-form.png)、[m3-s6-progress.png](evidence/v0.5.0/m3-s6-progress.png)、[m3-s6-fail.png](evidence/v0.5.0/m3-s6-fail.png) |
| S6-2 | 黄金样例全量回归 + 人工抽检（图表/公式/脚注/callout/合并表/交叉引用） | PASS | [m3-s6-manual-check.md](evidence/v0.5.0/m3-s6-manual-check.md)；[m3-s6-golden.txt](evidence/v0.5.0/m3-s6-golden.txt) |
| S6-3 | 全链路彩排：真实报告半成稿导出 docx + PDF | PASS（半成稿；S7 用定稿复证） | [m3-s6-summary.txt](evidence/v0.5.0/m3-s6-summary.txt)；[m3-s6-report-draft.pdf](evidence/v0.5.0/m3-s6-report-draft.pdf) |
| S6-4 | 注册表编辑 UI：S0 裁定不做 | PASS（ADR-0019 后移 M4+） | [decisions](../decisions.md) ADR-0019 |
| S6-5 | `export.*` 与 commands.md 对账 | PASS | [commands](../commands.md) M3 节；`export_pipeline.rs`/E1 |
| S7-1 | 真实报告定稿，覆盖面 ≥ S0 fixture 清单 | PASS | [report-final.md](../../dogfood/m3/report-final.md)（图/表/块公式/脚注/callout/交叉引用/合并表/块锚点/跨文档块嵌入）；[m3-s7-manual-check.md](evidence/v0.5.0/m3-s7-manual-check.md) |
| S7-2 | DoD：真实报告导出 docx + PDF，无需手工修补（E1） | PASS | [m3-s7-report-final.docx](evidence/v0.5.0/m3-s7-report-final.docx)、[m3-s7-report-final.pdf](evidence/v0.5.0/m3-s7-report-final.pdf)；[m3-s7-summary.txt](evidence/v0.5.0/m3-s7-summary.txt)；人工抽检逐项通过 |
| S7-3 | E1 失败注入：目标只读 / mermaid 失败 / Pandoc 缺失 / 版本不符 | PASS | `accept-m3-s7.sh` 段 C–F；[m3-s7-markers.jsonl](evidence/v0.5.0/m3-s7-markers.jsonl)；失败指引含 `fetch-export-deps.sh`/版本不符 |
| S7-4 | 黄金样例三件套终检 + 文本层 diff | PASS | [m3-s7-golden.txt](evidence/v0.5.0/m3-s7-golden.txt)（现场 PDF vs 基线，归一空白后零 diff） |
| S7-5 | 导出预算实测 + 3 万字长文输入延迟记录 | PASS（预算 release；长文 debug，release 阻断已记录） | [export-budget-s7.txt](evidence/v0.5.0/export-budget-s7.txt)；[longform-input-latency-s7.txt](evidence/v0.5.0/longform-input-latency-s7.txt) |
| S7-6 | 长文组件/表格路径 E1 截图与磁盘对账（S3–S5 收口核对） | PASS | [m3-s7-rendered.png](evidence/v0.5.0/m3-s7-rendered.png)（定稿渲染：插图/题注/callout/页边注）；[m3-s7-vault-before.sha256](evidence/v0.5.0/m3-s7-vault-before.sha256) vs [after](evidence/v0.5.0/m3-s7-vault-after.sha256) |
| S7-7 | acceptance/results/evidence + 文档同步与归档 | PASS | 本文件、[results.md](results.md)、[archive/](archive/)；README/roadmap/platforms/spec/decisions/commands/architecture 同步 |
| S7-8 | S7 自检修复：合并表题注 Typst label、mermaid 标签居中与墨色、插图 asset 协议、图内烘焙题注、长文脚本缩进 | PASS | `html_table_with_caption_gets_figure_label`；`exportAssets.test.ts`（带尺寸 foreignObject）；`accept-m3-s7` 截图；`perf-longform-input.sh` 重跑 |
| S7-9 | 版本 0.5.0 三处同步；门禁全绿；合入 `main` + annotated tag `v0.5.0`；删除同名分支 | PASS | [gates.txt](evidence/v0.5.0/gates.txt)；[results.md](results.md) §5；`check-version.sh 0.5.0` |

## 2. 门禁与回归

门禁原始输出统一落盘到 [evidence/v0.5.0/gates.txt](evidence/v0.5.0/gates.txt)，本档案不手抄数字（v0.4.0 的教训）。门禁同序内容：导出依赖校验、`cargo fmt --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --workspace --locked`、绑定漂移、`pnpm install --frozen-lockfile`、`check-version.sh 0.5.0`、`pnpm typecheck`、`pnpm lint`、`pnpm test`、`pnpm build`、Tauri debug 构建、证据写入守卫（含自检）、边界检查（含自检）、文档链接/同步（含自检）、设计一致性（含自检）、黄金样例对拍、崩溃烟测、bench 可编译、`git diff --check`。

E1 证据清单（`docs/m3/evidence/v0.5.0/`，脚本位于 `scripts/`）：

| 脚本 | 覆盖 | 等级 |
|---|---|---|
| `accept-m3-render.sh` | 公式/mermaid 渲染与失败态、窗口截图、vault 零写入 | E1 |
| `accept-m3-s4.sh` | callout/题注/交叉引用/脚注（宽屏 + 窄屏） | E1 |
| `accept-m3-s5.sh` | 表格组件渲染与合并往返、磁盘对账 | E1 |
| `accept-m3-s6.sh` | 导出浮层三态、失败注入、半成稿彩排 | E1 |
| `accept-m3-s7.sh` | DoD 定稿导出、四类失败注入、黄金回归、渲染截图、vault 零写入 | E1 |
| `accept-m3-export.sh` | 三件套对拍（typst/docx 文本层 + 现场 PDF vs 基线） | E2 |
| `perf-export.sh` / `perf-longform-input.sh` / `perf-gui.sh` | 导出预算、长文输入延迟、2k 冷启动/内存/击键 | E3 |

## 3. 残余与降级（详见 [results.md](results.md)）

| 项 | 状态 | 去向 |
|---|---|---|
| 真实个人 dogfood | 未进行（S0/S7 为真实材料写作与导出取证，非连续个人 dogfood） | M4 连续一周 dogfood |
| Windows 实测 | 未进行 | platforms 承诺 v1.1 |
| 长文输入延迟 release 口径 | 本机 release 应用构建受 proc-macro dylib 装载问题阻塞；已用 debug 口径记录并标注 | 换机/修复工具链后补测；导出预算 release 已达标 |
| 表格单元格内公式 | 编辑器表格组件按纯文本显示 `$…$` 源码（S5 明确「不做公式单元格」）；导出映射正确 | M4+ 评估公式单元格 |
| mermaid 深色主题导出 | 导出 SVG 使用当前应用主题；浅色 PDF 下的深色主题对比度未验证 | M4 深色收口 |
| 页边注长内容越出槽宽 / 悬停预览纯文本 | 记录 | M4 |
| pypdf CJK 抽取字间空格 / VF BaseFont 命名 | 比对已归一；不影响渲染 | 工具升级时复核 |
| 视图行集静态导出 / 无头 CLI 导出 / 图片宽度对齐 | 缺口表 | M4+ / v1.x |
| 真实个人 dogfood 数据丢失 | 未观察到，但不作为无风险证据 | M4 保存链路 dogfood |

## 4. S7 DoD 取证（2026-12-06）

- **报告**：`dogfood/m3/report-final.md`（真实材料定稿，`status: 定稿`）——标题块、摘要、6 个编号节、图 1、表 1–3（表 2 为 colspan/rowspan 合并表）、块公式、行内公式、脚注、callout、mermaid、交叉引用、同文档块引用 `#^c0ncl`、跨文档块嵌入（Bahdanau 笔记 `^k7f2a`）。
- **导出**：真实应用 `accept-m3-s7.sh` 段 A（docx）/段 B（PDF）成功；docx 文本层含「图 1/表 1/表 2/表 3」、合并表 `gridSpan`/`vMerge`、脚注与 ≥5 个 REF 域；PDF 3 页，文本层含题注、交叉引用与 mermaid 五节点中文标签，无 `Table:`/围栏源码残留。
- **失败注入**：只读目标 → IO「无法写入目标」+ 可执行检查清单；mermaid 坏图 → 显式中断且无产物；Pandoc 缺失 → `EXPORT_DEPENDENCY` 指引含 `fetch-export-deps.sh`；版本不符 → `EXPORT_DEPENDENCY`「版本不符」。
- **人工抽检**：见 [m3-s7-manual-check.md](evidence/v0.5.0/m3-s7-manual-check.md)（逐页目检 PDF + docx 文本层/结构 + 编辑器截图）。
- **无手工修补判据**：导出后未对 docx/PDF 做任何编辑、重排、替换图片或补字；产物直接作为投稿/交付件检查。过程中发现的三处导出坏/数据丢失风险（合并表题注 label、mermaid 标签位置、插图 asset 协议）已在导出前修复并回归，不属于手工修补。

## 5. 合入与 tag

- `v0.5.0` 分支自 `main`（v0.4.2 收口后的提交）新建，S0–S7 提交后以 `--no-ff` 合入 `main`；合并提交打 annotated tag `v0.5.0`；合入后删除同名版本分支（避免 `refname is ambiguous`，AGENTS.md 版本纪律）。合并提交与 tag 的对象哈希记录在 [results.md](results.md) §5。
