# M3 S0 · 范围收敛、契约与设计

> **归档说明（v0.5.0）**：本文是 M3 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M3 · 依赖：M2 v0.4.2 · 规模：M（5–8 天，含真实长文 dogfood） · 状态：**完成（2026-12-04）**；产出齐备、门禁全绿（实施记录见 §7）；契约/设计的作者评审确认为退出最后一环
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md) · 命令：[commands.md](../../commands.md) · 平台：[platforms.md](../../platforms.md)

## 1. 目标

在写任何 M3 功能代码前做两件事：一是用真实材料写一篇长文（dogfood），据真实痛点收敛本阶段范围；二是把方言、导出的契约、命令参数、ADR、语料与设计基线冻结。S0 结束时，S1–S7 只按文档施工，不临时决定数据语义。

## 2. 做与不做

### 做

- **真实长文 dogfood**：用 v0.4.2 现有能力写一篇真实材料长文（≥1 万字，含表格/图片/公式文本/链接），痛点清单按「数据丢失 / 慢 / 导出坏 / 写不下去」分类。
- spec 升 v0.32：§2.7 五扩展细化、§2.8 导出契约细化、§2.4 补 note_ref 入链；§6 变更登记。
- commands 冻结：`export.docx` / `export.pdf` / `export.typst` 与 `export.progress` / `export.done`。
- ADR：导出过滤器机制、表格组件保底触发口径、视图/看板导出呈现、注册表编辑 UI 评估结论。
- 语料：方言三形态 golden（M3 全部方言项）；导出黄金样例 fixture。
- 设计评审：屏 9（长文组件）/ 屏 10（导出浮层）。

### 不做

- 不写功能实现；不动命令注册表代码；不改前端组件。
- 不发明 spec §2.7 之外的新语法；三形态不齐的语法不进规范。
- 注册表编辑 UI 只评估、不实现。

## 3. 前置条件

- M2 已收口：`main` 含 v0.4.0 + v0.4.1 + v0.4.2，tag 不动。
- `v0.5.0` 分支已从 `main` 新建，版本 0.5.0 三处同步；工作区无未提交改动。
- dogfood 写作材料（真实报告选题）已选定——没有真实材料就不是本步要的 dogfood。

## 4. 施工步骤

### 4.1 真实长文 dogfood 与范围裁定

- 用 v0.4.2 现有能力写长文（≥1 万字）：frontmatter 属性、链接/反链、表格、图片、公式文本、视图引用都按真实需要使用；材料归 `dogfood/m3/`。
- 记录痛点清单，按「数据丢失 / 慢 / 导出坏 / 写不下去」分类，每条给复现与影响；清单是 M3 范围唯一加码来源。
- 范围裁定：无痛点支撑的特性不加；已有计划项若被痛点证明不需要，可降级并记录。裁定回写 [plan.md](../plan.md) §2。
- 注册表编辑 UI 评估（ADR-0013 重估点）：仅当手编 `iris.yaml` 出现真实阻塞痛点才排期薄壳，否则后移 M4+ 并记录结论。

### 4.2 spec 修订（v0.32）

- §2.7：callout 封闭类型清单；图/表/章计数与重排规则（`{-}` 不编号不占序）；表格 GFM→HTML 升格/降格规则（合并不丢）；脚注细则复核（维持冻结面）。
- §2.8：过滤器清单细化（ID 锚点/剥离、嵌入展开、callout→fenced div、交叉引用映射）；mermaid SVG 资源通道口径；视图/看板导出退化形态（`iris` 块=代码块 + 说明文字）。
- §2.4：补「frontmatter `note_ref`/`note_refs` 视为入链」（rename/move 必须改写）。
- §6 登记 v0.32；与 v0.31 的差异逐条可追溯。

### 4.3 commands 与事件冻结

- `export.docx(doc, dest)` / `export.pdf(doc, dest)` / `export.typst(doc, dest)`（内部，调试与黄金样例）：参数、返回、错误码（`EXPORT_FAILED` 等以 `error.rs` 为准，S2 实现时入枚举）。
- mermaid SVG 资源通道形态定案（导出命令携带资源，或等价两段式）；失败语义（渲染失败显式报错）。
- 事件 `export.progress`（phase, pct）/ `export.done`（path, format）载荷冻结；先登记 [commands.md](../../commands.md) 再实现（铁律 9）。

### 4.4 ADR

- 导出过滤器机制：内核预处理（comrak AST）+ 自有过滤器 vs pandoc-crossref 二进制。
- 表格组件（R3）保底触发口径：spike 什么算「手感不成立」。
- 视图/看板导出呈现：退化形态裁定（plan §2 既定方向，正式入 ADR）。
- 注册表编辑 UI：4.1 评估结论入册（修订 ADR-0013 的重估时点）。

### 4.5 语料先行

- 方言三形态 golden：M3 全部方言项（图/表题注、章节编号、交叉引用、callout、脚注、表格合并、公式/绘图导出映射）的磁盘/退化/导出期望 JSON，Rust/TS 共享。
- 导出黄金样例 fixture：**feature-complete 特性全覆盖基准**（图/表/公式/脚注/callout/mermaid/表格合并/块锚点，自包含资产）；三件套（docx / typst 源 / PDF）目录与对拍口径冻结（基线可为空壳，S2 填充）。spec §4.1 的「3 万字 + 20 图」为**性能基准文档**，不入库，由 S2 bench 从 fixture 扩展生成。
- 语料先于实现入库；每条标三形态归属（退化/渲染/导出），缺一不进（I6）。

### 4.6 设计评审

