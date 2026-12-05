# M3 证据目录（v0.5.0）

> 沿用 M2 口径：E1 真实应用 + 真实 vault + 磁盘/审计；E2 内核/会话；E3 bench/模拟；S 环境性 SKIP（不计入通过）。
> 门禁原始输出必须落盘，验收档案只引用文件、不手抄数字（docs/README 维护规则 8 / architecture §8）。

## 脚本 → 产出 → 等级

| 产出 | 脚本 | 等级 | 说明 |
|---|---|---|---|
| `gates.txt` | `bash scripts/gates.sh` | 门禁 | 全部门禁原始 stdout/stderr（含 fmt/clippy/cargo test/pnpm/边界/文档/黄金对拍） |
| `export-budget.txt` | `bash scripts/perf-export.sh` | E3 | 3 万字 + 20 张真实尺寸图 + callout/交叉引用/脚注/mermaid/HTML 表分支；5 轮中位数 |
| `longform-input-latency.txt` | `bash scripts/perf-longform-input.sh --write-evidence` | E3 | 等长同构双文档（各 3 万字、均含表格）交替 ≥5 轮；含公式内编辑与光标移动口径 |
| `m3-render-window.png` + `render-*.jsonl/txt` | `bash scripts/accept-m3-render.sh --force` | E1 | 窗口级截图 + `longform_rendered` marker 五项计数 + vault 前后 sha256 |
| `golden-diff.txt` | `bash scripts/accept-m3-export.sh` | E2 | 三件套对拍：typst 逐行、docx 文本层（含 footnotes.xml）+ 结构断言、**现场 PDF vs 入库文本基线** |
| `s0-dogfood-painlog.md` | 手写 | — | S0 真实材料写作练习的痛点清单（如实标注未走 GUI 链路） |

## 证据边界（如实记录）

- S0 dogfood 是**文件层真实材料写作练习**，非 GUI 个人 dogfood（roadmap §1.1：M4 才是第一次连续个人 dogfood）；作者为实施方，未披露时不得当作用户真实交付物。
- `longform-input-latency.txt` 当前记录的是 debug 构建实测（release 构建在本机受 proc-macro dylib 装载问题阻塞），与 spec §4.1「release 构建」口径的偏差已写入证据字段 `profile=`。
- 光标移动口径依赖 DocEditor 的 `selectionSet` 采样；未采样时证据如实记 `cursor_move_instrumented=false`。
- 黄金样例的 mermaid 资源用入库的 `res/mermaid.svg`（CI/无 WebView 的降级理由），非真实 mermaid 渲染产物。
- 冷启动（spec §4.1 <1s）本轮未复测：S3 自检把 mermaid/KaTeX 移出首屏 chunk 与 modulepreload（主 chunk gzip 420KB → 313KB），但缺真实壳 + 2k vault 的端到端实测。
