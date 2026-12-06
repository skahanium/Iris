# M3 S6 · 导出命令 UI 与全链路

> **归档说明（v0.5.0）**：本文是 M3 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M3 · 依赖：S2/S3/S4/S5 · 规模：M（4–6 天） · 状态：**已完成**
> 总纲：[plan.md](../plan.md) · 命令：[commands.md](../../commands.md) · 设计：屏 10（导出浮层）

## 1. 目标

把 S2 的无头管线接到真实应用：导出命令与浮层、进度与失败态、黄金样例全量回归，再用真实报告半成稿做一次全链路彩排——让 DoD（真实报告导出无需手工修补）在 S7 只做取证，不做探索。

## 2. 做与不做

### 做

- 导出命令 UI：命令面板/菜单入口（`export.docx` / `export.pdf`）、导出浮层（目标路径/格式，屏 10）、`export.progress` 进度、失败态可执行指引。
- 导出前 `ensureSaved`；导出输入为磁盘文本；活动文档按 §3.1 处理。
- mermaid SVG 预渲染接线（S3 通道 → S2 嵌入点）。
- 黄金样例全量回归（三件套对拍 + 文本层 diff + 人工抽检）。
- 全链路彩排：真实报告半成稿试导出，按「数据丢失 / 慢 / 导出坏」优先修。
- 注册表编辑 UI（仅 S0 裁定做时）：types 薄壳。

### 不做

- 不重做导出管线（S2 冻结）；不加导出格式（HTML/ePub 等不在 spec §2.8）。
- 不做批量导出/多文档合集导出（缺口表：多文件项目）。
- 不做打印预览分页编辑；PDF/A、PDF/UA 不承诺。

## 3. 前置条件

- S2：管线与黄金样例骨架可用；`export.*` 命令内核实现。
- S3：mermaid SVG 通道可用（含文档含 mermaid 的导出）。
- S4/S5：长文组件与表格路径已裁定并交付（全量或保底）。
- S0 屏 10 评审结论已回写。

## 4. 施工步骤

### 4.1 导出命令与浮层

- `export.docx` / `export.pdf` 进命令面板与菜单；浮层选目标路径/格式（默认名随文档）；Esc 取消。
- 导出前 `ensureSaved`（脏文档先落盘；保存失败则中止导出并提示）。
- mermaid 资源经 S0 冻结通道收集并传给内核；无 mermaid 文档零开销。

### 4.2 进度与失败态

- `export.progress`（phase/pct）驱动进度呈现；`export.done` 收尾；取消语义按命令表冻结口径。
- 失败态：Pandoc 缺失/版本不符、Typst 编译失败、mermaid 渲染失败、目标只读——统一可执行修复指引（spec §2.8：不静默降级）。

### 4.3 黄金样例全量回归

- 三件套对拍（docx 文本层 / typst 源 / PDF 文本层）+ 人工抽检（图表、公式、脚注、callout、合并表格、交叉引用逐项）。
- 结果落 `docs/m3/evidence/v0.5.0/`；回归脚本入 CI（铁律 8）。

### 4.4 全链路彩排

- 用 S0 真实长文（或其续写半成稿）走完整流程：编辑 → 渲染 → 导出 docx/PDF。
- 问题按「数据丢失 / 慢 / 导出坏」分类优先修；修不完的显式记 results 并给去向。
- 演示脚本：写一节含表格图表的论文 → 导出投稿版 PDF（roadmap §M3 演示）。

### 4.5 注册表编辑 UI（条件项）

- 仅当 S0 裁定做：types 增删改（`key: type` 简写与 `{type,label?,options?}`）+ 校验提示 + `iris.yaml` 写回边界（未知键保留、malformed 拒绝）。
- 挂独立入口（vault schema，不进设置面板——设计分界）；不做插件配置编辑。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| UI | 导出命令/浮层/进度/失败态可用（E1 截图 + 磁盘对账） |
| 契约 | `export.*` 与 commands.md 对账；失败注入全部显式 |
| 黄金样例 | 全量回归绿（三件套 + 人工抽检记录） |
| 彩排 | 真实报告半成稿导出成功；遗留问题显式记录 |
| 注册表 UI | 若做：与 types_get/写回边界一致；不做：评估结论已入册 |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：彩排暴露导出保真缺口（图表公式脚注）；进度/取消语义不清；注册表 UI 冲击主线。
- **缓解**：彩排提前、三类问题优先修；契约按 S0 冻结实现；注册表 UI 严格按 S0 裁定（默认不做）。
- **退出**：验收全过；S7 只做 DoD 取证与收口，不再有功能探索。

