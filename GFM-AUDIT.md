# Iris Markdown 语法 vs GFM 符合度审查

> **文档性质**：一次性审查记录（**不是活契约**）。按用户要求放在仓库根目录；`docs/` 下只放活契约与当前阶段记录（见 `docs/README.md` 维护规则 1 / 8 / 9）。
> **审查基线**：`main` @ `dd6656d`，版本 v0.11.23。
> **改动声明**：本次审查**零代码改动**。工作树中 `docs/debt.md` 的未提交改动在审查开始前就存在，与本次无关。
> **落地方式**：结论若被采纳，必须按 `docs/README.md` 维护规则迁入 `docs/spec.md`（§6 登记）、`docs/decisions.md`（ADR）、`docs/debt.md`（编号），届时本文件按规则 8 删除。根目录新增 `.md` 不在 `scripts/check-doc-links.sh` 的扫描面（该脚本只扫 `docs/**` 与根 `README.md` / `AGENTS.md`），不破坏任何门禁。

---

## 0. 摘要

立项时的要求是：**Iris 方言是 GFM 的超集，GFM 标准要全部实现，出现矛盾另行讨论**。

审查结论：**当前不满足这个定位**。实际状态是：

- **GFM 大部分已实现**，但有 **12 处缺口**（其中 5 处会造成错误渲染或内容丢失）；
- Iris 自有方言里有 **10 项改变了 GFM 语义**（GFM 会渲染出来的文本在 Iris 里消失或变样），严格说不是超集；
- **导出侧根本不是 GFM 口径**——用的是 Pandoc 的 `markdown` reader，与 GFM 有 8 项行为相反，其中一项（上下标）直接违反 Iris 自己的契约；
- **符合度无人看守**：全仓没有任何 GFM / CommonMark 官方 spec 套件对拍，导出黄金样例不含列表、任务列表、删除线、自动链接等构造，28 步门禁里没有一步检查 Markdown 语法正确性。

另有 4 件事需要用户拍板（见 §6）。

---

## 1. 前因：为什么发起这次审查

1. **立项要求**：Iris 的方言（交叉引用、题注、callout、脚注、公式、块 ID、wikilink、合并表格等）不属于 GFM，但定位是「GFM 的超集 + GFM 标准全部实现」。
2. **触发点**：上一轮定位并修复了两个编辑器缺陷——
   - 在段落开头加列表标记后，**光标只要还留在该列表项内，列表样式就不生效**（根因：显隐判据的作用域是整个 `ListItem` 节点，见 `src/editor/markerHide.ts:370` 与 `src/editor/typography.ts:159-163`）；
   - **回车一次多出一个空行**（根因：Enter 按 spec 写入「块分隔 = 恰好一个空行」，而渲染层没有任何折叠空行的规则）。
   这两个缺陷共同暴露了一个更大的问题：**编辑器呈现层与 GFM 渲染口径之间存在系统性差距**，不只是两处 bug。
3. **由此扩展为全量审查**：把「设计 → 内核 → 编辑器 → 导出 → 验证」五条线对 GFM 逐项过一遍，回答「差多少、差在哪、哪些是缺口、哪些是矛盾」。

---

## 2. 判定基线

### 2.1 GFM 是什么

GFM = CommonMark 核心 + 5 个扩展：**表格**、**任务列表**、**删除线**、**自动链接字面量**、**禁用原始 HTML（tagfilter）**。GFM spec 冻结在 `0.29-gfm`。

### 2.2 三端实际配置

