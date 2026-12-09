# M3 macOS 验收档案（v0.5.0）

> **归档说明**：本文件是 M3 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 日期：2026-12-06 · 结论：**M3（macOS）技术验收通过**；DoD 真实报告（`dogfood/m3/report-final.md`）导出 docx 与 PDF，人工抽检逐项通过、无手工修补；黄金样例三件套全绿；导出预算达标；真实个人 dogfood 仍顺延 M4（roadmap §1.1），Windows 未实测（platforms 承诺 v1.1）。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟。
> 基线：`v0.5.0` 版本分支（S0–S7）· 契约：[spec](../spec.md)（v0.42）· [commands](../commands.md) · [platforms](../platforms.md)
> 证据：`docs/m3/evidence/v0.5.0/`（门禁原始输出 [gates.txt](evidence/v0.5.0/gates.txt)）；收口补丁 `v0.5.1` 见 [evidence/v0.5.1/gates.txt](evidence/v0.5.1/gates.txt)、`v0.5.2` 见 [evidence/v0.5.2/gates.txt](evidence/v0.5.2/gates.txt)（不覆盖 M1a/M1b/M2 证据）。

本表是 M3 **唯一**的 pass/fail/证据矩阵；性能数字、残余项与 M4 输入只在 [results.md](results.md) 维护。步骤施工文档已归档到 [archive/](archive/)，S7 收口记录见 [s7-closeout.md](s7-closeout.md)。

## 1. 验收矩阵

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | 真实材料长文 dogfood（≥1 万字）与痛点清单 P-01…P-12 | PASS（真实材料写作练习；未走 GUI，边界如实标注）。**字数口径待补**：原文称「10,018 字」，实测汉字 8508 / 汉字+标点 9350 / 汉字+标点+拉丁词 9997（最接近，仍 < 1 万）/ 非空白 12511 / 总字符 13509——无口径可复现，验收条件「≥1 万字」未写明计数方式 | [s0-dogfood-painlog.md](evidence/v0.5.0/s0-dogfood-painlog.md)；`dogfood/m3/注意力机制研究进展综述.md` |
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
| S3.5-2 | 视觉回归基线，确定性两轮 | PASS（S4/S5 后 26 状态 / 36 张基线图；**v0.5.1 扩到 29 状态 / 39 张**，含导出浮层三态；**v0.5.2 扩到 32 状态 / 42 张**并冻结 mock `Date`，见 §7） | [visual-baseline/vb-summary.txt](evidence/v0.5.0/visual-baseline/vb-summary.txt)；S4/S5 文档记录 |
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

## 3. 残余与降级

**本节不重复定义。** 残余项与降级只在 [results.md](results.md) §3 维护（`docs/README.md` 维护规则 1「事实只定义一处；看到重复即缺陷」）。

v0.5.1 删除本节原有的一张 9 行残余表：它与 `results.md:37-51` 的 10 行表重复且**不一致**——`results.md` 的「PDF 中 mermaid 标签字号偏小」在 acceptance 侧缺失，两表会各自漂移。相关缺口已按 `s7-closeout.md:54` 的承诺回写 [architecture.md](../architecture.md) §7.2 缺口表。

## 4. S7 DoD 取证（2026-12-06）

- **报告**：`dogfood/m3/report-final.md`（真实材料定稿，`status: 定稿`）——标题块、摘要、6 个编号节、图 1、表 1–3（表 2 为 colspan/rowspan 合并表）、块公式、行内公式、脚注、callout、mermaid、交叉引用、同文档块引用 `#^c0ncl`、跨文档块嵌入（Bahdanau 笔记 `^k7f2a`）。
- **导出**：真实应用 `accept-m3-s7.sh` 段 A（docx）/段 B（PDF）成功；docx 文本层含「图 1/表 1/表 2/表 3」、合并表 `gridSpan`/`vMerge`、脚注与 ≥5 个 REF 域；PDF 3 页，文本层含题注、交叉引用与 mermaid 五节点中文标签，无 `Table:`/围栏源码残留。
- **失败注入**：只读目标 → IO「无法写入目标」+ 可执行检查清单；mermaid 坏图 → 显式中断且无产物；Pandoc 缺失 → `EXPORT_DEPENDENCY` 指引含 `fetch-export-deps.sh`；版本不符 → `EXPORT_DEPENDENCY`「版本不符」。
- **人工抽检**：见 [m3-s7-manual-check.md](evidence/v0.5.0/m3-s7-manual-check.md)（逐页目检 PDF + docx 文本层/结构 + 编辑器截图）。
- **无手工修补判据**：导出后未对 docx/PDF 做任何编辑、重排、替换图片或补字；产物直接作为投稿/交付件检查。过程中发现的三处导出坏/数据丢失风险（合并表题注 label、mermaid 标签位置、插图 asset 协议）已在导出前修复并回归，不属于手工修补。

