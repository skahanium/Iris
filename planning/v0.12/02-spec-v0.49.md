# 草案 · spec v0.49 修订（M5 · v0.12.0）

> 本文件是**修订指令 + 可粘贴文本**，不是契约。定稿后逐条应用到 `docs/spec.md`，并删除本文件。
> 依据：[ADR-0043](01-ADR-0043.md)（草案）。所有「插入 / 替换」均按当前 v0.48 的章节定位。

---

## A. 头部

第 3 行由：

```
> v0.48 · 2026-12-10 · 状态：冻结
```

改为：

```
> v0.49 · 2026-12-13 · 状态：冻结
```

---

## B. §1 不变量：在 I9 之后追加 5 行（表格内）

```
| I10 | 语法识别只有一处定义：构造集合、三形态与写盘策略登记在语法注册表；内核与编辑器从同一注册表派生识别分支，不得手写第二份 | 注册表完备性门禁（§2.7.2） |
| I11 | 呈现层只读语法模型：编辑器装饰层只消费 IR（含掩码），不得自行解析原文；迁移期例外按白名单登记且只减不增（v0.12.1 起为空） | `check-boundaries.sh` 白名单断言 + 代码审计 |
| I12 | 语料即契约：每个构造至少一条双侧语料与一条导出断言；新增/修改构造必须先更新语料 | 语料覆盖门禁（§2.7.2） |
| I13 | 语法层不写盘：识别不产生写入；任何改写 GFM 语义的写盘策略必须登记且 fail-closed | 注册表 `writes` 字段 + 写路径审计 |
| I14 | 呈现方言边界：方言只改变呈现，不改写磁盘语义；任何呈现替换必须可经光标或源码模式回退到原文，且不得把 GFM 可表达的结构改写掉 | 语料退化断言 + 写盘往返测试 |
```

并在表格后的说明列表追加一条：

```
- I6 的「三形态」自 v0.49 起由语法注册表逐项承载（§2.7.2）：构造表每行都有注册表主键，注册表与构造表集合必须相等。
```

---

## C. §2.6 视图与查询：在「查询块：正文恰好一个 `iris` 块……」条之后补一条

```
  - **`iris` 查询块的三形态（v0.49，[ADR-0043](decisions.md)）**：磁盘形态 = **顶层**围栏代码块，info string（trim 后）为 `iris`，围栏字符可为反引号或 `~`（GFM 合法形态），全文恰好一个；空块合法。CommonMark 退化 = 普通代码块（任何渲染器可原样读取）。Iris 渲染 = 视图打开时以查询结果替代正文、`iris` 块折叠为一行摘要并可展开源码，另有「编辑源码」逃生入口直通编辑器。导出 = 代码块（§2.8）。识别口径与注册表见 §2.7.2；本条的构造 id 为 `iris_query_block`；`type: view` 的 frontmatter 键集（`name / layout / folder / row_type`）为 `view_note`。
```

---

## D. §2.7 扩展方言：表头改造 + 新增 §2.7.2

### D1. 表头改造（**表整表加一列**）

当前表头：

```
| 语法 | 磁盘形态 | Iris 渲染 | 退化形态 | 导出映射（Typst / docx） |
```

改为：

```
| id | 语法 | 磁盘形态 | Iris 渲染 | 退化形态 | 导出映射（Typst / docx） |
```

每行首列补构造 id（`backtick` 包裹，注册表主键；下同）：

| 行（语法） | id |
|---|---|
| 块 ID | `block_id` |
| 块引用 | `block_ref` |
| 嵌入 | `embed` |
| 图题注 | `figure_caption` |
| 表题注 | `table_caption` |
| 交叉引用 | `crossref` |
| 章节编号 | `heading_attr`（`{#sec:id}` / `{-}` / `{-#sec:id}` 同属一条） |
| Callout | `callout` |
| 公式 | `math` |
| 绘图 | `mermaid` |
| 表格合并 | `html_table` |
| 脚注 | `footnote` |

> §2.7 开头那句「每个扩展必须同时具备三形态」后追加：
> `自 v0.49 起三形态与识别口径由语法注册表登记（§2.7.2），表中每行的 id 列即注册表主键；缺 id 的行不得新增。`