| 端 | 实际配置 | 证据 |
|---|---|---|
| 内核（Rust） | comrak **1.2.0**（`default-features = false, features = ["bon"]`）；开 `table` / `strikethrough` / `autolink` / `tasklist` / `footnotes` / `math_dollars` / `math_dollars_block`；显式关 `superscript` | `crates/iris-core/Cargo.toml:23`；`crates/iris-core/src/parser.rs:674-692` |
| 编辑器（TS） | `@lezer/markdown` **1.8.1**；唯一 grammar = `baseParser.configure([GFM])`，而 `GFM = [Table, TaskList, Strikethrough, Autolink]` | `src/editor/markdownParser.ts:14-17`；lezer `dist/index.js:2313` |
| 导出 | Pandoc **3.14**（随包），**`-f markdown`（Pandoc 自有方言），不是 `-f gfm`** | `crates/iris-core/src/export/mod.rs:170-171, 181-182`；`deps/pandoc/pandoc-3.14-arm64/bin/pandoc` |

comrak 自述「Compliant with CommonMark 0.31.2」，并明写「We remain executably compatible with [GFM] as it stands at 0.29-gfm」——**内核的 CommonMark 基线比 GFM 的基线更新**，这一点本身是好事，但要意识到两侧不是同一版。

### 2.3 spec 的承诺与「超集」的差距

- `docs/spec.md` 全文**没有「超集」声明**（唯一一处「超集」在 `spec.md:336`，讲搜索的子串/子序列，与方言无关）。
- 最接近的表述是 `docs/spec.md:229`：「磁盘形态即 CommonMark / GFM 原文，**退化形态一律为 CommonMark 原样可读**（Iris 不改写磁盘）」。
- 这是**退化可读**承诺，不是**渲染不变**承诺。§4.4 那 10 项冲突正是被这条 weaker 的承诺放行的。
- 唯一近似「超集」的等价表述在非契约文档里：`docs/glossary.md:44`「方言 / dialect：Iris 在 GFM 之上的扩展语法集合」。

---

## 3. 方法与证据等级

- **只读**：全程 read / grep / glob + 只读 bash；未运行任何会写文件的命令（gates、vitest、cargo test、visual-regression 都没跑）。
- **实测工具**（脚本都在 `/tmp/iris-probe/`，仓库零写入）：
  - lezer：仓库 `node_modules` 的 `@lezer/markdown` 1.8.1，打印语法树；
  - comrak：`~/.cargo` 中与 `Cargo.toml` 同版本的 1.2.0，临时 crate `--offline` 编译，打印 AST；
  - Pandoc：仓库自带 `deps/pandoc/pandoc-3.14-arm64/bin/pandoc`，`-f markdown` 与 `-f gfm` 同输入对比。
- **证据等级**：
  - **A = 实跑验证**（本文件 §7 附录有输出摘录）；
  - **B = 代码行号**（读了源码，未实跑）；
  - **C = 依赖库文档**（如 lezer README、comrak README）。
- **未能核实的项**：原计划联网核对 GFM spec 原文（单波浪线删除线、表格多余单元格两条），但搜索接口返回 401 不可用。这两条目前依据的是 comrak 实现（它自述与 0.29-gfm 可执行兼容）与我对 spec 的记忆，**建议后续换渠道再核一次**。

---

## 4. 发现

### 4.1 P0 —— GFM 未实现，且会造成错误渲染或内容丢失

#### P0-1 导出 reader 不是 GFM（8 项行为与 GFM 相反）

`crates/iris-core/src/export/mod.rs:170-171, 181-182` 用 `-f markdown`。同一段输入用随包 Pandoc 3.14 实测：

| 输入 | `-f markdown`（现状） | `-f gfm`（GFM 口径） |
|---|---|---|
| `a ~x~ b` | `#sub[x]` **下标** | 字面 `\~x\~` |
| `^y^` | `#super[y]` **上标** | 字面 |
| 裸 `https://example.com` | 纯文本 | `#link(...)` |
| `text` ⏎ `- item` | 不切块，输出 `text - item` | 段落 + 列表 |
| `text` ⏎ `> quote` | 不切块 | 段落 + 引用 |
| `> outer` ⏎ `> > nested` | 单层引用 + 字面 `\> nested` | 嵌套引用 |
| 围栏 ```` ```rust info ```` | **整块退化成行内 code** | 代码块 |
| 围栏 `~~~rust info` | 被下标吃掉：`#sub[]\~rust info line1 #sub[]\~` | 代码块 |