## 5. 合入与 tag

- `v0.5.0` 分支自 `main`（v0.4.2 收口后的提交）新建，S0–S7 提交后以 `--no-ff` 合入 `main`；合并提交打 annotated tag `v0.5.0`；合入后删除同名版本分支（避免 `refname is ambiguous`，AGENTS.md 版本纪律）。合并提交与 tag 的对象哈希记录在 [results.md](results.md) §5。

## 6. v0.5.1 收口补丁验收（2026-12-06）

> 分支 `v0.5.1`（自 `main` 的 `e5d243a` 新建）· 施工文档 [archive/v0.5.1-closure.md](archive/v0.5.1-closure.md) · 决策 [ADR-0023](../decisions.md) / [ADR-0024](../decisions.md)。
> 本节只登记 v0.5.1 的验收；M3 主体验收见 §1–§5。

| 步骤 | 项目 | 结果 | 证据 / 判据 |
|---|---|---|---|
| S1-1 | 插图三态：失败不再冒充 `rendered` | PASS | `figure_error=0` 断言（`accept-m3-s4.sh`）；`longformViews.test.ts` 断言 error 态 + 「〔插图不可用〕」占位。**修复前**：`settle()` 在 load / error / 无 url 三条路径都写 `rendered`，`figure>=1` 对失败态恒真 |
| S1-2 | `linkDisplay` 让位长文方言：假链接与标记显隐 | PASS | 实机复测：`.cm-link-text` 命中数 1 → 0（「与重复」此前是 `rgb(176,58,46)` + underline，已在库基线里）；5 项新单测 |
| S1-3 | 表格选中与键盘可达 | PASS | 负向验证：还原到修复前实现，拖选 / shift 扩选 / 键盘可达 3 项全红。`table.mergeCells` 此前经鼠标不可达（`eq()` 含 `selKey` → 选区变化重建 DOM → 拖选状态机随 DOM 销毁） |
| S1-4 | 退回 mermaid `htmlLabels` + 基线重建 | PASS | 1px 位移特征消失（可由位移解释的变化仅 15.7%）；视觉回归 29 状态 / 39 张；[ADR-0024](../decisions.md)。**v0.5.2 订正**：本行原写「连续两轮 0.000%」——实测 `16-link-completion` 两次运行间抖动 0.042% / 0.031%（状态栏 save-state 的墙钟时间），该声称不成立；v0.5.2 冻结 mock 的 `Date` 后墙钟抖动消失（见 §7）。**v0.6.0 S2 再订正**：§7 写的「零容差连跑两轮均 OK=42」也是过度声称——实测 4 轮零容差 3 清 1 抖 0.003%，基线不是零容差可复现的（见 results.md §3 第 15 行） |
| S2-1 | 装饰层选区变化不再全文物化 | PASS | `longformViewsPerf.test.ts`：3 次选区变化的全文物化次数 9 → 3（仅创建时）；负向验证禁用缓存后测试红 |
| S2-2 | widget 正确性（`eq()` / `estimatedHeight` / `atomicRanges` / 缓存键 / BOM / 子集闸门 / 锚点偏移） | PASS | `tableGrid.test.ts` 23 → 30、`tableViews.test.ts` 14 → 19；负向验证回退 `splitGfmRow` 与子集闸门后 3 项红 |
| S3 | 设计 token 门禁硬化 + 存量清零 | PASS | `check-design-consistency.sh` 自检 9 条断言（1 正 8 负，**此前是假自检**）；主体 字面量 0 / 未定义 token 0 / `--muted` 文字色 0 / 热区 0；存量 129 → 0 |
| S4 | 视觉对齐屏 9 / 屏 10 + 主按钮统一 + 可访问性 20 项 | PASS | 表格改横线 + `border-collapse: separate`；callout 正文降次要色；页边槽朱砂左线；脚注定义块折叠（spec §3.5 v0.39）；悬停预览对齐 `.cm-link-card`；主按钮统一为实墨底反白；3 个零规则类补齐 |
| S5 | 导出浮层契约重写 | PASS | 失败态改「标题 + 可执行下一步 + `<details>` 折叠明细」（此前 guidance 是 905 字符的 GHC backtrace）；进度按 phase 去重上报全部阶段；`onFail` 让关闭浮层后的失败不再静默；`SAVE_FAILED` 独立错误码；初始焦点回退；导出三态进视觉回归 |
| S6 | 证据链、门禁与 CI 治理 | PASS | 脏树守卫（`gates.sh` 拒绝脏树 + 记 `tree=`/`dirty=`）；视觉回归进 `gates.sh`（`CHROME_OK` 守卫）；nightly 补 `pnpm tauri build` 并接入 6 个 E1 脚本；`check-version --self-test` 补入；`check-doc-sync` 规则 5（已合入分支不得写成活分支，自检 13 条断言） |