### D2. 新增 §2.7.2（放在 §2.7.1 之后、「§2.8 导出契约」之前）

```
### 2.7.2 语法注册表与语法模型（v0.49，ADR-0043）

- **单一来源**：构造集合、三形态（磁盘 / 退化 / 渲染 / 导出）与写盘策略只在 `crates/iris-core/src/syntax/registry.rs` 的 `ConstructDef` 表中定义，构造 id 由 ts-rs 导出给外壳与编辑器；内核与编辑器的识别分支必须从注册表派生，**不得手写第二份**（I10）。
- **注册表字段**：`id` / `name` / `spec_anchor`（必须指向 §2.6 / §2.7 / §2.7.1 的真实行）/ `disk` / `degrade` / `render` / `export` / `writes`（`None` / `SpanRewrite` / `BlockRewrite`）/ `corpus`（语料 id，至少一条）/ `dialect_from`。
- **完备性**：§2.7 与 §2.7.1 的构造表每行都有 id 列；注册表 id 集合 = 两表 id 集合 ∪ 结构构造集合（`iris_query_block` / `view_note`，见 §2.6），双向相等；每个构造至少一条共享语料与一条导出断言；`writes = BlockRewrite` 必须配 fail-closed 测试（「合并不丢」口径）。
- **语法模型（IR）**：内核 `ParsedDoc` 增补 `syntax`：`constructs`（构造 span，含 id / 归属容器 / 结构化 payload）、`masks`（code / math / html / comment / frontmatter）、`diagnostics`。既有 `blocks` / `dialect` 字段保持原样，IR 是其超集而非第二套模型。
- **坐标约定**：跨侧断言一律使用 **UTF-16 半开区间**（编辑器原生坐标）；字节区间只在内核内部切片使用，不入双侧语料。
- **双侧一致**：Rust 与 TS 读取**同一份语料**并断言同一 IR；允许的差异必须登记在由原因与重估触发组成的 allowlist 中，不得静默跳过。
- **呈现只读**：自 v0.12.1 起编辑器装饰层只消费 IR（含掩码），不得自行 parse / scan 原文（I11）；v0.12.0 迁移期例外按 `check-boundaries.sh` 白名单登记。
- **围栏渲染器注册表**：按 info string 分派的渲染器即注册表的一类消费方；未知 info string 一律退化为代码块；`iris`（§2.6）与 `mermaid` 是首批注册项。插件仍不得新增语法（§2.7 既有条款）。
- **准入流程**：新增构造必须先提交「注册表条目 + 语料 + 三形态」，再写实现（§0「先补本文再写实现」）。
```

---

## E. §2.7.1 标准 Markdown 构造清单：表头加 id 列 + 新增/修订行

### E1. 表头改造

```
| id | 构造 | 磁盘形态 | Iris 渲染 | 退化形态 | 导出映射（Typst / docx） |
```

现有 21 行的 id 映射：

| 构造 | id | | 构造 | id |
|---|---|---|---|---|
| ATX 标题 H1–H6 | `heading_atx` | | 分割线 | `thematic_break` |
| Setext 标题 | `heading_setext` | | 链接 | `link_inline` |
| 段落 | `paragraph` | | 图片 | `image` |
| 强调 | `emphasis` | | 表格（GFM） | `table` |
| 删除线（GFM） | `strikethrough` | | 脚注 | `footnote` |
| 行内代码 | `code_inline` | | HTML 注释 | `html_comment` |
| 围栏 / 缩进代码块 | `code_fenced` | | 原生 HTML 块 | `html_block` |
| 引用 | `blockquote` | | 自动链接 | `autolink` |
| 列表 | `list_bullet` / `list_ordered` | | 硬换行 | `hard_break` |
| 任务列表（GFM） | `task_list` | | 转义与实体 | `entity` / `escape` |
| frontmatter | `frontmatter` | | | |