此外 `-f markdown` 默认开启 smart 标点（`...` → `…`）、implicit figures（独占段落的图片自动包 `#figure`）、并把漏网的 `[@x]` 当 Pandoc citation。

**其中下标/上标直接违反 Iris 自己的契约**：`docs/spec.md:256`「Iris 方言不含上标 / 下标 / emoji 短码」，内核 `parser.rs:683` 还专门关掉了 superscript——结果导出凭空造出来了。这是「实现与契约冲突」，按 AGENTS 铁律即缺陷。

#### P0-2 未定义的引用式链接被渲染成假链接

- lezer 官方 README 明写：*it doesn't validate link references, so it'll parse `[a][b]` and similar as a link, even if no `[b]` reference is declared*（证据等级 C）。
- 实测（证据等级 A）：`[foo]`、`[foo][bar]`、`![alt][ref]` 在**无任何定义**时都产出 `Link` / `Image` 节点；comrak 侧同一输入是纯 `Text`。
- `src/editor/linkDisplay.ts:219-321` 对 `Link` 节点无条件隐藏方括号、给文字打 `cm-link-text`（朱砂下划线 + `role="link"`）。

后果：**GFM 会显示为字面文本的 `[foo]`，在 Iris 编辑器里被画成链接**；同时与内核分叉。

#### P0-3 表格列对齐全链路缺失，且组件编辑会改写磁盘语义

- `src/editor` 与 `crates/iris-core/src/parser.rs` 全仓 grep `align` **零命中**（证据等级 A）。
- `src/editor/tableGrid.ts:65-71` 用 `Math.max(各行单元格数)` 补齐列数；`toGfm`（`:371-384`）恒写 `---`。
- GFM 规则是「列数由表头决定，多余单元格忽略」：comrak 实测截断（`parsed_cells = min(alignments.len(), this_row.cells.len())`），lezer 保留全部 `TableCell`。

后果：任何一次组件内编辑都会**丢掉对齐**、并把多余单元格变成真列。`docs/debt.md` C29 已登记，但它是**唯一一处「Iris 改写磁盘破坏 GFM 语义」**的项。

#### P0-4 链接引用定义裸露、引用式链接不可解析

- lezer 有 `LinkReference` 节点，但全仓只有 `src/editor/blockIds.ts:203` 拿它判脚注 trailer，**没有任何呈现层**。
- GFM 渲染时 `[foo]: /url` 整行不出现；Iris 编辑器原样显示。
- 引用式链接拿不到目标（`Link` 节点里没有 `URL` 子节点），悬停卡与跳转全无。
- spec §2.7.1 的构造清单里**没有「链接引用定义 / 引用式链接」这一行**（`docs/spec.md:244` 的链接行只写 `[t](u)`）。

#### P0-5 表格后紧跟 `---`：编辑器与内核结构不同

实测（证据等级 A）：

```
| a | b |
|---|---|
| 1 | 2 |
---
```

- lezer → `SetextHeading2[0,33]`（整块变成标题）
- comrak → `Table[1:1-3:9]` + `ThematicBreak[4:1-4:3]`

编辑器会把那行 `---` 当 Setext 下划线**整行折叠**（`src/editor/markerHide.ts:441-446`），视觉上分割线直接消失；`blockIds` 还会把它算作文本块，与内核（`parser.rs:894` 按 Table 处理）不一致。

### 4.2 P1 —— GFM 有、Iris 弱化或两侧分叉

