# M3c 验收档案（v0.7.0 · 收口补丁 v0.7.1）

> **归档说明**：本文件是 M3c 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 日期：2026-12-08 · 结论：**M3c 主体 `v0.7.0` 的机械门禁全绿，但审查与自查确认它不能算已验收**（新呈现未被测到、拍到、断言到）；收口补丁 `v0.7.1` 逐条修复并补齐证据，本表是 M3c **唯一**的 pass/fail/证据矩阵，性能数字、残余项与 M4 输入只在 [results.md](results.md)。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟。
> 基线：`v0.7.0` 版本分支（S1–S6）已合入 `main` 并打 annotated tag、同名分支已删除；本收口补丁分支 `v0.7.1`（S0–S11），版本 0.7.1。
> 契约：[spec](../spec.md)（v0.44）· [commands](../commands.md) · [platforms](../platforms.md) · [ADR-0027](../decisions.md) · [ADR-0028](../decisions.md)
> 证据：`docs/m3/evidence/v0.7.1/`（门禁原始输出 `gates.txt`、E1 三脚本与 perf 证据；不覆盖 M1a/M1b/M2/M3 历史证据）。

## 1. 审查发现项（v0.7.0）的逐条结论

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| P1-1 | frontmatter：`---` 被当 `HorizontalRule` / `SetextHeading` 隐藏、YAML 首行被套 H2；编辑器侧完全没有 frontmatter 概念 | PASS（折叠为一行徽记；光标进入 / 源码模式展开；不参与标记显隐与正文排版；`textBlocks()` 跳过 frontmatter） | [frontmatterFold.ts](../../src/editor/frontmatterFold.ts)、[frontmatterFold.test.ts](../../src/editor/__tests__/frontmatterFold.test.ts)（10 项）、基线 `03-editor.*` |
| P1-2 | 让位过宽：claim 了 7 个 dialect 数组整段，callout 正文 / 链接 label / 脚注页边注里的标记永不隐身；页边注与悬停预览是原始源码切片 | PASS（改为读各层**当前实际替换**的区间；页边注 / 悬停预览改走 `renderCellInline`；两条锁死缺陷的旧断言已推翻重写） | [replacedRanges.ts](../../src/editor/replacedRanges.ts)、[markerHide.ts](../../src/editor/markerHide.ts)、[longformViews.ts](../../src/editor/longformViews.ts)、[markerHide.test.ts](../../src/editor/__tests__/markerHide.test.ts) |
| P1-3 | 长文档静默失效：`ensureSyntaxTree` 超时回退到部分树，后台解析完成后不重扫 | PASS（两个 StateField 在语法树身份变化时重建；单测锁住「初始缺席 → 树身份变化后出现」） | [markerHide.ts](../../src/editor/markerHide.ts)、[htmlBlocks.ts](../../src/editor/htmlBlocks.ts)、`markerHide.test.ts`「长文档」用例（>100 万字符） |
| P1-4 | 验收链未闭环：无 M3c acceptance/results；README/roadmap 状态停在「进行中」；spec §6 的 v0.43 行仍写「只改契约不改实现」；为过门禁改写了 `docs/m3/*` 历史档案 | PASS（门禁「当前里程碑」变量化为 `docs/m3c` 并豁免历史档案；历史档案版本号已还原；本目录三件套 + roadmap/README 状态收口） | [check-doc-sync.sh](../../scripts/check-doc-sync.sh)（自检 21 条）、[docs/m3c/](README.md)、[roadmap.md](../roadmap.md) |
| P1-5 | 证据未覆盖新语法：新构造在 mock 文档末尾、没有任何状态滚到；E1 fixture 与机器断言不含 marker/badge/checkbox/comment；perf 无证据文件 | PASS（mock 文档顶部化 + `33-source-mode`；全量重拍 57 张并零容差复验；E1 新增 `syntax_rendered` 断言；perf 证据入库） | `scripts/visual-regression/mock-ipc.mjs`、`states.mjs`、[accept-visual-baseline.sh](../../scripts/accept-visual-baseline.sh)、`docs/m3/evidence/v0.7.1/` |
| P2-1 | 分割线不可点入（owner=自身 + atomic） | PASS（所属结构取自身且不设原子区间，光标可进入编辑源码） | [markerHide.ts](../../src/editor/markerHide.ts) |
| P2-2 | 围栏隐藏后留空行；`code-first/last` 落在空行 | PASS（围栏行整行折叠、不含行尾换行 + 零高占位 widget；首末样式落到内容行） | [foldGap.ts](../../src/editor/foldGap.ts)、[typography.ts](../../src/editor/typography.ts)、`markerHide.test.ts` |
| P2-3 | 单元格公式用纯文本正则（`` `$x$` `` 与 `\$5` 误判） | PASS（公式判定改为语法树驱动：只统计 `Escape` / `InlineCode` 之外的 `$`） | [tableCellInline.ts](../../src/editor/tableCellInline.ts)、[tableCellInline.test.ts](../../src/editor/__tests__/tableCellInline.test.ts) |
| P2-4 | 单元格子集外构造（图片 / 行内 HTML / 引用式链接 / 注释）被静默改写 | PASS（子集外一律原文 + 显式提示；注释折叠为徽记） | 同上 |
| P2-5 | 相邻行内注释点第二个展开第一个 | PASS（`pickComment` 先精确 `from` 命中，再半开区间） | [htmlBlocks.ts](../../src/editor/htmlBlocks.ts)、[htmlBlocks.test.ts](../../src/editor/__tests__/htmlBlocks.test.ts) |
| P2-6 | 命名实体只 6 个；数值实体可产生 NUL | PASS（命名实体走安全解码；数值实体拒绝 ≤0、>0x10FFFF 与孤立代理项） | [tableCellInline.ts](../../src/editor/tableCellInline.ts) |
| P2-7 | 三套 Markdown 语法（显示层 GFM-only / 四个模块各自 `markdownLanguage` / 内核 comrak+superscript） | PASS（共享 `gfmParser` + 跨侧 parity 测试；内核关闭 `superscript`） | [markdownParser.ts](../../src/editor/markdownParser.ts)、[markdownParser.test.ts](../../src/editor/__tests__/markdownParser.test.ts)、[parser.rs](../../crates/iris-core/src/parser.rs) |
| P2-8 | `claimedRanges` 缺 BOM 补偿（直接用 dialect 的剥 BOM 坐标） | PASS（让位区间改为从各层装饰集取**文档坐标**，不再经 dialect 的剥 BOM 坐标） | [replacedRanges.ts](../../src/editor/replacedRanges.ts) |
| P2-9 | 行内代码前导空格被吞 | PASS（空白吸收只对 `HeaderMark` / `QuoteMark` / `ListMark` 生效） | [markerHide.ts](../../src/editor/markerHide.ts)、`markerHide.test.ts` |
| P3 | 契约自相矛盾（spec v0.43：实体「保持可见」vs 解码、判据对象、让位范围、原子性） | PASS（spec v0.44 逐条收口 + ADR-0028 记录裁定与重估触发） | [spec.md](../spec.md) §3.1 / §3.5 / §2.7.1 / §6、[decisions.md](../decisions.md) ADR-0028 |

