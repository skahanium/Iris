# 编辑器 IR 双侧语料 allowlist（M5.5）

> spec I12 要求：Rust 与 TS 读取**同一份语料**并断言同一 IR；允许的差异必须登记在由**原因**与**重估触发**组成的 allowlist 中，不得静默跳过。
> 本表只登记 v0.12.9 B49 后仍保留的脚注定义体边缘差异；每条均附可复现的最小样例。语料对拍本身不跳过任何 case（全量严格 `toEqual`）——本表是「未入语料的已知边缘」清单，不是对拍豁免。
> 重估时先把最小样例加进 `tests/corpus/syntax-constructs.json` 复现；若改为修复，则删除对应行并在 [debt.md](../debt.md) B49 记录闭合证据（`file:line` / evidence）。

## 差异清单

| ID | 形态 / 最小样例 | TS IR（实际） | Rust IR（comrak） | 原因 | 重估触发 |
|---|---|---|---|---|---|
| IR-ALLOW-1 | 空首行脚注定义后跟**单个词**的 <4 列缩进行：`正文[^n]\n\n[^n]:\n   缩行\n` | `footnote 8..13`；无顶层 paragraph | `footnote 8..13` + `paragraph 17..19` | 顶层 Lezer 不识别 FootnoteDefinition，把 `[^n]:\n   缩行` 整体解析成一个 `LinkReference`（label 以 `^` 起，被引用定义收集忽略）；定义块 span 已与内核一致，但块结束后的 tail 未在顶层还原。 | Lezer 顶层支持脚注定义；或 B2 装饰层迁移需要消费「定义块结束后的 tail」区间时。 |
| IR-ALLOW-2 | 空首行脚注定义后跟 <4 列缩进的**含空白文本**：`正文[^n]\n\n[^n]:\n   后续 段落\n` | 顶层 `paragraph 8..22` + 额外 `soft_break 13..14`；缺 `paragraph 17..22` | `footnote 8..13` + `paragraph 17..22` | 同 IR-ALLOW-1 的顶层切分问题；此处 Lezer 把 `[^n]:\n   后续 段落` 解析成起于 8 的 `Paragraph`，IR 未按定义块边界裁剪。 | 同上。 |
| IR-ALLOW-3 | 定义首行正文以有序列表起头、后续列表项落在定义块外：`正文[^n]\n\n[^n]: 1. 有序\n   2. 列表\n` | `footnote 8..19` + 顶层 `paragraph 8..28`（含 `soft_break 19..20`）+ `list_ordered 14..19`；缺第二个有序列表 | `footnote 8..19`；`list_ordered 14..19`、`paragraph 17..19`、`list_ordered 23..28`、`paragraph 26..28`；无 `paragraph 8..28` | 顶层 Lezer 把定义行与后续 3 列缩进的 `2. 列表` 合并为段落（`2.` 不能打断段落）；内核在 FootnoteDefinition 结束后把该行当顶层有序列表。IR 未按定义块边界重切顶层树。 | 同上；或定义块 span 被用于覆盖/裁剪顶层段落时。 |

## 说明

- B49 已收敛、且进入 `tests/corpus/syntax-constructs.json`（footnote 组 17 条）两侧严格对拍的主流形态：定义体缩进规范化（`[^n]:\n    段落` 不再误判 `code_indented`）、续行/块引用/列表内脚注的 span 起点、定义体内列表（含续行/任务/有序/嵌套）、引用、围栏代码、标题、表格、HTML 块、公式（去重）、交叉引用与图题、`[ref]:` 引用定义进入文档级 refMap、块 ID 不产出（与内核一致）。
- 脚注引用 `[^m]` 落在定义块内时两侧都不计数、不产出 footnote_ref（内核 `def_ranges` 规则，既有行为）。
- 真实 keydown→paint 仍无采样（B40 保持开启）；`frame_proxy` 不进入本 allowlist，也不得当作帧预算。
