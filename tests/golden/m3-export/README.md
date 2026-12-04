# M3 导出黄金样例（S0 口径冻结 · S2 填充基线）

> 目录口径（S0 冻结，2026-12-04）：升级 Pandoc / typst crate **必须**重跑本样例（铁律 8 / R5）。

## 布局

```
tests/golden/m3-export/
  fixture.md            # 基准文档（feature-complete、自包含；本文件同目录）
  assets/               # fixture 引用的图片资产（自包含，不跨目录引用 dogfood）
  notes/mha.md          # 跨文档嵌入目标（导出展开用）
  expected/
    fixture.docx        # S2 填充（docx 产物；文本层 diff）
    fixture.typst       # S2 填充（Typst 源；逐行 diff）
    fixture.pdf         # S2 填充（PDF；文本层抽取 diff）
  README.md             # 本文件
```

- `expected/` 三件套在 S0 为空壳（目录占位），由 S2 生成并入库；对拍脚本命名随 S2（`accept-m3-export.sh` 或等价），入 CI。
- **性能基准文档**（3 万字 + 20 图）不入库：由 bench 脚本从 `fixture.md` 扩展生成（spec §4.1 导出预算口径）。
- mermaid 资源：fixture 的 mermaid 围栏在对拍时由外壳渲染 SVG 经 `assets` 通道提交（commands.md M3 S0 冻结）；CI 无 WebView 时用预生成 SVG 夹具，并注明降级理由。

## 对拍口径

| 产物 | 比对方式 | 判据 |
|---|---|---|
| `fixture.typst` | 逐行 diff（规范化行尾后） | 零 diff |
| `fixture.docx` | 文本层抽取 diff（pandoc/文本抽取） | 文本层零 diff；样式人工抽检 |
| `fixture.pdf` | 文本层抽取 diff | 文本层零 diff；版式人工抽检（CJK/题注/脚注页底） |

- 人工抽检清单（S6 全量回归）：图表题注与编号、交叉引用、callout、脚注页底与重复引用、公式、合并单元格、mermaid SVG、块锚点/剥离、跨文档展开、悬空占位。
- 基线更新流程：有意变更导出契约（spec §2.7/§2.8）时先改 spec，再重建三件套并在 results 记录原因；禁止无记录覆盖基线。
