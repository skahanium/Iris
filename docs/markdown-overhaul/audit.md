---
kind: transient
owner: skahanium
review_when: Markdown 体系系统整治收口、结论全部迁入 spec/decisions/debt 并验证通过后删除
---

# Markdown 语法与排版体系深度审计报告

本文回答：Iris 当前 Markdown 解析、排版、编辑交互与导出全链路存在哪些实证问题及其精确根因。
本文不回答：系统整治的修复设计与施工计划（见 [plan.md](plan.md)）；既有契约条款（见 [spec.md](../spec.md)）。

## 1. 审计范围与方法

**结论**：现有双侧语料与门禁全绿，但真实中文文档高频场景存在 23 项未覆盖缺陷（含 3 项 P0 级数据/导出损坏）。

- **基线**：v0.14.0（`HEAD edd13d2`）；`syntax_corpus`（5/5）与 `irCorpus.test.ts`（2/2）均绿。
- **前端实证**：使用真实 `@codemirror/state` / `@codemirror/view` / `@lezer/markdown` 与仓库编辑器模块执行 vitest + jsdom 探针。
- **后端与导出实证**：以 136 组 Markdown 样本对拍 Rust `comrak` IR 与前端 Lezer IR，并以随包 Pandoc 3.14 及 SQLite FTS5 trigram 实测输出。

## 2. 触发事件：两项直观排版异常的根因

**结论**：《国有企业管理人员处分条例》的「删后回车间距突增」与「跨选时间距再次弹开」，直接暴露了单换行模型与 0 高折叠空行的叠加冲突。

1. **为什么删除再回车后，第二十条与第二十一条间距加大？**
   - 外部 Markdown 原文在条款之间使用**单个 `\n`**（软换行），CommonMark 把整段连续单换行解析为**同一个 `Paragraph`**。
   - 排版层仅给 `Paragraph` 末行挂 `.cm-ink-para-end`（`padding-bottom: 0.75em`，`src/editor/typography.ts:149-150`、`src/editor/editor.css:585-587`），段内行之间无段距。
   - 在第二十一条行首按 Backspace 合并行后，再按 Enter 触发 `insertBlockBreak`（`src/editor/blockIdCommands.ts:151-170`），强行写入 **`\n\n`（空行块分隔）**，把单段拆成两个独立 `Paragraph`。
   - 新空行被 `.cm-ink-block-gap` 折成 0 高，前一段末行获得 `0.75em` 段距，视觉净增 `0.75em`。
2. **为什么鼠标跨选两条时，间距会在选中期间进一步加大？**
   - `isBlockGapLine`（`src/editor/typography.ts:107-112`）规定：只要任意选区触碰该空行，就撤掉 `.cm-ink-block-gap` 的 `height: 0` 折叠。
   - 跨选期间，空行瞬间恢复整行高 `1.8em`，叠加前段 `0.75em` 段距，间距骤涨至 `2.55em`，导致正文向下剧烈跳动。
   - 同时跨选触碰 `**第二十条**` 等节点，`markerHide.ts:501-505` 无差别展开所有 `**` 源码标记，引发二次折行重排。

## 3. 四大结构性病灶

**结论**：所有单点 bug 都源于四层架构错位，修补单点无法根治。

1. **行编辑器硬套块编辑器外观**：CM6 逐行渲染，但用 CSS 0 高隐藏真实 `\n\n` 空行；跨选触碰即现原形，导致「手风琴式跳动」与非段落块底部粘连。
2. **中文写作习惯与英文 CommonMark 冲突**：软换行变空格、裸 URL 不认中文标点、不认全角空格 `U+3000`，导致编辑、检索、快照、导出四侧行为割裂。
3. **三套解析器各自为战**：同一文档流经前端 Lezer（还并行两棵树）、后端 Rust `comrak`、导出 `Pandoc 3.14`。注册表仅登记 ID 元数据，门禁只锁 parse 入口不锁 `.tree` 消费。
4. **自生成语料造成盲区**：语料由内核自生成且几乎零覆盖中文真实形态，导致双侧同时出错或边缘漂移无法被门禁拦截。

## 4. 全栈问题清单（23 项）

### 4.1 A 级 · 数据静默损坏 / 导出内容销毁（P0，3 项）

