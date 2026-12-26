# M3 导出黄金样例（S0 口径冻结 · S2 填充基线 · 自检修复 v0.35）

> 目录口径（S0 冻结，2026-12-04）：升级 Pandoc / typst crate **必须**重跑本样例（铁律 8 / R5）。

## 布局

```
tests/golden/m3-export/
  fixture.md            # 基准文档（feature-complete、自包含；本文件同目录）
  fixture-view.md       # 视图笔记导出样例（v0.12.15 / C32）：type: view + iris 块 + 说明；
                        #   iris 块导出为代码块（spec §2.8），frontmatter 键集不进正文
  assets/               # fixture 引用的图片资产（自包含，不跨目录引用 dogfood）
  notes/mha.md          # 跨文档嵌入目标（独占段落 {.embed} → 导出展开）
  res/mermaid.svg       # mermaid 预渲染夹具（真实 SVG；CI 无 WebView 的降级理由）
  expected/
    fixture.docx        # docx 产物；文本层 + 结构断言
    fixture.docx.txt    # docx 文本层基线（document.xml + footnotes.xml）
    fixture.typst       # Typst 源；逐行 diff
    fixture.pdf         # PDF 产物（参考；版本锁定与编译由 export_pipeline 断言覆盖）
    fixture-view.typst     # 视图笔记 Typst 源；逐行 diff（export_pipeline::golden_view_note）
    fixture-view.docx      # 视图笔记 docx；文本层对拍
    fixture-view.docx.txt  # 视图笔记 docx 文本层；多行代码块在 docx 里是同段 <w:br />，
                           #   文本层抽取遇 w:br 插行（v0.13.4 / C41 已修），与 typst 源同口径
  README.md             # 本文件
```

- **性能基准文档**（3 万字 + 20 图）不入库：由 `perf_export_budget`（`xtask perf`）现场生成，
  图片取本目录 `assets/` 的真实尺寸资产，并覆盖 callout/交叉引用/脚注/mermaid/HTML 合并表分支。
- mermaid 资源：fixture 的 mermaid 围栏在对拍时由 `res/mermaid.svg` 提交（CI 无 WebView 的降级理由）；
  key 为**裸源码内容哈希** `mm-<fnv1a64>`（与 `export_assets_get` 同口径），不是块地址。

## 对拍口径

| 产物 | 比对方式 | 判据 |
|---|---|---|
| `fixture.typst` | 现场生成 vs 入库基线逐行 diff（规范化行尾） | 零 diff |
| `fixture.docx` | 现场生成 vs 入库 `fixture.docx.txt`（`document.xml` + `footnotes.xml` 去标签） | 文本层零 diff |
| `fixture.docx` 结构 | Rust 断言：REF 域数量、书签名唯一、`gridSpan`/`vMerge`（含续格）、真实脚注条数 | 全部通过 |
| `fixture.pdf` | 由 `export_pipeline` 生成并断言非空 + 字体嵌入（[ADR-0055](../../../docs/decisions.md)） | 编译成功、非空、字体嵌入 |

- 现场产物由 `golden_fixture_three_outputs` 写到 `<repo>/target/m3-golden/` 并打印 `GOLDEN_OUT_DIR=`；
  accept 脚本据此做真对拍（两侧必须有一侧是现场产物——**禁止**拿入库 PDF 与入库文本互相比对）。
- 基线缺失即失败（不自愈）。**PDF 文本层对拍已删除**（pypdf 与 `fixture.pdf.txt` 随 v0.12.21 清理，[ADR-0055](../../../docs/decisions.md)）；PDF 只保留编译成功 / 非空 / 字体嵌入的断言。
- 人工抽检清单（S6 全量回归 + S7 增补）：图表题注与编号、交叉引用、callout（含内部交叉引用）、脚注页底与
  重复引用同号、公式、合并单元格（含纵向合并）、**合并表的 `Table:` 题注与 `<tbl:id>` label**、mermaid SVG、
  块锚点/剥离、跨文档展开、悬空占位、图片占位（无法解析时）。
- 基线更新流程：`IRIS_UPDATE_GOLDEN=1 cargo test -p iris-core --test export_pipeline` 更新
  `fixture.typst` / `fixture.docx` / `fixture.docx.txt`；**人工复核后**一并提交（禁止无记录覆盖基线）。
- **只重算文本层**（v0.13.4 / C41）：`IRIS_UPDATE_GOLDEN_TEXT_ONLY=1 cargo test -p iris-core --test export_pipeline golden_ -- --nocapture`
  从**已入库**的 `expected/*.docx` 重算 `expected/*.docx.txt`——不重新导出、不触碰 `.docx` / `.typst` / `.pdf`、
  不需要导出依赖；文本层抽取口径（`docx_text_layer`）变更时用它重生成基线，同样**人工复核后**提交。

## v0.12.0 收口重拍与人工抽检记录（2026-12-13）

重拍原因：S5 落地后实测出四类导出回归（callout / 表题注内裸链接整篇硬失败、callout 正文围栏归一化静默删内容、
容器内 raw figure 静默丢图 + 死链、URL 含 `>` 产出畸形链接），收口修复后基线必须随之重拍。
fixture 新增 `## 导出回归场景（v0.12.0 收口）` 一节，逐项覆盖这些场景。

人工抽检（typst 源与 docx 文本层逐项核对，结论如下）：

| 场景 | 期望 | typst 源 | docx 文本层 |
|---|---|---|---|
| callout 内 scheme URL / `www.` / 邮箱 | 仍是链接，导出不得失败 | `#link("https://example.com")` / `#link("http://www.example.com")[www.example.com]` / `#link("mailto:a@b.com")[a\@b.com]` | 三者文本均在 |
| callout 正文含三反引号行内代码 | 内容不得被吃掉 | `` 用 `foo bar` 写代码。`` | `用 foo bar 写代码。` |
| 表题注内链接 | 链接保留 | `caption: [表 3 · 见 #link("https://example.com")]` | `表 3 · 见 https://example.com` |
| 引用块内图题注 | 图片与 label 不丢 | `#quote(block: true)[… #figure(image(…), caption: […]) <fig:quoted>]` | `图 2 · 引用内题注` |
| URL 含 `>` 的 `www.` | destination 转义 | `#link("http://www.example.com/a%3Eb")` | 文本保留 |
| 未引用引用定义 / HTML 注释 | 剥离，不以字面行进入产物 | 产物中无 | 产物中无 |

- 表编号顺延（新增 `{#tbl:regress}` → 后续表号 +1，交叉引用同步），图编号同理；属解析层顺序计数的预期结果。
- 裸链接由字面变为链接（v0.11.23 基线不转裸链接，debt A50 一直未兑现），属本版新能力面。
- **PDF 文本层**：v0.12.21 起不再对拍（pypdf 与 `fixture.pdf.txt` 已删除，[ADR-0055](../../../docs/decisions.md)）；`expected/fixture.pdf` 由 `export_pipeline` 现场重生成并断言。
