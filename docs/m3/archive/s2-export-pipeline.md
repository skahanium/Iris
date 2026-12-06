# M3 S2 · 导出管线内核

> **归档说明（v0.5.0）**：本文是 M3 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M3 · 依赖：S0/S1 · 规模：M（5–8 天） · 状态：**完成（2026-12-04）**；管线/过滤器/黄金样例/预算/失败注入全绿（实施记录见 §7）
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md) §2.8（v0.34） · 架构：[architecture.md](../../architecture.md) §5/§8

## 1. 目标

交付无头导出管线：版本锁定的 Pandoc/Typst、自有过滤器、`export.docx` / `export.pdf` / `export.typst` 内核实现与黄金样例骨架。本步不碰 UI——fixture 进、三件套（docx / typst 源 / PDF）出。

## 2. 做与不做

### 做

- 版本 pin（Pandoc 3.14 / typst 0.15.x）+ 随包 Pandoc 版本校验与显式失败。
- 过滤器：块 ID 锚点/剥离、嵌入展开、callout → fenced div、题注/交叉引用映射、mermaid SVG 嵌入点。
- `export.*` 三命令内核实现；模板与思源字体子集随包。
- 黄金样例骨架：三件套入库 + 对拍脚本（文本层 diff）。
- E3 导出预算 bench 与失败注入。

### 不做

- 不做导出 UI（S6）；不做 mermaid 实际渲染（S3 提供资源，本步先留嵌入点）。
- 不引入 pandoc-crossref 二进制、TeX 工具链、第二套 JS 引擎（plan §2 既定）。
- 不做 PDF/A、PDF/UA；不做无头/CLI 导出（R9：v1 仅应用内导出）。

## 3. 前置条件

- S0：spec §2.8 过滤器清单与资源通道口径冻结；导出 fixture 入库；`export.*` 命令已登记。
- S1：五扩展解析结果可用（过滤器消费内核 AST）。
- 随包 Pandoc 二进制与 Typst crate 版本进入依赖锁定流程（引入即锁定）。

## 4. 施工步骤

### 4.1 版本 pin 与随包校验

- pin 文件登记 Pandoc 3.14 / typst 0.15.x；`open_vault` 或导出前校验随包 Pandoc 版本。
- 缺失视为安装损坏；版本不符返回可执行修复指引（spec §2.8：失败必须显式）。

### 4.2 过滤器

- **块 ID**：文档内被引用的 ID → 导出锚点（Typst label / docx 书签）；其余剥离。
- **嵌入**：解析目标并展开（跨文档可）；悬空嵌入按 §3.4 占位，不静默丢。
- **callout**：→ fenced div（docx 由 Pandoc 映射引用样式；Typst 侧映射区块）。
- **题注/交叉引用**：pandoc-crossref 记法 → Typst label/`@label` 与 docx 交叉引用域；编号取 S1 解析层计数，两端一致。
- **块引用导出**：同文档内部锚点链接；跨文档快照 + 出处括注（spec §2.7 既定）。
- **mermaid**：SVG 嵌入点预留（资源由导出命令传入，S3 打通）。
- 输出干净 Markdown / Typst 源；过滤器有语料 golden（Typst 源对拍）。

### 4.3 `export.*` 内核实现

- `export.docx`：过滤后 Markdown → Pandoc → docx。
- `export.pdf`：过滤后 Markdown → Pandoc → Typst 源 → typst crate 进程内编译 → PDF；模板随包。
- `export.typst`：只产 Typst 源（调试与黄金样例）。
- 事件 `export.progress` / `export.done` 发射；导出输入永远是磁盘文本（调用方负责先 `ensureSaved`，S6 接线）。
- 错误：`INVALID_PARAMS` / `EXPORT_FAILED` / `PERMISSION_DENIED` / `IO`（以 `error.rs` 入册为准）；原文件与 vault 不产生任何写入。

### 4.4 黄金样例骨架

- fixture（S0 基准文档）导出三件套入库；对拍脚本：docx 文本层 diff、Typst 源 diff、PDF 文本层抽取 diff。
- 字体：思源子集随包（OFL）；模板与字体变更视为导出契约变更，必须重跑样例。
- 目录与命名按 S0 冻结口径；证据输出 `docs/m3/evidence/v0.5.0/`。