| # | 缺口 | 证据 | 等级 |
|---|---|---|---|
| 6 | **自动链接只有着色、无链接语义**：裸 URL 产 `URL` 节点（不是 `Link`），`linkDisplay` 只认 `Link` / `Image`，裸 URL 与 `<url>` 都只染 `cm-ink-url`，不可点击、无悬停卡、无 `role=link` | `src/editor/linkDisplay.ts:219`；`src/editor/typography.ts:246`；`src/editor/editor.css:743-746` | A |
| 7 | **tagfilter 零实现**：comrak 1.2.0 源码里根本没有这个选项（grep 零命中）；编辑器不渲染 DOM 所以呈现层空转；导出侧无契约 | `parser.rs:674-692`；全仓零命中 | A |
| 8 | **单波浪线 `~x~`**：comrak 判 `Strikethrough`（GFM 允许 1–2 个波浪线），lezer 只认 `~~` | 两侧实测 | A |
| 9 | **`_www.a.com`**：comrak 产 `Link`（GFM 允许 `*_~([` 前缀，comrak 的 `WWW_DELIMS` 为 `*_~([`），lezer 因 `\w` 含下划线而不认 | 两侧实测 | A |
| 10 | **表格多余单元格**：编辑器补齐、GFM 截断 | `tableGrid.ts:65-71` | A |
| 11 | **有序列表起始序号内核丢弃**（`NodeList` 整块不读，debt C30）；**引用块 / 列表内的表格编辑器无组件** | `parser.rs:903`；`src/editor/dialect.ts:1201` | B |
| 12 | **实体判据编辑器比 comrak 宽**：`&notanentity;` 被包成 `Entity` widget，comrak 视为字面文本 | lezer `dist/index.js:1412` | A |

### 4.3 P2 —— 验证缺口（符合度无人看守）

- **没有任何 GFM / CommonMark 官方 spec 套件对拍**：全仓搜 `spec.txt` / `commonmark-spec` / `gfm-spec` / `cmark` / `conformance` 零命中（证据等级 A）。
- `tests/corpus/*.expected.json` 由 `IRIS_UPDATE_CORPUS=1 cargo test` **从被测内核自己生成**（`crates/iris-core/tests/corpus.rs:183-202`）——是自洽 golden，不是外部 oracle。
- 双侧对拍（Rust ↔ TS）**零覆盖 12 类**：删除线、任务列表、自动链接、表格列对齐、实体、硬换行、链接引用定义、原始 HTML、代码块 info string、引用块嵌套、有序列表起始序号、缩进代码块。
- 导出黄金样例 `tests/golden/m3-export/fixture.md` **零列表行**（debt C32）、零任务列表、零删除线、零自动链接、零实体、零硬换行、零链接引用定义、零多词 info string、零嵌套引用——§4.1 P0-1 的八项一条都测不出来。
- `scripts/gates.sh` 28 步里**没有任何一步检查 Markdown 语法正确性或双侧一致性**；`scripts/lib/` 也没有相关脚本。

### 4.4 与 GFM 语义冲突的 Iris 方言（「超集」定位的真正问题）

| 扩展 | GFM 会渲染成 | Iris 行为 | 磁盘是否改写 | 判定 |
|---|---|---|---|---|
| 独立 `^id` trailer 行 | 一个含字面 `^id` 的段落 | 整行从 blocks 移除、不进全文索引 | 否 | **吃文本** |
| 行尾 `^id` | 字面文本 | 徽记、光标不可进入 | 否 | 呈现层冲突 |
| callout `> [!note]` | 引用块 + 字面 `[!note]` | 卡片，吞掉 `[!type]`（导出改写为 fenced div） | 否 | **吃文本** |
| 图题注 `![alt](src){#fig:id}` | 图片 + 字面文本 | 整段替换为图 + 题注 widget | 否 | **吃文本** |
| 表题注 `Table: … {#tbl:id}` | 普通段落 | 整行替换为题注样式 | 否 | **吃文本** |
| 交叉引用 `[@fig:id]` | 字面文本 | 替换为「图 N / 表 N / N.N 节」 | 否 | **吃文本** |
| 公式 `$…$` / `$$…$$` | 字面文本 | KaTeX；**公式内的链接与交叉引用不再被解析**（comrak 数学是叶子节点） | 否 | **吃文本** |
| 独占段落链接 + `{.embed}` | 普通链接 | 整行替换为嵌入卡片 | 否 | **吃文本** |
| frontmatter | 分割线 / Setext 下划线 + YAML 全文 | 折叠为徽记、导出剥离 | 否 | **吃文本** |
| 脚注 `[^1]` / `[^1]:` | **链接引用定义 + 引用式链接** | 脚注（页边注 / 悬停） | 否 | **语义撞车** |
| HTML 合并表格 | 照常渲染 `<caption>` / 内嵌标签 / 属性 | 子集外**拒绝改写**、导出显式 `EXPORT_FAILED` | 否 | 能力收窄 |

