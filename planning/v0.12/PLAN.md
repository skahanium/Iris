# 方案 · v0.12 · Markdown 语法体系地基

> **文档性质**：一次性长期方案（**不是活契约**）。放在 `planning/v0.12/`（`docs/` 之外的工作区：草案引用尚未存在的路径，且里程碑未开档时 `docs/m5/` 过不了 `check-doc-sync` 规则 1/1b，故不能进 `docs/`；`planning/**` 不在 `check-doc-links` 扫描面内）。结论落地后按 [docs/README.md](../../docs/README.md) 维护规则 8 删除本目录，事实迁入 `spec.md` / `decisions.md` / `debt.md` / `roadmap.md`（长期归宿是 `docs/m5/plan.md`，S0 落档）。
> **基线**：`main` @ `bb6a4e8`，v0.11.23。
> **边界（2026-12-13 用户明确）**：版本进入 **v0.12.x**，不再留在 v0.11.x；本方案**不以进入 v1.0.0 为目标**，也不作为 v1.0 的发布依据——v1.0.0 仍是 [roadmap.md](../../docs/roadmap.md) §2 的独立发布门，何时过由后续单独决定。
> **决断（2026-12-13）**：用户明确对 §9 五个问题不作个人判断、全部委托长期主义决断；最终决定见 §9（已替代原「需要拍板」清单）。
> **依据**：`GFM-AUDIT.md` 及其复审结论（本文件 §1 摘要）；契约 [spec.md](../../docs/spec.md)、架构 [architecture.md](../../docs/architecture.md)、台账 [debt.md](../../docs/debt.md)。

---

## 0. 目标与不变量

### 0.1 一句话

**把「Markdown 语法」做成项目里唯一一处定义、两侧（Rust 内核 / TS 编辑器）执行同一份模型、每个构造都有三形态与语料、并由门禁看守的能力层；删除所有第二套扫描器，此后新增构造的接入成本恒定。**

### 0.2 北极星指标（全部可测）

| # | 指标 | 现状 | 目标 |
|---|---|---|---|
| N1 | 语法定义处数 | 方言规则散在 `dialect.ts`（1348 行）、`longform.ts`、`markerHide.ts`、`blockIds.ts`、`viewNote.ts`、内核 `parser.rs` / `view.rs` / `export/filter.rs` | **1 处注册表 + 1 份 IR 定义** |
| N2 | 同一文档全量 parse 次数（一次击键 / 一次导出） | 击键 ≥2 次（`gfmParser.parse` 在装饰层重复，debt G17）；导出 ≥2 次（v0.11.11 已部分收敛） | 击键 **1 次语法树 + 1 次 IR 增量**；导出 **1 次 parse** |
| N3 | 构造×形态覆盖 | 语料 24 个文件；导出黄金样例零列表/任务列表/删除线/自动链接/实体/硬换行/引用定义/多词 info（C32） | **每个构造都有：双侧语料 + 退化断言 + 导出断言** |
| N4 | 双侧一致率 | 12 类构造零对拍（`_www.`、实体、表格列对齐、引用定义、原始 HTML、info string…） | **除登记例外外 100%**，例外必须带原因与重估触发 |
| N5 | 接入新构造的成本 | 平均 3–5 个文件（树扫描/掩码/装饰/导出/语料各一处） | **1 个 registry 条目 + 1 组语料**，0 处手写扫描 |

### 0.3 新增不变量（写进 spec §1）

| 编号 | 不变量 | 验收 |
|---|---|---|
| **I10** | 语法识别只有一处定义：构造集合、磁盘形态、退化/渲染/导出三形态、写盘策略都登记在注册表；内核与编辑器**都从注册表生成**识别分支，不得手写第二份 | 注册表↔内核/编辑器代码的完备性门禁（G-S1） |
| **I11** | 呈现层只读语法模型：编辑器装饰层只能消费 IR（含掩码），**不得自行 parse/scan 原文** | `check-no-standalone-scan.sh`（G-S2） |
| **I12** | 语料即契约：每个构造至少一组双侧语料 + 一条导出断言；新增/修改构造必须先改语料 | 语料覆盖门禁（G-S3） |
| **I13** | 语法层不写盘：识别不产生写入；写入只经既有闸门（I8/I9），且改写策略登记在注册表 | 注册表 `writes` 字段 + 写路径审计 |
| **I14** | 方言只改变呈现，不改变磁盘语义：任何呈现替换必须可经光标/源码模式回退到原文，且不得改写 GFM 可表达语义 | 语料里的退化断言 + C29 类写盘测试 |

> I14 是上一轮 GFM 审计「决策 1」的结论落地：**承诺磁盘兼容 + 退化可读 + 呈现增强，不承诺 GFM 渲染等价**；术语表中删除「GFM 超集」表述。

