---
kind: transient
owner: skahanium
review_when: M6-3 收口时（验收通过并写入结论归宿后删除）
---

# M6-3 · GFM/Math 符合度

本文回答：本阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- A39、A40、A41：容器内 Math、跨行行内 Math、行内代码跨块边界统一到内核 IR，并补双侧语料。
- A73：mermaid 围栏口径三处分叉统一到注册表口径（前缀匹配；`iris` 仍全等）。
- A77：tagfilter 写进 spec 声明不做并关闭债项。
- A78、A79、A80、A81：单波浪线删除线、`_www.` 自动链接、实体判据、容器内表格，逐条「补实现」或「写进 spec 声明不支持并关闭」。
- A54：改为固定夹具、双侧对拍与已知差异清单，不引入外部 oracle 依赖。
- C48：GFM 边角无外部看守，随本阶段一并收口。

## 进度（截至本次提交）

- 已完成：A73（mermaid 前缀统一 + 语料）、A40（行内代码掩码取树 InlineCode 区间）、A39 部分（跨行行内 Math 段内跨行 + 语料 math-multiline-inline）、A77–A81 声明（spec §2.7.1 已知差异）、A54（已知差异清单）、C48。
- 已完成（续）：A39 容器内 Math 的引用块多行形态（math-block + tex 剥 `>` 前缀 + 语料 math-blockquote-block）。
- 已完成（续）：A39 列表项内多行 $$ 块（ListItem 段落 → math-block，语料 math-list-block）。
- 已完成（续）：A39 顶层未闭合 display Math（closed:false 建模；语料 math-unclosed-block）。
- 已完成（续）：A39 引用块无前缀形态（`> $$` 行 + 顶层 `$$` 各发 closed:false 的 Math，2–4、7–9）。
- 已完成（续）：A41 的「段落行后 fenced math + trailer 的 blockIds 徽记」——blockScan math 判定合并条件，trailer 恢复。
- 未完成（留债）：A41 的无管道表头单列表 / 脚注定义内 link-ref 等 Lezer 与 comrak 扩展差异；该源 blockquote 节点 span 差异未入语料。

## 2. 现状（开工时核验）

- 债项 11 条：A39、A40、A41、A54、A73、A77–A81、C48。
- 语料：`tests/corpus/syntax-constructs.json` 71 case + `syntax-constructs.ir.json` 快照（`IRIS_UPDATE_SYNTAX_IR=1` 重生成）；测试 `syntax_corpus` / `syntax_shadow` / `syntax_semantics` / `syntax_masks` / `m3_math_blocks` / `m3_inline_spans` / `m3_table_corpus`。
- IR 已有构造：`CodeInline`、`Math`、`Autolink`、`Entity`、`Table` 等（registry.rs）。
- 契约面：spec §2.7 / §2.7.1；§2.7.2 注册表。

## 3. 逐条判定

| 债项 | 判定 | 做法 |
|---|---|---|
| A39 容器内 Math / 跨行行内 Math | 补实现 | `src/editor/longform.ts` 的 math 行扫改消费 IR 的 `Math` 构造 span（含容器内与跨行） |
| A40 行内代码跨块边界 | 补实现 | `src/editor/dialect.ts::inlineCodeRanges` 改消费 IR 的 `CodeInline` span，去掉「只认空行」的启发式 |
| A41 剩余 Math 边界 | 逐条 | 能进 IR 的补实现；不能的写进 §2.7.1「已知差异」 |
| A73 mermaid 口径 | 补实现 | IR 的 `info == "mermaid"` 改前缀匹配；Rust `syntax/build.rs`、TS `src/editor/ir.ts`、`export/filter.rs`、`fenceRenderers.ts` 四处统一；`iris` 仍全等；语料加前缀 case 并重生成 IR 快照 |
| A77 tagfilter | 声明不做 | spec §2.7.1 写「不实现 tagfilter」；debt 改「不做（spec 已声明）」 |
| A78 单波浪线删除线 | 声明不支持 | spec 写明只认 `~~`（构造表即 `~~x~~`）；debt 改「不做（spec 已声明）」 |
| A79 `_www.` 自动链接 | 声明不支持 | spec 写明 `www.` / `<https://…>` 仍支持、`_www.` 不承诺；debt 改「不做」 |
| A80 实体判据 | 以 HTML5 实体表为准 | spec 写明判据；编辑器已用 `known` 挡呈现（A61）；debt 改「不做（spec 已声明）」 |
| A81 容器内表格 | 声明不支持 | spec 写明「编辑器只渲染顶层表格」；debt 改「不做（spec 已声明）」 |
| A54 外部 oracle | 已知差异清单 | spec §2.7.1 新增「已知差异」小节列 A77–A81（+A41 残留）；不引入外部 oracle；debt A54 改写 |
| C48 | 随 A54 收口 | debt 处置改写 |

## 4. 依赖

- 前置：M6-1（IR 单入口与解析次数约束）；M6-2 已收口。
- 后置：无直接后置；M6-5 的第二解析器拆除同样受益于 IR 单入口。

## 5. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | §2.7 | 符合度条款逐条修订，每条硬条款补反例 |
| spec.md | §2.7.1 | 行内代码与 Math 边界条款修订；新增「已知差异」小节 |
| spec-history.md | — | v0.51 行追加 M6-3 摘要（同一 spec 版本） |

## 6. 实施步骤（分提交计划）

1. 契约先行：spec §2.7 与 §2.7.1 条款修订、已知差异；spec-history v0.51 摘要。
2. 补语料：9 个 case（容器内 Math、跨行行内 Math、行内代码跨块、mermaid 前缀、tagfilter、单波浪线、`_www.`、实体、容器内表格）→ syntax-constructs.json + 重生成 IR 快照；先跑对拍看差异。
3. A39 实现。
4. A40 实现。
5. A41 逐条。
6. A73 统一前缀口径。
7. A77–A81 声明 + A54 已知差异 + debt 收口。
8. 收口：全量测试 / perf / gate；删 03-gfm.md；README 表 / 进度。

## 7. 验收清单

- 双侧语料对拍全绿；黄金样例（docx 与 typst 源）全绿。
- A 类 8 条 + A54 + C48 逐条 debt 改写为「已修」或「不做（spec 已声明）」。
- 本阶段不新增常驻断言；不新增门禁。

## 8. 不做

- 不新增方言、不改磁盘形态。
- 不引入新依赖（不引入外部 oracle）。
- 不新增门禁、CI job、xtask 子命令。

## 9. 风险与缓解

- 补实现（A39 / A40 / A41）会动 TS 编辑器 → 用既有语料 + 红外对拍护栏；改完跑全量。
- 语料快照重生成按既有方式（IRIS_UPDATE_SYNTAX_IR=1），不能手改。
- 声明不支持要写在契约面 spec，不能只在 debt 里说；口径是「不承诺」不是「已实现」。
- 若补实现超预算：优先 A73 + 声明类 + A54；未完成项如实留债。

## 10. 结论归宿（收口时填写）

- 契约：spec §2.7 与 §2.7.1、spec-history v0.51。
- 债项：debt A39、A40、A41、A54、A73、A77、A78、A79、A80、A81、C48 处置改写。
- 删除本文件时在提交信息声明上述归宿。