### 4.5 E3 预算与失败注入

- 导出预算：3 万字 + 20 图，PDF <10s、docx <5s（spec §4.1 硬门槛，基准机 release）；`perf-export.sh`（或等价）断言。
- 失败注入：Pandoc 缺失/版本不符、Typst 编译失败、目标只读/无权限、坏 mermaid 资源；全部显式报错、不落半截产物。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| 管线 | fixture → 三件套无 UI 全链路可跑；vault 零写入 |
| 过滤器 | 语料 golden 全绿（锚点/剥离/嵌入/题注/交叉引用/callout） |
| 黄金样例 | 三件套入库且对拍脚本可重复运行（文本层 diff 通过） |
| 性能 | E3 导出预算达标或显式记录差距（超预算即缺陷，spec §4.1） |
| 失败注入 | 缺失/版本不符/编译失败/只读均显式、可执行指引、无半截产物 |
| 门禁 | fmt/clippy/test、check-version/boundaries |

## 6. 风险与退出

- **风险**：R5 模板漂移与 Typst 0.x 边缘缺口（CJK 标点挤压）；过滤器语义漂移；导出预算不达标。
- **缓解**：版本 pin + 黄金样例三件套（铁律 8）；过滤器语料先行；预算 bench 先行，超预算先测后改。
- **退出**：验收全过；S3 只需把 mermaid 资源接进既定嵌入点，S6 只做 UI 接线。

## 7. 实施记录（2026-12-04）

**4.1 版本 pin 与随包校验**

- `scripts/export-pins.json`（唯一版本真相）+ `scripts/fetch-export-deps.sh`（幂等获取 + SHA 校验，GitHub 官方失败自动走镜像前缀）；`deps/` gitignore。**实测环境吻合 spec 锁定**：Pandoc 3.14（arm64-macOS）与 typst/typst-pdf/typst-assets/typst-layout **0.15.1** 全部真实可用；字体 = Noto Sans CJK SC Regular（= 思源黑体同源，OFL）。
- `export::resolve_pandoc`：`IRIS_PANDOC` → 随包位置（exe 旁 / macOS Resources）→ 开发环境 `deps/` → PATH；`check_pandoc` 校验 `pandoc 3.14` 首行，缺失/版本不符 → `EXPORT_DEPENDENCY` + 可执行修复指引。`resolve_font_dirs` 同策略。

**4.2 过滤器（`export/filter.rs`，两阶段）**

- 编译期 `expand_embeds`：递归展开（深度 4、环防护），悬空 `〔缺失嵌入：path〕`（§3.4）。
- 渲染期 span 改写（编号全部取 S1 解析层计数——v0.32/v0.34 同源原则）：块 ID 被引用→锚点（`::: {#id}` 包块，typst label/docx 书签同机制）、未引用→剥离（trailer 整行删）；同文档 `#^id`→`#id`；跨文档块引用/文档链接→快照+出处括注（悬空→目标已删除）；交叉引用 docx=**REF 域**（自设书签 `rf_fig_x`，不依赖 pandoc 哈希书签）/ typst=内链；题注编号写入（docx 还写自设书签）；callout 已知类型→fenced div、未知保持引用块；mermaid→SVG 资源图（缺资源/非法 SVG 显式失败）。
- **实证发现并绕开两个 pandoc 陷阱**：① HTML 合并表被 pandoc 拆成裸块、两侧都丢结构 → 过滤器自转换（typst `table.cell(colspan/rowspan)` / docx OOXML `gridSpan/vMerge`，`parse_html_table` 最小子集）；② 行内/块级数学必须经 pandoc 的 TeX→Typst math 转换（fixture 过度转义的 `\\sqrt` 曾致假失败，已修）。
- callout 区域 span 按整行扩张（QuoteParagraph sourcepos 不含行首 `> `，否则残留孤立前缀）。

**4.3 `export.*` 内核实现**