### 0.4 不做什么（防范围蔓延）

- 不替换解析引擎（内核 comrak / 编辑器 lezer 不变），不引入第二套 Markdown 实现。
- 不实现插件运行时；只把 spec §2.7 已承诺的「围栏渲染器注册表」接缝做实（`iris`、mermaid 是前两个用例，交叉引用 [architecture.md](../../docs/architecture.md) §7 S7）。
- 不改数据模型（块身份、链接语法、扩展方言、视图格式）、不改 IPC 公共语义（只做**加法**：新增只读查询字段/命令）。
- 不做 CommonMark/GFM 全量 spec 套件；只做**块级子集**外部 oracle（v0.12.4 引入，已决，见 §9.4）。
- 不做 wikilink（1.x 迁移命令）、不做 PDF/A、不做 Windows 验收。
- 不把「顺手看到的缺陷」塞进本序列；新缺陷按版本纪律单独开补丁。

---

## 1. 现状病根（诊断）

| # | 病灶 | 证据 | 代价 |
|---|---|---|---|
| D1 | **语法识别有 10 个入口** | `src/editor/` 下 `blockIds` / `htmlBlocks` / `linkCompletion` / `linkDisplay` / `linkHover` / `listIndent` / `longform` / `markerHide` / `markerSpace` / `typography` 各自 `gfmParser.parse` / `syntaxTree` / 行扫描；外壳 `viewNote.ts` 再手写一套 `iris` 围栏扫描 | 同一文档在两处得到不同结论（A39–A48 全是这一族） |
| D2 | **同一份文本反复全量 parse** | debt G17：每击键 2 次全量 parse + 9 处 `doc.toString()` + 8 个装饰 StateField 全量重建；导出侧 `expand_embeds` / `filter_markdown` / `verify_images` / `collect_resources` 曾各 parse 一次 | 性能预算靠余量硬扛，30k 文档无扩展空间 |
| D3 | **两套行内代码掩码** | `longform.ts` 正则 vs `dialect.ts` 状态机（A48）；围栏缩进判据两侧不同（A47） | 掩码错一处，公式/引用/表格全部错位 |
| D4 | **方言扫描器自成体系** | `dialect.ts` 1348 行产出 12 类结构（题注/交叉引用/脚注/callout/表格/数学/frontmatter…），与 GFM 树各干各的 | 每次修方言都要重新对齐树与行扫描（v0.11.21–23 连续三个补丁都在修这类） |
| D5 | **内核与导出各自 parse** | `parser.rs` 2621 行 + `export/filter.rs` 1778 行；filter 需要重新 parse 才能拿到 span | 同一文档两种语义（`-f markdown` 造出上下标就是极端案例） |
| D6 | **语料是自洽 golden** | `tests/corpus/*.expected.json` 由内核自己生成；无外部 oracle；导出黄金样例对 GFM 构造零覆盖（C32） | 门禁全绿 ≠ 符合契约（ADR-0028 的教训） |
| D7 | **结构化语法未入方言表** | `iris` 查询块、视图 frontmatter 键集不在 §2.7 / §2.7.1；`iris` 块由内核 `view.rs:961` 与外壳 `viewNote.ts:69` 各扫描一次；spec §2.7 宣称的围栏渲染器注册表**实现零命中** | 视图/属性与语法体系脱节；用户手写 ` ``` iris ` / `~~~iris` 无法识别 |
| D8 | **符合度无人看守** | 28 步门禁无 Markdown 语法检查步骤（behavior 层只有自洽语料与黄金对拍） | 同类缺陷反复出现（v0.11.20–23 的 GFM 对齐补丁即循环） |

**判据**：D1–D5 是「一个基础层被十个地方各自实现」的典型结构债；只修缺陷（继续打补丁）会持续产生新缺陷，因此本轮允许**结构性大改**，但必须一次性收敛、不留双实现。

---

## 2. 目标架构

```
                    ┌────────────────────────────────────────────┐
                    │  L4 注册表（Construct Registry，单一事实源） │
                    │  构造 × 磁盘 × 退化 × 渲染 × 导出 × 写盘 × 语料 │
                    └───────────────┬────────────────────────────┘
                                    │ 生成 / 对拍
   ┌────────────────────────────────┴────────────────────────────────┐
   │                    L1 语法模型（SyntaxModel · IR）                │
   │  blocks（既有，不改） + constructs（构造 span） + masks + diags    │
   └───────┬──────────────────────────────┬──────────────────────────┘
           │ 内核侧（comrak + 掩码）        │ 编辑器侧（lezer + 掩码）
   ┌───────┴────────┐            ┌────────┴─────────┐
   │ L0 解析         │            │ L0 解析           │
   │ comrak 1.2      │            │ @lezer/markdown   │
   └───────┬────────┘            └────────┬─────────┘
           │                              │
   ┌───────┴────────┐            ┌────────┴─────────┐
   │ L3 导出映射     │            │ L2 呈现（装饰层） │
   │ filter 消费 IR  │            │ 只读 IR，零 parse │
   └────────────────┘            └──────────────────┘
