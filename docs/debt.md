# 技术债台账

> 唯一维护处（`docs/README.md` 维护规则 9）。其余文档的「已知残余」一律改为引用本文件，不复述。
> **M5.5 政策（2026-12-15）**：硬化期的冻结/闭合/接受规则见 `docs/m5/hardening.md` §4；本文件只记条目与触发，批次映射见 `docs/m5/plan.md`（阶段收口后按规则 8 删除，历史按 `git show <commit>:<path>` 检出）。
> 注：本文件中的 `docs/m*/…` 证据与档案指针均为历史定位——M0–M3f 档案已按 docs/README 维护规则 8 删除，内容见对应 git tag；本台账的判定与数字本身仍有效。
>
> 字段：**编号 · 一句话 · 证据（文件:行号）· 处置**。
>
> **编号锚点不删**：已了结的条目保留编号、行内压成一句话——`docs/` 下有多处按编号引用本文件（B14 / B3 / B7 / B43 / B32 / A0 / C4 / C29 / G12 / G14 / G15 等），删编号会打断这些链接。
>
> 分类判据（来自 `PLAN-v0.10.1-v0.10.2.md` §2.1，原文件已按 docs/README 维护规则 8 删除，见 git tag `v0.10.1`）：
> - **A 类 · 契约违反型**：契约写了、实现没达标；会持续产生新缺陷。必须修，且先补门禁。
> - **B 类 · 文档漂移型**：同一事实多处各写一遍、部分已过期。必须修。
> - **C 类 · 结构型**：规模 / 边界 / 死资产；清理代价远超补丁。记台账，不在补丁内动。

## 0. 本版本的流程决断（record）

### 0.1 v0.9.1 未合入、未打 tag（**已收口：2026-12-10**）

- 事实（历史）：`branch-v0.10.0` 的提交序列为 `35e86d1 v0.9.1/s8-shell-spacing` → `d5b7d2a v0.10.0/s1-region-lines` → … → `756d897 v0.10.0/s4-adjacency`；当时最新 tag 为 `v0.9.0`，v0.9.1 的 8 个提交从未合入 `main`、从未打 tag。
- 依据：AGENTS.md 版本判据反模式第 1 条；ADR-0032 `docs/decisions.md:581` 声明的 `gates-final.txt` 不存在。
- **收口（2026-12-10，用户确认）**：`main` 从 `v0.9.0` 线性快进到 `v0.10.2`，并在四个版本的末端提交上打 annotated tag：`v0.9.1` @ `35e86d1`（8 个提交）、`v0.10.0` @ `756d897`（4 个提交）、`v0.10.1` @ `5fdc1ae`（2 个提交）、`v0.10.2` @ v0.10.2 的收口提交（5 个提交）。四个提交的版本号逐一核对为 0.9.1 / 0.10.0 / 0.10.1 / 0.10.2。
- **验收依据（如实记录）**：v0.10.2 跑过完整 28 步 release 门；v0.9.1–v0.10.1 是其**祖先树**，各自在开发期跑过 commit/behavior 门，但**没有独立的 release 证据**。重估触发：在对应 tag 上 `--out <version>/gates-final.txt` 重跑（约 40 分钟）。
- 版本分支已按纪律删除。

### 0.2 补丁分支的建点偏离（record，已随 §0.1 收口失效）

- 计划 §3.2 要求「从 `main` 新建 `branch-v0.10.1`」。实际从 `branch-v0.10.0` 的 HEAD 新建。
- 等价性论证：`main` 当时停在 v0.9.0，尚未含 v0.9.1 / v0.10.0 的提交；`branch-v0.10.1` 的内容必须建立在 M3f（v0.10.0）已落地的树之上。从 HEAD 建分支得到的内容与「v0.9.1、v0.10.0 依次合入 main 后再开分支」**逐字节等价**。
- 处置：**接受**（一次性代价，已在 §0.1 收口）。

### 0.3 D6 的代码注释项挪到 v0.10.2（record）

- 计划 D6 含 3 处代码注释失真（`src/shell/breakpoints.ts:4-6`、`crates/iris-core/src/export/mod.rs:7`、`src/editor/longformViews.ts:545`）与 2 处代码内 160ms 注释（`App.tsx:2700`、`BacklinksPanel.tsx:42`）。
- 决断：这些改动触及 `src/**` / `crates/**`，会让 v0.10.1 从「只跑 commit 层」变成「commit + behavior」，违背「纯文档补丁」的可独立验收性。**全部挪到 v0.10.2 的 S4**。
- v0.10.1 只保留纯文档侧的时长订正（`docs/design/README.md:97`）。

### 0.4 补丁版本改 spec 不升 spec 版本号（先例）

- `docs/spec.md:495` 的 §6 行版本列写 `v0.46`（当时版本），而头部已升至 `v0.47`。即：**补丁的 spec 改动登记在当前版本号下，不 bump**。此后各补丁沿用。

### 0.5 v0.11.0–v0.11.3 随 v0.11.4 一起进 `main`，**不打 tag**（record）

- 事实：`branch-v0.11.0` → … → `branch-v0.11.4` 线性堆叠在 `main`（v0.10.2）之上。**只给 v0.11.4 打 annotated tag**——v0.11.0–v0.11.3 从未独立跑过 release 门，给它们打 tag 等于宣称「已验收」，而 v0.11.0 还是 M4 小版本。
- 与 §0.1 的差别：v0.9.1–v0.10.1 当年**打了 tag**（用户确认的收口方式），本轮**不打**。
- 验收依据：v0.11.4 跑过完整 28 步 release 门；v0.11.0–v0.11.3 是其**祖先树**，**没有独立的 release 证据**。
- 门禁：规则 27（roadmap §1.3 分支状态 ↔ `git tag`）此前把「已合入」也当作 tag 存在的依据，会把「已合入，未打 tag」这种合法状态判成红；v0.11.4 收窄为**只按 tag 措辞判**。

### 0.6 v0.11.8 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.7` 的 HEAD（`17bd083`）新建 `branch-v0.11.8`。`main` 当时停在 v0.11.6，尚未含 v0.11.7 的 9 个提交；v0.11.8 的内核冗余清理必须建立在 v0.11.7 的基线与夹具之上。从 HEAD 建分支与「先合入再开分支」**逐字节等价**。
- 代价：v0.11.7 与 v0.11.8 都**没有独立的 release 证据**；按 §0.5 先例，序列收口时只给末端版本打 tag。
- 处置：**接受**（与 §0.2 同型的流程代价）。

### 0.7 v0.11.9 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.8` 的 HEAD 新建。v0.11.9 的锁分层必须建立在 v0.11.8 的索引调优之上（`incremental_vacuum` / 预编译语句 / `index_file_with` 都是它要保留的语义）。代价同 §0.6。处置：**接受**。

### 0.8 v0.11.10 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.9` 的 HEAD 新建。v0.11.10 的并行 parse 必须建立在 v0.11.9 的锁分层之上（`read_parts` / `long_op_parts` / 锁外自由函数）。代价：v0.11.7–v0.11.10 都无独立 release 证据。处置：**接受**。

### 0.9 v0.11.11 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.10` 的 HEAD（`f2217d0`）新建。v0.11.11 的冗余消除必须建立在 v0.11.10 的解析器与导出管线之上。代价：v0.11.7–v0.11.11 无独立 release 证据。处置：**接受**。

### 0.10 v0.11.12 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.11` 的 HEAD（`b6ebee4`）新建。v0.11.12 的前端冗余消除与 v0.11.11 的内核改动互不依赖。代价：v0.11.7–v0.11.12 无独立 release 证据。处置：**接受**。

### 0.11 v0.11.13 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.12` 的 HEAD（`91cce6a`）新建。v0.11.13 是本轮序列的**末端版本**，其契约订正与资产决定建立在 v0.11.10–12 的实测之上。代价：v0.11.7–v0.11.12 无独立 release 证据；v0.11.13 跑完整 28 步发布门并打 tag。处置：**接受**。

### 0.12 v0.11.14 建点记录：从 `main` 新建（合规）

- 从 `main` 的 HEAD（`ec5e4d9`，即 v0.11.13 的合入提交）新建 `branch-v0.11.14`。本版是对 v0.11.13 收口时暴露的发布门自检缺陷的补丁修复。
- v0.11.14 跑完整 28 步发布门并打 tag；v0.11.13 的 gates.txt 保留为历史证据。

### 0.13 v0.11.15 建点记录：从 `main` 新建（合规）

- 从 `main` 的 HEAD（`9b596ba`，即 v0.11.14 的合入提交）新建。本版是对 v0.11.10–v0.11.13 验收中反复踩到的假回归问题的补丁修复。v0.11.15 跑完整 28 步发布门并打 tag。

### 0.14 v0.11.16 建点记录：从 `main` 新建（合规）

- 从 `main` 的 HEAD（`aac9954`，即 v0.11.15 的合入提交）新建。本版是补 v0.11.12 未做的前端 memo 化。v0.11.16 跑完整 28 步发布门并打 tag。

### 0.15 v0.11.17 建点记录：从 `main` 新建（合规）

- 从 `main` 的 HEAD（`f4b9506`，即 v0.11.16 的合入提交）新建。本版是纯文档订正（debt G15 定案 + v0.11.16 result.md 追加 + roadmap §1.3 登记），无行为变化。
- **门禁取舍**：按铁律 10 的分层，纯文档改动由 `changed-tier.sh` 路由到 commit 层（debt G10 记为「接受」）；**未跑 28 步发布门**——本次改动不含行为与视觉契约，跑它 40 分钟不提高质量。

### 0.16 v0.11.21 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.20` 的 HEAD（`81b1b16`）新建 `branch-v0.11.21`（与 §0.2 / §0.6 同型）。v0.11.20 的列表呈现与缩进尚未合入 `main`；v0.11.21 的 Markdown 写入安全必须建立在同一棵树上（`linkCompletion.ts` / `tableGrid.ts` / `dialect.ts` 的行号与上下文）。
- 代价：v0.11.20 与 v0.11.21 都还没有独立 release 证据；按 §0.5 先例，序列收口时只给末端版本打 tag。处置：**接受**。

### 0.17 v0.11.22 / v0.11.23 建点记录：从 `main` 新建（合规）

- v0.11.22 首提交 `3bae4b2` 的父提交 = `b2da851` = tag `v0.11.21`；v0.11.23 首提交 `7943192` 的父提交 = `d3a4a54` = tag `v0.11.22`。v0.9.0 之后 `main` 无 merge 提交、线性快进，故两个父提交即当时 `main` 的 HEAD → **两版均合规，无建点偏离**，本节仅为留痕。

### 0.18 v0.12.0 开档：M4 收口与 M5 插入（record）

- M4（打磨）以 **v0.11.23** 收口：v0.11.x 补丁序列末端版本为 v0.11.23，**v0.11.24 不再发布**。
- DoD 差异如实记录：M4 的「连续一周只使用 Iris」为 **PARTIAL**（仅第 1 天，见 G13）——义务转入 M5 的 dogfood 日志（`docs/m5/dogfood.md`），作为 v0.12.x 证据之一；不以伪造日志补齐。
- B46（M4 验收清单三件交付物不存在）**作废**：需求并入 M5 验收档案（`docs/m5/`），不单独立项。
- `docs/m4/**`（README / plan / dogfood / evidence）按 [docs/README.md](README.md) 维护规则 8 删除（历史在 tag `v0.11.19`–`v0.11.23` 与提交信息中）；`CURRENT_MILESTONE_DIR` 切到 `docs/m5`。
- M5（语法体系地基，v0.12.0）为插入里程碑：v1.0.0 的位置与发布门不变；本阶段**不以进入 v1.0.0 为目标**（用户 2026-12-13 明确）。
  - **后续（2026-12-17，[ADR-0053](decisions.md)）**：本条「v1.0.0 的位置与发布门不变」已被推翻——v1.0.0 与阶段序列解绑，改为**独立立项**的发布门槛（阶段收口、债务清零、门禁全绿都不是准入条件）；原句保留为历史记录，不改写。

### 0.19 v0.12.18 / v0.12.19 / v0.12.20 建点偏离：未从 `main` 新建（record）

- 建点：`branch-v0.12.19` 从 `branch-v0.12.18` 的 HEAD（`c2b1e3c`）新建，`branch-v0.12.20` 从 `branch-v0.12.19` 的 HEAD（`15b91f3`）新建；二者均非从 `main` 新建（`branch-v0.12.18` 自身从 `main` 的 `1b992b2` 新建）。三条分支**均未合入 `main`、均无 tag**；`main` 仍停在 v0.12.17 合入后的文档提交（`1b992b2`）。
- 等价性论证：v0.12.18（B7a 门禁可靠性与完备性）、v0.12.19（B7b A 类处理）、v0.12.20（B7c 债务收口与验收）是**同一 B7 批次的三段**，后段依赖前段的判据与交付；从上一版 tip 新建与「先合入再开下一版分支」逐字节等价。**三版不可独立验收**，不能只合入其中一段。
- 代价：无法只合入 v0.12.19 而不带 v0.12.18；三条分支均无 tag。
- 处置：**已执行**——发布门 28 步全绿零 SKIP（证据 `docs/m5/evidence/v0.12.20/gates.txt`，随删档进入 git 历史：`git show 5d92525:docs/m5/evidence/v0.12.20/gates.txt`）后，三版随 `branch-v0.12.20` **一次性合入 `main`**（合并提交 `7d2fa27`）；tag 按用户指示不补；**后续版本分支必须从 `main` 新建**。