| 编号 | 问题摘要 | 代码定位 | 实测后果 |
|---|---|---|---|
| M-01 | 独占段落的自动链接被 Rust 误判为 `embed` | `crates/iris-core/src/parser.rs:443-490`、`crates/iris-core/src/export/filter.rs:415-445` | 单独一行的 `https://…` / `www.…` / `a@b.com` / `<url>` 导出后全部变成 `〔缺失嵌入：…〕`，原链接销毁 |
| M-02 | 裸 URL 后接中文标点，三侧边界全部打架 | `crates/iris-core/src/parser.rs:765-784`、`crates/iris-core/src/export/filter.rs:897-921`、`crates/iris-core/src/export/mod.rs:45` | `见 www.example.com。后面` 导出被重写为 `[www.example.com。后面](<http://www.example.com。后面>)`，中文正文被写进 URL；`https://…，后面` 三侧截断各异 |
| M-03 | 行首 Backspace 静默删光全角空格 / NBSP 正文行 | `src/editor/blockIdCommands.ts:191-193` | `甲\n　　\n乙丙` 第 3 行首按 Backspace 直接变 `甲乙丙`；`.trim() === ""` 吃掉 `U+3000` / `NBSP`，且越界删掉段内软换行 |

### 4.2 B 级 · 换行、块分隔与跨选排版体验割裂（P1，5 项）

| 编号 | 问题摘要 | 代码定位 | 实测后果 |
|---|---|---|---|
| M-04 | 外部单换行文档与 Iris 新敲段落间距分裂 | `src/editor/blockIdCommands.ts:151-170`、`src/editor/typography.ts:149-150` | 外部文档单 `\n` 紧排，Iris 内 Enter 写 `\n\n` 带 `0.75em` 段距；同一文档越编越花，缺规范化整理手段 |
| M-05 | 跨段拖选时折叠空行弹开，页面剧烈跳动 | `src/editor/typography.ts:107-112`、`src/editor/blockGapCaret.ts:72` | 拖选每越过一个段落空行，正文下跳 `1.8em`，选区终点漂移 |
| M-06 | 跨选期间沿途所有 Markdown 标记无差别炸开重排 | `src/editor/markerHide.ts:501-505`、`src/editor/typography.ts:213-218` | 复制拖选时 `**` / `*` / 链接路径 / 列表左缩进瞬间展开，行宽剧变、文本疯狂折行 |
| M-07 | 软换行在编辑 / 检索 / 快照 / 导出四侧割裂 | `crates/iris-core/src/index/mod.rs:586-592`、`crates/iris-core/src/resolver.rs:357-394`、`crates/iris-core/src/export/mod.rs:45` | `第一行中文\n第二行中文`：编辑换行；FTS5 trigram 搜不到跨行词；快照塞 ASCII 空格；Pandoc 导出糊成一段并塞空格；外部单换行全文塌成 1 个巨型块 |
| M-08 | 顶层空行折叠为 0 高后，非段落块全丢底部呼吸距 | `src/editor/typography.ts:41-52`、`src/editor/editor.css:564-783` | H4–H6、代码块、引用块、列表末项无块底距，与下段死贴；反之引用内与松散列表内空行不折叠，段距飙至 `2.55em` |

### 4.3 C 级 · 编辑器键盘与渲染硬缺陷（P1–P2，9 项）