```

### 2.1 语法注册表（L4）

Rust 侧定义、`ts-rs` 导出 TS 只读表（沿用现有绑定漂移门禁），是**唯一**事实源：

```rust
pub struct ConstructDef {
    pub id: ConstructId,          // 枚举，与 IR payload 一一对应
    pub name: &'static str,       // "callout"
    pub spec_anchor: &'static str,// "§2.7 表 Callout 行"（门禁校验存在）
    pub disk: &'static str,       // 磁盘形态
    pub degrade: DegradePolicy,   // CommonMark 退化（原样 / 剥离标记 / 可见占位）
    pub render: RenderPolicy,     // 呈现（替换区间 / 标记染色 / 保持原文）
    pub export: ExportPolicy,     // Typst / docx 映射（或 EXPORT_FAILED）
    pub writes: WritePolicy,      // None / SpanRewrite / BlockRewrite（BlockRewrite 必须 fail-closed）
    pub corpus: &'static [&'static str], // 必填，至少一条
    pub dialect_from: u16,        // 引入的方言版本
}
```

规则：
- 注册表**不含**识别逻辑，只含元数据；识别逻辑仍在内核/编辑器各自的 IR builder（同语言同进程，无跨语言代码共享的必要）。
- `ConstructId` 由 `ts-rs` 导出，编辑器与内核共用同一枚举，**IPC 与语料都按 id 断言**。
- 注册表是文档的机器可读副本：`spec_anchor` 必须是 `docs/spec.md` 中真实存在的标题/行文本，由门禁双向对拍（防 B 类漂移）。

### 2.2 语法模型（L1 · IR）

在既有 `ParsedDoc` 上**增补**，不建第二套模型（避免新债）：

```rust
pub struct SyntaxModel {
    pub dialect_version: u16,
    pub blocks: Vec<Block>,            // 既有模型原样保留（数据模型冻结）
    pub constructs: Vec<ConstructSpan>,
    pub masks: Vec<MaskRange>,         // code / math / html / comment / frontmatter
    pub diagnostics: Vec<Diagnostic>,
}

