# M3 S2 · 导出管线内核

> 所属：M3 · 依赖：S0/S1 · 规模：M（5–8 天） · 状态：**未开工**
> 总纲：[plan.md](plan.md) · 契约：[spec.md](../spec.md) §2.8（导出契约） · 架构：[architecture.md](../architecture.md) §5/§8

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
