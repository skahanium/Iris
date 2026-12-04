# M3 S7 · 收口与验收

> 所属：M3 · 依赖：S0–S6 · 规模：M（3–5 天） · 状态：**未开工**
> 总纲：[plan.md](plan.md) · 验收：`acceptance.md`（S7 产出） · 结果：`results.md`（S7 产出）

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
