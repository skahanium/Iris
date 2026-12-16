# v0.12.14 验收结论（M5.5 B6a 呈现正确性）

> 状态：**已完成**（perf-gui 输入 P95 一项记为阻塞，见「性能」）。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 起因

M5.5 B6「呈现与视图收口」原计划在 v0.12.14 一次交付。复核 [plan.md](../../plan.md) 后按
hardening §6 的时间盒拆成两批：**B6a 呈现正确性（v0.12.14）** 与 **B6b 视图接入与块身份
（v0.12.15）**，B7 顺延 v0.12.16。用户裁决链接「可点」的口径为**内部目标跳转、外部 URL 不打开**。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| A50 | 自动链接按链接呈现（`role=link` + `tabindex` + 悬停卡）；⌘/Ctrl+点击与聚焦回车跳内部目标，外部 URL 不动作 | `linkDisplay.test.ts`「A50」9 条、`linkHover.test.ts` 1 条、`App.test.tsx` 2 条 |
| A51 | 引用式链接 / 图片按 IR 构造门控：解析不出 → 原文呈现；未解析引用式图片 → alt + 显式提示 | `linkDisplay.test.ts`「A51」5 条 |
| A52 | 表后 `---` = 分割线、`===` 并入表（GFM/comrak 口径）；三条语料双侧 IR 对拍 | `a52TableUnderline.test.ts` 9 条；`irCorpus` 71 例 |
| C29 | 表格列对齐解析 / 写回 / 渲染 + 升格拒绝 + 列数由表头决定 | `tableGrid.test.ts` +6、`tableViews.test.ts` +3 |
| 围栏渲染器 | 注册表（`mermaid` 前缀 / `iris` 全等）+ `iris` 查询块编辑器摘要呈现 + markerHide 让位 | `fenceRenderers.test.ts` 4 条、`irisBlockDecor.test.ts` 6 条 |
| A54 | 外部 13 类 GFM oracle 延后（[ADR-0051](../../../decisions.md)） | 债务 A54 四元组 |
| 新债 | A71（外部 URL 打开）、A73（mermaid 口径三处分叉） | `docs/debt.md` |

## 门禁

- commit 层 18 步：全绿（`failed=0 skipped=0`）。
- behavior 层 9 步：`failed=0 skipped=1`（skip = PDF 文本层对拍，见下）。
- release 层 28 步：`failed=0 skipped=1`，原始输出见 [gates.txt](gates.txt)（含视觉回归 154 张 OK、
  30k 字 IR P95 0.83ms ≤ 8ms、2k 搜索 P95 0.69ms ≤ 预算）。
- **skip 的那一步**：`accept-m3-export.sh` 的 PDF 文本层对拍需要 pypdf，本机没有该模块 → exit 77
  SKIP（不计通过）。typst 源 / docx 文本层 / docx 结构三件套对拍已通过；本批**未改导出路径**
  （C29 的对齐保留由 Pandoc 原样交 reader，内核与过滤器零改动），PDF 金样不受影响。补跑方式：
  `MIMO_PYTHON=<含 pypdf 的解释器> bash scripts/accept-m3-export.sh`。

## 视觉

见 [visual-before-after.md](visual-before-after.md)：16 个状态 72 张重拍（均有意改动），其余 82 张保持原基线；
重拍后全量对拍 `OK=154`。

## 性能

- 无头：`parse_perf`（30k 字）IR 构建 P95 0.83ms、`search_2k_p95_budget` 均在预算内（gates.txt）。
  呈现层新增的三处扫描（`linkDisplay` 的构造区间、`tableUnderline` 的纯函数行扫描、`irisBlockDecor`）
  只在文档变化时重算；`b2InputCount.test.ts` 的 3 万字 parse/toString 计数用例未变。
- `perf-gui.sh --strict`：**阻塞，未采到输入 P95**。应用构建成功、冷启动 `cold_start_input_ms=1333`、
  `memory_rss_kb=172080` 已测到，但输入采样靠 osascript 发按键，macOS 拒绝
  「osascript 不允许发送按键」（辅助功能权限未授予运行脚本的宿主应用），`perf 样本不足：0`。
  用户裁决：先交付、证据记阻塞。补跑方式：在「系统设置 → 隐私与安全性 → 辅助功能」授权后
  `bash scripts/perf-gui.sh --strict --out docs/m5/evidence/v0.12.14`。