- `export.docx/pdf/typst`（session `export_doc` + commands 三臂，参数 `doc/dest/assets?` 与冻结一致）+ 只读 IPC `export_assets_get`（mermaid 清单，key=块地址）。
- 管线：过滤 → Pandoc（stdin→stdout/`-o`，`--resource-path` = vault+临时目录）→ docx/Typst 源；PDF = Typst 源 + `include_str!` 模板 → `typst::compile`（内存 World + typst-assets 拉丁字体 + deps/fonts CJK）→ `typst_pdf::pdf` 进程内出 PDF。
- 事件 `export.progress`（单调 phase/pct）/`export.done`；失败不发 done；vault 零写入（mermaid SVG 落导出临时目录并清理）。

**4.4 黄金样例骨架（三件套已入库）**

- `tests/golden/m3-export/expected/`：`fixture.typst`（逐行对拍）/ `fixture.docx` + `fixture.docx.txt`（文本层）/ `fixture.pdf`（对拍判据：现场 vs 基线各自抽文本）+ `fixture.pdf.txt`（人工复核记录，抽取依赖 pypdf 版本）。`IRIS_UPDATE_GOLDEN=1` 再生成；`scripts/accept-m3-export.sh` 对拍可重复运行。自包含资产（assets/notes/ 迁入，S0 自检教训）。
- 文本层人工复核：编号同源（1/1.1/图 1/表 1/1.1 节）、悬空降级、`{-}` 标题文字、数学字形、合并表、callout 正确。**脚注在首版是错的**（重复引用各自生成脚注，页底 4 条），已在自检修复中改为同号标记并重建三件套。

**4.5 E3 预算与失败注入**

- `scripts/perf-export.sh`（release）：首版 bench 用 20 张 1×1 PNG 且绕开所有昂贵分支，数字不可外推；自检修复后改为 20 张真实尺寸图 + callout/交叉引用/脚注/mermaid/HTML 表分支，5 轮中位数 **docx 174ms（预算 5000）/ PDF 181ms（预算 10000）**，证据 `docs/m3/evidence/v0.5.0/export-budget.txt`。
- 失败注入全过：Pandoc 缺失/版本不符→`EXPORT_DEPENDENCY`（指引含 fetch 脚本）、mermaid 缺资源/非法 SVG→`EXPORT_FAILED`、dest 为目录→`INVALID_PARAMS`、目标只读→显式失败且无半截产物。

**测试与门禁**：`export_filter` 7/7、`export_pipeline` 3/3（+perf ignore）、`typst_pdf` 3/3；全量 cargo test 23 套件全绿、前端 351 passed；fmt/clippy（-D warnings）/typecheck/lint/build、check-version 0.5.0 / boundaries / doc-links / doc-sync 全绿。契约登记：spec v0.34（§2.7 导出映射落地口径）、architecture §2 增 `export` 模块（18 个）。

**自检修复（2026-12-05，spec v0.35）**：

