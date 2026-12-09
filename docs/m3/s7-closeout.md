# M3 S7 · 收口与验收

> **归档说明**：本文件是 M3 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 所属：M3 · 依赖：S0–S6 · 规模：M（3–5 天） · 状态：**完成（2026-12-06）**
> 总纲：[plan.md](plan.md) · 验收：[acceptance.md](acceptance.md) · 结果：[results.md](results.md)

## 1. 目标

把 M3 从「功能可用」收成「可验收」：DoD 真实报告导出取证、黄金样例与性能记录、acceptance/results/evidence、文档与版本同步，最后合入并打 tag。

## 2. 做与不做

### 做

- DoD 证据：真实材料报告（含图表公式）导出 docx 与 PDF，无需手工修补（E1）。
- 黄金样例三件套终检；导出预算实测与回归记录。
- `docs/m3/acceptance.md`（唯一 pass/fail 矩阵）与 `results.md`；证据 `docs/m3/evidence/v0.5.0/`。
- 文档同步：README/roadmap/platforms/spec/decisions/commands；步骤文档归档 `docs/m3/archive/`。
- 版本 0.5.0 三处同步；合入 `main` + annotated tag `v0.5.0`。

### 不做

- 不扩 M4 打磨；不在收口阶段重写方言/导出架构；发现缺陷开 `v0.5.x` 补丁。
- 不把 curated/演示材料冒充真实报告（DoD 必须真实材料）。

## 3. 前置条件

- S0–S6 各自退出条件通过；`export.*` 与 commands.md 对账一致。
- `v0.5.0` 分支版本 0.5.0；工作区无未提交改动。
- 真实报告定稿（含图表、公式、脚注、callout、交叉引用、表格——覆盖面不小于 S0 fixture 清单）。

## 4. 施工步骤

### 4.1 DoD 证据

- 真实报告从 Iris 导出 docx 与 PDF；证据含导出物 + 人工抽检记录（逐项：图表公式脚注 callout 交叉引用合并表格）。
- 「无需手工修补」判据：导出物可直接交付使用，任何修补动作都算 FAIL 并记 results。
- 黄金样例三件套终检 + 文本层 diff；与演示脚本（投稿版 PDF）一并留档。

### 4.2 E1 脚本与证据

- `accept-m3-export.sh`（命名随 S2）：导出成功路径 + 失败注入（Pandoc 缺失/版本不符、mermaid 渲染失败、目标只读）。
- 长文组件/表格路径 E1 截图与磁盘对账（S3–S5 的证据收口核对，不重做功能）。
- 证据写 `docs/m3/evidence/v0.5.0/`；不覆盖 M2 证据。

### 4.3 性能与规模

- 导出预算（3 万字 + 20 图：PDF <10s、docx <5s）实测入 results；超预算即缺陷，不达标不许收口。
- 3 万字长文输入延迟对照记录；夜间 2k/20k 继续。

### 4.4 文档与版本

- `acceptance.md`：唯一 pass/fail/证据矩阵，每行可追溯到测试名或证据文件。
- `results.md`：性能、残余、M4 输入；不重复 acceptance 的 pass/fail。
- 同步 roadmap/README/platforms/spec/decisions/commands；缺口表回写 architecture（视图行集导出、无头 mermaid 等）。
- 版本 0.5.0 三处同步；`check-version.sh 0.5.0`、`check-boundaries.sh`、`check-doc-links.sh` 门禁全绿。

### 4.5 合并与 tag

- 验收全过后：`v0.5.0` 合入 `main`（no-ff），合并提交打 annotated tag `v0.5.0`。
- **合入后删除同名分支**（AGENTS.md 版本纪律，避免 refname 歧义）；旧 tag 不动。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| DoD | 真实报告导出 docx + PDF，无需手工修补（E1 + 人工抽检记录） |
| 黄金样例 | 三件套终检全绿 |
| 性能 | 导出预算达标；长文输入延迟记录 |
| 文档 | acceptance/results/evidence/README/roadmap/spec/commands 同步 |
| 版本 | 0.5.0 三处同步；tag 在 main 合并提交；分支已删 |
| 门禁 | Rust/前端/版本/边界/文档链接全绿 |

## 6. 风险与退出

- **风险**：真实报告导出仍有手工修补点；个别方言项只能 PARTIAL；E1 自动化抖动。
- **缓解**：S6 彩排已提前暴露；PARTIAL 显式标注不冒充；E1 数据断言 + 重试，不伪造通过。
- **退出**：M3 验收矩阵无未解释的 FAIL；残余项写入 results 并明确去向；tag `v0.5.0` 完成；M4 入口接续。

## 7. 实施记录（2026-12-06）

**DoD 定稿与 E1 取证**