真正会**改写磁盘**的只有三处：

1. 表格组件重写（对齐丢失、列数归一）—— `src/editor/tableGrid.ts:371-384`；
2. 未闭合 `[[` 在保存前剥离 —— `src/editor/linkCompletion.ts`；
3. 行首块标记后的全角空格转半角（输入辅助，spec 声明「不是方言扩展」）—— `src/editor/markerSpace.ts`。

**纯超集（GFM 渲染不变）**：属性块 `{#sec:id}` / `{-}`（只识别不改文本）、`[[wikilink]]`（当前不识别，1.x 才落地）、HTML 注释徽记、任务列表只读复选框、硬换行与转义符保持可见。

---

## 5. 评审结论

### 5.1 总评

**当前实现不是「GFM 全量 + Iris 超集」，而是「GFM 大部分 + 12 处缺口 + 10 项语义冲突 + 导出侧非 GFM 口径」。**

按「立项要求」逐条对照：

| 立项要求 | 现状 | 结论 |
|---|---|---|
| GFM 标准全部实现 | 块级基本齐（分割线与链接引用定义在内核不入块）；行内缺引用式链接呈现；GFM 5 扩展中表格对齐与 tagfilter 未实现，自动链接只有着色 | **未达成** |
| Iris 方言是 GFM 超集 | 10 项方言改变 GFM 渲染结果（其中 8 项「吃掉」GFM 会渲染的文本）；1 项（表格组件）会改写磁盘 | **未达成**（是「磁盘兼容 + 退化可读」，不是严格超集） |
| 出现矛盾另行讨论 | 已盘点出 4 件需拍板的事（§6） | **待用户决策** |

### 5.2 分层结论

- **设计层**：`docs/spec.md` 从未声明「超集」，只承诺「退化可读」，因此 10 项冲突在契约上「合法」，但与立项定位不符；§2.7.1 构造清单缺 6 类（tagfilter、链接引用定义 / 引用式链接、行内 HTML、软换行、表格列对齐、引用式图片）。
- **内核层**：块边界层面基本遵循 CommonMark + GFM 的表格 / 任务列表 / 删除线 / 自动链接；但结构信息（列表类型与起始序号、任务勾选、表格对齐、代码 info string、HTML 块类型、全部行内节点）**一律不暴露**，只保留原文切片；分割线与链接引用定义**完全不入块、不进索引**。
- **编辑器层**：不读语法树的自研扫描（`dialect.ts` / `longform.ts` / `tableGrid.ts` / `blockIds.ts`）是漂移源；最严重的是**不校验引用定义**（lezer 的已知限制被 Iris 放大成假链接）与**表格对齐零实现 + 改写磁盘**。
- **导出层**：**最严重的一层**。`-f markdown` 与 GFM 有 8 项行为相反，其中上下标直接违反 Iris 契约；黄金样例对这些缺口零检出力。
- **验证层**：符合度没有外部 oracle，只有手写语料与自生成 golden；28 步门禁无 Markdown 相关检查。

### 5.3 风险分级