## 7. 实施记录（2026-12-06）

**导出命令 UI**（屏 10 三态，文本/键盘可达）：

- `ExportDialog`（`src/shell/ExportDialog.tsx`）：常规态（格式单选 docx/PDF——选中
  朱砂侧线 + 淡朱砂底；目标输入 +「选取…」；导出/取消）→ 进度态（`export.progress`
  phase/pct + 细线进度；「取消」= 关闭浮层、任务继续，commands.md M3 冻结口径）→
  失败态（错误标题 + **可执行修复指引** + 重试/关闭）。焦点环 --focus-outline，
  初始焦点在「导出」（Return 可触发，E1 键盘路径）。
- 入口：命令面板 `export.docx` / `export.pdf`（内核返回宿主意图 → 打开浮层并预置
  格式）+ 文件操作菜单「导出…」。导出前 `ensureSaved`（保存失败显式中止并给指引）；
  mermaid 资源经 S3 通道（`collectExportAssets`）提交，渲染失败显式中断不落空图。
- 失败映射：EXPORT_DEPENDENCY / EXPORT_FAILED / IO / INVALID_PARAMS / DOC_NOT_FOUND
  各给标题 + 指引（IO 附可执行检查清单）；单测覆盖注入矩阵（含 mermaid 失败、
  保存失败、重试）。

**E1（`accept-m3-s6.sh`，真实应用四段）**：A1 docx（彩排主体，文本层对账含
「图 1/表 1」）+ A2 PDF（投稿版演示）+ B1 只读目标失败注入（失败态截图 + 指引断言）
+ B2 mermaid 失败注入（显式中断、无产物）+ C 黄金样例回归收编；dogfood 库零写入
对账。证据 `docs/m3/evidence/v0.5.0/m3-s6-*`。

**黄金样例全量回归**（铁律 8）：三件套对拍绿；fixture 补 `date` 字段（v0.36 标题块
date 分支此前无覆盖）；人工抽检逐项记录见 `m3-s6-manual-check.md`。

**全链路彩排**：真实报告半成稿 `dogfood/m3/report-draft.md`（标题块/摘要/编号节/
图/表/callout/脚注/交叉引用/mermaid/公式）→ docx + 投稿版 PDF，逐页目检通过；
演示脚本（写一节含表格图表的论文 → 导出投稿版 PDF）达成。

**彩排暴露并已修复的保真缺口**（详见 m3-s6-manual-check.md §3）：

1. **标题块 date 生成非法 Typst**（`#datetime(...)` 在 code 模式）——带 date 的 PDF
   编译必炸；金样无 date 从未暴露。改发 `datetime(...)`，金样补 date 锁分支。
2. **mermaid 标签 foreignObject**：Typst 告警拒收且内容不绘制——导出侧
   `sanitizeMermaidSvgForExport` 改写为纯 `<text>/<tspan>`（编辑器渲染不受影响）；
   渲染配置 `htmlLabels: false` + 受保护指令键补 `htmlLabels`。
3. **CFF CID 字体空轮廓 Type3**：NotoSansCJKsc OTF 被 typst-pdf 转为空轮廓 Type3，
   PDF 正文整体不可见且无告警（文本层对拍照常通过掩盖了它）——字体换 glyf 轮廓的
   NotoSansSC-VF（wght 轴），金样 PDF 基线重生成并逐页目检。
4. **导出浮层初始焦点 bug**：`dest` 初值为空串使「导出」disabled，Modal 初始焦点
   落空（E1 Return 落空）——初值取 props。

**注册表编辑 UI**：不做（ADR-0019 已裁定后移 M4+，评估结论已入册）。

**已知残余**（记 m3-s6-manual-check.md §4）：pypdf CJK 抽取带字间空格（比对需归一）；
docx 经 Pandoc 写失败表现为 EXPORT_FAILED（commands.md 既定口径，指引可读性一般）；
VF BaseFont 命名怪癖（Thin）不影响渲染粗细。