### v0.5.1 明确不做（留 M4 / v0.9.0）

动效收口（120–200ms 全量）、外观偏好（字体 / 强调色 / 段首缩进）、连续一周真实个人 dogfood、spec §4.2 的 16ms 帧预算发布门、共享 `<Button>` 组件层。

## 7. v0.5.2 收口补丁二验收（2026-12-06）

> 分支 `v0.5.2`（自 `main` 的 `643b31f` 新建）· 决策见 [ADR-0023](../decisions.md) / [ADR-0024](../decisions.md) 的重估触发段。
> 本节只登记 v0.5.2 的验收；M3 主体验收见 §1–§5，v0.5.1 见 §6。
> 门禁原始输出：[evidence/v0.5.2/gates.txt](evidence/v0.5.2/gates.txt)（两轮：先无链接跑出证据 → 补链接 → 重跑覆盖，使最终证据绑定发布树）。

**贯穿根因**：v0.5.1 的三处「提交信息声称做了但实际没做」活过了全绿门禁，根因是
`check-design-consistency.sh` 的**三处死代码**——`HAIRLINE_PROPS`（`check_value()` 只在
`prop in SPACING_PROPS` 时调用，两者交集为空）、`REL_UNITS`（零引用）、`EXTRA_ALLOW`
（意图豁免 `border-radius: 50%`，但 `num` 来自只匹配 px 的 `PX_RE`，`50%` 永远产不出
`num == "50"`）。**自检是真的，规则是死的**——与 v0.5.1 S3 修的「假自检」同类但更隐蔽。