- 屏 9 长文组件：callout 卡片、图/表题注与编号、页边脚注/悬停、公式、mermaid、表格组件（含合并态）；密度、空态/错态、窄屏退化。
- 屏 10 导出浮层：目标路径/格式选择、进度、失败态（可执行修复指引）；浮层语言沿 `--overlay`。
- 结论回写 [design README](../../design/README.md)；mockups 并入（新增或并入屏 2 细化）；不在 S0 写组件。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| dogfood | 真实材料长文（≥1 万字）落 `dogfood/m3/`；痛点清单四分类可追溯；范围裁定回写 plan §2 |
| spec | v0.32 评审通过，§6 有登记 |
| commands | `export.*` 三命令 + 两事件参数/返回/错误冻结并登记 |
| ADR | 四项议题接受或明确否决（含注册表编辑 UI 结论） |
| 语料 | 方言三形态 golden + 导出 fixture 入库、可执行 |
| 设计 | 屏 9/10 评审结论回写 design README；实现边界明确 |
| 门禁 | `check-version.sh 0.5.0`、`check-boundaries.sh`、`check-doc-links.sh` |

S0 不产生 E1 证据；它产生后续步骤的契约与测试输入。

## 6. 风险与退出

- **风险**：dogfood 没有真实材料退化成 curated 演练；范围被想象需求带偏；设计缺口（长文组件无稿）拖住 S3–S5。
- **缓解**：选题必须是真要交的报告；痛点清单是唯一加码来源；设计评审前置，S3–S6 只消费结论。
- **退出**：上述验收全过；S1–S7 可以只依赖文档、语料与设计结论开工。

## 7. 实施记录（2026-12-04）

**dogfood 与范围裁定（4.1）**

- `dogfood/m3/`：真实材料长文《注意力机制研究进展综述》10,018 字（Word 式计数：CJK 8,482 + 标点 882 + 西文词 654）。含 frontmatter 属性、25 处链接/引用（含 1 处块引用——目标笔记手写冻结 ID `^k7f2a`）、2 图、3 表、7 处块级公式 + 多处行内公式、2 脚注、mermaid 代码块、`type: view` 视图笔记、`iris.yaml` 三类型注册表；`assets/gen-figures.py` 可再生配图（Pillow，image_gen 不可用）。
- 痛点清单 P-01…P-12（四分类）：`docs/m3/evidence/v0.5.0/s0-dogfood-painlog.md`。**证据边界如实标注**：文件层真实材料写作练习，未走 GUI 交互链路——「数据丢失/输入延迟」类标记未覆盖，不冒充（M4 才是第一次真实个人 dogfood）。
- 范围裁定：主线七项全部被痛点支撑，维持不动；图片宽度/对齐控制记缺口表（M4+）；多行公式对齐（align）进 S2 黄金样例观察、不扩范围；注册表编辑 UI 未命中痛点判据 → 后移 M4+（ADR-0019）。

**契约（4.2–4.3）**

- spec v0.32：§2.4 `note_ref`/`note_refs` 视为入链；§2.7 callout 封闭六类型、图/表/章三线独立计数与 `{-}` 不占序、编号不落盘且渲染/导出同源、表格升格/降格「合并不丢」、脚注编号按首次引用顺序且重复同号；§2.8 过滤器映射细化、mermaid 资源通道（`export_assets_get` + `assets` 提交、失败显式）、视图笔记导出退化（`iris` 块=代码块）。§6 已登记。
- commands.md「M3 S0 契约冻结」：`export.docx`/`export.pdf`/`export.typst`（`doc, dest, assets?`）与只读 IPC `export_assets_get`、事件 `export.progress`/`export.done` 载荷冻结；错误码 `EXPORT_FAILED`/`EXPORT_DEPENDENCY` 归 S2 入 `error.rs`。

**ADR（4.4）**

- ADR-0016 导出过滤器=内核预处理+自有过滤器（不引 pandoc-crossref）；ADR-0017 R3 保底触发口径（四条客观判据 + 2 人日主观收敛线）；ADR-0018 视图导出退化（行集不静态渲染）；ADR-0019 注册表编辑 UI 后移 M4+（消费 ADR-0013 重估点）。

**语料与设计（4.5–4.6）**

- `tests/corpus/m3-dialect.json`：19 例 × 四形态（退化/渲染/Typst/docx），方言九项全覆盖；`tests/golden/m3-export/`：fixture（feature-complete、自包含）+ README 口径 + `expected/` 占位（S2 填三件套）。**口径澄清**：黄金样例 fixture 为紧凑的特性全覆盖基准；spec §4.1 的「3 万字 + 20 图」性能基准文档不入库，由 S2 bench 从 fixture 扩展生成（README 已写死）。
- `crates/iris-core/tests/m3_corpus.rs` 4/4 绿（清单成对、callout 冻结一致、源码解析无损、fixture 覆盖）。
- 设计屏 9（长文组件）/屏 10（导出浮层）入库 `docs/design/mockups/`；design README 十屏表 + M3 对齐节 + 状态矩阵回写。

**门禁**

- `check-version.sh 0.5.0` 通过（版本 0.5.0 三处同步；AGENTS.md 校验为自检修复后补入脚本）；`check-doc-links.sh` / `check-doc-sync.sh`（spec v0.32）通过；`m3_corpus` 4/4。

**自检修复（2026-12-05）**：本步交付物在自检中暴露的问题与处置——语料例数口径更正（18→19，`m3_corpus.rs` 下限断言改为精确值）；`check-version.sh` 增 AGENTS.md 校验与期望版本参数；`check-doc-sync.sh` 覆盖面扩到 `docs/m3/`（此前 m3 入口文档的 spec 版本与过期状态全部逃过门禁）；证据目录补 `README.md` 与 `gates.txt`（M2「手抄门禁数字」的教训此前在本阶段回归）。