## 2. 自查发现项（不在审查报告里）的结论

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| Z-1 | 内核 `visit` 无 `NodeValue::TaskItem` 分支 → 任务列表项不产生任何 Block（无块 ID、无 FTS） | PASS（补分支 + 单测 + 语料；既有语料零偏移变化） | [parser.rs](../../crates/iris-core/src/parser.rs)、`tests/corpus/task-list.*` |
| Z-2 | `dialect.ts` 剥 BOM 后判 frontmatter，内核 `parse_doc` 不剥 BOM → 两侧判定相反（铁律 6 漂移） | PASS（`detectFrontmatter` 与内核一致：带 BOM 不认 frontmatter） | [dialect.ts](../../src/editor/dialect.ts)、`frontmatterFold.test.ts` |
| Z-3 | CM6 会丢弃紧跟 block replace 之后那一行的行装饰（v0.7.0 的 Setext 折叠已受影响，frontmatter 折叠同样会踩） | PASS（折叠区间取 `[line.from, line.to]` 不含换行 + 零高占位 widget；后一行保住排版类） | [foldGap.ts](../../src/editor/foldGap.ts)、`markerHide.test.ts`、`frontmatterFold.test.ts` |
| Z-4 | `perf-longform-input.sh` 在 source lib **之前**调用 `evidence_version_dir` → 必然 exit 127 | PASS（顺序修正；`--help` 可跑） | [perf-longform-input.sh](../../scripts/archive/perf-longform-input.sh) |
| Z-5 | `--text-marker` 用 `color-mix` 且与 `--text-secondary` 实测仅 ΔRGB 14–18，标记与注释不可区分 | PASS（改字面色值；设计门禁规则 13 断言对比度 ≥ 1.5:1，浅 1.73:1 / 深 1.66:1） | [tokens.css](../../src/design/tokens.css)、[check-design-consistency.sh](../../scripts/check-design-consistency.sh) |