| 级别 | 事项 | 后果 |
|---|---|---|
| **丢内容 / 改磁盘** | P0-1 导出 reader；P0-3 表格组件重写；trailer `^id` 整行不入块 | 导出产物与源码语义不一致；编辑表格静默改变 GFM 结构 |
| **错误渲染** | P0-2 假链接；P0-5 表格后 `---` 被吞；P1-8/9 单波浪线与 `_www.` 两侧分叉 | 用户看到的内容与 GFM / 内核不同 |
| **呈现降级** | P1-6 自动链接只着色；P1-7 tagfilter 空转；P1-12 实体判据 | 不丢数据，但与 GFM 渲染结果不同 |
| **验证盲区** | 无 spec 套件；golden 与双侧对拍覆盖缺口；门禁无相关步骤 | 以上问题不会被任何门禁发现 |

### 5.4 与上一轮两个缺陷的关系

上一轮的「列表样式不生效」与「回车多出空行」属于同一类问题：**编辑器呈现层与 GFM 渲染口径之间没有系统性对齐**。本审查把这类问题从「两处 bug」扩展成了完整清单——P0-2 / P0-4 / P0-5 / P1-6 / P1-8 / P1-9 / P1-10 / P1-12 都是同一族。

### 5.5 与既有债务的对应

| 既有编号 | 状态 |
|---|---|
| `docs/debt.md` C29（表格列对齐） | 仍然成立，且本审查确认它是**唯一改写磁盘**的项，建议提级 |
| C30（内核丢弃有序列表信息） | 仍然成立 |
| C31（列表项块身份两侧未对拍） | 仍然成立 |
| C32（导出黄金样例不含列表） | 仍然成立，且范围比原登记更大（还有任务列表、删除线、自动链接、实体、硬换行、引用定义、info string、嵌套引用） |
| A39 / A40 / A41（math 与行内代码边界分叉） | 仍然成立 |
| —— | **新增待登记**：P0-1 导出 reader 口径、P0-2 引用式链接假链接、P0-4 链接引用定义无呈现、P0-5 表格后 `---` 分叉、P1-7 tagfilter 空白、P1-8/9/12 两侧分叉、验证层无外部 oracle |

---

## 6. 需要用户拍板的事项

### 决策 1：「超集」的判定标准

- **背景**：现在 spec 只承诺「磁盘不变 + 退化可读」（`docs/spec.md:229`），这放行了 §4.4 的 10 项冲突；立项定位是「GFM 超集」。
- **选项**：
  - **A. 严格超集**：磁盘不变 **且** GFM 渲染不变。代价：trailer `^id`、callout `[!type]`、题注属性块、交叉引用、公式、embed、frontmatter 这 8 项「吃文本」的呈现必须改（或改为不隐藏原文），其中脚注 `[^1]` 与 GFM 链接引用定义的撞车最硬。
  - **B. 维持现状口径**：磁盘不变 + 退化可读，冲突项保留，但把口径写进 spec 并明确「Iris 渲染不等于 GFM 渲染」。
  - **C. 折中**：只把「会改写磁盘」的项（表格组件）收敛到 GFM 口径，呈现层冲突保留并登记为债务。
- **影响**：决定 §4.4 是否要动，也决定 §5.5 新增债务的优先级。

### 决策 2：导出 reader 是否切 `-f gfm`

- **背景**：`-f markdown` 与 GFM 有 8 项行为相反（§4.1 P0-1），其中上下标直接违反 Iris 契约。
- **切过去的收益**：一次性修掉下标/上标、裸 URL、列表与引用打断段落、嵌套引用、多词 info string、smart 标点六项。
- **切过去的连带影响**（已用随包 Pandoc 实测 `--list-extensions=gfm`）：
  - `+emoji`：gfm reader 会打开 emoji 短码，而 Iris 契约明确**不含** emoji（`docs/spec.md:256`）——**新冲突**；
  - `-implicit_figures`：独占段落图片不再自动包 `#figure`，图题注产物形态会变，`tests/golden/m3-export/expected/*` 需要重拍；
  - `+alerts`：GitHub alerts 会生效，与 Iris 自己的 callout 处理叠加；
  - `+tex_math_dollars` / `+tex_math_gfm`：公式口径变化，需与内核 comrak `math_dollars` 对拍；
  - `+yaml_metadata_block`、`+raw_html`、`+task_lists`、`+strikeout`、`+pipe_tables`、`+footnotes`、`+autolink_bare_uris`：与现状一致或更接近 GFM。