## A 类 · 契约违反型（76 项；A68–A70 为 M5.5 新增，状态以表内为准）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| A0 | ~~**索引体积预算在真实形状下不达标**~~ | `docs/spec.md:417`（分档 + WAL 口径）；`docs/roadmap.md:183`（「关闭 debt A0」） | **已修**（v0.11.13）：spec §4.1 改按语料形状分档。**残余**（保存路径不截断 WAL）已写进 spec §4.1，不另立条目 |
| A1 | ~~编辑器文本选区不可见~~ | `src/editor/DocEditor.tsx:199-204` | **已修**（v0.10.2 S3-1） |
| A2 | ~~⌘K 选中行不可见~~ | `src/shell/CommandPalette.module.css:51-53` | **已修**（v0.10.2 S3-2） |
| A3 | ~~⌘P 选中行不可见~~ | `src/shell/UnifiedSearch.module.css:96-109`（v0.11.19 并入） | **已修**（v0.10.2 S3-2） |
| A4 | ~~搜索结果选中行不可见~~ | 同上 | **已修**（v0.10.2 S3-2） |
| A5 | ~~表格选中单元格不可见~~ | `src/editor/editor.css:278-281` | **已修**（v0.10.2 S3-2） |
| A6 | ~~补全弹窗选中项不可见~~ | `src/editor/DocEditor.tsx:379-383` | **已修**（v0.10.2 S3-2） |
| A7 | ~~`PropertiesPanel` 添加菜单 hover 1.01:1~~ | `src/shell/PropertiesPanel.module.css:267-269` | **已修**（v0.10.2 S3-3；v0.11.0 改回 `--hover` 压暗极性，成因已消除） |
| A8 | ~~⌘K 行 hover 1.01:1~~ | `src/shell/CommandPalette.module.css:47-49` | **已修**（v0.10.2 S3-3） |
| A9 | ~~⌘P 行 hover 1.01:1~~ | `src/shell/UnifiedSearch.module.css:105-107` | **已修**（v0.10.2 S3-3） |
| A10 | ~~搜索结果行 hover 1.01:1~~ | 同上 | **已修**（v0.10.2 S3-3） |
| A11 | ~~导出格式 chip hover 1.01:1~~ | `src/shell/ExportDialog.module.css:45-48` | **已修**（v0.10.2 S3-3） |
| A12 | ~~视图工具条按钮 hover 1.01:1~~ | `src/shell/ViewPane.module.css:79-82` | **已修**（v0.10.2 S3-3） |
| A13 | ~~表格数据行 hover 1.01:1~~ | `src/shell/ViewPane.module.css:231-233` | **已修**（v0.10.2 S3-3） |
| A14 | ~~看板卡 hover 1.01:1~~ | `src/shell/BoardPane.module.css:100-104` | **已修**（v0.10.2 S3-3） |
| A15 | ~~单元格编辑器 chip hover 1.01:1~~ | `src/shell/CellEditor.module.css:79-84` | **已修**（v0.10.2 S3-3） |
| A16 | ~~`.ghost` 按钮 hover（paper 专用）1.01:1~~ | `src/shell/components/Button.module.css:96-98` | **已修**（v0.10.2 S3-3） |
| A17 | ~~`.secondary` 按钮双面使用，paper 上 hover 空操作~~ | `src/shell/components/Button.module.css:66-69` | **已修**（v0.10.2 S3-3，改走边框色） |
| A18 | ~~块 ID 徽记把 `--hover` 当**静态底色**用~~ | `src/editor/DocEditor.tsx:217-240` | **已修**（v0.10.2 S3-3） |
| A19 | **反链当前项 hover 零反馈**：`.item:hover` 仍在 `.item[data-current="true"]` 之前，同特异度 (0,2,0) 后者胜出 | `src/shell/BacklinksPanel.module.css:117-124` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：选中规则后补 `.item[data-current="true"]:hover/:focus-visible { box-shadow: var(--cursor-ring) }`；设计门禁新增规则 23（选中项 hover 必须可见，`check-design-consistency.sh` + 自检夹具） |
| A20 | **大纲当前项 hover 零反馈**（同 A19） | `src/shell/BacklinksPanel.module.css:256-264` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：同 A19，`.outlineItem[data-current="true"]:hover/:focus-visible` 加 `--cursor-ring` |
| A21 | **设置导航当前项 hover 零反馈**：`.navItem:hover` 仍在 `.navItem[aria-current="page"]` 之前 | `src/shell/SettingsPanel.module.css:60-70` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：同 A19，`.navItem[aria-current="page"]:hover/:focus-visible` 加 `--cursor-ring` |
| A22 | **视图分区选中项 hover 零反馈**：`.dbItemSelected:hover` 存在但解析到 `--raised`，与选中态同值 → 无可见变化 | `src/shell/FileTree.module.css:475-487` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：选中面与 hover 拆分；hover 保留 `--raised` 底并加 `box-shadow: var(--cursor-ring)` |
| A23 | ~~toast 退场用 `--ease`（契约要求 `--ease-in`）~~ | `src/App.module.css:299-303` | **已修**（v0.10.2 S4-1） |
| A24 | ~~侧栏筛选框无焦点环~~ | `src/shell/FileTree.module.css:138-141`（`searchTrigger`；筛选框已随 v0.11.19 撤销） | **已修**（v0.10.2 S3-8） |
| A25 | ~~callout 渲染泄漏原始类型关键字~~ | `src/editor/longformViews.ts:227-236` | **已修**（v0.10.2 S3-11） |
| A26 | ~~右栏 tab 激活态 2px 墨线逃过规则 16~~ | `src/shell/BacklinksPanel.module.css:50-55`；`scripts/check-design-consistency.sh:1150-1157` | **已修**（v0.10.2 S3-5 + 规则 16b；现为状态选择器**豁免**而非改写） |
| A27 | ~~**CM6 基础主题盖过 editor.css 的单类行规则**~~（§3.5 的引用 / 代码块 / 分割线 / 段距 / 标题边距在真实浏览器里从未生效） | `src/editor/editor.css:500-698`（全部 `.cm-line.cm-ink-*`）；`src/editor/__tests__/listRender.test.ts:256-277` | **已修**（v0.11.20） |
| A28 | ~~**交叉引用 span 在实体后漂移**~~ | `crates/iris-core/src/parser.rs:1293` / `:1396`；`tests/corpus/m3-inline-spans.json` | **已修**（v0.11.21：Text 节点改扫源切片，双侧锁 span） |
| A29 | ~~**转义交叉引用/脚注引用被当成真引用**~~ | `crates/iris-core/src/parser.rs:1384-1396`；`src/editor/dialect.ts:144-145` | **已修**（v0.11.21：按 `[` 前连续反斜杠奇偶跳过） |
| A30 | ~~**HTML 合并表命名实体二次转义**~~ | `src/editor/htmlEntities.ts`；`src/editor/tableGrid.ts:12,202` | **已修**（v0.11.21：共用完整 HTML5 命名实体解码，越界/NUL fail-closed） |
| A31 | ~~**多行公式块被拆成段落/列表**~~ | `crates/iris-core/src/parser.rs:685-689` / `:882-885`；`tests/corpus/m3-math-blocks.json` | **已修**（v0.11.22：启用 comrak `math_dollars` + `math_dollars_block`，双侧对拍） |
| A32 | ~~**表题注在段落续行两侧相反**~~ | `src/editor/dialect.ts:599,626,683`（`paraOpenBefore`） | **已修**（v0.11.22） |
| A33 | ~~**跨行行内代码第二行仍扫方言**~~ | `src/editor/dialect.ts:216`（`inlineCodeRanges`）+ `:270`（按行掩码） | **已修**（v0.11.22；v0.11.23 修掉其引入的回归 A35） |
| A34 | ~~**导出 HTML 表子集外构造静默丢内容**~~ | `crates/iris-core/src/export/filter.rs:293-307` / `:1559-1692` | **已修**（v0.11.22：导出侧子集闸门显式 `EXPORT_FAILED`） |
| A35 | ~~**v0.11.22 回归：未闭合反引号 run 终止全篇代码掩码**~~ | `src/editor/dialect.ts:258-265`；`src/editor/__tests__/inlineCodeRanges.test.ts` | **已修**（v0.11.23：未匹配 run 只跳过自身） |
| A36 | ~~**行内公式与 comrak 分叉**~~ | `src/editor/longform.ts:218-220`（按 comrak `scan_to_closing_dollar` 重写） | **已修**（v0.11.23） |
| A37 | ~~**单行 `$$x$$` 块归属与 spec 细则冲突**~~ | `docs/spec.md:207` / `:219`；`tests/corpus/m3-math-blocks.json` | **已修**（v0.11.23：spec 明确「独占段落（可带 trailer）且整行仅一个展示式」是 Math 块） |
| A38 | ~~**HTML 表属性 tokenizer 两侧不一致**~~ | `crates/iris-core/src/export/filter.rs:1617`；`src/editor/tableGrid.ts:264` | **已修**（v0.11.23：同一 tokenizer，值只允许 ASCII 数字） |
| A39 | **容器内 Math 块 / 跨行行内 Math 两侧未对齐**：comrak 在 `> $$`、列表内 `$$` 产 MathBlock，编辑器只按裸行扫描；`$a⏎b$` comrak 产 Math，编辑器行内扫描遇换行停止 | `src/editor/longform.ts:144-210` / `:251`；`crates/iris-core/src/parser.rs`（comrak math 选项） | **延后（v0.12.19 B7b，写四元组）**：理由——容器/跨行 Math 契约未定，inline widget 跨行需先验证 CM6 约束；代价/收益——改动跨解析与装饰层，本批收益低于回归风险；可观测触发——用户编辑容器内/跨行 Math 时报告错位，或语料加入对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后，不随 B7b 扩范围 |
| A40 | **行内代码不能跨块边界**：`inlineCodeRanges` 只以**空行**判块边界，仍会把跨围栏/标题/列表边界的反引号配对 | `src/editor/dialect.ts:216-265`（`:233-241` 注释只提空行） | **延后（v0.12.19 B7b，写四元组）**：理由——需要 GFM 树 InlineCode 边界或显式块边界，先与 A33 统一口径；代价/收益——跨树/块边界实现复杂，本批不扩范围；可观测触发——用户代码片段跨块边界被误配对，或 GFM 语料出现对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后 |
| A41 | **v0.11.23 后剩余非阻塞 Math 边界**：缩进 trailer `$$x$$⏎  ^abcde` 两侧不一致；容器内 fenced math 内核有 MathBlock、编辑器无 range；无管道表头单列表 / 脚注定义内 link-ref 等 Lezer 与 comrak 扩展差异；fenced math 在段落行后 + trailer 的 blockIds 徽记丢失 | `src/editor/longform.ts` / `blockIds.ts` / `dialect.ts`；`crates/iris-core/src/parser.rs` | **延后（v0.12.19 B7b，写四元组）**：理由——发布不阻塞，需按 A39/A40 记录并补语料；代价/收益——Math 边界长尾差异，本批只收口 A 类明确违反；可观测触发——用户报告 Math 边界错位、或双语料新增对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后并补语料 |
| A42 | **未引用脚注定义块折叠后无页边注**：折叠遍历 `d.footnotes`（含 `number: null`），页边注只遍历 `d.footnoteRefs` → 宽屏下正文与页边都看不到内容 | `src/editor/longformViews.ts:829` vs `:956` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：折叠遍历与窄屏文末列表都过滤 `number === null`；无引用定义保持源码可见，正文/页边/文末不重复；`longformViews.test.ts` 覆盖 |
| A43 | **公式/mermaid 层不读 `claimedRanges`**：只掩码围栏与行内代码，不识别表格块与 HTML 块 → 单元格内 `$x$` 在源码态被渲染成公式（与 `tableCellInline` 的「公式不渲染」提示自相矛盾）；HTML 块内 mermaid 被渲染；与表格整块 block replace 形成嵌套替换 | `src/editor/longformDecor.ts`（`buildState` 不读 `claimedRanges`，`:275` 只导出本层区间）；`src/editor/longform.ts:46` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：`buildState` 用模型层 `structuralClaimRanges`（表格块 / HTML 块 / frontmatter）过滤，不依赖其它 field 更新顺序；`longformDecor.test.ts` 覆盖表格内公式 / HTML 内 mermaid |
| A44 | **装饰层「光标进入」判据不一**：长文视图 / 公式层 / 表格层 / frontmatter 用 `selection.main`，标记层与 HTML 块用 `selection.ranges` → 多光标时两层状态相反 | `src/editor/longformDecor.ts:156`、`longformViews.ts:648`、`tableViews.ts:476,585,605`、`blockIds.ts:566,649`、`frontmatterFold.ts:82` vs `markerHide.ts` / `htmlBlocks.ts:111` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：longformDecor / longformViews / tableViews / frontmatterFold / irisBlockDecor 统一为 `state.selection.ranges` 任一选区严格 overlap；行为测试覆盖多光标；spec §3.1 已澄清（§6 登记） |
| A45 | **`linkDisplay` 不让位表格块**：`claimedByDialect` 只查 `footnoteRefs` / `crossrefs` → 表块内链接仍产出 `[` / `](目标)` 的 replace + 原子区间，与表格整块 block replace 嵌套 | `src/editor/linkDisplay.ts:207-218` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：`claimedByDialect` 增读模型结构占位（表格块 / HTML 块 / frontmatter），表块内链接不再产出嵌套 replace；`linkDisplay.test.ts` 覆盖 |
| A46 | **让位清单缺「行尾 ID」**：§3.1 让位规则明列行尾 ID，`claimedRanges` 只有 4 个 accessor + frontmatter，`blockIds.ts` 未导出任何 replaced-ranges 访问器 | `src/editor/markerHide.ts`（`claimedRanges`）；`src/editor/blockIds.ts` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：`blockIds.ts` 导出 `blockIdsReplacedRanges` 并入 `claimedRanges`；`markerHide.test.ts` 覆盖 |
| A47 | **围栏起始允许任意缩进**：用 `line.trimStart()` 判围栏，缩进 ≥4 的 ````mermaid` 在编辑器渲染成图，内核按缩进代码块处理 | `src/editor/longform.ts:90`；对照 `src/editor/dialect.ts` 的 `relIndent < 4` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：围栏起始 `indentColumns < 4` 才开围栏；`longform.test.ts` 覆盖 |
| A48 | **两处行内代码掩码实现不同**：`longform.ts` 用正则（不处理转义反引号、不处理空片段），`dialect.ts` 用状态机 | `src/editor/longform.ts:33-34` vs `src/editor/dialect.ts:216-265` | **已实现，待基线机视觉验收（v0.12.19 B7b）**：`longform.ts` 删除本地正则，复用 `dialect.inlineCodeRanges` 状态机（在已掩码围栏/代码块的文本上）；`longform.test.ts` 覆盖 |
| A49 | ~~**导出 reader 方言未显式声明**：`-f markdown` 依赖 Pandoc 默认扩展，造出 Iris 契约不含的上下标 / 智能标点 / 隐式 figure（GFM 审计 P0-1）~~ | `crates/iris-core/src/export/mod.rs`（`EXPORT_READER`） | **已修（v0.12.0 S5）**：显式 pin + 围栏归一化 + 裸自动链接按 IR 重写 + 图题注显式 raw figure；黄金三件套重拍（ADR-0043） |
| A50 | ~~**自动链接未兑现「链接呈现」**：裸 URL 只染色、不可点 / 无悬停 / 无 `role=link`（spec §2.7.1 v0.49 已写死）~~ | `src/editor/linkDisplay.ts`（自动链接分支）；`src/editor/linkHover.ts`（`autolinkCardDom`） | **已修（v0.12.14 B6a）**：IR `autolink` 构造补 `role=link` + `tabindex` + 悬停卡（外部 URL 只悬停，不打开——A71）；尖括号显隐沿用 markerHide。测试：`linkDisplay.test.ts`「A50 自动链接呈现」4 条 + `linkHover.test.ts` 1 条；见 `m5/evidence/v0.12.14/result.md` |
| A51 | ~~**引用式链接假呈现**：lezer 不校验引用定义，`[foo]` 无定义仍产 `Link`，`linkDisplay` 无条件隐藏括号~~ | `src/editor/linkDisplay.ts`（`LINK_CONSTRUCT_IDS` 门控）；`src/editor/ir.ts`（无构造即解析失败） | **已修（v0.12.14 B6a）**：装饰以「存在覆盖同区间的 IR 链接构造」为单一判据，无构造 → 原文呈现（含 `[[wikilink]]`）；未解析引用式图片 → alt 文本 + 显式提示；定义行保持源码可见。测试：`linkDisplay.test.ts`「A51」5 条 |
| A52 | ~~**表格后紧跟 `---` 两侧分叉**：编辑器整块 SetextHeading2，内核 Table + ThematicBreak~~ | `src/editor/tableUnderline.ts`（新）；`src/editor/ir.ts` / `dialect.ts`；语料 `table-then-thematic-break` / `table-then-equals-line` / `table-then-blank-thematic-break` | **已修（v0.12.14 B6a）**：以 GFM/comrak 为准——`---` = 分割线、`===` 并入表；解析前等长掩码 + 合成/延长构造，方言分类器同步守卫；三条语料双侧 IR 对拍（`irCorpus` 71 例严格 toEqual）。测试：`a52TableUnderline.test.ts` 9 条 |
| A53 | ~~**视图 / 属性语法未登记**：`iris` 查询块无三形态、内核与外壳各扫描一次；`type: view` 键集未入构造表~~ | `crates/iris-core/src/view.rs`（`ViewNoteModel` / `view_note_model`）；`src/shell/ViewPane.tsx`；`src/shell/viewNote.ts`（只剩展示层排序） | **已修（v0.12.14 B6a + v0.12.15 B6b）**：spec §2.6 / §2.7.2 登记 `iris_query_block` / `view_note`（v0.12.0）；围栏渲染器注册表 + 编辑器摘要（v0.12.14）；只读 IPC `view_note_model`（ADR-0043 决定 7 兑现，`syntax::iris::scan` 唯一实现）替代外壳手写扫描（v0.12.15）。测试：`view.rs` note_model 6 条、`ViewPane.test.tsx` +3 |
| A54 | **GFM 符合度无外部看守**：语料 expected 由内核自生成，发布门无 Markdown 检查（步数与顺序见 `AGENTS.md` 铁律 10） | GFM 审计 §4.3；[decisions.md](decisions.md) ADR-0051 | **延后（v0.12.14，ADR-0051 修订 ADR-0043 决定 8）**：现有固定夹具 + 注册表完备性门禁 + 双侧 IR 对拍继续承担看守；外部 13 类块级 oracle 明确延后，不伪造覆盖报告。四元组见 ADR-0051（触发：第二维护者 / GFM 升级争议；复核点：M5.5 收口（v0.12.20）复核，仍延后） |
| A55 | ~~**导出回归：callout / 表题注内的裸链接让整篇导出硬失败**；callout 正文按「含三反引号」逐行归一化静默删内容；URL 含 `>` 产出畸形 angle destination~~ | `export/filter.rs`（(11a) 无覆盖守卫 / (11) 逐行扫描 / destination 未转义） | **已修（v0.12.0 收口）**：(11a)/(11b) 移到 callout 之前 + 覆盖守卫；`www.` 窄重写 + 百分号转义；scheme URL 与邮箱交 reader（ADR-0044）；回归语料 7 条 + 黄金场景 |
| A56 | ~~**引用块 / 列表项内的图题注 raw figure 静默丢图** + 产物出现字面 `#figure(...)` + `[@fig:id]` 变死链；`verify_images_materialized` 看不见 raw 块里的图~~ | `export/filter.rs`（图题注 replacement 续行无容器前缀） | **已修（v0.12.0 收口）**：续行补容器前缀；raw 块图片名单单独校验；黄金场景 `figure-in-blockquote` |
| A57 | ~~**IR `owner` 索引在 `finish()` 排序后失效**（实测自指 / 指向 callout），全仓零断言~~ | `syntax/build.rs`（`push` 返回排序前下标） | **已修（v0.12.0 收口）**：排序后重映射 + `tests/syntax_semantics.rs` 归属不变量 |
| A58 | ~~**IR `diagnostics` 恒空**（唯一生产者被 `body_offset > 0` 门挡住，而 `frontmatter_error` 只在 `body_offset == 0` 时出现）~~ | `syntax/build.rs` | **已修（v0.12.0 收口）**：诊断移出该分支 + 断言 |
| A59 | ~~**引用定义扫描四类错**：段落续行假阳、无目标假阳、多行定义只取首行、引用块内漏判~~ | `syntax/build.rs`（`push_reference_definitions`） | **已修（v0.12.0 收口）**：容器感知 + 续行 + 与 comrak 段落交叉校验（fail-closed + `refdef_ambiguous` 诊断）+ `[^label]` 一律按脚注 |
| A60 | ~~**`iris` 识别口径与 spec §2.6 不符**：`~~~` 与带空格 info 不认；代码块内的 ````iris``` 误判为查询块~~ | `syntax/iris.rs` | **已修（v0.12.0 收口）**：围栏感知 + 顶层判定 + `~` / trim info；残余：列表项内围栏无法在纯文本扫描里区分（M5.5 B2 / v0.12.9 由语法树裁定） |
| A61 | ~~**未知命名实体被标成 `entity`**（无 known 标记，spec 要求保持字面）；**嵌套图片的引用式链接误判为 `link_inline`**~~ | `syntax/build.rs`（`push_entities` / `bracket_shape`） | **已修（v0.12.0 收口）**：`Entity { known }`（HTML5 实体表）+ 括号配对判定 |
| A62 | ~~**注册表四个策略枚举零消费且与实现矛盾**：三处 `Stripped` 构造过滤器实际保留；`html_table` 登记 `ExplicitFailure` 而实际映射成功~~ | `syntax/registry.rs`；`tests/syntax_registry.rs` | **已修（v0.12.0 收口）**：新增 `Metadata` / `MappedOrExplicitFailure`；过滤器剥离 HTML 注释与未引用定义；策略对拍门禁（Stripped ↔ `expect_filtered`、BlockRewrite ↔ fail-closed 测试） |
| A63 | ~~**R7 漏 `ensureSyntaxTree(`**（施工单明列三条入口只实现两条）、白名单按 basename 匹配、「只减不增」无机械约束~~ | `scripts/check-boundaries.sh` | **已修（v0.12.0 收口）**：正则补第三支 + 相对路径匹配 + 冻结集合断言 + 三条负向自检夹具 |
| A64 | ~~**无 parse 次数断言 + 会话级导出重复解析**（mermaid 预检与导出各自 `expand_embeds_parsed`）~~ | `parser.rs` / `session.rs` / `export/*` | **已修（v0.12.0 收口）**：线程局部 `parse_stats()` + `ExportPre` 复用 + `tests/export_single_parse.rs` |
| A65 | ~~**S5 人工抽检记录缺失**（m5/README 却标「完成」）~~ | `tests/golden/m3-export/README.md`；`docs/m5/evidence/v0.12.0/result.md:10,25` | **已修（v0.12.0 收口）**：记录入库；PDF 文本层已按同一 pypdf 口径零 diff（v0.12.0 result） |
| A66 | ~~**I12「双侧语料」只有 Rust 一侧**，spec 无迁移期豁免（I11 有）→ 冻结契约与实现冲突~~ | `docs/spec.md` I12 / §2.7.2 | **已修（v0.12.8 B1）**：TS IR 构建器 `editor/ir.ts` + `syntax-constructs.ir.json` 全量对拍 + md 语料 expected 对拍；B2 只负责装饰层消费与旧白名单清零 |
| A67 | ~~**GFM 表格 `BlockRewrite` 无 fail-closed 测试**：升格/降格写回由 TS 侧执行（`table.mergeCells` 返回宿主意图），Rust 侧只有网格语义语料~~ | `crates/iris-core/src/commands.rs`；`src/editor/tableGrid.ts`；`src/editor/__tests__/tableGrid.test.ts` | **已修（v0.12.0 收口）**：注册表 `fail_closed_test` 支持 `ts:` 前缀，指向 TS 侧既有 fail-closed 测试「存在合并时拒绝降格 GFM（丢合并的转换必须拒绝）」；门禁按前缀扫 `src/**/__tests__/*.test.ts`，`table` 移出待办清单 |
| A68 | ~~**CRLF 保存后索引 size 与磁盘不一致**：写盘编码为 CRLF，索引记录 LF 长度，下次开库被误判为已变更并重索引~~ | `crates/iris-core/src/write.rs:388-401`、`session.rs:424-429`、`index.rs:1059`、`vault.rs:241-246`、`index.rs:3050` | **已修（v0.12.10 B3）**：`WriteResult` 增 `bytes`（实际落盘字节，含 CRLF 编码），六处 `after_write` 全部改传 `result.bytes`；`documents.size/hash` 与磁盘一致，重开对账只做 hash 校验不重索引。测试 `session::tests::crlf_save...` / `crlf_freeze...`、`property_set::crlf_preserved_on_disk`、`rename::crlf_inlink_rewrite_keeps_index_in_sync`；见 `m5/evidence/v0.12.10/result.md` |
| A69 | ~~**`editorText` 成为第二文档真相**：外部重载文本与旧 prop 等值时 `DocEditor` 不替换缓冲；`returnToView` 可能用旧文本渲染视图~~ | `src/App.tsx:226,270,858,983`、`src/editor/DocEditor.tsx:461,766` | **已修（v0.12.12 B5-E）**：App 增 `docRevision`，所有权威文本替换走 `commitEditorText`（5 处 `setEditorText` 收口）；`DocEditor` 在 `text` 等值时按 revision 仍整块替换（同 text 同 revision 不清用户输入）；`returnToView` 前取 `editorViewRef` 最新缓冲同步。测试：`DocEditor.test.tsx` revision 用例、`App.test.tsx`「B5 E」两条（等值重载 / 源码往返）；见 `m5/evidence/v0.12.12/result.md` |
| A70 | ~~**长异步后无会话复检即 `attachDoc`**：冻结/属性写回/改链在 await 后可能切回旧文档~~ | `src/App.tsx:983`（`attachDoc` 的 optional expected-session 守卫）、await 前捕获会话的 5 个调用点 | **已修（v0.12.12 B5-F）**：await 前捕获 `docSession.ref.current`，`attachDoc(..., expected)` 首行用 `===` 复检（含 captured null）；冻结 / reattach / 属性写回 / createDoc / 另存副本 / selectDoc 全部纳入；stale 只跳过 UI 重挂，磁盘/索引照常。测试：`App.test.tsx`「B5 F」两条 deferred（冻结、属性写回中途切到 b.md 后仍停在 b）；见 `m5/evidence/v0.12.12/result.md` |
| A71 | **外部 URL 点击打开未兑现**：spec §2.7.1 写「可点」，v0.12.14 起内部目标可跳转、外部 URL 只悬停不打开（用户裁决：不引入系统 opener 能力） | `src/editor/linkDisplay.ts`（`linkActivationExtension`）；`docs/spec.md` §2.7.1 点击口径 | **延后（v0.12.14）**：理由——打开外部 URL 需要系统 opener 能力，与「核心零网络 / 能力只属于插件」的铁律 2 与 I5 决策耦合，需先定能力边界；代价收益——放弃一键打开外链的便利，换取不引入新的系统能力面；可观测触发——用户明确要求打开外链，或插件能力面（I5）落地；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A73 | **mermaid 围栏口径三处分叉**：IR（Rust `syntax/build.rs` 与 TS `ir.ts`）用全等 `info == "mermaid"`，编辑器渲染与导出 `mermaid_body` 用前缀——` ```mermaid foo ` 在 IR 是 `code_fenced`、在编辑器与导出按 mermaid 处理 | `crates/iris-core/src/syntax/build.rs:258`；`src/editor/ir.ts:1103`；`crates/iris-core/src/export/filter.rs:143`；`src/editor/fenceRenderers.ts` | **延后（v0.12.14）**：注册表已按契约逐项登记匹配方式（`mermaid` 前缀 / `iris` 全等，spec §2.6 写死 iris 全等），未改 IR；理由——统一为前缀需改双侧 IR + 语料快照，超出 B6a 时间盒；代价收益——保留一处只影响 IR 消费方的口径差；可观测触发——出现依赖 `mermaid` 构造的 IR 消费方，或 GFM 升级争议；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A74 | **文首 / 文末空行只能单向前推**：块分隔光标守卫（v0.12.16）在文首空行上只能把光标推向前进方向、文末空行只能推向后退方向，于是「文首按 ←」「文末按 →」成为无操作 | `src/editor/blockGapCaret.ts`（`gapTarget`）；`src/editor/typography.ts` | **延后（v0.12.16）**：理由——零高行没有可停靠的落点，推向另一侧是唯一自洽的选择；代价收益——到头时该方向键不移动（与「文档开头 / 结尾」的心智一致）；可观测触发——用户要求在文首 / 文末空行上停靠编辑；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A75 | **手动创建的空 `未命名.md` 也会被销毁**：关闭标签的判定是「默认名 + 磁盘仅 ASCII 空白」，无从区分文件由外壳创建还是用户手动创建 | `src/shell/blankDoc.ts`（`isUntitledPath` / `isBlankText`）；`src/App.tsx`（`discardBlank`） | **接受（v0.12.16）**：理由——内容为空意味着没有数据损失，且名字与自动生成口径完全一致；代价收益——放弃「来源可区分」，换取判定可跨重启成立（记录来源的方案在重启后必然丢失）；可观测触发——用户反馈空白文档被误删；复核点——出现误删反馈时改为记录自动创建来源（vault 内可再生标记） |
| A76 | **门禁在 CPU 争用下有两处时间敏感用例偶发失败**：①`blockIds.test.ts`「800 块文档的单次输入仲裁保持低耗时」（性能预算用例，三路并发全量运行时 3 次里 2 次失败）；②`App.test.tsx`「编辑区右缘悬浮按钮列承载命令面板与导出」（v0.12.16 一次发布门运行中 Escape 关闭命令面板的 `waitFor` 未通过）。空闲机器单独运行与全量运行均稳定通过 | `src/editor/__tests__/blockIds.test.ts`、`src/__tests__/App.test.tsx` | **已修（v0.12.18 B7a；v0.12.20 复核订正）**：① `blockIds.test.ts` 补确定性计数断言（`gfmParser.parse` 调用数 = 2，不随块数增长）；**800 块墙钟判据移出默认 `pnpm test`，改由 `scripts/perf-headless.sh` 显式运行**（`IRIS_PERF_TESTS=1 pnpm vitest run src/editor/__tests__/blockIds.test.ts` 接线）；② `App.test.tsx` 的 Escape 关闭与导出浮层两处改用 `waitFor` 默认窗口（不再用 5s 墙钟死线）；**根因是 IME 组合态的模块级 wall-clock 状态跨用例残留**（`src/shared/ime.ts` 的宽限窗口会吞掉 Esc）——v0.12.18 改成同步断言后本用例在发布门实跑中偶发失败（单跑绿、全量跑红），v0.12.20 增 `resetImeStateForTests()` 并在 `src/testSetup.ts` 的 `beforeEach` 归零，`Modal.test.tsx` 另在 `afterEach` 跑完退场定时器并清掉全部 `#root`（模块级 `inertDepth` 泄漏）。全量 `pnpm test` 连跑 5 次全绿（1003 passed / 4 skipped） |

## B 类 · 文档漂移型（51 项；B47–B51 为 M5.5 新增，状态以表内为准）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| B1 | ~~视觉基线张数 60（8 处写 59）~~ | `scripts/accept-visual-baseline.sh:5-10`（不再复述张数）；`scripts/gates.sh:495-500` | **已修**（v0.10.1 D1）。证据文件 `measure-chrome.mjs` / `accept-chrome-geometry.sh` 已移入 `scripts/archive/` |
| B2 | ~~测试数 658 passed / 1 skipped（2 处写 655）~~ | 同 B1（两个证据文件已归档） | **已修**（v0.10.1 D1） |
| B3 | ~~内核模块 18（`architecture.md:157` 写 17；`glossary.md:40` 自带过期副本）~~ | `docs/architecture.md:59` / `:157`；`crates/iris-core/src/lib.rs:6-23` | **已修**（v0.10.1 D1；`glossary.md:40` 改为引用本条） |
| B4 | ~~命令标题不一致（切换源码模式 / 源码模式切换）~~ | `crates/iris-core/src/commands.rs:290`；`docs/commands.md:27` | **已修**（v0.10.1 D1；规则 7 机械拦后续漂移） |
| B5 | ~~命令里程碑 6 条漂移~~ | `crates/iris-core/src/commands.rs:185,393,408,441,458,475` vs `docs/commands.md:20,38,39,42-44` | **已修**（v0.10.1 D1） |
| B6 | ~~`view.create` 参数缺 `row_type?`~~ | `docs/commands.md:38`；`crates/iris-core/src/commands.rs:399,931-932` | **已修**（v0.10.1 D1） |
| B7 | ~~`editor.focusMode` 在文档登记但 registry 不存在~~ | `docs/commands.md:28`；`crates/iris-core/src/commands.rs:598,696` | **已修**（v0.10.1 D1；现已注册） |
| B8 | ~~`app.openSettings` 描述仍四项~~ | `crates/iris-core/src/commands.rs:143-146`（现列八项） | **已修**（v0.10.2 S1-6） |
| B9 | ~~`--dur-exit` = 120ms（4 处写 160ms）~~ | `src/design/tokens.css:196`；`docs/design/README.md:97` | **已修**（v0.10.2 S4 + v0.10.1 D1；`m1a/results.md` 已随档案删除） |
| B10 | ~~字号六档（`roadmap.md:72`/`:123` 写七档）~~ | `docs/roadmap.md:72,123,165`；`docs/spec.md:367` | **已修**（v0.10.1 D1；§6 历史行仍写七档，按维护规则 8 不重写） |
| B11 | ~~M3e 已收口（`roadmap.md:78` 仍写「进行中」）~~ | `docs/roadmap.md:78` | **已修**（v0.10.1 D1） |
| B12 | ~~当前里程碑 M3f（注释写 M3e）~~ | `scripts/check-doc-sync.sh:34`；`docs/README.md:39` | **已修**（v0.10.1 D1；当前里程碑为 M4） |
| B13 | ~~`visual-baseline-win32/` 已删（两处暗示仍存在）~~ | `docs/roadmap.md:75` | **已修（v0.10.1 D1）；历史残余接受（v0.12.20 B7c）**：`docs/design/README.md`、`docs/roadmap.md` 的历史里程碑段仍提及 `visual-baseline-win32/`（v0.9.0 已删）；理由——按维护规则 8 不重写历史段；代价/收益——历史段可能被误读为现行事实，换取历史不重写；可观测触发——历史段被当作现行基线依据；复核点——下一阶段收口复核；现行基线口径以 `docs/design/README.md`「视觉回归」节为准 |
| B14 | ~~字体三项承诺 15 处指向 v0.10.0、0 处承接~~ | `docs/spec.md:266` / `:387`、`docs/platforms.md:51`、`src/design/tokens.css:125-137`、`docs/roadmap.md:72,75` | **已修（v0.10.1 D1：改期至 M4/v0.11.0 并已交付）；残余已收口（v0.12.20 B7c）**：design README 235/254 标为 v0.9.0 / v0.5.0 时口径并指向现行 spec §2.8 与 `scripts/export-pins.json`（两款字体）；platforms/spec/architecture 的复述已历史化 |
| B15 | ~~`platforms.md:53` 引用 `m3e/results.md` §4（实际 §6）~~ | `docs/platforms.md:53` | **已修**（v0.10.1 D1；已改为指向 git tag） |
| B16 | ~~spec §6 正向缺口：区域线判据在 §6 无对应行~~ | `docs/spec.md:365` / `:508①` | **已修**（v0.10.1 D1；规则 8 机械拦后续漂移） |
| B17 | ~~spec §6 反向缺口：`--sidebar-w`/`--panel-w` 在正文不存在~~ | `docs/spec.md:366` / `:508②` | **已修**（v0.10.1 D1） |
| B18 | ~~`--hairline` → `--quote-bar` 改名只落地引用条~~ | `docs/spec.md:378` / `:508③` | **已修**（v0.10.1 D1） |
| B19 | ~~标题行高 spec 1.4 vs mockup 1.25~~ | `docs/spec.md:374`、`src/design/tokens.css:153`、`src/editor/editor.css:500-518`、`docs/design/mockups/shared.css:170-173` | **已修**（v0.10.1 D1）：三方统一到 `--lh-tight`（1.4） |
| B20 | ~~门禁报错文案指向不存在的 token~~ | `scripts/check-design-consistency.sh:15-17` | **已修**（v0.10.1 D1） |
| B21 | ~~孤立文档 `docs/m0/perf.md`、`docs/m3/handover-v0.6.2.md`~~ | 两文件均已于 v0.11.18 删除 | **已修**（v0.10.1 D1）；对象已随档案删除消失 |
| B22 | ~~引用不存在的路径（5 项）~~ | — | **已修（v0.10.1 D1）；残余已收口（v0.12.20 B7c）**：`docs/architecture.md` 改指 `crates/iris-core/benches/` |
| B23 | ~~IPC 目录缺 3 条（26 个只列 20）~~ | `docs/commands.md:100-102`；`src-tauri/src/main.rs:51,52,55` | **已修**（v0.10.1 D1） |
| B24 | ~~spec §3.5 内部：主题化 3 项 vs 设置面板 5 项~~ | `docs/spec.md:394` vs `:395` | **已修**（v0.10.2 S1-6）。**新漂移**：`docs/spec.md:395` 正文仍写**五项**，与 §6（`:512①`「扩为八项」）与 `commands.rs:145-146` 的八项不一致 |
| B25 | ~~29 个历史文档无归档 banner~~ | `scripts/check-doc-sync.sh:14-15`（规则 3/4 已随档案删除移除） | **已关闭**：对象（`docs/m0`–`docs/m3f`）已整体删除，规则 4 失去检查面 |
| B26 | ~~`docs/README.md` 阶段表自身不一致~~ | `docs/README.md` | **已修**（v0.10.1 D1） |
| B27 | ~~证据目录 README 覆盖不齐~~ | `docs/m4/evidence/`（17 个版本目录） | **已关闭**（v0.11.18：对象随历史证据删除消失） |
| B28 | ~~spec 用内核函数名指代 IPC~~ | `docs/spec.md:47` | **已修**（v0.10.1 D1） |
| B29 | **重复维护未收敛**：基线张数、发布门步数、焦点环、字体承诺、右栏退出时长仍多处各写一遍 | v0.12.20 B7c 复核清点：活文档复述仍余 **6 处 / 1 文件**（均在 `docs/m5/plan.md`：基线张数 4 处、发布门步数 2 处；该文件本轮为只读范围，收口时随 `docs/m5/` 删除）；其余活条目已改为指向唯一声明处；历史 ADR / spec §6 / roadmap 历史版本行与历史 DoD / debt §0.x 记录 / design 历史段落 / evidence 按规则 8 不重写 | **已修（v0.12.20 B7c 收口）**：`docs/m5/` 已按维护规则 8 删除，剩余 6 处复述随之消失；其余活条目已改为指向唯一声明处：按维护规则 9 收敛单一出处——发布门步数的唯一活声明在 [AGENTS.md](../AGENTS.md) 铁律 10（步数与顺序以 `scripts/gates.sh --self-test` 断言为准），视觉基线张数的唯一声明在 [design/README.md](design/README.md)「视觉回归」节（以 `docs/design/visual-baseline/` 磁盘为准）；本轮已把债务台账活条目（A54、C28、C42、G0、G12、G17–G20、G24）、roadmap 当前状态行与其他活文档复述改为指针；历史 ADR、spec §6、roadmap 历史版本行与历史 DoD、debt §0.x 记录与 evidence 按规则 8 不重写 |
| B30 | ~~证据目录硬编码 `docs/m3`~~ | `scripts/lib/evidence-out.sh:27-41`（按 `CURRENT_MILESTONE_DIR` 推导） | **已修**（v0.10.1 D1） |
| B31 | ~~规则 4/8 只查名字不查值；`all_defined` 含组件局部 token~~ | `scripts/check-design-consistency.sh:1309-1335`（规则 4b） | **已修**（v0.10.1 D3） |
| B32 | ~~多条规则无 `expect_fail` / `expect_pass`~~ | 当前 `expect_fail` 48 条、`expect_pass` 17 条 | **已修**（v0.10.1 D3） |
| B33 | ~~`lib/changed-tier.sh --self-test` 无人调用~~ | `scripts/gates.sh:414-419` | **已修**（v0.10.1 D3） |
| B34 | ~~门禁规则 16 结构盲区~~ | `scripts/check-design-consistency.sh:1091-1182`（规则 16b） | **已修**（v0.10.1 D3：含「按基线边框 ≥2px 区分」与状态选择器豁免；`box-shadow` 画线经评估不纳入，见 ADR-0034） |
| B35 | ~~`CHECKED_PROPS` 只 28 个属性~~ | `scripts/check-design-consistency.sh:239-253`（现 29 个，`outline-offset` 已入 `HAIRLINE_PROPS`） | **已修**（v0.10.1 D3 + v0.10.2 S3-7） |
| B36 | `GATES_ALLOW_SKIP=1` 时 SKIP 不计入失败 | `scripts/gates.sh:526-532`（默认 SKIP 返回 **3**，不静默通过） | **接受（v0.12.20 B7c 复核）**：理由——默认 SKIP 返回 3，只有显式 `GATES_ALLOW_SKIP=1` 才放行；代价/收益——CI 偶发 SKIP 仍可放行，换取不把环境噪声当失败；可观测触发——证据出现 `skipped>0` 仍被当绿；复核点——M5.5 收口（v0.12.20）复核保留 |
| B37 | 已入库证据早于当前脚本 | 证据是历史快照 | **接受（v0.12.20 B7c 复核）**：理由——按维护规则 8 不重写已入库证据；代价/收益——老证据与现脚本口径可能不同，换取历史可追溯；可观测触发——需要用旧证据复核新结论；复核点——M5.5 收口（v0.12.20）复核保留 |
| B38 | **规则 4/8 值盲区**：`--text-secondary` ≥4.5:1、`--border-control` ≥3:1、`--focus-outline`、`--dur-*`、尺度类仍无人查 | `scripts/check-design-consistency.sh`（规则 26 v0.12.20 起解析 spec §3.5） | **已修（v0.12.20 B7c）**：规则 26 从 spec §3.5 解析声明值并与 tokens.css 浅/深双主题对拍（32 项：字号六档、动效、界面尺度、边框简写、焦点环、`--text-secondary` ≥4.5:1 / `--muted` ≥3:1 / `--border-control` ≥3:1 等）；自检新增 28 条负向夹具；见 `v0.12.20` evidence |
| B39 | **尺寸阶梯 token 仍不存在**（`width/height/max/min` 无 token 可走） | `src/design/tokens.css`（只有 `--sp-*` / `--lh-*` / `--fw-*` / `--row-h` / `--control-*`）；`scripts/check-design-consistency.sh:239-253` 不含这些属性 | **延后（v0.12.20 B7c 复核）**：理由——现有尺寸由 `--sp-*` / `--control-*` 表达，新增完整 `width/height` token 阶梯属设计语言扩展；代价/收益——无 token 可走，换取不新增一层未充分消费的 token；可观测触发——出现控件尺寸漂移或设计评审要求统一尺寸阶梯；复核点——下一阶段设计语言立项时 |
| B40 | **帧预算（keydown→paint）无任何测量** | 此前全仓 `PerformanceObserver` / `first-paint` / `long-animation-frame` / `INP` 零命中；`scripts/perf-gui.sh` 注释自陈「全仓仍无任何采样」 | **已修（v0.12.11）**：真实 keydown→paint 由 Event Timing API（`name=keydown` 的 `event` entry `duration`）采样：`src/editor/perfPaint.ts:27`（helper；`durationThreshold=16ms`，仅 ≥16ms 有 entry，故为有下限的趋势值）、`src/editor/DocEditor.tsx:510`（仅测试构建挂 observer）、`src/App.tsx:3188`（`perf_paint` marker）、`scripts/perf-gui.sh:225`（p95 输出）。macOS release 基线机 `m5/evidence/v0.12.11/perf-gui.txt` 记录 `paint_p95_ms`（`source=event_timing`、样本数/`ok=strict`/head/loadavg 见文件头）；`frame_proxy` 仍单独保留且不冒充。§4.2 16ms 目标线只记趋势、不阻断 | 已复核（v0.12.11）；每次 release GUI 性能复测沿用同口径（WebKit 不支持 Event Timing 时输出 unavailable，不得回退代理冒充） |
| B41 | ~~**黄金样例 PDF 未随字体栈变更重生成**~~ | `tests/golden/m3-export/expected/fixture.pdf`（现嵌入 `NotoSerifSC-ExtraLight` / `NewCMMath-Book` / `DejaVuSansMono`） | **已修**（v0.11.4 `faf46fd`「B41 收口」）。台账此前仍写「字体就位后跑 `accept-m3-export.sh --update`」 |
| B42 | 随包字体的**打包端到端未实测** | `src/shell/bundledFonts.ts:25-38`；`src-tauri/tauri.conf.json:31,39-42` | **延后（v0.12.20 B7c 复核）**：理由——需打包后 Windows 真机验收，平台发布未立项；代价/收益——打包端 `asset://` 与 `document.fonts` 加载未被实测，换取不伪造跨平台证据；可观测触发——Windows 真机验收立项或字体加载反馈；复核点——平台发布立项时 |
| B43 | `check-doc-links.sh` 不覆盖**反引号内**的仓库路径 | `scripts/check-doc-links.sh:32-36`（先剥行内代码再匹配 `](target)`；脚本头 `:8-10` 明写排除） | **不做（v0.12.20 B7c 复核）**：理由——规划文档合法引用未来产物，一刀切「路径必须存在」会产假阳性，需先区分「验收清单」与「计划」两类文档；代价/收益——反引号内断链无机械看守，换取不误杀计划引用；可观测触发——反引号内路径造成实际断链/评审误判；复核点——需要文档类别标注时另立 |
| B44 | 规则 26 名不符实：对拍的是脚本基线而非 spec §3.5 | `scripts/check-design-consistency.sh`（规则 26） | **已修（v0.12.20 B7c）**：规则 26 改为解析 spec §3.5 声明值 ↔ tokens.css（32 项，浅/深双主题）；spec 小节缺失/为空 fail-closed；自检覆盖 spec 值漂移、token 漂移与门槛漂移 |
| B45 | `platforms.md:56` 承诺的「字体加载失败时在状态栏提示」零实现 | `src/shell/bundledFonts.ts` 只 `console.warn`；`src/` 与 `crates/` 无字体回退的状态栏文案 | **延后（v0.12.20 B7c 复核）**：理由——补状态栏提示属新增用户可见能力面，需小版本；代价/收益——字体失败仅控制台告警，换取不越补丁契约面；可观测触发——字体加载失败反馈成为用户问题或状态栏入口设计落定；复核点——下一功能批次 |
| B46 | M4 验收清单的三件交付物不存在 | `scripts/manual-acceptance-v0.11.0.mjs` / `docs/m4/results.md` / `docs/m4/evidence/v0.11.0/` 全部不存在 | **作废**（M4 按 §0.18 以 v0.11.23 收口）：需求并入 `docs/m5/` 验收档案 |
| B47 | **M5.5 开档盘账：文档/计数/状态漂移 + 历史 tag 缺失** | `docs/roadmap.md` §1.3、`docs/m5/`、`docs/debt.md`、`docs/architecture.md`、`docs/design/README.md`、`git tag` | **已修（v0.12.7 B0）**：状态/计数/链接对齐；21 个有历史依据的 tag 已按发布提交补打并推送；审计见 `m5/evidence/v0.12.7/tags.txt`；v0.12.6 无独立 evidence 作为历史缺口接受，不回填假证据 |
| B48 | **v0.12.7 的 GUI 三项与帧预算代理未在基线机取得数值**（冷启动到可输入、内存、3 万字输入 P95、`perf_frame`） | `scripts/perf-gui.sh` 仅支持 macOS（`osascript` / `ps -axo`）；本机 Windows 的 Tauri 构建因钉住的 arm64 Pandoc 不可用（[platforms.md](platforms.md)） | **已修（v0.12.9）**：macOS 基线机 release 口径 `bash scripts/perf-gui.sh --strict` 通过，原始输出 `m5/evidence/v0.12.7/perf-gui.txt`（`ok=strict`；head/loadavg/样本数见文件头）；输入 P95 由 CUA 注入（本机 osascript 被 TCC 拒绝 1002），见 `m5/evidence/v0.12.9/result.md` | 已复核（v0.12.9 输入性能批前）；B40 真实 keydown→paint 已于 v0.12.11 由 Event Timing 补上，`frame_proxy` 仍仅代理 |
| B49 | **TS IR 的脚注定义体与 comrak FootnoteDefinition 边缘不完全同构**：`[^n]:` 空首行 + 缩进内容被 TS 子解析为 `code_indented` 而 Rust 为 `paragraph`；定义体内的方言构造（交叉引用/脚注引用等）未投影 | `src/editor/ir.ts` 的脚注体子文档解析；B1 双侧语料只覆盖普通/多行纯文本与内联样式脚注体 | **已修（v0.12.9）**：子解析前按 comrak 容器前缀规范化（续行剥引用前缀 + 4 列/列表内容缩进），坐标双表回映；定义体公式/块 ID/引用定义/方言投影对齐；footnote span 起点对齐 `contentOffset`，嵌套引用/列表/HTML/列表续行修正；+16 条双侧语料（footnote 共 17 条）。残余 3 类曾登记于 `m5/ir-allowlist.md`；**已修（v0.12.11）**：IR-ALLOW-1/2/3 脚注定义边界 tail 已对齐（`src/editor/ir.ts:743` `pushFootnoteTails` + `:1333` `isFootnoteBoundaryNode`），3 条最小样例已入双侧语料（全语料 68 条）、Rust IR 快照重生成、TS 全量严格对拍通过，allowlist 清零；见 `m5/ir-allowlist.md` 与 `m5/evidence/v0.12.11/result.md` | 已复核（v0.12.11）；Lezer 支持 FootnoteDefinition 或 B2 迁移消费 tail 时再评估是否删重切代码 |
| B50 | **散文状态行与 tag 事实的漂移无门禁**：规则 27 只覆盖 roadmap §1.3 的分支名列（`scripts/check-doc-sync.sh` 规则 27 自陈「散文状态行不在范围」），`docs/README.md` / 根 `README.md` / 当前里程碑 README 的散文状态行不在检查面 | 本轮实测漂移（行号为订正前）：`docs/README.md:25-26`（已交付只到 v0.12.13、M5.5 区间写 –v0.12.14）、`docs/m5/README.md:3/35/36`（状态行仍写「v0.12.16 进行中」、已交付只到 v0.12.13、退役义务重编入 `8/9/13`）、`docs/m5/plan.md:1/42`（标题 –v0.12.16、B7 证据列写 `v0.12.16/result.md`）、`docs/m5/hardening.md:14`（范围末尾写 v0.12.16）、根 `README.md:7`（已交付只到 v0.12.13） | **接受残余（v0.12.20 B7c 复核）**：上述漂移已订正；机械断言不做——理由：散文解析脆弱、误报风险高于收益；代价/收益：接受散文状态行仍可能漂移，换取不引入脆弱正则；可观测触发：再次出现同类漂移并造成评审误判；复核点——下一阶段收口复核 |
| B51 | **裸 `v1` 范围措辞未解绑**：spec §2.2 / §2.5 / §2.7 / §2.8 的「v1 不做 / 编号样式 v1 固定 / v1 不引入第二套 JS 引擎」、architecture §7 缺口表（「v1 仅应用内导出」「v1 不做」）、`docs/commands.md` 的「v1 命令目录」标题、roadmap §3 标题、debt C9 / ADR 表 0003（「v1 后启用」「插件运行时排 v1 后」）仍以 v1 作范围限定词 | 上述各行（订正前） | **已修**（2026-12-17 同批收口）：live 文档的裸 v1 范围措辞改为「当前」/「首个对外发布后」——证据：`docs/spec.md:66,149,225,294`、`docs/architecture.md:254,289,292`、`docs/commands.md:13`、`docs/roadmap.md:263`、`docs/debt.md:260,339`、`docs/design/README.md:123,139`；历史 ADR-0001 / ADR-0002 原文、ADR-0053 背景引文与 spec §6 变更记录中的引述按维护规则 8 保留；design/README 的「设计基线 v1 / v1 结构稿」是设计稿版本号，保留。复核点：B7c 阶段验收 |

## C 类 · 结构型（44 项；C38–C44 为 M5.5 新增，记台账、按批次处理）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| C1 | `App.tsx` 3466 行 / 55 `useState` / 49 `useCallback` / 26 `useEffect` | `src/App.tsx` | M5.5 B5：`currentOffset`/面板状态下沉、Profiler 后评估；不整体重写 |
| C2 | 前端 11 个 >500 行文件 | `FileTree.tsx` 1464、`dialect.ts` 1348、`longformViews.ts` 1236、`blockIds.ts` **1103**、`ViewPane.tsx` 966、`DocEditor.tsx` 833、`tableGrid.ts` 767、`tableViews.ts` 725、`markerHide.ts` 583、`UnifiedSearch.tsx` 514、`PropertiesPanel.tsx` 513 | M5.5：只随 B2/B5 触及的边界拆，不按行数拆 |
| C3 | Rust **15** 个 >500 行文件（src 侧） | `index.rs` 4914、`parser.rs` 2675、`view.rs` 2595、`session.rs` 2476、`commands.rs` 2419、`export/filter.rs` 2075、`properties.rs` 1947、`write.rs` 1220、`vault.rs` 1120、`syntax/build.rs` 1066、`watcher.rs` 942、`syntax/registry.rs` 761、`resolver.rs` 724、`view_state.rs` 711、`export/mod.rs` 596 | M5.5：不按行数拆；仅按 B2/B3/B4 的真实边界（IR/索引/锁）处理 |
| C4 | 层级方向门禁已加、**拆分未做** | `scripts/check-boundaries.sh:8,29-69`（R6 跨层 import，v0.11.13 落地） | M5.5 B7a（v0.12.18）：判据已加固并分栏（值 / 类型依赖，见 G19）；**值依赖未清零**，见 C43；不搬大模块 |
| C5 | 命令分支测试**部分覆盖**：`view.addRow` / `doc.rename` / `doc.move` / `folder.create` 已有；`view.create` / `doc.delete` / `export.*` 仍零测试 | `src/__tests__/AppViewCommit.test.tsx:139,170`、`src/__tests__/App.test.tsx:375,383,1438-1450` | 推 M4（补剩余 3 组） |
| C6 | 零测试模块**部分收口**：`motion.ts` / `recentVaults.ts` 已有测试；`BoardPane.tsx` / `usePropertiesPanel.ts` 仍无 | `src/shell/__tests__/motion.test.ts`、`recentVaults.test.ts` | 推 M4 |
| C7 | ~~`SettingsPanel.test.tsx` 几何断言空转~~ | `src/shell/__tests__/SettingsPanel.test.tsx:46-63`（`:61-62` 自陈「C7 修复」） | **已修**。残余：断言只到 `controls.length > 0` / `viewport.w > 0`，jsdom 下 `getBoundingClientRect` 全零，像素几何仍无断言 |
| C8 | `ViewPane` 列宽防抖**已覆盖**、**竞态仍无测试** | `src/shell/__tests__/ViewPane.test.tsx:280-308`（`it("C8：列宽防抖合并…")`） | 推 M4（补落盘期间再调宽 / 卸载后落盘 / 响应乱序） |
| C9 | `Registry.plugins_enabled` 只写不读 | `crates/iris-core/src/properties.rs:708,790,988` | 接受（ADR-0007/0011 的接缝，首个对外发布后启用） |
| C10 | `Actor::Plugin` 零生产构造 | `crates/iris-core/src/model.rs:14,23,56,65` | 同上 |
| C11 | `CommandVisibility` 从不校验 | `crates/iris-core/src/commands.rs:570`；`src-tauri/src/ipc.rs`（零命中） | 同上 |
| C12 | ~~`snapshot_from_entries` / `view_rows` 死函数~~ | `crates/iris-core/src/index.rs:2244` | **已修**（v0.11.8 删 `snapshot_from_entries`）。**需订正**：v0.11.8 记的「`view_rows` 不是死函数」与当前代码不符——该方法**零调用点** |
| C13 | ~~10 个零引用 TS export~~ | `src/shell/icons.tsx`、`src/editor/longformDecor.ts` | **已清**（v0.10.2 S3-13） |
| C14 | 4 个零引用 binding | `src/ipc/bindings/` | 接受（ts-rs 镜像，删除会与漂移门禁脱钩） |
| C15 | ~~`CALLOUT_TYPES` 三份拷贝无对拍~~ | `scripts/check-design-consistency.sh:1546-1628`（规则 24，5 处对拍） | **已修**（v0.11.4 加规则 24；台账此前仍写「推 0.11.0」） |
| C16 | **`COLUMN_MIN/MAX` 两侧各写、无对拍** | `src/shell/ViewPane.tsx:61-62`、`crates/iris-core/src/view_state.rs:19-20`；`scripts/` 零命中 | **已修（v0.12.20 B7c）**：`check-boundaries.sh` 新增 R10，解析两侧常量并断言 TS=60/800 = Rust=60/800；自检覆盖任一侧漂移、常量缺失、MIN≥MAX |
| C17 | ~~Pandoc 版本 6 处硬编码~~ | `scripts/check-doc-sync.sh:209-241`（规则 9 三处对拍） | **已修**（v0.10.1 D3）。残余：规则 9 只对拍常量，`export/mod.rs:89,99` 与两个测试文件里的 `pandoc-3.14-arm64` **路径字面量**未对拍 |
| C18 | ~~UI 文案重复~~ | `src/shell/copy.ts:45-53`（集中为 `needDoc` / `saveIncomplete` / `indexUnavailable`） | **已修**（v0.10.2 S1-9）。原证据「见 PLAN §2.5」指向已删文件；残余：`src/App.tsx:2207`、`src/shell/ExportDialog.tsx:259` 仍内联「保存未完成」变体 |
| C19 | ~~`StatusBar.tsx:55` 硬编码绕过 `indexErrorText()`~~ | `src/shell/StatusBar.tsx:54`（已改走 `UI_COPY.indexUnavailable`） | **已修**（v0.10.2 S1-9） |
| C20 | ~~3 处注释与实现不符~~ | `src/shell/breakpoints.ts:4-6`、`crates/iris-core/src/export/mod.rs:7-8`、`src/editor/longformViews.ts:541-547` | **已修**（v0.10.2 S4） |
| C21 | ~~`LEGACY_ALLOW` 15 条中 6 条挂账 4 个版本~~ | `scripts/check-design-consistency.sh:305-307,544-550`（含清单腐化检测） | **已收口**（v0.10.2 S3-12：抽 `--error-bar`；另 3 条复核后保留） |
| C22 | ~~`blockIds.ts:178` 已知缺口自 v0.4.1 挂账 6 个版本~~ | `src/editor/blockIds.ts:229-263,274-279,321-329`（`isTrailerParagraph` 同构实现） | **已修**（v0.11.2 / v0.11.4 `976e130`）。台账此前仍写「接受」并在「已接受的债」表重复 |
| C23 | ~~第三断点 `720px` 只在 CSS + 门禁~~ | `src/shell/breakpoints.ts:8-10`；`scripts/check-design-consistency.sh:203` | **已修**（v0.10.1 D1：登记为设置面板专享断点） |
| C24 | 脚本无自动化调用方 | `scripts/` 非 archive 脚本 32 个；真零执行点仅 `perf-release-blackbox.sh`（其余三处引用都是注释） | 推 M4（版本收口时归档；`scripts/archive/` 已归档 30 个） |
| C25 | `dogfood/` 146 文件已跟踪，与验收语料耦合 | `.gitignore`、5 处脚本 | 接受 |
| C26 | `check-boundaries.sh` 扫描面 | R5 已加（`crates/iris-core/src` 零网络）；`src-tauri/` 与 `.github/` 仍不在范围；R3 仍缺 `sendBeacon` / `EventSource` / `WebRTC` | **已修（v0.12.20 B7c）**：R3 补 `sendBeacon` / `EventSource` / WebRTC 符号；R5 扫描面扩到 `src-tauri/` 与 `.github/`（配置 URL 10 处均走本地/schema 白名单）；自检覆盖新符号与新扫描面 |
| C27 | ~~`check-evidence-writes.sh` 只扫 `scripts/`~~ | `scripts/check-evidence-writes.sh:112-118`（扫 scripts / src / crates / src-tauri / .github） | **已修**（v0.10.1 D3） |
| C28 | **窗口化假设等高行**：`ROW_PITCH = ROW_H + 1`（33px）写死 | `src/shell/FileTree.tsx:65,68,573-574,739-742,1077-1078`；视觉基线张数见 [design/README.md](design/README.md)「视觉回归」节 | M5.5 B5：仅当 Profiler/视觉 A/B 证明有必要时动；否则保留现状（非等高行的收益不足） |
| C29 | ~~**表格列对齐（`:---` / `:---:` / `---:`）编辑器不解析也不渲染**，结构命令整块重写后对齐丢失且无提示~~ | `src/editor/tableGrid.ts`（`Grid.align` / `parseGfm` / `toGfm` / `toHtml`）；`src/editor/tableViews.ts`（`toDOM` + 升格拒绝） | **已修（v0.12.14 B6a）**：列对齐解析（复用 `ir.ts` 的 `tableAlignments`，无第二份实现）/ canonical 写回 / 逐列渲染；列数由表头决定、多出单元格丢弃；升格 HTML 遇对齐**拒绝并显式提示**（`lastTableActionError`）；注册表 `fail_closed_test` 指向新用例。测试：`tableGrid.test.ts` +6、`tableViews.test.ts` +3 |
| C30 | 内核丢弃有序列表信息（`NodeList` 整块不读） | `crates/iris-core/src/parser.rs:903` | 不做（v0.11.20）；触发：需要按列表类型检索 / 视图筛选 / 由内核生成导出时 |
| C31 | ~~列表项块身份两侧口径不同，未对拍~~ | `src/editor/blockScan.ts`（列表项分段：单元恒为 `ListItem`，只在嵌套子列表处切段）；`tests/corpus/block-id-transactions.json`（`expected_blocks` 字段） | **已修（v0.12.15 B6b）**：语料加 `expected_blocks`（13 条列表用例，含 loose 任务项 / 项内引用 / 围栏代码 / 标题 / 表格 / 子列表后尾段），`corpus.rs` 与 `blockIds.test.ts` 双侧对拍种类 + 行区间；编辑器 `blockScan` 按内核 `visit_item` 分段（嵌套子列表切父项、loose 项不切、项内段落/任务标记/引用/代码/表格/标题全部并入项段——此前任务项 0 块、loose 项 2 块） |
| C32 | ~~导出黄金样例不含列表~~；视图笔记导出样例 | `tests/golden/m3-export/fixture-view.md` + `expected/fixture-view.{typst,docx,docx.txt}` | **已修（v0.12.0 S5 + v0.12.15 B6b）**：fixture 已补列表等；视图笔记导出金样（typst 源 + docx 文本层，不进 PDF 三件套）：`iris` 块 = 代码块、说明照常、frontmatter 键集不进正文。见 `m5/evidence/v0.12.15/result.md` |
| C33 | 表格源码内 Tab / Shift+Tab 无单元格导航 | `src/editor/listIndent.ts:336`（全局绑定）；`src/editor/tableViews.ts` 无 Tab 处理 | 不做（v0.11.20 用户裁定）；触发：表格编辑效率成为高频抱怨时 |
| C34 | `[[wikilink]]` 读取识别与写回标准链接未实现；v0.11.21 只保证已闭合原文不被剥离 | `crates/iris-core/src/parser.rs:674-677`（comrak wikilinks 未开，且 `collect_links` 只处理 Link/Image）；`src/editor/linkDisplay.ts` 零 wikilink 分支 | 推 1.x 迁移命令（ADR-0040）；触发：迁移器开工或用户要求立即读取/转换 |
| C35 | 折叠后的块分隔空行**不能点击、也不会被上下方向键停留**（0 高行没有可命中的高度，光标不会掉进看不见的行；段间空白靠块首 Backspace 合并或源码模式编辑） | `src/editor/editor.css` 的 `.cm-ink-block-gap`；`src/editor/typography.ts::isBlockGapLine` | 接受（v0.12.5，ADR-0045）；触发：用户要求“鼠标点进段间空行”或需要可见的空行作为留白时，评估“显示块分隔空行”开关或 1px 命中区 |
| C36 | **loose list 项间空行不折叠**（与顶层空行不同，它是列表结构；折叠会抹掉 tight / loose 的呈现差异） | `src/editor/typography.ts::isBlockGapLine`（两侧节点跨行即不折） | 保守不做（v0.12.5）；触发：用户要求“列表项之间也只显示一行”时，先确认 loose 语义呈现是否可接受 |
| C37 | **段内硬换行无键位**：Shift+Enter 是软换行（导出并回一行）；硬换行要行尾 `\` 或两空格，且 §3.1 要求标记可见 | `src/editor/blockIds.ts` 的 Enter 绑定；`@codemirror/lang-markdown` 的 Enter 命令会吃掉尾随空格 | 不做（v0.12.5）；触发：用户要求“导出保留手动断行”→ 另立硬换行键位 / 导出映射决策 |
| C38 | **单 `Mutex<Indexer>` + 长任务持锁**：export 在 session 锁内跑 Pandoc/Typst；rebuild 全程持 index 锁；保存先拿 session 锁再等 index 锁；open_vault 持双锁对账 | 旧 `src-tauri/src/ipc.rs:125-170`、`crates/iris-core/src/session.rs:152-160,977-989,1881-1884`、`commands.rs:963-974` | **已修（v0.12.11，ADR-0049）**：`CommandDescriptor.long_running`（`commands.rs:33`；index.rebuild/verify、export.*、app.openVault）替代 `LONG_OPS`；`ipc.rs:133` 按元数据只锁内取 parts、锁外执行；`session.rs:381` `export_doc_with`、`:1972` `rebuild_index_with` 按批释放 index 锁、`:132/:150/:1951` openVault begin/run/finish 把对账移出 session 锁；进度经 `event.rs::with_progress_forwarder` 不在 index 锁内 emit（rebuild 批间直接 emit）。锁作用域测试：`session.rs::tests::open_vault_begin_exposes_state_and_progress_off_lock_thread`、`rebuild_index_with_releases_lock_between_batches`，`src-tauri/src/ipc.rs::tests::open_vault_reconcile_does_not_block_doc_read`、`export_runs_outside_session_lock`；不拆 Session/不引连接池。见 `m5/evidence/v0.12.11/result.md` / `m5/evidence/v0.12.11/gates.txt` | 已复核（v0.12.11）；后续多窗口/插件/真实取消需求出现时按 ADR-0049 重估 |
| C39 | **`parser ↔ syntax::build ↔ properties` 生产环；索引路径白算 IR** | `crates/iris-core/src/parser.rs:108-109,193-204`、`syntax/build.rs:15,826`、`properties.rs:134`；30k parse P50 3.78ms / IR 0.86ms | **待修（M5.5 B1/B3 按实测决定）**：索引/rename/session 不消费 `parsed.syntax`；若 20k rebuild 回退明显，拆 core parse 与按需 IR；不为此搬大模块 |
| C40 | ~~**watcher/reconcile/rename 重复读/解析 + 全量链接 pass**~~ | `crates/iris-core/src/watcher.rs:258-260,276,278-282`、`index.rs:3045-3075,3107-3111`、`session.rs:848-894` | **已修（v0.12.10 B3）**：watcher 外部 md 变更复用已读 bytes/hash（`index_file_with`，测试计数器锁 `index_file_calls` 不增）、`IndexError/DocChanged` 移出 index 锁（`try_lock` 测试）；reconcile 两阶段批写（`write_batches`，20k 空库/大增量）+ 不再跑 `resolve_all_links`（计数器锁 0），补 `old_ids` 块链接收集；rename 20k 实测超过 1.0s 决策线 → `link_source_docs` 全库扫描改 rayon 并行（仍以磁盘为准），after 低于决策线。见 `m5/evidence/v0.12.10/result.md` |
| C41 | **docx 文本层抽取对多行代码块不断行**：Pandoc 把围栏代码块写成同一段落内的 `<w:br/>`，`docx_text_layer` 只拼 `<w:t>` 不插行，`fixture-view.docx.txt` 里三行 `iris` 查询粘成一行（导出产物本身正确） | `crates/iris-core/tests/export_pipeline.rs`（`docx_text_layer`）；`tests/golden/m3-export/expected/fixture-view.docx.txt` | 推后续补丁：`docx_text_layer` 遇 `<w:br/>` 插行后重生成全部 `.docx.txt` 基线（三件套 + view）；触发：下次导出金样重拍 |
| C42 | **视觉回归 runner 的 CDP 调用无超时**：发布门在 2026-12-17 01:33 跑视觉步骤时静默挂起 6 小时（128 张捕获完成、medium 视口未跑完、无任何输出；总张数见 [design/README.md](design/README.md)「视觉回归」节）；`waitFor` 的 15s 死线依赖 `evaluate` 返回，若 CDP 响应永不回来（renderer 卡死 / Target 创建无响应）则死线永不检查。单独重跑同命令全量正常，属偶发 | `scripts/visual-regression.mjs`（`cdp.send` / `evaluate` / `captureState`） | **已修（v0.12.18 B7a；同日复核加固）**：`Cdp.send` 每条调用带统一超时（默认 30s，`VR_CDP_TIMEOUT_MS` 可调；超时 reject 并从 `pending` 移除，迟到响应被忽略），连接建立同样有死线；`captureState` 在 attach 失败时回收 target、关闭失败不掩盖原始错误；捕获失败仍按 ERROR 记入汇总并走既有「重试一次」；汇总前排空 stdout/stderr 后强制 `process.exit`（SKIP 经 `exitCode=77` 走同一退出路径）。复核修复：`VR_CDP_TIMEOUT_MS` 非法值回退 30000；`Cdp` 拆到 `scripts/visual-regression/cdp.mjs`；夹具 `scripts/test-visual-cdp-timeout.mjs` 7 组断言覆盖超时 reject / pending 清理 / 迟到响应忽略 / send 抛错 / 事件路由，输出见 `m5/evidence/v0.12.18/cdp-timeout.txt`。`waitFor` 的 15s 死线不再依赖 `evaluate` 返回。**残余**：超时值是兜底（正常单态远低于 30s）；视觉回归只在 release 层跑，CI 不覆盖 |
| C43 | **R6 值依赖未清零**（v0.12.18 B7a 收窄 C4）：`editor→shell` 的 `NARROW_MAX`（longformViews）/ `motionMs`（DocEditor）、`shell→editor` 的 `errorText`（ViewPane）、`ipc→editor` 的 `renderMermaidSvg`（exportAssets）、`editor→ipc` 的 `assetUrl` / `executeCommand` / `linkCandidates` 仍是运行时值依赖 | `scripts/check-boundaries.sh` 的 `R6_ALLOW_VALUE`（6 条） | **延后（v0.12.18）**：理由——清零需把值下沉到公共模块或改模块归属（`errorText` 在 `usePanelQueries.ts` 已有第二份实现），属搬模块而非补丁；代价与收益——接受三层仍有 6 条值依赖，换取不引入新抽象、不动模块边界；可观测触发——出现第二处消费同一值依赖，或层级方向造成真实缺陷（循环 import / 初始化顺序）；复核点——B7c 阶段验收 |
| C44 | **`src/editor/tableCellInline.ts` 自建第二解析器（登记放行，待拆）** | `src/editor/tableCellInline.ts:14,18`：`import { GFM, parser as baseParser } from "@lezer/markdown";` / `const cellParser = baseParser.configure([GFM]);` —— 违反「语法识别单入口」（spec I11 / R7 精神），属**既有偏离**；`scripts/check-boundaries.sh` R7 将它（`src/editor/tableCellInline.ts`）与唯一 parser 定义处（`src/editor/markdownParser.ts`）一起具名登记放行，其余文件禁止从 `@lezer/markdown` 取 `parser` 或调用 `.configure(...)` 构造解析器 | **登记放行，待拆（v0.12.20 B7c）**：先加门禁再拆（同 C4 处置范式）——理由：本轮收口不做行为面改动，迁移单元格解析器需双侧语料与视觉复验；代价：「单入口」在表格单元格内联这一支上仍不成立；可观测触发：单元格内联语法与 IR/内核出现语义漂移，或下次触碰 `tableCellInline.ts` / R7 判据时；复核点：下一阶段收口复核（与 C4 同批复核） |

## 门禁覆盖盲区（29 项；G19–G24 为 M5.5 新增，状态以表内为准）

| # | 契约 | 现状 | 处置 |
|---|---|---|---|
| G0 | spec §4.1 性能预算在发布门里零测量（步数与顺序见 `AGENTS.md` 铁律 10） | `scripts/gates.sh:513`（`perf-headless.sh` 已折进「基准可编译」步骤，实跑 bench + 2k `view_perf` 五项 + `search_2k_p95_budget`） | **接受残余（v0.12.20 B7c 复核）**：理由——2k 五项与 bench 已进发布门，20k 与 GUI 三项需专门测量装置；代价/收益——20k/GUI 不在每版发布门，换取不把重测量引入发布门步骤；可观测触发——性能硬门槛回归争议或 20k 场景成为验收焦点；复核点——下一阶段性能测量立项 |
| G0b | ~~无 `limit` 视图形态零覆盖~~ | `crates/iris-core/tests/view_perf.rs`（`view_query_no_limit_2k/20k_p50_p95`） | **已修**（v0.11.7） |
| G0c | ~~`view_query_backlinks_2k/20k_p50_p95` 是死代码~~ | `scripts/perf-views.sh`、`scripts/perf-headless.sh` | **已修**（v0.11.7） |
| G0d | ~~`perf-gui.sh` 的 `--no-prewarm` 是死代码~~ | `scripts/perf-gui.sh` | **已修**（v0.11.7） |
| G0e | ~~nightly 规模门跑 debug 口径~~ | `.github/workflows/nightly.yml` | **已修**（v0.11.7：补 `--release`） |
| G1 | ~~命令注册表 ↔ `docs/commands.md`（铁律 9）零检查~~ | `scripts/check-doc-sync.sh:171`（规则 7，含自检 `:820-868`） | **已修**（v0.10.1 D3） |
| G2 | ~~命令 title/description 文案质量只断言非空~~ | `scripts/check-doc-sync.sh:145-147`（`BANNED` 术语黑名单） | **已修**（v0.10.1 D3） |
| G3 | ~~事件登记 ↔ `commands.md` 零检查~~ | `scripts/check-doc-sync.sh:290-353`（规则 25，含自检 `:950-976`） | **已修**（v0.10.1 D3；台账此前仍写「推 0.11.0」） |
| G4 | 平台承诺（铁律 7）只查过期措辞 | `scripts/check-doc-sync.sh:11-12,56-59`（规则 2）；`docs/platforms.md` 在检查面内但只查措辞 | **延后（M5.5 不扩门禁）**：需要真实平台承诺漂移事件再评估；基线已覆盖 spec §4 平台口径 |
| G5 | spec §3.5「界面尺度 / 字体栈 / 光标 / elevation / 装饰层 / CJK / 主题化 / 设置面板」 | 规则 26 现从 spec §3.5 解析声明值；`38` 与 `120–230` 已入对拍 | **已修（v0.12.20 B7c）**：与 B44 同一实现；32 项已核对；`--shell` 壳色/面差与 tokens 的漂移已在本批订正 spec §3.5（§6 登记，历史行不改） |
| G6 | `.iris/` 写入面白名单（铁律 1） | `scripts/` 下 `.iris` 命中全是注释 / 用法 / 术语黑名单，无任何写入面白名单机械检查 | **已修（v0.12.20 B7c）**：`check-boundaries.sh` 新增 R9，静态扫描生产代码 `.iris` 写入入口并要求显式白名单；真实仓库 6 处命中均在已登记入口；自检覆盖 Rust/TS/`src-tauri` 未登记写入面 |
| G7 | ~~spec §6 变更记录完整性零检查~~ | `scripts/check-doc-sync.sh:206`（规则 8，含自检 `:869-902`） | **已修**（v0.10.1 D3） |
| G8 | ~~导出依赖三处版本对拍零检查~~ | `scripts/check-doc-sync.sh:209-243`（规则 9，含自检 `:903-921`） | **已修**（v0.10.1 D3）。残余见 C17 |
| G9 | ~~`mock-ipc.mjs` ↔ 注册表零检查~~ | `scripts/check-doc-sync.sh:246-287`（脚本内编号是 **10**，非台账写的「规则 23」） | **已修**（v0.10.1 D3） |
| G10 | 只跑 commit 层的路径无行为验证 | `scripts/lib/changed-tier.sh:30-52` | **接受（v0.12.20 B7c 复核）**：理由——门禁分层是 ADR-0032 的设计取舍，改动风险由人工评审承担；代价/收益——纯 commit 路径不自动跑行为验证，换取秒级反馈；可观测触发——commit 层路径连续引入行为回归；复核点——下一阶段复核分层路由 |
| G11 | ~~自检夹具缺口（B32）与 `changed-tier.sh --self-test` 无人调用（B33）~~ | `scripts/gates.sh:414-419` | **已修**（v0.10.1 D3） |
| G12 | ~~commit 层有未声明的外部依赖~~ | `scripts/gates.sh:463`（收窄为 `cargo clippy -p iris-core`） | **已修（v0.11.6）；残余接受（v0.12.20 B7c）**：`src-tauri` 三个薄胶水文件的 clippy lint 不被任何层覆盖；理由——不能新增 behavior 步骤（会改变发布门步数；步数唯一活声明见 `AGENTS.md` 铁律 10）；代价/收益——薄胶水 lint 无机械看守，换取发布门步骤不变；可观测触发——src-tauri 胶水出现实际 clippy 缺陷；复核点——发布门步骤调整时 |
| G13 | **M4 DoD「连续一周只使用 Iris」未达成** | `docs/m4/dogfood.md` 只有第 1 天；`docs/m5/dogfood.md` 目前仅 1 条开档记录 | **PARTIAL / 接受（v0.12.20 M5.5 收口）**：理由——M4 未达成，M5.5 期间仅 1 条开档记录，不能补写、不能伪造；代价/收益——接受连续使用证据缺失，保留如实记录；可观测触发——后续里程碑要求 dogfood 证据；复核点——下一阶段收口 |
| G14 | ~~perf 脚本无机器负载守卫~~ | `scripts/lib/evidence-out.sh`（`evidence_loadavg_line` + `evidence_guard_machine_idle`）+ 四条 perf 脚本接线 | **已修**（v0.11.15）。残余：负载信号有噪声，硬阈值只能兜底明显饱和；能证伪「回归」的只有同一时刻的 A/B 对照 |
| G15 | ~~`FileTree` 的 `entries` prop 不能稳定化~~ | `src/App.tsx:2813`（`treeEntries` useMemo + 稳定回调）、`src/shell/FileTree.tsx:1306`（`memo(FileTreeImpl)`）；`src/shell/__tests__/b5Profile.test.tsx`（20k 三臂 Profiler）；`scripts/visual-regression.mjs`（截图前 rAF2） | **已修（v0.12.12 B5-B）**：Profiler 20k×20 臂对照——fresh ~185ms/提交、仅稳定 entries ~173ms（内部 memo 因 `folders` 默认新数组等不命中）、完整 `entries + 全部 props 回调 + memo(FileTree)` ~0ms。稳定化后 17/18/19 三状态 zero-diff；v0.11.16 的「行背景漂移」定位为**截图旧帧伪影**（DOM `:hover` 已在 dbItem、像素仍是上一处指针的 row hover），在视觉脚本截图前强制 double-rAF 后 3/3 0.000%（非产品回归、未重拍基线）；证据 `m5/evidence/v0.12.12/filetree-profiler.txt` |
| G16 | ~~**悬停卡每次全文物化**~~ | `src/editor/linkHover.ts:17`（`view.state.doc.toString()`，`hoverTooltip` 120ms 触发；超时还会全量 parse） | **已修（v0.12.9 B2，随 linkHover 迁移顺带）**：悬停目标读 `EditorModel.links` + `EditorModel.raw`（同一次 parse 的投影），不再逐次全文 `doc.toString()` / parse；证据 `m5/evidence/v0.12.9/result.md`。**v0.12.12 复核**：`src/editor/linkHover.ts:24` 仍取 `editorModelOf(view.state)` 的 `model.raw`，无全文 `doc.toString()`；`linkHover.test.ts` 2/2 通过；见 `m5/evidence/v0.12.12/result.md` |
| G17 | ~~**每击键多次全文档解析 / 物化**~~ | v0.12.6 常态：9 处 `doc.toString()`；含 `$` 文档最多 5 次全量 `gfmParser.parse`（blockIds/linkDisplay + 3 处 `findLongformRanges`）；另 8 个装饰 StateField 全量重建 | **已修（v0.12.9 B2）**：10 个装饰文件改消费 `EditorModel`（唯一 IR 构建器一次 parse；R7 旧白名单清零）；每击键全文 parse=1、全文 toString≤3、选区变化 0 次（`src/editor/__tests__/b2InputCount.test.ts`，3 万字）；视觉基线全量零差异（张数见 [design/README.md](design/README.md)「视觉回归」节）、输入 P95 不回归见 `m5/evidence/v0.12.9/result.md` |
| G18 | ~~**语法注册表 / 双侧一致 / 禁止自 parse 无门禁**~~ | 全仓零检查（GFM 审计 §4.3） | **已修（v0.12.0 S6）**：注册表完备性（`tests/syntax_registry.rs`：构造 ↔ spec 两表）、逐构造语料与导出断言（`tests/syntax_corpus.rs` / `tests/syntax_filtered.rs`）、双侧影子对拍（`tests/syntax_shadow.rs`）、`check-boundaries` **R7** 语法识别入口白名单（含自检夹具）。全部挂进既有 commit/behavior 步骤，未新增发布门步骤（步数与顺序见 `AGENTS.md` 铁律 10） |
| G19 | **R4 漏 `api/core` / `api/event`；R6/R7 门禁盲区** | `scripts/check-boundaries.sh:184`（R4 只含 window/menu/path/plugin-dialog）；`src/editor/longformViews.ts:27` 直连 `convertFileSrc`；R6 只匹配双引号相对路径、只覆盖 3 个目录；R7 只匹配 3 种调用串，别名可绕过 | **已修（v0.12.18 B7a）**：R4 正则补 `api/core` / `api/event` 并覆盖动态 import，白名单按入口登记（`ipc/commands.ts` / `ipc/testHooks.ts` / `ipc/events.ts`），`longformViews.ts` 的 `convertFileSrc` 改经 `ipc/commands.ts` 的 `toAssetSrc`（editor 层不再直连平台 API）；R6 登记表分**值依赖**（`R6_ALLOW_VALUE`，只减不增）与**类型依赖**（`R6_ALLOW_TYPE`）两栏，判据扩到单引号 / 动态 `import("…")` / re-export；R7 增**导入点 + 标识符**断言（生产代码只有 `editor/ir.ts` 可从 `markdownParser` 导入，`gfmParser` 标识符不得出现在其它生产文件，注释行豁免），`blockScan.ts` 改为从 `ir.ts` 导入 `ParseTree` 类型。自检补 14 条夹具；不新增发布门步骤（步数与顺序见 `AGENTS.md` 铁律 10）。**残余**：R6 值依赖未清零，见 C43 |
| G20 | **只读 IPC 表 / 事件 payload / registry→execute 完备性无机械对拍** | `src-tauri/src/main.rs:50-76` 的 27 个 handler、`docs/commands.md` 只读 IPC 表、`ipc.rs:812-853` 事件桥、`commands.rs:614-977` 静态 match；新增项需改 5 处 | **已修（v0.12.18 B7a）**：`scripts/check-doc-sync.sh` 规则 28a/28b/28c（挂进既有步骤，不新增发布门步骤；步数与顺序见 `AGENTS.md` 铁律 10）——28a 只读 IPC 表 ∪ 测试专用 IPC 表 ↔ `main.rs` 的 `generate_handler!`（实测 27 ↔ 27）；28b `ipc.rs::attach_event_bridge` 的事件名与 payload 键 ↔ commands.md 事件表（8 ↔ 8），前端 `listenKernel("…")` 订阅名 ⊆ 事件表（7 条）；28c `registry()` id ↔ `execute` 的 `match id` 臂（按 `|` 拆分，36 ↔ 36）。自检各含一致态 + 负向夹具。**未做**：参数键对拍（按收益取舍） |
| G21 | **CI 的 behavior 路由把 `behavior=true` 当裸布尔再拼前缀，行为层恒被跳过** | `.github/workflows/ci.yml:68-86`（`behavior="$(changed-tier.sh)"` 后 `echo "behavior=${behavior}"`，再比较 `"$behavior" != "true"`）；本次 B0 的 `force_behavior=true` run 实测缓存/行为步骤仍为 `-` | **已修（v0.12.7 B0）**：按 changed-tier 的输出合约解析并 fail-closed；修复后 CI run 49494044099 实际执行 behavior 9 步并全绿（证据见 `m5/evidence/v0.12.7/result.md`） |
| G22 | **前端测试钩子没有机械门控**：100+ 处 `testMarker` 调用点各自写 `if (testRef.current?.hook)`，漏一处就静默 `invoke("test_marker")` | `src/ipc/testHooks.ts`（模块级 `enabled` 仅由成功的 `testConfig(hook=true)` 打开）；`scripts/check-boundaries.sh` R8 + 自检夹具；`src/ipc/__tests__/testHooks.test.ts` | **已修（v0.12.12 B5-G）**：R8 只允许 `ipc/testHooks.ts` 直接 `invoke` 两个测试命令；单测覆盖未启用零 invoke；Rust 侧 `test_hook_enabled` 真门不动（证据见 `m5/evidence/v0.12.12/result.md`）。**v0.12.13 收紧**：原规则只匹配「`invoke` 与命令名同行」，`const cmd = "test_marker"; invoke(cmd)` 与跨行 `invoke(\n "test_config")` 都能绕过；改为按**命令名字面量**判定，自检补两枚反例夹具（证据见 `m5/evidence/v0.12.13/result.md`） |
| G23 | **`blockIds` 单测用墙钟断言，机器负载下必挂**：「800 块文档的单次输入仲裁保持低耗时」断言 `<100ms`；三路并发跑整套时实测 204ms，9/9 次失败（v0.12.13 复核时实测） | `src/editor/__tests__/blockIds.test.ts:131` | **已修（v0.12.18 B7a）**：默认门禁改为**确定性计数断言**——一次仲裁只解析两次（`gfmParser.parse` 调用数 = 2，不随块数增长）；**800 块墙钟判据移出默认 `pnpm test`，改由 `scripts/perf-headless.sh` 显式运行**（`IRIS_PERF_TESTS=1 pnpm vitest run src/editor/__tests__/blockIds.test.ts`）。空闲机器与并发全量各跑一遍通过 |
| G24 | **v1.0.0 与阶段序列的解绑无机械断言** | ADR-0053 的禁止措辞（`进入 v1.0.0` / `v1.0.0 待开 / 进行中` / `终点是 v1.0.0`）、roadmap §1.3 的 v1.0.0 行与 §2 标题、AGENTS 铁律 11 此前无任何检查 | **已修**（2026-12-17 纯文档批次；同日复核扩面）：`scripts/check-doc-sync.sh` 规则 28——v1.0.0 行分支名不得写回 `branch-v1.0.0`、该行与 §2 两个标题须含「未立项」、AGENTS 须含铁律 11 锚点、禁止三类绑定措辞（`不得/不能/不再/无需/无须/禁止/不要` 否定式放行）、扫描面见 `scripts/check-doc-sync.sh` 规则 28（递归 `docs/**/*.md`，排除 decisions/debt/evidence）、platforms 发布门槛列须含「未立项」；自检含一致态、6 条负向与 2 条否定式正向夹具；挂进既有步骤，发布门步数不变（唯一活声明见 `AGENTS.md` 铁律 10） |

## ADR 重估触发（53 个 ADR；表内 53 行，B7c 已补 0045 / 0046 / 0051 / 0052）

> 判定：**未触发**（条件不成立）/ **已触发·已兑现**（条件成立且已有版本兑现）/ **已触发·未处置**（条件成立但未做）。
> 「触发条件」列用分号分隔同一 ADR 的多条触发。

| ADR | 触发条件（摘要） | 判定 | 说明 |
|---|---|---|---|
| 0001 | 信创用户需求 + 有人愿承担 Linux 维护 | 未触发 | `platforms.md` 仍只承诺 macOS / Windows |
| 0002 | Typst 1.0 发布或破坏性升级；CJK/表格无法绕过 | 未触发 | typst 0.15.1（`export-pins.json`） |
| 0003 | 插件运行时落地、多窗口、共享 vault 竞态 | 未触发 | 插件运行时排首个对外发布后 |
| 0004 | 系统性 ID 错配且语料无法收敛 | 未触发 | 语料全绿 |
| 0005 | 必须支持符号链接别名；平台归一化改变 | 未触发 | |
| 0006 | Windows 发布前需 ACL 承诺；元数据丢失报告 | 未触发 | Windows 真机验收前（未立项） |
| 0007 | 插件运行时开工、多窗口、非宿主调用者 | 未触发 | |
| 0008 | 必须保留旧时间戳；对账改全量 hash | 未触发 | `index.verify` 是显式命令，不改常态对账 |
| 0009 | M2 注册表编辑 UI 开工；跨 vault 共享 | 已触发·已兑现 | 后移由 ADR-0013 / ADR-0019 承接 |
| 0010 | 20k 索引体积 ×3；短查询 20k 不可接受；正则/模糊/语义搜索 | 未触发 | 20k 预算实测过（`v0.4.1`） |
| 0011 | 插件运行时开工；非宿主调用者；多窗口 | 未触发 | |
| 0012 | 多跳关联 / 图遍历需求 | 未触发 | |
| 0013 | M3 评估；手编 `iris.yaml` 真实痛点 | 已触发·已兑现 | ADR-0019 承接（后移 M4+） |
| 0014 | 跨 vault 共享视图状态 | 未触发 | |
| 0015 | 一视图混合多行类型；多看板分组字段 | 未触发 | `group` 单字段 |
| 0016 | 期刊模板记法 / 必须用 Lua filter | 未触发 | 黄金样例覆盖 |
| 0017 | 长文表格频率超预期；CM6 表格成熟方案 | 未触发 | 表格全量路径已开（R3 关闭） |
| 0018 | 报告需要贴视图结果 | 未触发 | 视图块导出仍退化 |
| 0019 | 手编 `iris.yaml` 阻塞痛点；M4 dogfood 提出 | 未触发 | M4 未开始 |
| 0020 | 编译时间/体积瓶颈；独立发布无导出版内核 | 未触发 | `export-pdf` 特性仍在 |
| 0021 | v0.6.0 合并紧凑档与窄屏档为「响应式分档」；第三档评估 | 已触发·已兑现 | `spec.md:363-367`（v0.41 合并；<400px 裁定不做） |
| 0022 | 附件显示限单文件；Windows asset 行为不一致 | 未触发 | 按目录放行 |
| 0023 | `<Button>` 组件层落地后可收敛图标清单 | 已触发·已兑现 | v0.6.0 S4 删除手维护 `ICON_BUTTON_SELECTORS` |
| 0024 | mermaid `htmlLabels` 语义变化；新 foreignObject 形态 | 未触发 | |
| 0025 | v0.6.0 后 M4 发现某条 §3.5 不可实现 | 未触发 | |
| 0026 | Windows 真机 8 向缩放/最大化异常 | 未触发 | Windows 真机验收未立项 |
| 0027 | v0.7.0 发现 §3.1/§3.5 条款不可实现；M4 dogfood 暴露语法呈现问题 | 未触发 | |
| 0028 | M4 dogfood 暴露语法问题；v0.44 条款不可实现 | 未触发 | |
| 0029 | 需要「整篇文档级」章节编号开关；关闭态与 `{-}` 分歧 | 未触发 | 应用级开关已够 |
| 0030 | 高密度视图失去结构感；字体随包受阻 | 已触发·已兑现 | ① 数据表格专属结构线 v0.11.0 开；② 字体随包 v0.11.0 交付、v0.11.4 补屏内消费。残余见 B42 |
| 0031 | 补丁被用来装小版本能力；`branch-` 前缀与 CI glob 冲突 | 已触发·已收口 | v0.9.1 曾未合入/未打 tag；2026-12-10 四个版本线性合入并打 tag（见 §0.1） |
| 0032 | 改用 PR 流程；CI 恢复视觉回归信号 | 未触发 | CI 仍不跑 release 层 |
| 0033 | 数据表格单开一类结构线 | 未触发 | 沿用 ADR-0030 的重估点 |
| 0034 | 规则 22 豁免清单两次版本内未下降；规则 7 术语黑名单误拦合法描述；M4 完成设计语言修订后规则 22 白名单须随新 token 语义重写 | 已触发·已兑现（第三条） | v0.11.0 的 ADR-0036 决定「规则 22 `HOVER_OK` 按底面重写」；前两条未触发 |
| 0035 | dogfood 反馈浅色读不出层级；M4 保留 hover 提亮极性则规则 22 改按底面白名单；字体随包在 M4 受阻则回 ADR-0030 字体条款 | 已触发·已兑现（后两条） | ② v0.11.0 改压暗极性 + 规则 22 按底面；③ v0.11.1 经镜像取得字体、v0.11.4 补屏内消费。第①条未触发（dogfood 只有 1 天） |
| 0036 | dogfood 反馈压暗 hover 不够明显；第三层面在深色下失衡；数据表格列线在窄屏太密 | 未触发 | 三条全部以 dogfood 反馈为条件，而 `docs/m4/dogfood.md` 只有第 1 天且汇总五维全为「待评」——**本 ADR 的重估触发在 M4 内无法验证** |
| 0037 | dogfood 反馈删除需要撤销；⌘F 与 ⌘⇧F 语义分界混淆；视图空态引导入口不够醒目 | 未触发 | 同 ADR-0036。注：`doc.delete` 的 ⌘K 入口已在 v0.11.4 归入 `PALETTE_HIDDEN_IDS` |
| 0038 | 同屏两分区结果互相挤压 → 改文档/内容标签切换；「边输边筛树」被怀念 → 评估统一搜索文档分区加实时树内预览；命令面板砍项出现高频手发 → 修入口而非加回面板；文件行无日期影响「最近改了什么」的感知 → 评估在 ⋯ 菜单或状态栏补修改时间 | 未触发 | 四条均以 dogfood 反馈为条件（v0.11.19 统一搜索刚落地） |
| 0039 | 全角空格输入辅助被抱怨 → 加应用级开关而不是删掉辅助；Tab 吞掉造成键盘可达性问题 → 评估 Esc 后放行 Tab；需要中文序号列表 → 另开版本按 C 方案做方言扩展（先改 spec §2.7 并给齐三形态）；有序列表需要保留源序号 → 缩进/退层时同步重排源序号 | 未触发 | 四条均未收到反馈（v0.11.20 刚落地）；第 3 条与 C30 相关 |
| 0040 | 1.x 迁移命令开工，或用户要求立即读取/转换 wikilink | 未触发 | 见 C34 |
| 0041 | 用户需要 `<caption>` 保真时扩展 HCell/表模型；comrak math 行为升级时重跑语料 | 未触发 | 见 A34 / A41 |
| 0042 | 需要行内公式跨行渲染时，先解决 inline widget 跨行装饰限制；需要严格 HTML 属性保真时扩展 HCell | 未触发 | 见 A39 / A38 |
| 0043 | IR 重建 3 万字 P95 > 8ms 或输入延迟硬门槛回归；lezer / comrak 大版本改变语法树形状且语料无法消化；M5.5 B2 / v0.12.9 迁移出现无法解释的视觉差异；需要行内全量 oracle 或第二套解析引擎 | 未触发 | 见 A49–A54 / G18；v0.12.x 逐版判定 |
| 0044 | Pandoc 升级改变 `autolink_bare_uris` 边界口径（尤其 CJK 标点）；M5.5 B2 / v0.12.9 编辑器接入 IR 后 `www.` 呈现与导出口径分叉；frontmatter 严格子集扩展到能覆盖坏 YAML | 未触发 | 见 A55–A66 |
| 0045 | 用户要求导出保留段内手动断行；出现依赖「空行可见 / 可点击」的工作流；真机或视觉回归发现折叠造成光标 / 滚动异常 | 已触发·已兑现 | v0.12.16 真机反馈左右 / 词级 / 指针落入零高行；ADR-0052 以纯选择集事务守卫兑现意图（未改 block widget / 未整体回滚）；其余两条未触发 |
| 0046 | pnpm / Node 升级节奏加快导致 `packageManager` 频繁冲突；`__MACOSX` 目录在 file_list 中造成实际困扰 | 未触发 | Node 26 / pnpm 12.26.0 钉版与 `.npmrc` 仍一致；`__MACOSX` 未见实际困扰 |
| 0047 | M5 义务无法在 v0.12.1–4 交付，或版本顺序/文档体系冲突；M5 未收口而需新阶段 | 已触发·已兑现 | v0.12.7 开档：v0.12.1–4 退役重编为 M5.5（v0.12.7+） |
| 0048 | TS IR 与 Rust 无法在语料上对齐；视觉回归无法解释；需要第二解析入口 | 未触发 | 见 A66 / G17 / B2 |
| 0049 | 多窗口/插件/真实取消需求出现；锁测试证明批间一致性无法保持 | 未触发 | 见 C38 / M5.5 B4 |
| 0050 | 图谱/大图/PDF 预览业务立项；真实 GPU 渲染收益被证明 | 未触发 | 见 ADR-0050；M5.5 只做测量与合成层卫生 |
| 0051 | 出现第二维护者；出现 GFM 升级争议（lezer / comrak 行为差异无法由固定夹具判定） | 未触发 | B7c 复核仍无第二维护者或 GFM 升级争议；A54 继续延后 |
| 0052 | 需要把光标停在块分隔空行上（显示块分隔空行开关）；真机（WKWebView）仍见两条竖线；用户反馈空白文档被误删 | 未触发 | 三项触发截至 B7c 均未出现；v0.12.17 关窗热修未改判定 |
| 0053 | 用户决定立项 v1.0.0 / v1.1；出现对外分发硬需求（签名与公证、安装包分发、许可决定）；第二维护者加入需要 semver 承诺 | 未触发 | v1.0.0 与阶段序列解绑（ADR-0053）；每次阶段收口复核「是否有立项依据」 |

## 已接受的债（不再追踪）

> 本表是 A/B/C/G 各表「接受 / 不做」条目的**索引**，不重复陈述理由；新增接受项须同时在主表登记。

| 项 | 主表条目 | 理由 |
|---|---|---|
| 4 个零引用 binding | C14 | ts-rs 完整镜像；删除会与「bindings 漂移」门禁脱钩 |
| `Actor::Plugin` / `plugins_enabled` / `CommandVisibility` 未消费 | C9 / C10 / C11 | ADR-0007 / ADR-0011 刻意冻结的插件接缝；`architecture.md:167`「立边界，不建运行时」 |
| `LEGACY_ALLOW` 剩余 9 条 | C21（已收口，保留 3 条复核后条目） | 语义必要（visually-hidden `-1px`、透明占位、虚线环、3px callout 色条等） |
| 已入库证据早于当前脚本 | B37 | 证据是历史快照，按维护规则 8 不重写 |
| `m3e/results.md` / `m1a/results.md` 中的过期数字 | B9 / B14 | 历史档案已随 v0.11.18 删除；改期事实记本台账 |
| `dogfood/` 已跟踪 | C25 | 被 5 处验收脚本强依赖，迁移需独立评估 |
| 只跑 commit 层的路径 | G10 | 门禁分层是 ADR-0032 的设计取舍 |
| `check-doc-links.sh` 不覆盖反引号内路径 | B43 | 规划文档合法引用未来产物；需先区分「验收清单」与「计划」两类文档 |
| `FileTree` 的 `entries` prop 不稳定化 | G15 | 收益与代价不对等；`memo(FileTree)` 与 10 个 `useCallback` 一并搁置 |
| `v0.12.6` 无独立 evidence | B47（已修；此项仍接受） | 历史缺口不回填假证据；v0.12.7+ 每版至少 `result.md` |
| GUI 三项与帧代理数值待 macOS 基线机 | B48 | 平台限制；v0.12.9 输入性能批复核前补齐，不伪造数值 |

## v0.10.2 收口记录（2026-12-09）

- **纸面层 18 处 token 空操作全部修复**：6 处选中 → `--shell`（`.cm-selectionBackground` → `--selection`）、12 处 hover → `--shell`（`.secondary` 改走边框色）、4 处选中项 hover 零反馈（把 hover 规则移到选中规则之后）——**注：该条与当前代码不符，见 A19–A22（v0.11.23 复核发现 hover 重排未兑现）**。
- **规则 22/16b/4b 的 PENDING_FIX 清单清零**（19 条全部命中过再删除；机制保留）。
- **焦点环**：9 处 `outline-offset: -2px` → `--focus-offset-inset`；筛选框补 `:focus-visible`；顶栏与面板 tab 指示线 `--ink` → `--text-secondary`。
- **LEGACY_ALLOW**：4 条 `2px solid var(--danger)` 收口为 `--error-bar`；`.tab` / 页边注 / 嵌入块 3 条复核后保留；9 条 outline-offset 豁免删除。
- **命令面板**：6 条死入口隐藏、按命名空间分组、内部组折叠、`index.rebuild/verify` 加确认、`table.*` 上下文灰显、34 条文案去内核术语。
- **能力面入口**：顶栏全文检索 / 导出按钮（**v0.11.19 撤销**：搜索并入统一搜索、导出移编辑区右缘悬浮列，ADR-0038）；视图落点选择弹窗；文件行修改时间（**v0.11.19 撤销**，ADR-0038）；筛选框语法提示（v0.11.19 随行内筛选框撤销）；状态栏去重复篇数。
- **动效**：toast 退场 `--ease-in`；光标闪烁 `--dur-caret` + `--ease-caret`（减少动态效果下常亮）。
- **注释失真**：`breakpoints.ts` / `export/mod.rs` / 两处 160ms 全部订正。
- **已完成**：60 张视觉基线重拍 + `--threshold 0` 复验 OK=60；手工验收 15 项机械化为 16 条断言全部 PASS；`gates --tier release` 28 步 failed=0 skipped=0。
- **仍待（2026-12-13 复核）**：设计语言修订（ADR-0035）**已完成**——由 ADR-0036 在 v0.11.0 交付；`width/height` 尺寸阶梯（B39）**仍未完成**，当前已 v0.11.23。