## 3. v0.7.1 收口步骤

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0 | 门禁先行：doc-sync 当前里程碑变量化 + 历史档案豁免；设计门禁规则 13；`ci.yml` 步骤名去硬编码；历史档案还原 | PASS | [check-doc-sync.sh](../../scripts/check-doc-sync.sh)、[check-design-consistency.sh](../../scripts/check-design-consistency.sh)、[ci.yml](../../.github/workflows/ci.yml) |
| S1 | 共享 GFM parser + 四模块统一 + 内核关 `superscript` + parity 测试 | PASS | `markdownParser.ts`、`markdownParser.test.ts`、`parser.rs` |
| S2 | frontmatter 折叠组件 + BOM 口径对齐 + `textBlocks()` 跳过 | PASS | `frontmatterFold.ts`、`dialect.ts`、`blockIds.ts` |
| S3 | 让位收窄为实际替换区间 + 页边注 / 悬停预览内联渲染 | PASS | `replacedRanges.ts`、`longformViews.ts`、`markerHide.ts` |
| S4 | 长文档重建 + 分割线可点入 + 行内代码前导空格 + 相邻注释命中 + 围栏折叠 | PASS | `markerHide.ts`、`htmlBlocks.ts`、`typography.ts`、`foldGap.ts` |
| S5 | 单元格内联收口（公式语法树判定 / 子集外原文 + 提示 / 实体完备 / 注释徽记） | PASS | `tableCellInline.ts`、`tableCellInline.test.ts` |
| S6 | 内核 TaskItem 分支 + 语料 | PASS | `parser.rs`、`tests/corpus/task-list.*` |
| S7 | 文档与注释收尾（正文九类 / 架构缺口表时点 / roadmap §1.3） | PASS | `typography.ts`、`architecture.md`、`roadmap.md` |
| S10 | 语料补删除线 / 块级注释；导出回归断言；长文档重建单测 | PASS（13 对语料对拍通过；导出四类构造各有断言） | `tests/corpus/strikethrough.*`、`tests/corpus/html-comment.*`、[export_pipeline.rs](../../crates/iris-core/tests/export_pipeline.rs) |
| S11 | 视觉基线覆盖新语法 + `33-source-mode` + 全量重拍 + 零容差复验；E1 fixture 与 `syntax_rendered` 断言；perf 脚本修复 | PASS（57 张零容差复验 OK=57） | `scripts/visual-regression/`、[design/README.md](../design/README.md)「视觉回归」节、`accept-visual-baseline.sh` |

## 4. 机械门禁与证据

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| G-1 | `pnpm typecheck` / `pnpm test` | PASS（60 文件 / 650 通过、1 跳过） | `gates.txt`（v0.7.1） |
| G-2 | `cargo fmt --check` / `cargo clippy -D warnings` / `cargo test --workspace` | PASS | 同上 |
| G-3 | 语料对拍（铁律 6，13 对 `.md` + `.expected.json`） | PASS | `tests/corpus/` |
| G-4 | 视觉回归（33 状态 × 2 视口 = 43 light + 14 dark = 57 张） | PASS（全量重拍后 `--threshold 0` 零容差复验 OK=57） | `docs/design/visual-baseline/`、[design/README.md](../design/README.md) |
| G-5 | 文档同步 / 文档链接 / 设计一致性 / 版本一致性 | PASS（spec v0.44；版本 0.7.1 五处同步） | `gates.txt`（v0.7.1） |
| G-6 | `scripts/gates.sh`（28 步） | 见 [results.md](results.md) 与 `docs/m3/evidence/v0.7.1/gates.txt` | 同上 |
| G-7 | E1 三脚本（真实应用 + WKWebView）与 perf 证据 | 见 [results.md](results.md)（实测与口径如实记录） | `docs/m3/evidence/v0.7.1/` |
