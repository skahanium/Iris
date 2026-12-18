# 编辑器 IR 双侧语料 allowlist（M5.5）

> spec I12 要求：Rust 与 TS 读取**同一份语料**并断言同一 IR；允许的差异必须登记在由**原因**与**重估触发**组成的 allowlist 中，不得静默跳过。
> 语料对拍本身不跳过任何 case（全量严格 `toEqual`）——本表只登记「尚未入语料的已知边缘」，不是对拍豁免。

## 当前状态（v0.12.11）：无残余

**IR-ALLOW-1/2/3 已全部关闭**（v0.12.11，B3/B4 残余收口）：

- 修复：`src/editor/ir.ts` 的 `isFootnoteBoundaryNode`（只跳过「起点落在定义区间内、终点越过区间末尾」的顶层误并节点；包含脚注定义的正常 Blockquote 等容器不被误伤）+ `pushFootnoteTails`（从定义行之后的 tail 做 fragment 子文档解析并映射回原文坐标；列表起点裁到列表标记，对齐 comrak 的块 span）。
- 3 条此前的最小样例已加入 `tests/corpus/syntax-constructs.json`（`footnote-empty-first-tail-word` / `footnote-empty-first-tail-text` / `footnote-ordered-list-tail`，footnote 组 20 条、全语料 68 条）；`syntax-constructs.ir.json` 由 `IRIS_UPDATE_SYNTAX_IR=1` 重生成，TS `irCorpus.test.ts` 全量严格对拍通过、无跳过。
- 闭合证据：[v0.12.11/result.md](evidence/v0.12.11/result.md)、[v0.12.11/gates.txt](evidence/v0.12.11/gates.txt)（commit/behavior 原始输出为同目录 `gates-commit.txt` / `gates-behavior.txt`）。

## 说明

- B49 已收敛、且进入 `tests/corpus/syntax-constructs.json` 的主流形态：定义体缩进规范化（`[^n]:\n    段落` 不再误判 `code_indented`）、续行/块引用/列表内脚注的 span 起点、定义体内列表（含续行/任务/有序/嵌套）、引用、围栏代码、标题、表格、HTML 块、公式（去重）、交叉引用与图题、`[ref]:` 引用定义进入文档级 refMap、块 ID 不产出（与内核一致）。
- 脚注引用 `[^m]` 落在定义块内时两侧都不计数、不产出 footnote_ref（内核 `def_ranges` 规则，既有行为）。
- 真实 keydown→paint 自 v0.12.11 起由 Event Timing API 采样（B40 已关闭，见 `docs/debt.md` B40 与 [v0.12.11/perf-gui.txt](evidence/v0.12.11/perf-gui.txt)）；它不属于本 allowlist，`frame_proxy` 仍不得冒充 paint。