- **选项**：A 直接切 `-f gfm` 并逐项处理连带影响；B 保留 `markdown` 但显式关闭 `subscript` / `superscript` / `smart` / `implicit_figures` 并补 `autolink_bare_uris`；C 暂不动，只登记债务。

### 决策 3：编辑器如何处理「lezer 不校验引用定义」

- **背景**：P0-2 / P0-4 是同一个根因——lezer 不查定义表，Iris 又无条件把 `Link` 节点当链接渲染。
- **选项**：
  - A. 编辑器自建引用定义表（扫 `LinkReference` 节点），只对能解析出目标的引用式链接做链接呈现；
  - B. 对没有 `URL` 子节点的 `Link` 节点不做链接呈现（至少不再把 `[foo]` 画成假链接）；
  - C. 维持现状，登记债务。
- **影响**：A 最彻底但要动 `linkDisplay` / `linkHover` / `tableCellInline` 三处；B 最小改动、立刻消除假链接。

### 决策 4：是否把 GFM spec 套件引入门禁

- **背景**：§4.3——符合度目前没有外部 oracle，28 步门禁无 Markdown 相关检查，导出黄金样例对 P0-1 零检出力。
- **选项**：
  - A. 引入 GFM / CommonMark 官方 spec 套件（内核侧跑 comrak 对拍，编辑器侧跑 lezer 对拍），挂在 behavior 层；
  - B. 只扩充现有手写语料与 golden fixture（补列表、任务列表、删除线、自动链接、实体、硬换行、引用定义、info string、嵌套引用）；
  - C. 暂不动。
- **影响**：A 能持续守住「GFM 全量」这个定位；B 成本低但仍是自洽 golden。

---

## 7. 附录

### 7.1 实测记录（证据等级 A）

**lezer 1.8.1（编辑器 grammar）**

```
"[foo]"                          → Paragraph  Link[0,5]  LinkMark  LinkMark
"[foo][bar]"                     → Paragraph  Link[0,10]  LinkMark  LinkMark  LinkLabel
"[foo]: /url \"t\"\n\ntext [foo] here"
                                 → LinkReference[0,15] … Paragraph  Link[22,27]
"see www.example.com and https://x.y and a@b.com and <https://z>"
                                 → URL[4,19]  URL[24,35]  URL[40,47]  Autolink[52,63]
"| a | b |\n|---|---|\n| 1 | 2 |\n---"   → SetextHeading2[0,33]  HeaderMark[30,33]
"| a | b |\n|---|---|\n| 1 | 2 | 3 |"   → Table … TableRow … TableCell×3
"a ~x~ b"                        → Paragraph（无 Strikethrough）
"_www.a.com"                     → Paragraph（无 URL 节点）
"&notanentity;"                  → Paragraph  Entity[0,13]
"~~~c~~~"                        → FencedCode  CodeMark  CodeInfo
```

**comrak 1.2.0（内核，Iris 同款 options）**

```
"[foo] and [bar][baz]"           → Paragraph  Text("[foo] and [bar][baz]")
"[foo]: /url \"t\"\n\ntext [foo] here"
                                 → Paragraph[3:1-3:15]  Text  Link(url="/url")  Text
"_www.a.com … (www.x.com"        → Link(url="http://www.a.com") … Link(url="http://www.x.com")
"a ~x~ b and ^y^ c"              → Paragraph  Text  Strikethrough  Text("x")  Text(" b and ^y^ c")
"| a | b |\n|---|---|\n| 1 | 2 |\n---"   → Table[1:1-3:9] + ThematicBreak[4:1-4:3]
"| a | b |\n|---|---|\n| 1 | 2 | 3 |"   → Table（第三格被截断）
"| a | b |\n| :- | -: |\n| 1 | 2 |"    → Table(alignments=[Left, Right])
"5. five\n6. six"                → List(start=5, delim=Period, tight=true)
```