| 编号 | 级别 | 问题摘要 | 代码定位 | 实测复现与根因 |
|---|---|---|---|---|
| M-09 | P1 | Backspace 块合并多处失灵与反直觉 | `src/editor/blockIdCommands.ts:185-202` | ① 单字符段（`甲\n\n乙`）因 `line.from + 1` 越界不合并；② 连续多空行一次全吞并拼行；③ 标题/引用/代码后按一次 Backspace 不合并 |
| M-10 | P1 | 段首按 Tab 只缩进首行 | `src/editor/listIndent.ts:255-270` | 光标在段首（offset 0）按 Tab 仅首行加 `　　`；`blockAt` 用 `resolveInner(pos, -1)` 排除了 `Paragraph.from` |
| M-11 | P1 | 引用/列表容器内排版丢失；多行 Setext 续行丢类 | `src/editor/typography.ts:128-160` | `> # 标题` / `- # 标题` / `> - a` 首行 / 引用段落均丢类（行首只命中标记）；Setext 条件 `lineFrom > node.from` 跳过全部正文续行 |
| M-12 | P1 | 围栏正则误伤内容行；引用内围栏完全不折叠不渲染 | `src/editor/typography.ts:27,171-179`、`src/editor/markerHide.ts:60,429-440`、`src/editor/longform.ts:82-135` | 四反引号内 ` ``` ` 与正文 ` ```js ` 丢代码背景与边框；`> ```js` 不折叠、残留 `> `，`> ```mermaid` 扫描不到 |
| M-13 | P1 | 富文本与图片粘贴契约零实现 | `src/editor/DocEditor.tsx:578-649`、`src/editor/copy.ts:1-16` | 全 `src/` 无 paste 事件处理；[spec.md](../spec.md) §3.1 承诺的富文本转 Markdown 与图片落盘 `assets/` 尚未落地 |
| M-14 | P2 | 空 ATX 标题（`###`）变不可编辑「幽灵行」 | `src/editor/markerHide.ts:339-348,501-505` | 标记隐身且设 atomic，严格 overlap 无正文可落脚，键盘左右键永无法进入 |
| M-15 | P2 | 链接 label 的行内代码含 `]` 时后半文字消失 | `src/editor/linkDisplay.ts:234-251` | 链接文字含行内代码 `]`（目标 `target.md`）时只显示 `a `；`labelEnd` 找闭合 `]` 未跳过 code span |
| M-16 | P2 | Setext 重复 replace；块公式源码受 Markdown 干扰；生产未开多光标 | `src/editor/markerHide.ts:449-453,481-483`、`src/editor/typography.ts:115-222`、`src/editor/DocEditor.tsx:578-649` | Setext 下划线同时落 fold 与 HeaderMark；编辑 `$$…$$` 时反引号隐身且套段缩进；`allowMultipleSelections` 仅测试开启 |
| M-17 | P2 | 任务列表复选框只读不可点 | `src/editor/markerHide.ts:153-178` | 点击 `☐`/`☑` 无反应，改动必须切源码模式手敲 |

### 4.4 D 级 · 双侧漂移、导出分歧与架构门禁盲区（P1，6 项）

| 编号 | 问题摘要 | 代码定位 | 实测后果 |
|---|---|---|---|
| M-18 | 单波浪线 `~x~` 后端违反契约、双侧分裂 | `crates/iris-core/src/parser.rs:768` | [spec.md](../spec.md) §2.7.1 规定只认 `~~x~~`，但 comrak 把 `~**加粗**~` 判成删除线，前端不认 |
| M-19 | `IdPlacement::Inline` 为不可达死分支 | `crates/iris-core/src/syntax/build.rs:103-120`、`src/editor/ir.ts:963-973`、`crates/iris-core/tests/syntax_shadow.rs:127-135` | `starts_with('^')` 对行内 ID 恒为 true，所有块 ID 全标 `trailer`，测试用同逻辑自证 |
| M-20 | 多处边缘语法前后端分叉 | `src/editor/ir.ts:284-296,468-476`、`src/editor/blockScan.ts`、`crates/iris-core/src/parser.rs` | ① `...` 闭合 frontmatter 前端泄漏段落进 mask；② 引用内表格列对齐多算 1 列；③ 未引用脚注前端仍出 IR；④ 尖括号 `<url>` 去括号口径不一；⑤ 列表内 Setext 前端多 1 个 `soft_break`；⑥ 列表项末行 `^id` 不一致（A82） |
| M-21 | Pandoc 列表打断与编辑器/内核冲突 | `crates/iris-core/src/export/mod.rs:45` | `+lists_without_preceding_blankline` 使 `段落\n2. 二` 在编辑器与内核是单段，导出变有序列表 |
| M-22 | I10 / I11 落空，四轨并行与双重解析 | `src/editor/DocEditor.tsx:629`、`src/editor/editorModel.ts:130-143`、`crates/xtask/src/boundaries.rs:283-310` | 前端每击键跑 CM6 增量树 + 全量 `editorModelField`；8 个生产文件直接读 `.tree`；`SyntaxModel`/Lezer/`DialectStructure`/`blockScan` 四轨并行 |
| M-23 | 语料自证盲区与门禁断层 | `tests/corpus/`、`src/editor/__tests__/irCorpus.test.ts`、`crates/iris-core/tests/syntax_filtered.rs` | allowlist 文件缺失；md 对拍忽略 `diagnostics`；无中文标点/全角空格/单换行/独占 URL/单波浪线样本；导出门禁只测 filter 不测 Pandoc 输出 |

## 5. 后续归宿

本报告的全部结论已转化为产品决策与分阶段改造方案，见 [plan.md](plan.md)。