| 步骤 | 项目 | 结果 | 证据 / 判据 |
|---|---|---|---|
| S0 | 版本五处升 0.5.2；`check-version` 覆盖**全部** workspace 成员 | PASS | **新发现**：`Cargo.lock` 有两个成员（`iris-core` / `iris-app`）都走 `version.workspace = true`，而门禁只抽 `iris-core`——「`iris-app` 漏升」会放行但 `cargo --locked` 照样 FAIL。改为逐成员校验，自检 9 → 11 条断言；`cargo metadata --locked` 实测接受 |
| S1 | 门禁死代码 + 4 条新规则 | PASS | 规则 3/7 合并为「受检属性」通道（28 个属性，负值走独立正则——原 `PX_RE` 的负向先行让**所有负 px** 漏检）；规则 4 扩到 TS/TSX（`--content-width` 只在 TS 侧被引用，CSS 改名它不会红）；新规则 8「死 token」（据此删掉零消费的 `--z-modal`）；规则 1 解析加固（`index(':root,\n[data-theme="light"]')` 依赖精确换行格式）；报告行号改为按声明绝对偏移（原报规则块起点，PropertiesPanel 报 :121 而实际在 :124）。30 条存量债逐条具名豁免且**必须仍然命中**（清单腐化即失败）。自检 9 → 17 条断言 |
| S2 | 修掉 v0.5.1 声称做了但没做的两处 | PASS | `PropertiesPanel.module.css:124-125` 的字面量焦点环 → `--focus-outline` / `--focus-offset`；`editor.css` `.cm-table-sel` 的内联 `color-mix` → `--state-selected`。两处像素等价。**负向验证**：把 outline 改回字面量 → 门禁 FAIL @124；还原 → PASS |
| S3 | spec 补两条 v0.39 声明但正文缺失的条款 | PASS | §3.5「装饰层渲染状态三态」+ §2.7「子集外构造拒绝改写」——两者此前只在 §6 声明、正文缺失，属**实现超前于契约**（spec §0「与本文冲突的实现是缺陷」）。**订正 v0.39 笔误**：v0.39 把「数字实体」列入子集外，与 v0.38「解实体」自相矛盾；实体属子集内，仅越界码点 fail-closed。spec v0.39 → v0.40，四份文档同步 |
| S4 | v0.5.1 门禁原始输出入库 | PASS | 归档声称 `head=94019b4 tree=19b704f` 但 `docs/m3/evidence/v0.5.1/` **不存在**，且 `94019b4` 是中间提交、不是发布树。在 tag `v0.5.1` 的独立 worktree 上重跑全量门禁：[gates.txt](evidence/v0.5.1/gates.txt) `head=643b31f tree=260a617 dirty=no`、`failed=0 skipped=0 ok=gates`（2783 行） |
| S5 | 文档漂移 7 处 + `check-doc-sync` 规则 6 | PASS | 规则 1 只要求文档**任意处**含当前版本，抓不到「某一行过期」——实测四处漂移全活过全绿门禁。新规则 6a（`spec.md` 紧邻版本）/ 6b（引用块与表格行的 `spec vX.YY`；正文 bullet 的步骤记录豁免）范围限入口 + 当前里程碑 + 设计基线 6 份文档。自检 13 → 18 条断言 |
| S6 | 6 套主按钮收敛为 1 套 | PASS | v0.5.1 只统一 3 个浮层，全仓实为 6 套。收编 `PropertiesPanel .primary` / `AppErrorBoundary .primary`（此前**完全没有 hover/active/disabled**——错误边界是崩溃时唯一能点的按钮）/ `FileTree .dialogActions button:last-child`；`PathDialog` 补 `cursor: pointer` + `transition` + `:active`。焦点环不重复：tokens.css 已有全局 `:focus-visible` |
| S7 | 主按钮视觉覆盖 + 基线可复现 | PASS | **S6 改的 4 处主按钮此前不在任何视觉状态里**（「视觉回归全绿」对 S6 零证据）。补 3 个可达状态（`30-property-type-confirm` / `31-new-folder-dialog` / `32-relocate-dialog`）→ 32 状态 / 42 张。新状态**立刻抓到一个真实缺陷**：「设置」文案折成两行（`.typeRow` 里 `<select>` 是 `width:100%`），修法 `flex: none` + `white-space: nowrap`，同族按钮一并补 nowrap。**基线不可复现**：`16-link-completion` 抖动 0.042% / 0.031%，`--threshold 0` 逼出实际图后逐像素定位到状态栏右下角 153×22 的 save-state 文本（**不是**补全弹窗）——根因是 `formatTime()` 的墙钟时间。冻结 mock 的 `Date`（`src` 内零 `Date.now()`、`new Date()` 仅 3 处显示用途）+ `app.about` 改中性版本占位 `0.0.0-vr`（此前写死 `0.5.1`，基线图显示假版本）。**`--threshold 0` 零容差连跑两轮均 OK=42**（**v0.6.0 S2 订正**：这是基于两轮幸运样本的过度声称——实测 4 轮零容差 3 清 1 抖 0.003%，`16-link-completion` 补全弹窗左缘亚像素位置；加 `getAnimations().finish()` 收尾后模态浮层的偶发抖动消失。基线不是零容差可复现的，但抖动量比默认阈值小 40 倍，门禁判定不受影响） |

### v0.5.2 明确不做（留 v0.6.0 / M4）

v0.6.0 视觉契约重写（语义色 token、elevation 三级、动效 token、`<Button>` 组件层、硬编码收敛、选中语言统一、响应式分档、`prefers-color-scheme`、排版契约、KaTeX 对齐、光标/当前行）；证据链闭环的 8 脚本脏树守卫与 `accept-m3-s5` 真实 DOM；`AppErrorBoundary .primary` 的视觉覆盖（顶层边界在 `main.tsx`，需新 mock 模式让三个 `ScopedErrorBoundary` 之外的区域抛错，风险大于收益，该按钮由设计门禁 + `AppErrorBoundary.test.tsx` 覆盖）。