- **脚注重复引用同号**（P0）：过滤器此前完全没有脚注分支，重复 `[^label]` 各自生成脚注（页底重复、编号漂移，违反 spec §2.7 冻结契约，且违规产物被固化为黄金基线）。现按解析层编号把后续引用改写为**同号上标标记**（docx 用 `FootnoteReference` 样式的同号上标、typst 用同号上标），页底只有一条内容；三件套已重建，docx 结构断言锁「真实脚注条数 = 定义数」。
- **vault 边界与零网络**（P0）：嵌入展开 / 跨文档链接 / 图片读取此前直接 `root.join()`，可读 vault 外任意文件并可被 Pandoc 嵌入产物，远程图片还会触发下载。现全部走 `path::resolve_existing_nfc`（不跟随符号链接、不得越出 vault），图片**预物化**到导出临时目录并以 bare 名引用，Pandoc `--resource-path` 只指向该目录；无法解析的图片降级为可见占位 `〔图片未导出：target〕`，引用式图片显式失败；导出收尾校验「产物中不得残留未物化图片目标」。
- **随包**（P0）：`tauri.conf.json` 的 `bundle.resources` 打包 Pandoc 与 OFL 字体（`beforeBuildCommand` 先跑 `fetch-export-deps.sh`）；`resolve_pandoc`/`resolve_font_dirs` 在 `.app` 包内不再回退构建机路径；`check_pandoc` 改为首行精确匹配 + 校验退出码。
- **typst 告警即失败**：此前丢弃 `warned.warnings`，缺 CJK 字体时静默产出豆腐块 PDF；现告警一律按失败处理，并补「缺字体必须失败」测试。
- **callout 嵌套替换**：callout 内含交叉引用 / 图片 / 脚注 / 块 ID / mermaid / HTML 表时不再因区间重叠整篇失败（先在区域内应用子替换，再整体包 fenced div）。
- **mermaid 资源通道**：key 由位置型块地址改为**裸源码内容哈希**（嵌入展开会让块地址漂移，必然「资源缺失」）；`export_assets_get` 返回**剥围栏的裸源码**且基于展开稿列举（跨文档嵌入的 mermaid 也要预渲染）；`export_doc` 校验 key 覆盖。
- **docx 书签**：无 `{#sec:id}` 的标题不再写同名书签 `rf_sec_h`；书签 id 从高位起避开 Pandoc 自增 id；重复 ID 只让首个书签生效。
- **HTML 合并表**：纵向合并补 `<w:vMerge/>` 续格（此前只写 restart，Word 里合并丢失）；属性解析支持单引号 / 无引号并要求属性名前为空白（此前 `colspan='2'` 静默按 1）；查找改为 ASCII 大小写不敏感且偏移不变（`to_lowercase()` 会让 `İ`/`ẞ` 改变字节长度导致切错或 panic）；单元格文本先解实体再按目标转义（此前二次转义、typst 侧只转义 `[]`）。
- **导出目标与落盘**：`dest` 必须非空 / 非目录 / 父目录存在 / 扩展名与格式一致 / **不得落在 vault 内**（vault 零写入、防覆盖源文档）；落盘改「同目录临时文件 + rename」；临时目录改 Drop 守卫（此前 `check_pandoc` 早退会泄漏）；进度事件改在真实阶段边界发射；PDF 路径不再重复跑过滤器；块级嵌入只内联该块。
- **黄金对拍**：PDF 文本层改为**现场生成 PDF vs 入库基线**（此前是入库 PDF 与入库文本互比，永远通过）；基线缺失即失败；pypdf 缺失以 77 结束（SKIP）；`--update` 重算 PDF 文本基线；docx 文本层纳入 `word/footnotes.xml` 并补结构断言（REF 域 / 书签唯一 / gridSpan / vMerge / 脚注条数）；fixture 补齐独占段嵌入、callout 内交叉引用、纵向合并与真实 mermaid SVG 夹具（此前入库的 `mermaid-5-4.svg` 是空壳且无代码引用）。
- **门禁与 CI**：CI/nightly 增 `fetch-export-deps.sh`（带缓存）——此前 CI 无 deps 时导出测试 `assert!` 必红；`gates.sh` 默认输出改 M3 证据目录并拒绝写入 M1a/M1b/M2 证据；CI 门禁落盘去掉 `|| true`、改 artifact 上传；`gates.sh` 修掉汇总退出码被 `tee` 吞掉的 bug。
- 已知残余（记 architecture §7.2）：PDF 无标题页与文档元数据（模板未渲染）、docx 由 Pandoc 生成 Title 段与正文 H1 并存；嵌入展开后被嵌入文档的标题参与章计数。

**自检修复二轮（2026-12-05，spec v0.36）**：

- **标题块与文档元数据**：frontmatter `title` / `authors`(`author`) / `date` 进入产物——PDF 在正文前渲染标题块并写 `#set document(title/author/date)`（`date` 仅接受 `YYYY-MM-DD`，否则只渲染不写元数据，避免 typst 类型错误）；docx 侧把 `authors` 键改名为 `author` 以对齐 Pandoc 的 Title/Author 段。三件套已重建，标题块在三端一致。
- **引用式图片**：`![alt][ref]` 通过改写单行链接引用定义的 dest 物化（此前显式失败）；定义缺失或非单行时仍显式失败，收尾校验按解析后的目标判断。
- **导出引擎依赖门控**（ADR-0020）：typst 全家改为 `export-pdf` 特性（默认开）；`--no-default-features` 得到不含排版引擎与 ~19MB 内嵌字体的纯文本内核（285 单测全绿），未启用特性时 `export.pdf` 返回显式 `EXPORT_DEPENDENCY`。