pub struct ConstructSpan {
    pub id: ConstructId,
    pub start_utf16: u32, pub end_utf16: u32,   // 跨侧规范坐标（与 CM6 一致）
    pub start_byte: u32,  pub end_byte: u32,    // 内核切片用（编辑器可留空）
    pub owner: Option<u32>,                     // 容器归属：引用块 / 列表项 / 单元格
    pub payload: ConstructPayload,              // 结构化数据（见下）
}
```

**坐标约定**：跨侧断言一律用 **UTF-16 半开区间**（CM6 原生坐标，内核已有 `utf16_of`）；字节区间只在内核内部使用，不入跨侧语料。这一条写进 spec，避免 v0.11.21「源切片坐标」类问题再犯。

**payload 是类型化的**（不是字符串）：表格 `{ align: [Left, Center, Right], header_cells: u32 }`、callout `{ kind, title_span }`、题注 `{ id, caption_span }`、交叉引用 `{ kind, target, dangling, number_label }`、脚注 `{ label, number, repeated }`、公式 `{ display: bool, closed: bool }`、块 ID `{ value, placement: Inline|Trailer }`、`iris` 块 `{ query_span, clauses }`、frontmatter `{ body_offset, keys }`。

**掩码是一等公民**：`masks` 统一产出，供 IR builder 自己与呈现层共用；两套 inline-code 掩码、围栏缩进分歧（A47/A48）在此一次性收敛。

### 2.3 内核侧

- `crates/iris-core/src/parser.rs`（2621 行）拆为 `syntax/{mod, block, inline, dialect, mask, math, table}.rs`；`parser.rs` 保留为兼容 facade（`parse_doc` 签名不变）。
- 内核 IR builder：comrak 树（块/行内/位置）+ 掩码 + 方言规则 → `SyntaxModel`。
- `view.rs` 的 `extract_iris_block` 改为从 IR 取 `ConstructId::IrisQueryBlock`；`is_view_note` 走 IR。
- 数据模型（`Block` 字段、块 ID、地址）不动；`ParsedDoc` 增加 `syntax: SyntaxModel`，旧字段保留。

### 2.4 编辑器侧

- 新增 `src/editor/syntax/`：`model.ts`（IR 类型，由 ts-rs 生成部分）、`build.ts`（lezer 树 + 掩码 → IR）、`field.ts`（CM6 `StateField`，文档变更时增量重建）。
- **单遍 + 增量**：树由 CM6 自身维护；IR 只在文档变更时重建，按行块缓存（行内容哈希 + 掩码上下文），目标 30k 文档 IR 重建 P95 < 8ms（release，目标线，不阻断）。
- 所有装饰层改为**只读 IR**：`markerHide` / `longform*` / `tableViews` / `blockIds` / `linkDisplay` / `linkHover` / `listIndent` / `markerSpace` / `htmlBlocks` / `frontmatterFold`。
- 删除：`dialect.ts`、`longform.ts` 的行扫描部分、`linkDisplay.build` 里的 `gfmParser.parse`、`linkHover` 的 `ensureSyntaxTree` 全量回退、`blockIds` 自建扫描、`typography` 的重复 `syntaxTree` 读取。

### 2.5 导出侧

- `filter_markdown` 改为消费内核 `SyntaxModel`（一次 `parse_doc`，不再二次解析）；`expand_embeds` 与过滤共享同一 parse 结果（沿用 v0.11.11 的合并方向，推到终点：**一次导出 = 一次 parse**）。
- reader 改为**显式 pin 的字符串常量**（`EXPORT_READER`），按 GFM 审计复审结论采用「markdown + 显式扩展集」并补围栏归一化；不用 `-f gfm`（filter 依赖 fenced_divs / raw_attribute / attributes / REF 域，实测不可行），`commonmark_x` 作为 0.13 候选并登记重估触发。
- 导出断言进语料：每个构造一条 `expect.filtered`（确定性字符串，不依赖 Pandoc），黄金三件套只做最终验收。

### 2.6 视图 / 属性接入

- `ConstructId::IrisQueryBlock` + `ConstructId::Frontmatter` + 视图笔记结构（`type: view` 的键集）进注册表与语料；`iris` 围栏渲染器按 spec §2.7 的注册表接缝实现（未知围栏一律退化代码块）。
- 新增**只读** IPC `view.note_model`（或 `view_query` 的加法字段）：返回 `{ summary, explanation_span, query_span }`，外壳不再自解析视图笔记；命令先登记 [commands.md](../../docs/commands.md) 再实现（铁律 9）。
- 属性侧只补契约交叉引用（§2.7.1 frontmatter ↔ §2.5 写回 ↔ §2.4 `note_ref`），不改数据面。

### 2.7 门禁如何挂（28 步不动）

ADR-0032 锁定 28 步段名序列，**不新增步骤**；新检查全部挂进既有步骤：

| 检查 | 挂载点 |
|---|---|
| 注册表完备性（构造↔文档↔语料↔导出断言↔写盘策略） | `check-doc-sync.sh` 新规则（commit 层既有步骤内） |
| 禁止装饰层自行 parse（grep 白名单，逐步收紧到零） | `check-boundaries.sh` 新 R 规则（commit 层既有步骤内） |
| 语料双侧一致（Rust + TS 读同一份 corpus，断言同一 IR） | `cargo test`（behavior 层既有步骤内）与 `pnpm test` |
| 导出 golden + 每构造 `expect.filtered` | 黄金样例对拍步骤（release/behavior 既有步骤内） |
| 性能断言（IR 重建 P95、输入延迟） | 「基准可编译」步骤内的 `perf-headless.sh` |

---

## 3. 构造清单（登记范围）

`docs/spec.md` §2.7（12 行）+ §2.7.1（21 行，含 3 处分拆）+ 新增 5 行，去重后 = **40 个构造**，另加 2 个结构构造（`iris_query_block` / `view_note`）= 注册表 **42 项**（id 见 spec v0.49 草案）。按组登记：

| 组 | 构造 |
|---|---|
| GFM / CommonMark 基础（20） | paragraph、ATX heading、setext heading、thematic break、blockquote、bullet list、ordered list（含 start/delim）、task list、fenced code（含 info string）、indented code、emphasis、inline code、inline link、**link reference definition**、**reference link（full/collapsed/shortcut）**、image、**reference image**、autolink（angle / bare URL / www / email）、hard break、escape、entity、**inline HTML**、HTML block、table（**align**） |
| Iris 方言（12） | block ID（inline / trailer）、block ref、embed `{.embed}`、figure caption `{#fig:id}`、table caption `Table: … {#tbl:id}`、crossref `[@fig|tbl|sec:id]`、heading attr `{#sec:id}` / `{-}` / `{-#sec:id}`、callout `> [!type]`、math（inline / display）、mermaid fence、HTML table（merged cells 子集）、frontmatter |
| 结构 / 视图（3） | `iris` 查询块、`type: view` 笔记结构、footnote definition/ref（与 GFM 引用定义冲突已裁定以脚注为准） |

> 加粗项是本轮新增/首次登记的构造；wikilink 登记为**预留未启用**（1.x 迁移命令）。

---

## 4. 分期路线（v0.12.0 → v0.12.4）

原则：每期**独立可描述、独立可验收、可单独回退**；不把收口捆进里程碑版本（AGENTS 反模式 1）；每期结束都要过对应层门禁并留下证据。

### v0.12.0 · M5「语法体系地基」（小版本 · 规模 L）

**为什么是小版本**：spec 有实质修订（新增 I10–I14、§2.7 注册表化、§2.7.1 三形态完备、§2.8 导出 reader 显式化、§5 呈现方言边界）+ 用户可见的新能力面（导出不再凭空造上下标 / 智能标点 / 隐式图表；多词 info 围栏与 `~~~` 围栏正确导出；裸 URL 在导出中成为链接；列表/引用可打断段落）。

**内容**
1. 契约前置（ADR-0043 + spec v0.49 + §6 登记 + roadmap §1.3 的 M5/v0.12.0 行 + glossary「方言」定义改写）。
2. 注册表 L4 + IR L1（Rust 定义、ts-rs 导出、语料 schema v3）。
3. 内核侧产出 IR：`parser.rs` 拆分 + `view.rs` / `parse_doc` 接线；**行为等价**（影子对拍：新 IR 与旧解析在全部现有语料上逐字节一致）。
4. 导出侧：reader 显式 pin + 扩展集 + 围栏归一化（多词 info → `{.first}`）+ filter 消费 IR（一次 parse）+ 导出语料 `expect.filtered` 骨架。
5. 门禁：注册表完备性 + 禁止自 parse 白名单（初始允许 10 个文件，逐版本收紧）+ 语料 v3 双侧骨架。

**DoD**
- 现有 24 个语料文件全部升级到 v3 并通过（kernel 侧）；旧 expected 一次性重生成且 diff 仅包含 schema 字段。
- 导出黄金三件套重拍 + 人工抽检 docx/PDF 文本层（上下标消失、智能标点消失、围栏恢复成代码块）。
- `bash scripts/gates.sh --tier release` 28 步全绿零 SKIP + 证据入库。
- 性能：30k 文档解析 P95 不回归；导出一份 3 万字文档的 parse 次数 = 1（探针断言）。
- 注册表：42 项（40 构造 + 2 结构）全部有条目；`spec_anchor` 双向对拍通过。

**风险 / 回退**：comrak 拆分可能改变块边界 → 影子对拍 + 全量语料；导出 goldens 二进制更新 → `accept-m3-export.sh --update` + git 可回退。

### v0.12.1 · 编辑器接入 IR（补丁 · 规模 L，**行为等价迁移**）

**内容**：`src/editor/syntax/`（IR builder + StateField + 增量缓存）+ 10 个装饰层改只读 IR + 删除 `dialect.ts` / `longform.ts` 行扫描 / `blockIds` 自扫描 / `linkDisplay` 自 parse；白名单从 10 收紧到 0。

**DoD（等价性是硬验收）**
- **全量视觉基线零差异**（`node scripts/visual-regression.mjs` 不带 `--update`，通过/失败逐张核对；张数以脚本输出为准，不复述数字）：证明这是纯等价迁移，不是「重拍把它变成正确」。
- 击键 P95、IR 重建 P95 记录进证据；`gfmParser.parse` 在装饰层出现次数 = 0（门禁断言）。
- 全部现有 TS 测试通过（除明确删除的死导出）。
- 28 步全绿 + 证据入库。

**风险 / 回退**：像素一旦有差异，必须解释到根因（参考 G15 教训：解释不到就不许重拍）；整期可回退（StateField 是独立扩展，删掉即回旧扫描器）。

### v0.12.2 · 呈现正确性（补丁 · 规模 M）

**内容**：引用式链接解析（定义表 + 解析不出目标按字面呈现，P0-2/P0-4）；自动链接「链接呈现」（可点/悬停/`role=link`，P1-6）；未知命名实体保持字面（P1-12）；表格列数按表头截断 + **列对齐解析/保留/写回**（P1-10 / C29）；表格后 `---` 两侧一致（P0-5）；`iris` 块在编辑器内按注册表渲染（摘要折叠 + 编辑源码逃生）。

**DoD**：新增语料逐项通过（含 `table-align`、`ref-link`、`autolink`、`entity`、`setext-after-table`、`iris-fence`）；视觉基线按**有意变更**重拍并人工逐屏对照；表格组件"再次保存不改写对齐/列数"的往返测试 20 次全绿（C29 的验收口径）。

### v0.12.3 · 视图 / 属性契合（补丁 · 规模 S）

**内容**：`view.note_model` 只读 IPC（先登记 commands.md）；外壳删除 `viewNote.ts` 的围栏扫描；`iris` 围栏渲染器注册；frontmatter 契约三处交叉引用；视图笔记导出语料 + golden fixture。

**DoD**：视图笔记在编辑器/视图面板/导出三处对 `iris` 块与 frontmatter 结论一致（语料断言）；` ``` iris ` / `~~~iris` 的识别口径在契约里写死并有测试。

### v0.12.4 · 符合度看守与收口（补丁 · 规模 M）

**内容**：语料扩充到 13 类（删除线/任务列表/自动链接/对齐/实体/硬换行/引用定义/原始 HTML/info string/嵌套引用/有序起始/缩进代码/视图笔记）；**引入** GFM 块级子集 oracle（已决，见 §9.4：pinned commit + 生成脚本 + allowlist + license 登记）；债务清零核验（§5 清单逐条关闭或**重新判定并写明理由**）；`GFM-AUDIT.md` 与本文档按规则 8 删除，事实迁入 spec / ADR / debt。

**DoD**：注册表↔文档↔语料↔导出门禁全绿；`debt.md` 中本方案相关条目全部有处置；性能与可视化证据入库。

---

## 5. 删除清单（技术债清零）

| 文件 / 模块 | 现状 | 目标 |
|---|---|---|
| `src/editor/dialect.ts`（1348 行） | 12 类方言的行扫描 | **删除**，规则进 IR builder |
| `src/editor/longform.ts` 行扫描 | inlineCodeRanges / findLongformRanges | **删除**，掩码与 math spans 进 IR |
| `src/editor/blockIds.ts` 自扫描 | 块 ID 扫描 + trailer 判定 | 只读 IR；扫描进 IR builder |
| `src/editor/markerHide.ts` 行扫描 | 标记显隐区间自算 | 只读 IR（标记 span 由 IR 给出） |
| `src/editor/linkDisplay.ts` 自 parse | `gfmParser.parse(text)` | 只读 IR；引用定义表由 IR 提供 |
| `src/editor/linkHover.ts` | 悬停时全量 parse 回退 | 只读 IR |
| `src/editor/tableGrid.ts` | 只跳分隔行、恒写 `---` | 解析/保留对齐与表头列数 |
| `src/shell/viewNote.ts` 围栏扫描 | 手写 ` ```iris ` 扫描 | 消费 `view.note_model` |
| 内核 `parser.rs` | 单文件 2621 行 + 各构造手写分支 | `syntax/` 子模块 + 注册表驱动 |
| 内核 `export/filter.rs` | 需要自己再 parse | 消费 `ParsedDoc.syntax` |
| `CALLOUT_TYPES` 等常量 | 多处拷贝（已对拍） | 注册表唯一定义 |

**债务映射**（本方案负责关闭或重新判定）：
- A39 / A40 / A41 / A42 / A43 / A44 / A45 / A46 / A47 / A48（方言扫描与让位/掩码/容器族）→ v0.12.1 / v0.12.2。
- C29（表格对齐与列数）→ v0.12.2；C30（有序列表起始）在 IR 里变为 `payload` 可得，**重新判定**（不再"不做"，改为低成本顺带解决）；C31（列表项块身份对拍）→ v0.12.0 语料；C32（导出样例零列表）→ v0.12.0 / v0.12.4。
- G16（悬停全文物化）/ G17（每击键多次全量 parse）→ v0.12.1 关闭。
- B29（重复维护未收敛：基线张数/28 步）→ v0.12.4 收口时按维护规则 9 处理。
- GFM 审计新登记项（导出 reader、引用式链接、自动链接、表后 `---`、符合度看守）→ 对应版本关闭。
- **新债闸门**：任何一期结束时若产生"临时双实现 / TODO 挂账 / 白名单扩大"，必须在本期内清偿，不允许跨版本遗留（I11 门禁 + 白名单只减不增）。

---

## 6. 验收与证据

### 6.1 三层门禁

- **commit**（秒级、脏树可跑）：注册表完备性、禁止自 parse（白名单）、`check-doc-sync` 新规则、`cargo fmt/clippy`、`pnpm typecheck/lint`。
- **behavior**：`cargo test`（含语料双侧）、`pnpm test`（含 TS 侧语料）、bindings 漂移、黄金对拍、基准。
- **release**（28 步，缺省）：上述 + 全量视觉基线 + 证据写入 `docs/m5/evidence/v0.12.x/gates.txt`（若定 M5；里程碑目录按 roadmap 决定）。

### 6.2 等价性验收（重写的安全网）

1. **影子模式**：v0.12.0 起新 IR 与旧解析并存，测试对全部语料断言「两模型逐构造一致」；不一致必须解释或修正，不许 skip。
2. **像素零差异**：v0.12.1 的验收是「全量视觉基线零差异」——这是"等价迁移"最硬的证据，杜绝"重拍基线掩盖回归"。
3. **行为变更单列**：v0.12.2 起的有意行为变更逐条列出（before/after），每条对应一条语料或基线，人工复核。

### 6.3 性能断言

- 现有硬门槛不放松（输入延迟 P95 < 50ms、保存 < 100ms、导出预算）。
- 新增目标线：30k 文档 IR 重建 P95 < 8ms（release）、单次导出 parse 次数 = 1、`gfmParser.parse` 装饰层调用次数 = 0。

### 6.4 证据

每期 `docs/<当前里程碑>/evidence/vX.Y.Z/`：gates.txt、perf 输出、视觉对拍结果、语料覆盖报告、行为变更清单；验收结论只在验收档案，数字只在一处（维护规则 1/9）。

---

## 7. 风险与回退

| # | 风险 | 缓解 | 回退 |
|---|---|---|---|
| R1 | 大改引入不可见回归 | 影子对拍 + 像素零差异 + 逐构造语料 | 每期独立可 revert；StateField 独立扩展 |
| R2 | IR 与旧 `ParsedDoc` 双模型并存变成新债 | 双实现期限**不超过一个版本**；I11 门禁 + 白名单只减不增 | 同上 |
| R3 | 导出 goldens 重拍把"错误"固化成"正确" | 人工抽检 + 文本层断言 + 与 GFM 参考渲染对照；行为变更逐条记录 | 二进制可 git 回退 |
| R4 | 语料 schema v3 破坏既有测试 | 一次性迁移脚本 + 旧字段兼容；迁移提交单独可回退 | 同上 |
| R5 | 单人负荷 / 节奏 | 每期可独立停下；v0.12.0 后可按需暂停 | — |
| R6 | 范围蔓延（顺手做 wikilink/插件） | §0.4 明确不做；新需求单独立项 | — |

---

## 8. 版本与流程纪律

### 8.1 版本表

| 版本 | 级别 | 内容 | 关键证据 |
|---|---|---|---|
| v0.12.0 | **小版本（M5 里程碑）** | 契约 + 注册表 + IR + 内核接线 + 导出 reader/围栏/filter | 语料 v3 + goldens + 28 步 |
| v0.12.1 | 补丁 | 编辑器接入 IR（等价迁移）+ 删除 6 处扫描 | 全量基线零差异 + perf |
| v0.12.2 | 补丁 | 呈现正确性（引用链接/自动链接/实体/表格/`iris` 块） | 新语料 + 有意基线变更清单 |
| v0.12.3 | 补丁 | 视图/属性契合（IPC + 围栏渲染器） | 视图语料 + golden |
| v0.12.4 | 补丁 | 符合度看守 + 债务清零 + 收口 | 覆盖报告 + 台账 |

- 每版从 `main` 新建 `branch-v0.12.x`，验收后合入并打 annotated tag；版本号五处同步。
- v0.12.0 前先在 roadmap §1.3 增一行声明级别与里程碑（评审据此核对）。
- **不要在 v0.12.0 里塞「顺带修的其他缺陷」**；看到就登记，按补丁排期。

### 8.2 与 v1.0.0 的边界

- 本方案终点是 **v0.12.4**。v1.0.0 的发布门（roadmap §2：性能、签名公证、Obsidian 可读、导出保真、文档体系）**不由本方案触发或承诺**。
- 本方案的产出是 v1.0 的**输入**（更可靠的导出、可测的符合度、更低的维护成本），不是 v1.0 的进度。
- 若用户后续决定进入 v1.0，按既有纪律另开 `branch-v1.0.0`，本方案不再新增范围。

### 8.3 文档同步

- 每期开工前：ADR（如新增决策）→ spec → architecture（若边界变化）→ roadmap → commands（若新增命令）→ debt → glossary。
- `GFM-AUDIT.md` 与本方案的结论落地后按规则 8 删除；根目录不留长期文档（维护规则 1 单一事实源）。

---

## 9. 已决事项（2026-12-13，用户委托决断）

> 用户明确：对以下五项不作个人判断，全部按长期主义委托决断。以下是最终决定（替代原「需要拍板」清单），并已回写进 §0.4 / §4。

### 9.1 登记为 M5 / v0.12.0 —— **决定：是**

- 理由：版本纪律要求「版本号 ↔ 里程碑」一一对应（roadmap §1.3），且小版本必须是「spec 实质修订 + 用户可见新能力面」。本方案的注册表化与三形态完备化是 spec 实质修订，导出保真提升是新能力面。M3c / M3f 已有「插入里程碑」先例，插入不改变 v1.0.0 的位置。
- 落地：roadmap §1.3 新增一行（M5 · v0.12.0，规模 L）；v1.0.0 行与发布门一字不动。
- 风控：M5 不装「顺手缺陷」；收口放 v0.12.4（AGENTS 反模式 1）。

### 9.2 v0.12.0 的范围与级别 —— **决定：保持「契约 + 注册表 + IR + 内核 + 导出」为一个小版本，不拆**

- 理由一（纪律必然）：拆掉导出修正后，v0.12.0 只剩纯架构改动、无用户可见能力面，按 AGENTS 判据即「补丁性质」；而用户已定进入 0.12.x，0.12.0 不能装补丁内容，导出修正必须留在 0.12.0 提供能力面。
- 理由二（避免耦合债）：导出 filter 本来就要在 v0.12.0 改为消费 IR（一次 parse），reader 与围栏归一化共用同一批黄金样例；拆版本会让同一函数改两次、golden 拍两次。
- 理由三（范围正确）：它不是「M5 之后的收口」，而是语法体系三形态中**导出形态的根**——放在地基版本里是范围正确，不是捆绑收口。
- 落地：v0.12.0 内部按「契约 → 注册表/IR → 内核 → 导出」提交；导出是分支内最后一个可独立验证的模块（黄金重拍 + 人工抽检后才算完成）。
- 风险：体量 L。以影子对拍 + 分模块 gating 控制；若进度失控，允许「v0.12.0 只交付契约+注册表+内核+导出，编辑器迁移进 v0.12.1」——该切分已在 §4 预留。

### 9.3 语料 schema v3 一次性重生成 —— **决定：接受，且要求 diff 只增不改**

- 理由：自洽 golden 的语义是「全量一致」，分步迁移会让旧期望值与新 schema 并存漂移，直接违反「不背债」。
- 约束（写进施工单）：
  1. v3 对旧文件是**加法**：`blocks` 原样保留，新增 `syntax_version` / `constructs` / 可选 `expect.filtered`；
  2. 重生成单独一个提交；**任何非加法 diff 必须在提交说明里解释**（旧值本就对 → 生成器 bug；旧值本就错 → 归入对应构造修复并单列）；
  3. Rust 与 TS 两侧测试都断言 `version == 3`；
  4. 重生成前先跑旧 corpus 全绿作为对照基线。

### 9.4 外部 oracle —— **决定：引入，但只做「块级 + pinned + allowlist」**

- 理由：自洽语料防回归，防不了「两侧一起读错 spec」（本次审计的病根）。GFM spec 冻结在 0.29-gfm，是一次性导入、长期受益的资产。
- 范围与合规：
  1. 只导入**块级**样例（块边界/块类型/列表起始与紧疏/引用嵌套/围栏 info/表格列数与对齐/HTML 块/引用定义），不比对行内树（行内由自有语料 + 行内单测承担）；
  2. 生成脚本按 **pinned commit（记录 sha）** + 样例标签过滤，产物是 JSON 夹具，**不手改**；
  3. 文件级 license 头 + `THIRD_PARTY_LICENSES.md` 登记（CC-BY-SA 4.0：测试夹具、不随安装包分发、保留署名与同许可）；
  4. 已知分叉进 `tests/conformance/allowlist.json`，每条带原因与重估触发（不得静默 skip）；
  5. 挂 behavior 层，不进 28 步。
- 落地：v0.12.4 引入。若 license 或 CI 成本超出预期，唯一允许的降级是「保留生成脚本 + 语法快照不入库」，重估触发记入 debt。

### 9.5 v0.12.1 「基线零差异」 —— **决定：接受，作为硬验收**

- 理由：这是「等价迁移」唯一可信的证据；项目已有反例（G15：未解释差异不许重拍；v0.11.12 的 memo 实验因未解释项被放弃），沿用同一纪律。
- 定义与例外协议：
  1. 同一基线机、同一构建、同一组状态下逐张对比，差异必须为 0；
  2. 非零差异先查根因（IR 产出顺序 / 装饰合并 / 坐标偏移），**解释不到根因不得重拍**；确认是迁移引入的真实差异 → 该条不得进 v0.12.1，回到 IR 修正；
  3. 已知环境性非确定按既有清单核减，清单不放宽；
  4. v0.12.2 的有意行为变更才允许重拍，且逐条列 before/after + 人工逐屏对照。

### 9.6 决断的连带调整

- §0.4 与 §4 的 oracle 措辞已由「可选/待确认」改为「已决」。
- 施工单顺序固定：**ADR-0043 → spec v0.49 → 注册表/IR 类型 → 语料 v3 → 内核 → 导出 → 门禁**。
- 本文件在结论迁入 spec / ADR / debt / roadmap 后按维护规则 8 删除；根目录不留长期文档。

---

> **落地方式**：方案被采纳后，§0.3 的不变量与三形态规则进 spec §1/§2.7，§2 的架构进 architecture §7（或新增一节），版本与分期进 roadmap §1.3，债务映射进 debt.md，实施后按维护规则 8 删除本文件。