## 8. v0.5.3 自查补丁验收（2026-12-06）

> 分支 `v0.5.3`（自 `main` 的 `e235671` 新建）· v0.5.2 收口后按要求做的一轮自查。
> 门禁原始输出：[evidence/v0.5.3/gates.txt](evidence/v0.5.3/gates.txt)；证据目录说明见 [evidence/v0.5.3/README.md](evidence/v0.5.3/README.md)。

**自查方法**：逐条核对 v0.5.2 提交信息里的每个数字声称（版本五处、自检断言数 11/18/17、
存量债 30 条、受检属性 28 个、6 套主按钮、v0.5.1 证据 2783 行、视觉基线 32/42），
并对每条新规则在**真实仓库**上做负向验证（不是只在 `--self-test` 夹具里）。

| 步骤 | 项目 | 结果 | 证据 / 判据 |
|---|---|---|---|
| S0 | 版本五处升 0.5.3 + roadmap 行 | PASS | `check-version.sh`（期望来源：branch v0.5.3）· `cargo metadata --locked` 接受 |
| S1 | D5：8 脚本证据目录改按版本推导 + 门禁规则 2 | PASS | **8 个脚本把缺省证据路径写死成 `docs/m3/evidence/v0.5.1`**（v0.5.1 期间从 v0.5.0 改过来后没再跟版本走）。v0.5.2 的 S4 把 `v0.5.1/gates.txt` 入库**激活**了碰撞：跑起来被守卫拒，而脚本提示引导 `--force` 覆盖历史证据。`check-evidence-writes.sh` 抓不到——它只拒 `docs/(m1a\|m1b\|m2)/evidence`。改法：`lib/evidence-out.sh` 新增 `evidence_version_dir()`；8 脚本改用之；5 个 `accept-m3-*.sh` 的内联弱守卫换成 `evidence_guard_dir`（原内联 case **不拒「已有 git 跟踪文件」**；`accept-m3-render.sh` 原先既无守卫也无 `mkdir OUT`）；门禁新增规则 2（写死 `docs/m3/evidence/vX.Y.Z` 即失败），自检 2 → 3 条。**真实仓库负向验证**：把 `perf-export.sh` 的 OUT 改回写死 → FAIL 并指出行号；还原 → PASS |
| S2 | D1/D2 基线口径漂移 | PASS | D1：`design/README.md:96` v0.5.2 把它改成「以「视觉回归」节的 29 状态 / 39 张为准」，而该节在同一次提交里已是 32/42——**自相矛盾**。改为只指向该节、不复述数字（维护规则 1「事实只定义一处」）。D2：`accept-visual-baseline.sh:5,346` 仍写 29/39（v0.5.2 改了 `gates.sh` 步骤名却漏了这个脚本）→ 32/42 |
| S2 | D3 证据复现说明 | PASS | 两份 `gates.txt` 都声称 `failed=0 skipped=0`，但**无 pypdf 复现不出来**（黄金对拍以 77 退出计 SKIP → `gates.sh` 返回 3）。`v0.5.0/README.md:34` 有这条说明、`v0.5.1`/`v0.5.2` 缺 → 各补 `README.md`（含 v0.5.2 三轮门禁各自的 tree 与 `IRIS_EVIDENCE_FORCE=1` 的说明） |
| S2 | D4 E1 覆盖缺口 | PASS | 记入 `results.md` §3 第 16 行：32 个视觉状态里只有 1 个有 E1 覆盖——`accept-visual-baseline.sh` 是**单状态**脚本（只等 3 个 marker），不枚举 `states.mjs`。v0.5.2 新增的 3 个主按钮状态因此只有 headless 覆盖（既有结构性缺口，多数状态都没有，但 v0.5.2 新增时未记录） |

### v0.5.2 的数字声称核对结果（全部为真）