> `code_fenced` 与 `code_indented` 拆两个 id；`list_bullet` / `list_ordered` 拆两个 id；`escape` 与 `entity` 拆两个 id。
> **跨表同 id**：`footnote`（脚注）在 §2.7 表与 §2.7.1 表各出现一行（一行写方言三形态、一行指向 §2.7），注册表主键只登记**一次**；完备性对拍按 id **集合**相等，并断言每个 id 至少出现在一行。
> 合计：§2.7 12 个 + §2.7.1 24 个（21 行含 3 处分拆，同 id 计一次）+ 新增 5 个 = **40 个构造**。另有 2 个**结构构造**登记在 §2.6（`iris_query_block` / `view_note`），注册表合计 **42 项**。
> 另需在 §2.7.1 表内新增以下行（全部新登记，本版**冻结三形态**）：

### E2. 新增构造行（5 条）+ 修订既有行（1 条）

```
| `link_reference_definition` | 链接引用定义 | `[label]: dest "title"`（缩进 ≤ 3） | 源码可见，**不作为链接呈现**；被引用解析消费 | 原样（CommonMark 渲染器隐藏该行） | 被引用式链接 / 图片消费；未被引用的定义由过滤器剥离，不得以字面行进入产物 |
| `link_reference` | 引用式链接 | `[t][ref]` / `[t][]` / `[ref]` | 解析成功 → 与内联链接同一呈现；**解析失败 → 原文呈现，不得画成链接** | 原样 | Typst link / docx 超链接（同内联链接） |
| `image_reference` | 引用式图片 | `![alt][ref]` | 解析成功 → 插图 widget；失败 → alt 文本 + 显式提示 | 原样 | Typst image / docx 图片（同内联图片） |
| `html_inline` | 行内 HTML | `<span>…</span>` 等 | 按原文显示并标注「原生 HTML」，不渲染 DOM、不执行 | 原样 | 依 Pandoc / Typst 能力保真或显式降级，**不得静默丢内容** |
| `soft_break` | 软换行 | 段内单个换行（非两空格 / 非反斜杠） | 段内换行，不隐藏 | 原样 | 行内空格（导出不产生额外换行） |
| `table`（修订既有行） | 表格（GFM） | 管道表；**分隔行 `:-` / `:-:` / `-:` 定义列对齐；列数由表头决定，数据行多出的单元格按 GFM 忽略** | 既有表格组件；**保留并呈现列对齐**；组件内编辑写回后对齐与列数不得改变 | 原样表格 | Typst table / docx 表格（含对齐） |
```

### E3. 修订既有行（原文 → 新文）

1. **自动链接行**：

