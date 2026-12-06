# M3 证据目录（v0.5.0）

> 沿用 M2 口径：E1 真实应用 + 真实 vault + 磁盘/审计；E2 内核/会话；E3 bench/模拟；S 环境性 SKIP（不计入通过）。
> 门禁原始输出必须落盘，验收档案只引用文件、不手抄数字（docs/README 维护规则 8 / architecture §8）。

## 脚本 → 产出 → 等级

| 产出 | 脚本 | 等级 | 说明 |
|---|---|---|---|
| `gates.txt` | `bash scripts/gates.sh` | 门禁 | 全部门禁原始 stdout/stderr（含 fmt/clippy/cargo test/pnpm/边界/文档/黄金对拍） |
| `export-budget.txt` | `bash scripts/perf-export.sh` | E3 | 3 万字 + 20 张真实尺寸图 + callout/交叉引用/脚注/mermaid/HTML 表分支；5 轮中位数（S2） |
| `export-budget-s7.txt` | `bash scripts/perf-export.sh --out …` | E3 | S7 收口复测（release，5 轮中位数） |
| `longform-input-latency.txt` + `longform-input-markers/` | `bash scripts/perf-longform-input.sh --profile debug --write-evidence` | E3 | 等长同构双文档（各 3 万字 / 260 块 / 均含表格）交替 5 轮，n=500–545/条件；含正文插入、公式内编辑、光标移动三种口径（S3） |
| `longform-input-latency-s7.txt` + `longform-input-latency-s7-markers/` | 同上 + `--out …`（markers 目录按输出名派生） | E3 | S7 收口复测（debug；release 构建受阻已记录） |
| `m3-render-window.png` + `render-*.jsonl/txt` | `bash scripts/accept-m3-render.sh --force` | E1 | 窗口级截图（CGWindowID）+ `longform_rendered` 五项计数机器断言 + vault 前后 sha256 |
| `m3-s4-*` / `m3-s5-*` / `m3-s6-*` | `accept-m3-s4/s5/s6.sh` | E1 | 长文组件/表格/导出 UI 三段窗口级证据（见各 summary 与人工抽检） |
| `m3-s7-report-final.docx/.pdf` + `m3-s7-rendered.png` + `m3-s7-markers.jsonl` | `bash scripts/accept-m3-s7.sh` | E1 | DoD 定稿导出 docx + PDF、渲染截图、失败注入、vault 零写入；人工抽检 `m3-s7-manual-check.md` |
| `m3-s7-golden.txt` | `accept-m3-s7.sh` 段 G（调 `accept-m3-export.sh`） | E2 | S7 黄金样例终检输出 |
| `perf-gui.txt` | `bash scripts/perf-gui.sh --strict --out docs/m3/evidence/v0.5.0/` | E3 | 2k vault 冷启动 / 常驻内存 / 30k 击键 P95（debug 测试钩子） |
| `m3-s7-golden.txt`（原写 `golden-diff.txt`，该文件不存在） | `bash scripts/accept-m3-export.sh` | E2 | 三件套对拍：typst 逐行、docx 文本层（含 footnotes.xml）+ 结构断言、**现场 PDF vs 入库基线 PDF**（同一 pypdf 现场抽取） |
| `s0-dogfood-painlog.md` | 手写 | — | S0 真实材料写作练习的痛点清单（如实标注未走 GUI 链路） |
| `m3-s7-manual-check.md` | 手写 | — | S7 DoD 逐页目检 + docx 结构 + 无手工修补判据 |

## 证据边界（如实记录）

- S0 dogfood 是**文件层真实材料写作练习**；S7 的 `report-final.md` 是真实材料定稿（同一作者、真实选题），两者都**非连续个人 dogfood**（roadmap §1.1：M4 才是第一次）；未披露时不得当作用户真实交付物。
- `longform-input-latency.txt` / `longform-input-latency-s7.txt` / `perf-gui.txt` 均为 **debug** 构建实测（release 构建在本机受 proc-macro dylib 装载问题阻塞），与 spec §4.1「release 构建」口径的偏差已写入证据字段 `profile=`；debug 数字不冒充 release。导出预算为 **release**。
- 冷启动实测 886ms（<1s 硬门槛，热缓存）；**重建应用后的首次冷缓存启动实测 1144ms**，两者都记录在案——门禁按热缓存口径判定（与 M1b 同口径）。
- 输入延迟：S3 证据正文插入口径 widget 开销 0–5%、公式内编辑 16.7%（超 R4 的 10% 回归线，硬门槛 50ms PASS，p95 21ms）；S7 复测正文 0.0%、公式内编辑最新一轮 0.0%（三轮 16.7% → 10.0% → 0.0%，噪声级；硬门槛 PASS，p95 max 25ms）。趋势项仍记 architecture §7.2（区间增量重算）。
- 光标移动口径由 DocEditor 捕获阶段 keydown + `selectionSet` 采样提供（S7 实测 400 样本，`cursor_move_instrumented=true`）。
- 黄金样例的 mermaid 资源用入库的 `res/mermaid.svg`（CI/无 WebView 的降级理由），非真实 mermaid 渲染产物；S7 DoD 的 mermaid 走真实应用渲染（`accept-m3-s7.sh` 截图/PDF）。
- 冷启动已实测（见 `perf-gui.txt`）：S3 自检把 mermaid/KaTeX 移出首屏 chunk 与 modulepreload（主 chunk gzip 420KB → 313KB），热缓存 886ms。

- 本地复跑黄金 PDF 文本层对拍需要 pypdf（CI 固定 7.2.0）：`python3 -m venv /tmp/iris-py && /tmp/iris-py/bin/pip install pypdf==7.2.0`，再 `MIMO_PYTHON=/tmp/iris-py/bin/python bash scripts/gates.sh`。pypdf 缺失时 `accept-m3-export.sh` 以 77 结束（SKIP），不计入通过。