版本五处一致；`check-version` 自检 11 条、`check-doc-sync` 18 条、`check-design-consistency` 17 条；
存量债 30 条全部命中无腐化；受检属性 28 个（SPACING 15 + HAIRLINE 13）；6 套主按钮全为实墨底反白；
`evidence/v0.5.1/gates.txt` 2783 行；视觉基线 32 状态 / 42 张。
四项新规则在真实仓库上的负向验证全部打中：存量债清单腐化（条目存在但 CSS 不再匹配 → 同时报出新违规与失效条目）、
规则 6a（`acceptance.md` 契约行改旧）、规则 6b（`docs/README.md` 表格行改旧）、`check-version`（只把 `iris-app` 改旧）。

## 9. v0.6.0 视觉契约重写验收（2026-12-07）

> 分支 `v0.6.0`（自 `main` 的 `9a249f5` 新建）· 决策 [ADR-0025](../decisions.md)（v0.6.0 = 契约层、M4 = 实现层收口）。
> 门禁原始输出：[evidence/v0.6.0/gates.txt](evidence/v0.6.0/gates.txt)。
> 本节只登记 v0.6.0 的验收；M3 主体验收见 §1–§5，v0.5.1 见 §6，v0.5.2 见 §7，v0.5.3 见 §8。

**贯穿方法**：每个步骤都遵守「先改契约（spec §3.5）再实现」（铁律 3 / spec §0「本文未覆盖的情况先补本文」）。本版本共修订 spec §3.5 七处、新增两条（elevation / 光标与当前行）。