**Pandoc 3.14（随包），同一输入 `-f markdown` vs `-f gfm`**

```
markdown: a #sub[sub] b and #super[sup] c        gfm: a \~sub\~ b and ^sup^ c
markdown: see https:/\/example.com               gfm: see #link("https://example.com")
markdown: text - item                            gfm: text ⏎ - item
markdown: #quote[outer \> nested]                gfm: 嵌套 #quote
markdown: `rust info line1`（围栏退化）           gfm: ```rust 代码块
markdown: #sub[]\~rust info line1 #sub[]\~       gfm: ```rust 代码块
markdown: "quoted" -- … done（smart）             gfm: \"quoted\" -\- \.\.\. done
markdown: #figure(image(...), caption:[alt])     gfm: #box(image(...))
markdown: text @unknownkey more（citation）       gfm: text \[\@unknownkey\] more
```

### 7.2 证据索引

- 内核配置：`crates/iris-core/src/parser.rs:674-692`
- 内核丢弃：`parser.rs:903`（`NodeList` 不读）、`:909`（`TaskItem`）、`:910`（`ThematicBreak` 不产块）、`:892`（代码块 info string 不读）、`:893`（HTML 块类型不区分）、`:894`（表格对齐不读）、`:779`（块文本恒为原文、实体不解码）
- 编辑器 grammar：`src/editor/markdownParser.ts:14-17`；`src/editor/DocEditor.tsx:544`
- 引用式链接：`src/editor/linkDisplay.ts:219-321`；`src/editor/linkHover.ts:16-29`
- 表格：`src/editor/tableGrid.ts:65-71`（补齐列）、`:76-78`（分隔行只跳过第二行）、`:371-384`（`toGfm` 恒写 `---`）；`src/editor/tableViews.ts:683`
- Setext 折叠：`src/editor/markerHide.ts:441-446`
- 链接引用定义仅被 blockIds 使用：`src/editor/blockIds.ts:203-205`
- 自动链接着色：`src/editor/typography.ts:246`；`src/editor/editor.css:743-746`
- 导出 reader：`crates/iris-core/src/export/mod.rs:170-171, 181-182`
- spec：`docs/spec.md:229`（退化可读）、`:241`（列表）、`:242`（任务列表只读）、`:244`（链接）、`:246`（表格）、`:250`（自动链接）、`:251`（硬换行）、`:256`（不含上下标 / emoji）、`:315`（Enter 块分隔）、`:375`（段距）
- 债务：`docs/debt.md` C29 / C30 / C31 / C32 / A39 / A40 / A41
- 验证：`crates/iris-core/tests/corpus.rs:183-202`（expected 自生成）；`tests/golden/m3-export/fixture.md`；`scripts/gates.sh`

### 7.3 局限与未核实项

1. **GFM spec 原文未能联网核对**（搜索接口 401）。单波浪线删除线、表格多余单元格两条依据 comrak 实现与记忆，建议换渠道复核。
2. **编辑器自研扫描的若干结论为代码阅读所得**（证据等级 B），未逐条实跑：`dialect.ts` 的图片只认 `](`（`:514`）、引用块 / 列表内表格被跳过（`:1201`）、`tableCellInline` 只处理 `Link` / `Autolink`（`:167`）。
3. **未跑任何测试或门禁**：本次为只读审查，未执行 `pnpm test` / `cargo test` / `gates.sh`，因此不构成任何验收结论。
4. 导出侧结论基于随包 Pandoc 3.14 的 stdin/stdout 探针；Iris 的 `filter_markdown` 会在 Pandoc 之前改写部分 span（块 ID、交叉引用、callout、mermaid、HTML 合并表），**这些改写不改变 reader 方言**，故探针结论对最终产物成立，但未走完整导出管线验证。
