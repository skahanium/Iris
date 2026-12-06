# M3 导出黄金样例（S0 口径冻结 · S2 填充基线 · 自检修复 v0.35）

> 目录口径（S0 冻结，2026-12-04）：升级 Pandoc / typst crate **必须**重跑本样例（铁律 8 / R5）。

## 布局

```
tests/golden/m3-export/
  fixture.md            # 基准文档（feature-complete、自包含；本文件同目录）
  assets/               # fixture 引用的图片资产（自包含，不跨目录引用 dogfood）
  notes/mha.md          # 跨文档嵌入目标（独占段落 {.embed} → 导出展开）
  res/mermaid.svg       # mermaid 预渲染夹具（真实 SVG；CI 无 WebView 的降级理由）
  expected/
    fixture.docx        # docx 产物；文本层 + 结构断言
    fixture.docx.txt    # docx 文本层基线（document.xml + footnotes.xml）
    fixture.typst       # Typst 源；逐行 diff
    fixture.pdf         # PDF 产物（参考；文本层基线见下）
    fixture.pdf.txt     # PDF 文本层**人工复核记录**（由 accept 脚本 --update 生成；
                        #   抽取依赖 pypdf 版本，**不是门禁判据**）
  README.md             # 本文件
```

- **性能基准文档**（3 万字 + 20 图）不入库：由 `perf_export_budget`（`scripts/perf-export.sh`）现场生成，
  图片取本目录 `assets/` 的真实尺寸资产，并覆盖 callout/交叉引用/脚注/mermaid/HTML 合并表分支。
- mermaid 资源：fixture 的 mermaid 围栏在对拍时由 `res/mermaid.svg` 提交（CI 无 WebView 的降级理由）；
  key 为**裸源码内容哈希** `mm-<fnv1a64>`（与 `export_assets_get` 同口径），不是块地址。

## 对拍口径

| 产物 | 比对方式 | 判据 |
|---|---|---|
| `fixture.typst` | 现场生成 vs 入库基线逐行 diff（规范化行尾） | 零 diff |
| `fixture.docx` | 现场生成 vs 入库 `fixture.docx.txt`（`document.xml` + `footnotes.xml` 去标签） | 文本层零 diff |
| `fixture.docx` 结构 | Rust 断言：REF 域数量、书签名唯一、`gridSpan`/`vMerge`（含续格）、真实脚注条数 | 全部通过 |
| `fixture.pdf` | `scripts/accept-m3-export.sh` 用**现场生成**的 `target/m3-golden/fixture.pdf` 与入库 `fixture.pdf` **各自抽文本后比对**（同一 pypdf，排除工具版本差异） | 归一空白后零 diff |

- 现场产物由 `golden_fixture_three_outputs` 写到 `<repo>/target/m3-golden/` 并打印 `GOLDEN_OUT_DIR=`；
  accept 脚本据此做真对拍（两侧必须有一侧是现场产物——**禁止**拿入库 PDF 与入库文本互相比对）。
- 基线缺失即失败（不自愈）；pypdf 缺失以退出码 77 结束（SKIP，不计入通过）。
- 人工抽检清单（S6 全量回归 + S7 增补）：图表题注与编号、交叉引用、callout（含内部交叉引用）、脚注页底与
  重复引用同号、公式、合并单元格（含纵向合并）、**合并表的 `Table:` 题注与 `<tbl:id>` label**、mermaid SVG、
  块锚点/剥离、跨文档展开、悬空占位、图片占位（无法解析时）。
- 基线更新流程：`IRIS_UPDATE_GOLDEN=1 cargo test -p iris-core --test export_pipeline` 更新
  `fixture.typst` / `fixture.docx` / `fixture.docx.txt`；再跑 `bash scripts/accept-m3-export.sh --update`
  同步 `fixture.pdf` 并用现场 PDF 重算 `fixture.pdf.txt`；**人工复核后**一并提交（禁止无记录覆盖基线）。