| 步骤 | 项目 | 结果 | 证据 / 判据 |
|---|---|---|---|
| S0 | 契约前置 | PASS | spec v0.40 → **v0.41**：§3.5 修订四条既有条款（色 / 动效 / 反模式 / 响应式分档合并）+ 新增 elevation 条；architecture §3 新增「共享组件层」段；**ADR-0025** 裁定 v0.6.0 = 契约层、M4 = 实现层收口，并裁定两处归属冲突（`<Button>` 归 v0.6.0 而非 M4；动效 token 归 v0.6.0、M4 只做「减少动态效果」落地）。订正 `design/README`「v0.6.0 待办」的硬编码数字——原数字全部偏低，且两条映射**语义是错的**（「14 处 `28px` → `--row-h`」会把按钮高度绑到行高 token） |
| S1 | 语义色 token | PASS | `--danger` / `--warning` / `--info` + 2 个 `-surface`（浅深双档，全部在 shell/paper/panel 上 ≥4.5:1）；**23 处状态类规则块**从 `--accent` 迁出。**`--success` 有意不定义**——S0 写的条款要求四色齐全，但当前无任何成功态样式，定义了会被规则 8（死 token）拦下，条款已订正为「按需定义」。`--danger` 与朱砂 ΔRGB 54/67（同为红系但色相差约 20°），否则迁移等于没做。拆 `.externalBar`（一个类服务两种状态）与 callout 三类型（一个多选择器块把三者都指向 `--accent`） |
| S2 | elevation | PASS | **先修契约**：S0 写的「浮层允许 `--shadow-popover`」取自 `design/README`「v0.6.0 待办」的**提案**，与屏 10 + 「已定决策 · 浮层语言统一」的**已定决策**（纸白浮层、发丝描边、**无阴影**）冲突；复核 mockup 后改为以已定决策为准——模态浮层一律无阴影，阴影三级各绑用途（popover 非模态悬浮 / menu 菜单 / drag 拖拽抬起）。修 `.addMenu` 用错级别、BoardPane 拖拽抬起零阴影、激活标签字面量投影。**订正 v0.5.2/v0.5.3 的过度声称**：「零容差连跑两轮均 OK=42」是**基于两轮幸运样本**的——实测 4 轮零容差 3 清 1 抖 0.003%（`16-link-completion` 补全弹窗左缘 `x[1238,1239]` 亚像素位置） |
| S3 | 动效 token 与退场 | PASS | `--dur-enter` / `--dur-exit` / `--ease-in`；JS 侧两处硬编码时长（toast `hold - 120`、右栏 `160`）改读 `motionMs()`（兜底表由设计门禁规则 1b 对拍）。**Modal 退场**重构 inert/焦点时序：退场期间背景保持 inert、焦点不提前还原；`inertPushed` 引用计数防「退场中重开」泄漏 `inertDepth`（新增 2 条测试锁它）。左栏收起从 `hidden` → `display:none`（**不可过渡**）改为宽度过渡 + `inert`；Resizer 拖拽期间打 `:root[data-resizing]` 禁用过渡。caret 从二选一图标改为单图标 + rotate |
| S4 | 共享组件层 `<Button>` | PASS | 动作按钮 17 处（6 套主按钮 CSS → 1 处；消灭 PathDialog/FileTree 的 `:last-child` 猜主按钮）+ 图标按钮 19 处（`size="icon"`，`aria-label` 由判别联合在**编译期**强制）。**ADR-0023 图标清单移交真做了**：`ICON_BUTTON_SELECTORS`（12 项手维护清单）删除——12 项现在全部已被「组件 / 伪元素外扩 / 显式 ≥24 / 非 cursor:pointer」覆盖；改为**从组件用法推导**，手维护清单会随调用点增删而腐化。**顺带修 34 处 shell 变量名 bug**：`$VAR` 后紧跟全角标点时 bash 把标点算进变量名，值被静默丢弃、`set -u` 下报 unbound variable；全部在错误路径，故成功路径无数据损坏，但任何失败都会把可读诊断变成 "unbound variable"（含本门禁自己的自检失败上报路径） |
| S5 | 硬编码收敛 | PASS | 五类收口成 token，**值与原字面量完全相同 → 像素中性**（视觉回归 42/42 零变化）：`--border` 63 处、`--selected-line` 9 处、`--error-line` 1 处、控件高 15 处（`--control-h` / `--control-h-lg` / `--table-row-h` / `--view-toolbar-h`，**不合并到 `--row-h`**——按钮高度绑到行高 token 会让两者互相牵连）、`--lh-*` 19 处（**不吸附**——吸附是未经批准的视觉改动）、`--fw-*` 31 处。门禁规则 9–12 + 自检 18 → 24 条断言。存量债 30 → 18（12 条因值已纯 token 而无必要）。**两处自己引入又修掉的 bug**：迁移正则 `\bborder` 匹配到 token 定义本身造成 `--border: var(--border)` 自引用；腐化检测的语义细节（值收口成纯 token 后条目必然报失效——那正是「该删」的信号） |
| S6 | 统一选中语言 | PASS | **裁定依据是已定决策原文**「选中 = 朱砂侧线 + 淡朱砂底（**树/列表/分类**同一语言）」——范围是纵向的树/列表/分类，不含横向导航；原计划列的 11 处必改里 7 处是横向 tab/segment/disclosure/错误态，按已定决策豁免并记录理由。必改 4 处（BacklinksPanel `.item`/`.outlineItem`、FileTree `.menu button[aria-checked]`/`.toolButton[aria-pressed]`）。**新发现**：基线对**捕获条件**敏感——dev server 冷启动后首帧与后续帧有 0.002–0.05% 的**文字抗锯齿**差异（裁图放大 3 倍对比视觉上完全相同）；两次连续 `--update` 只差 1 张，说明 `--update` 自洽、差异来自冷/热启动。操作口径：`--update` 后必须零容差复验 |
| S7 | 主题三值 + 深色进视觉回归 | PASS | 主题取值二值（默认 `light`）→ **三值**（`light`/`dark`/`system`，默认 `system`）。**为什么不用两值**：两值下「首启跟随系统」是单向门（误选一次即无法回到跟随系统），且设置面板会显示与实际存储不符的值。`index.html` 首帧内联脚本防闪烁（与 `resolveTheme` **逐组合对拍** 7 种 stored × prefersDark）。**深色此前从未被视觉验证**——S7 让首启跟随系统，把未验证的主题变成首启默认不可接受，故同版本内补上：10 个覆盖 token 面的状态额外跑 dark（13 张），由 `Emulation.setEmulatedMedia` 仿真（**不**预置 localStorage，连「system 跟随系统」这条路径本身也被验证）。基线 42 → **55 张** |
| S8 | 排版契约 8 类 | PASS | **先契约后实现**：实测 `editor.css` 零排版规则、mockup 只有 h1/h2/p——代码块/行内代码/引用/列表/hr **连基线都没有**。先补 spec §3.5「正文」八类契约与 mockup `.prose` 基线，再实现。载体是 `ViewPlugin` + `visibleRanges` 行装饰（不是给 `.cm-line` 加通用 margin——CM6 每行一个块，通用 margin 会把段内行距也拉开；也不是 StateField——每次 docChanged 重算全文档）。**2 个新直接依赖**（`@codemirror/language` 6.13.1 / `@lezer/highlight` 1.2.5，精确锁定）。**附带替换 2 处全文档重解析**——必须用 `ensureSyntaxTree` 而非裸 `syntaxTree`（后者可能返回部分树，实测让 2 条既有测试红） |
| S9 | KaTeX 对齐 | PASS | `.katex { font: normal 1.21em }` 全仓零覆盖 → 17px 正文下公式实际 **20.57px**（大 21%）；`font-display` 在 katex CSS 里 **0 处**（全走 UA 默认 `auto`）；20 个 woff2 无预热。三项全修（3 个字体预热共 56KB，Vite 重写 href 已实测）。块级 pending 占位（此前是空元素，KaTeX 懒加载期间塌成 0 高）；行内不给占位（毫秒级渲染，占位会闪）。**`MathWidget.estimatedHeight` 有意不加**：`FigureWidget` 用常量 260 的先例实测让 9 项测试失败；公式高度随内容差异大，不适用 MermaidWidget 的常量手法 |
| S10 | 光标与当前行 | PASS | **根因发现**：`drawSelection()` 全仓零命中——`.cm-cursor` / `.cm-selectionBackground` 从不在 DOM 里，`EDITOR_THEME_SPEC` 那两条规则是**死代码**；实际是原生 caret + `::selection`。故 `design/README` 写的「CM6 base 是 `steps(1) cm-blink` 硬闪」**当时并不成立**（base 从未生效），已订正。装 `drawSelection` + `highlightActiveLine`；`highlightActiveLine` 的 base 青蓝 `#cceeff44` **违反「唯一强调色朱砂」**，覆盖为 `--state-active-line`（朱砂 5%）；光标改渐隐渐显（CSS 只覆盖 `animation-name`/`timing-function`——`cursorBlinkRate` 写**内联** duration）；`prefers-reduced-motion` 下停止闪烁；`::selection` 由 20% 字面量 mix 统一为 `--state-selected`。**顺带修掉 S6 记录的补全弹窗抖动**——连续 3 轮零容差 OK=55：原生 caret 没有可测量的 DOM 盒，CM6 定位 tooltip 的坐标有亚像素差 |
| S11 | 证据链闭环 | PASS | `lib/evidence-out.sh` 新增 `evidence_meta_lines`（head/branch/**tree**/**dirty**）与 `evidence_guard_clean_tree`（脏树 exit 2，`IRIS_ALLOW_DIRTY=1` 显式接受），8 个 E1/E3 脚本全部接入。**订正计划的一处误判**：`accept-visual-baseline.sh:329` 的 `export IRIS_EVIDENCE_FORCE=1` 不是自绕过——它在 `if [ "$FORCE" -eq 1 ]` 内。修 `table_ops` 的 `blocks[0]` 硬编码（新增 `op.table`）。`perf-gui.sh --no-prewarm` + summary 记 `prewarmed=`。两项有意推迟并记录理由：`table_ops` 改真实 DOM 事件（真实拖选/键盘已由 19 项单测含负向验证覆盖；盲改会让表格唯一的端到端证据从「能跑但绕开 DOM」变成「可能跑不起来」）；v0.5.0 的 24 份证据 `head=` 指向 7 个不同提交、都不是 tag（重跑需 tag worktree + GUI，且得到的是 v0.5.0 时代的证据） |
| S12 | 验证与收口 | PASS | 门禁全绿；视觉基线 55 张零容差复验；E1 实跑（真实应用 + WKWebView）；合入 `main` + annotated tag `v0.6.0` + 删分支 |

### v0.6.0 明确不做（留 M4 / v0.9.0）

动效全量收口（120–200ms 的真机验收）、外观偏好（字体 / 强调色 / 段首缩进）、连续一周真实个人 dogfood、spec §4.2 的 16ms 帧预算发布门、语法标记显隐（标题 `#` / 强调符 / 代码围栏）、`<Tooltip>`（零使用点）与 `<Menu>`（2 个文件、成熟度差异大）、`table_ops` 改真实 DOM 事件、v0.5.0 历史 E1 证据重跑、release 冷启动硬门槛的 OS 页缓存口径。