- `dogfood/m3/report-final.md` 定稿（`status: 定稿`）：标题块、摘要、6 个编号节、图 1、表 1–3（表 2 为 colspan/rowspan 合并表）、块公式、行内公式、脚注、callout、mermaid、交叉引用、同文档块引用 `#^c0ncl`、跨文档块嵌入（`文献/Bahdanau2015.md#^k7f2a`）。`report-draft.md` 保留为 S6 彩排件，不改写历史证据。
- `scripts/accept-m3-s7.sh`（真实应用，E1）：段 0 渲染（滚动收集 `longform_views_rendered` / `longform_rendered` 计数，窗口截图 `m3-s7-rendered.png`）；段 A docx（文本层含图 1/表 1/表 2/表 3、`gridSpan`/`vMerge`/脚注/REF 域）；段 B PDF（3 页，含题注、交叉引用、mermaid 五节点中文标签，无源码残留）；段 C–F 失败注入（只读目标 → IO 指引；mermaid 坏图 → 显式中断无产物；Pandoc 缺失/版本不符 → `EXPORT_DEPENDENCY` 含修复指引）；段 G 黄金回归；dogfood 库前后 sha256 一致。
- 证据：`docs/m3/evidence/v0.5.0/m3-s7-{report-final.docx,report-final.pdf,rendered.png,markers.jsonl,summary.txt,vault-*.sha256,golden.txt}`；人工抽检见 `m3-s7-manual-check.md`。

**黄金样例终检**

- 三件套对拍绿（现场 PDF vs 入库基线，归一空白后零 diff；typst/docx 文本层零 diff）。
- S7 自检把「`Table:` 题注 + HTML 合并表」加入 fixture（`{#tbl:merge}` + 交叉引用），锁住此前缺失的 Typst `<tbl:…>` label 分支；fixture 配图重生成（图内不再烘焙题注），三件套基线同步更新。

**性能与规模**

- 导出预算 release 复测：docx 194ms / PDF 198ms（预算 5000/10000ms），见 `export-budget-s7.txt`。
- 长文输入延迟 debug 复测：正文 P95 max 24ms、公式内编辑 25ms（硬门槛 50ms PASS；公式内编辑开销 0.0%，三轮 16.7% → 10.0% → 0.0% 为噪声级，R4 趋势项仍记录），2000 样本/条件；release 应用构建受本机 proc-macro dylib 装载问题阻塞，证据字段如实记 `profile=debug`，见 `longform-input-latency-s7.txt`。
- 视觉回归 36 状态 × 2 视口确定性（S3.5 32/32 → S4/S5 扩到 36）；冷启动/内存/击键沿用 S3.5 `perf-gui.txt`。

**S7 自检发现并修复的缺陷**

1. **合并表题注在 Typst 侧丢 label（导出失败）**：`Table: … {#tbl:id}` 紧邻 HTML 合并表时，过滤器仍把题注行当 Pandoc 表题注，HTML 块又被换成裸 `#table(...)`——`[@tbl:id]` 指向不存在的 label，PDF 编译报 `label does not exist`（S7 真实报告首验）。修复：Typst 侧把题注编号与 label 直接包进 `#figure(..., kind: table)`，题注行删除；docx 侧保持书签 + 题注段落。新增 `html_table_with_caption_gets_figure_label`，并给黄金 fixture 补题注锁分支。
2. **mermaid 标签位置错误（观感缺陷，S6 遗留）**：`foreignObject` 改写成 `<text>` 后只写 `x=0`，而 mermaid 的标签组在 `translate(-w/2,-h/2)`，文字落到标签框左上角并溢出。修复：按 `foreignObject width/height` 计算 `x=w/2`、`y=h/2+0.35em`，显式墨色 `#2b2c2e` + `stroke="none"`；`exportAssets.test.ts` 用带尺寸的真实结构锁回归。
3. **编辑器插图不显示（数据/观感缺口）**：`convertFileSrc` 依赖 Tauri asset 协议，但从未启用 `protocol-asset` 且 scope 为空——S4 的插图在真实应用里落「〔插图不可用〕」。修复：启用 `protocol-asset` + `assetProtocol.enable`，`asset_url` 在返回路径前**只把该附件所在目录**加入 scope（最小授权）；S7 截图确认插图加载。
4. **配图内烘焙题注与导出题注重影**：`assets/gen-figures.py` 把「图 1 · …」画进 PNG，导出又生成题注。修复：生成器不再烘焙题注，重生成两张图（同步 fixture 资产）。
5. **真实 vault 的 YAML 解析错误**：`文献/Tay2022.md` 的 `title` 含 `: ` 未加引号，状态栏长期显示「解析错误 1 条」。修复：加引号；S7 E1 状态栏 0 错误。
6. **长文延迟脚本汇总段 IndentationError**：`perf-longform-input.sh` 的 Python 汇总块有一处跨行字符串缩进错误，跑完 5 轮后汇总必崩（S3 证据由旧版脚本产出，未暴露）。修复后重跑并落 S7 证据。

**残余**：真实个人 dogfood/Windows 顺延；release 长文延迟待补测；表格公式单元格、mermaid 深色主题导出、视图行集静态导出、无头导出等记 results §3 / architecture §7.2。