```
| 自动链接 | `<https://…>` / 裸 URL（GFM） | 链接呈现；尖括号按 §3.1 显隐 | 原样 | Typst link / docx 超链接 |
```

改为：

```
| `autolink` | 自动链接（GFM） | `<https://…>` / 裸 URL / `www.example.com` / `a@b.com` | **链接呈现**：可点、可悬停、可键盘聚焦（`role="link"`），与内联链接同一交互；尖括号按 §3.1 显隐 | 原样 | Typst link / docx 超链接 |
```

2. **转义与实体行**：在末尾补一句

```
未知命名实体（不在 HTML5 实体表内的 `&name;`）按 GFM 口径**保持字面**，不得按前缀实体部分解码。
```

3. **HTML 注释 / 原生 HTML 块**：在「HTML 注释」行导出列补 `（不导出且不得影响编号）`；在「原生 HTML 块」行补一句：

```
当前 reader 下 HTML 块按 Pandoc 的 native divs 解析、保留文本内容；改 reader 时必须保持"不静默丢内容"这一条（§2.8）。
```

### E4. 表后追加两条说明

```
- **表格列对齐与列数（v0.49）**：编辑器表格组件必须解析、保留并在写回时原样输出分隔行的对齐（`---` / `:--` / `:-:` / `--:`）；列数由表头决定，数据行多出的单元格在呈现层隐藏、写回时按 GFM 丢弃语义处理。升格为 HTML table 时对齐无法表达——按 §2.7「子集外构造拒绝改写」口径拒绝并显式提示，不得静默丢失。
- **引用式链接（v0.49）**：编辑器必须建立文档内链接引用定义表；能解析出目标才做链接呈现，解析不出按原文呈现（`linkDisplay` 不得对无 URL 子节点的 `Link` 节点无条件装饰）。定义行本身保持源码可见（不折叠），与 frontmatter 徽记不是一类。
```

---

## F. §2.8 导出契约：在原「读取边界」条之前补三条

```
- **导出 reader 显式声明（v0.49，ADR-0043）**：导出使用的 Pandoc reader 方言必须写成显式常量并锁定（当前值：`markdown-superscript-subscript-smart-implicit_figures-blank_before_blockquote-blank_before_header+autolink_bare_uris+lists_without_preceding_blankline`），**不得依赖 Pandoc 的默认 reader**。禁止开启 Iris 方言不含的扩展：上下标、emoji 短码、智能标点（smart）、隐式 figure。不切 `-f gfm`：filter 依赖 fenced_divs / raw_attribute / attributes / REF 域，gfm reader 不支持。
- **围栏归一化（v0.49）**：交给 Pandoc 之前，围栏 info string 含空白时必须按 GFM 语义归一化为类名（首个词 → `{.词}`，其余词丢弃——GFM 渲染器同样忽略）；围栏字符、缩进与容器前缀（引用块 / 列表内）保持不变。`~~~` 围栏按 GFM 合法形态处理。
- **单一解析（v0.49）**：一次导出对同一正文只做一次语法解析——过滤器消费内核 `ParsedDoc.syntax`，不得二次解析；每个登记构造至少有一条 `expect.filtered` 断言（§2.7.2），黄金三件套（docx / typst 源 / PDF）只作最终验收。
```

并把「读取边界（v0.35）」条开头改为：

```
- **读取边界（v0.35；v0.49 起与 §2.7.2 的 IR 同源）**：……
```

---

## G. §5 兼容性与迁移：新增「呈现方言边界」条 + 修订 Pandoc 句

1. 把现有的：

```
- **Pandoc markdown**：方言建立在 Pandoc 记法之上；docx 导出保真优先级高于导入保真。
```

改为：

```
- **Pandoc 记法与导出 reader**：方言记法仍以 Pandoc 记法书写（题注、交叉引用、属性块）；但**导出 reader 是显式声明的实现细节**，不是方言的定义域，口径见 §2.8。docx 导出保真优先级高于导入保真。
- **呈现方言边界（v0.49，ADR-0043）**：Iris 对 GFM 的承诺等级是「**磁盘兼容**（GFM 文本可被任何 GFM 渲染器原样读取）+ **退化可读** + **呈现增强**」；**不承诺 Iris 渲染与 GFM 渲染等价**。呈现层可以替换或隐藏被识别为方言的原文（WYSIWYM），前提是：（a）磁盘字节不被方言改写语义；（b）光标进入或源码模式可回退到原文；（c）"吃文本"的构造必须有点按或光标入口。与 GFM 记法撞车时以 Iris 契约为准：`[^label]` 一律按脚注（§2.7），**不是**链接引用定义。
```

---

## H. §6 变更记录：追加一行

```
| 2026-12-13 | v0.49 | M5 语法体系地基（v0.12.0，[ADR-0043](decisions.md)，**修订既有条款 + 补未覆盖情况**）：①§1 新增 I10–I14（单一语法源 / 呈现只读 IR / 语料即契约 / 语法层不写盘 / 呈现方言边界），I6 的三形态改由注册表承载；②§2.7 与 §2.7.1 两张构造表加 `id` 列（注册表主键，共 40 个构造；另有 2 个结构构造见 §2.6），§2.7 表新增 `heading_attr` / `html_table` 等既有构造的显式 id；③新增 §2.7.2 语法注册表与语法模型（注册表字段 / 完备性 / IR 字段 / UTF-16 跨侧坐标 / 双侧一致 / 呈现只读 / 围栏渲染器注册表 / 准入流程）；④§2.7.1 新增 `link_reference_definition` / `link_reference` / `image_reference` / `html_inline` / `soft_break` 五行，修订 `table`（列对齐与表头列数）与 `autolink`（链接呈现：可点 / 悬停 / role=link），补「未知命名实体保持字面」与「表格列对齐 / 引用式链接」两条说明；⑤§2.6 补 `iris` 查询块三形态与 `view_note` 构造；⑥§2.8 补导出 reader 显式声明、围栏 info string 归一化、单一解析与每构造导出断言；⑦§5 新增「呈现方言边界」（磁盘兼容 + 退化可读 + 呈现增强，不承诺渲染等价）并把 Pandoc reader 从「定义域」改为「实现细节」。命令、数据模型、视图格式零变化 |
```

---

## I. 术语表（`docs/glossary.md`）联动

1. 「方言 / dialect」定义由：

```
| 方言 / dialect | Iris 在 GFM 之上的扩展语法集合，版本记于 `iris.yaml` |
```

改为：

```
| 方言 / dialect | Iris 在 GFM 磁盘语法之上叠加**呈现层**语义的扩展语法集合，版本记于 `iris.yaml`；承诺磁盘兼容、退化可读、写入不改变 GFM 可表达语义，**不承诺 GFM 渲染等价**（spec §5） |
```

2. 在「三形态」行之后新增两行：

```
| 语法注册表 / construct registry | 构造 × 三形态 × 写盘策略 × 语料的唯一事实源；表与 spec 构造表 id 集合双向相等（spec §2.7.2） |
| 语法模型 / IR | 内核与编辑器从同一语料产出的识别结果（块 + 构造 span + 掩码 + 诊断）；跨侧坐标统一 UTF-16（spec §2.7.2） |
```

---

## J. 必须同步修改的其它文件（同一提交）

| 文件 | 改动 |
|---|---|
| `README.md` | 状态行：`M0–M3f 已收口；M4（打磨）收口中；spec v0.48` → `M0–M4 已收口；M5（语法体系地基）收口中；spec v0.49`；当前阶段入口改指 `docs/m5/` |
| `docs/README.md` | spec 行 `（v0.48）` → `（v0.49）`；「当前阶段」表 M4 行 → M5 行（指向 `m5/README.md · plan`）；推荐阅读顺序第 6 条改 M5 |
| `docs/design/README.md` | 第 3 行与第 154 行的 `[spec §3.5](../spec.md)……（v0.48）` → `v0.49`（规则 6a） |
| `docs/roadmap.md` | 新增 `### M5 · 语法体系地基（规模 L · v0.12.0）`；§1.2 设计轨道表加 M5 行（仅记「无设计语言变更，仅语法体系」，若需要）；§1.3 加 v0.12.0 行；§M4 状态行补「以 v0.11.23 收口（dogfood PARTIAL）」；v0.11.12 行里的 `[v0.11.12 证据](m4/evidence/…)` 链接改为反引号路径（m4 目录删除后成死链） |
| `docs/debt.md` | §0 增「M5 插入与 M4 收口」记录；「42 个 ADR」→「43 个 ADR」并追加 ADR-0043 重估触发行；G13/B46 处置改为「随 M4 收口转入 M5」 |
| `docs/m5/README.md` / `plan.md` | 新建（当前里程碑入口；契约行必须写 `spec.md`（v0.49）；不得含 `STALE_PATTERNS` 措辞） |
| `scripts/check-doc-sync.sh` | `CURRENT_MILESTONE_DIR="docs/m4"` → `"docs/m5"` |
| `docs/commands.md` | 本版零变化；`view.note_model` 在 v0.12.3 登记（不提前写） |

---

## K. 应用后的自检

```bash
bash scripts/check-version.sh --from-branch        # 0.12.0
bash scripts/check-doc-sync.sh                      # 规则 1/1b/2/5/6/8/27
bash scripts/check-doc-links.sh                     # docs/** 与根 README 的链接
bash scripts/check-design-consistency.sh            # 本版不改设计 token，应保持全绿
```

> 注意：`check-doc-sync` 规则 8 要求 §3.5 里出现的 `vX.YY` 都在 §6 有对应行；本版不新增 §3.5 版本引用，不会触发。
> 规则 27：v0.12.0 行必须写「进行中」且**不得**打 tag（tag 在 v0.12.0 验收后打）。
