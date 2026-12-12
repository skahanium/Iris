# 技术债台账

> 唯一维护处（`docs/README.md` 维护规则 9）。其余文档的「已知残余」一律改为引用本文件，不复述。
> 注：本文件中的 `docs/m*/…` 证据与档案指针均为历史定位——M0–M3f 档案已按 docs/README 维护规则 8 删除，内容见对应 git tag；本台账的判定与数字本身仍有效。
>
> 字段：**编号 · 一句话 · 证据（文件:行号）· 处置（已修 / 待修 / 推 0.11.0 / 推 M5 / 接受）· 挂账版本数**。
>
> 分类判据（来自 `PLAN-v0.10.1-v0.10.2.md` §2.1，原文件已按 docs/README 维护规则 8 删除，见 git tag `v0.10.1`）：
> - **A 类 · 契约违反型**：契约写了、实现没达标；会持续产生新缺陷。必须修，且先补门禁。
> - **B 类 · 文档漂移型**：同一事实多处各写一遍、部分已过期。必须修。
> - **C 类 · 结构型**：规模 / 边界 / 死资产；清理代价远超补丁。记台账，不在补丁内动。

## 0. 本版本的流程决断（record）

### 0.1 v0.9.1 未合入、未打 tag（**已收口：2026-12-10**）

- 事实（历史）：`branch-v0.10.0` 的提交序列为 `35e86d1 v0.9.1/s8-shell-spacing` → `d5b7d2a v0.10.0/s1-region-lines` → … → `756d897 v0.10.0/s4-adjacency`；当时最新 tag 为 `v0.9.0`，v0.9.1 的 8 个提交从未合入 `main`、从未打 tag。
- 依据：AGENTS.md 版本判据反模式第 1 条；ADR-0032 `docs/decisions.md:581` 声明的 `gates-final.txt` 不存在。
- **收口（2026-12-10，用户确认）**：`main` 从 `v0.9.0` 线性快进到 `v0.10.2`，并在四个版本的末端提交上打 annotated tag：
  - `v0.9.1` @ `35e86d1`（8 个提交）
  - `v0.10.0` @ `756d897`（4 个提交）
  - `v0.10.1` @ `5fdc1ae`（2 个提交）
  - `v0.10.2` @ v0.10.2 的收口提交（5 个提交）
  四个提交的 `Cargo.toml` / `package.json` / `AGENTS.md` 版本号逐一核对为 0.9.1 / 0.10.0 / 0.10.1 / 0.10.2。
- **验收依据（如实记录）**：v0.10.2 跑过完整 28 步 release 门（`docs/m3f/evidence/v0.10.2/gates.txt`、`gates-final.txt`）；v0.9.1–v0.10.1 是其**祖先树**，各自在开发期跑过 commit/behavior 门，但**没有独立的 release 证据**。若将来要求每个 tag 都有独立 release 证据，重估触发：在对应 tag 上 `--out <version>/gates-final.txt` 重跑（约 40 分钟，旧树跑视觉基线可能需按 `--update` 口径重拍个别状态）。
- 版本分支已按纪律删除（`branch-v0.9.1` / `branch-v0.10.0` / `branch-v0.10.1` / `branch-v0.10.2`）。

### 0.2 补丁分支的建点偏离（record，已随 §0.1 收口失效）

- 计划 §3.2 要求「从 `main` 新建 `branch-v0.10.1`」。实际从 `branch-v0.10.0` 的 HEAD 新建。
- 等价性论证：`main` 当前停在 v0.9.0，尚未含 v0.9.1 / v0.10.0 的提交。`branch-v0.10.1` 的内容必须建立在 M3f（v0.10.0）已落地的树之上——否则 S1–S4 引用的行号与文件全部不存在。从 HEAD 建分支得到的内容与「v0.9.1、v0.10.0 依次合入 main 后再开分支」**逐字节等价**；合并顺序仍可保持线性，分支创建点不影响提交图的内容。
- 代价：在 M4 补做 v0.9.1 / v0.10.0 的合入与 tag 之前，`main` 与本分支的共同祖先仍是 v0.9.0。这一点已记入 §0.1 的 M4 收口项。
- 处置：**接受**（一次性代价，已在 §0.1 收口）。

### 0.3 D6 的代码注释项挪到 v0.10.2（record）

- 计划 D6 含 3 处代码注释失真（`src/shell/breakpoints.ts:4-6`、`crates/iris-core/src/export/mod.rs:7`、`src/editor/longformViews.ts:545`）与 2 处代码内 160ms 注释（`App.tsx:2700`、`BacklinksPanel.tsx:42`）。
- 决断：这些改动触及 `src/**` / `crates/**`，会让 v0.10.1 从「只跑 commit 层」变成「commit + behavior」，违背「纯文档补丁」的可独立验收性。**全部挪到 v0.10.2 的 S4**。
- v0.10.1 只保留纯文档侧的时长订正（`docs/design/README.md:97`）。`docs/m1a/results.md:107` 是历史档案，按维护规则 8 不改写，记入 §B 台账。

### 0.4 补丁版本改 spec 不升 spec 版本号（先例）

- `docs/spec.md:495` 的 §6 行版本列写 `v0.46`（当时版本），而头部已升至 `v0.47`。即：**补丁的 spec 改动登记在当前版本号下，不 bump**。
- 本版本沿用：§6 新增行的版本列写 `v0.47`。

### 0.5 v0.11.0–v0.11.3 随 v0.11.4 一起进 `main`，**不打 tag**（record）

- 事实：`branch-v0.11.0` → `branch-v0.11.1` → `branch-v0.11.2` → `branch-v0.11.3` → `branch-v0.11.4`
  线性堆叠在 `main`（v0.10.2）之上。v0.11.4 合入时四个祖先一并进 `main`。
- **只给 v0.11.4 打 annotated tag**。v0.11.0–v0.11.3 **不打 tag**：它们从未独立跑过
  release 门，没有任何 release 证据；给它们打 tag 等于宣称「已验收」，而 v0.11.0 还是
  M4 小版本（里程碑版本尤其不该无独立验收就 tag）。
- 与 §0.1 的差别：v0.9.1–v0.10.1 当年**打了 tag**（用户确认的收口方式），本轮**不打**。
  若将来要求每个版本都有独立 tag 与 release 证据，重估触发：在对应提交上
  `--out <version>/gates-final.txt` 重跑（约 40 分钟；v0.11.0 的视觉基线可能需按
  `--update` 口径重拍个别状态）。
- 验收依据（如实记录）：v0.11.4 跑过完整 28 步 release 门
  （`docs/m4/evidence/v0.11.4/gates.txt`）；v0.11.0–v0.11.3 是其**祖先树**，各自在开发期
  跑过 commit / behavior 门，但**没有独立的 release 证据**。
- 门禁：规则 27（roadmap §1.3 分支状态 ↔ `git tag`）此前把「已合入」也当作 tag 存在的
  依据，会把「已合入，未打 tag」这种合法状态判成红；v0.11.4 收窄为**只按 tag 措辞判**
  （tag 存在性 ≠ 合并状态）。

### 0.6 v0.11.8 建点偏离：未从 `main` 新建（record）

- 计划（AGENTS.md「版本与分支纪律」）要求「每次开发从 `main` 新建 `branch-vMAJOR.MINOR.PATCH`」。
  实际从 `branch-v0.11.7` 的 HEAD（`17bd083`）新建 `branch-v0.11.8`。
- **等价性论证**（与 §0.2 同型）：`main` 当前停在 v0.11.6，尚未含 v0.11.7 的 9 个提交。
  v0.11.8 的工作（内核冗余清理）必须建立在 v0.11.7 的基线与夹具之上——否则它引用的
  `scripts/gen-vault.mjs`、`scripts/perf-headless.sh`、`view_query_no_limit_*` 与
  `docs/m4/evidence/v0.11.7/baseline.md` 全部不存在。从 HEAD 建分支得到的内容与
  「v0.11.7 先合入 main 再开分支」**逐字节等价**；合并顺序仍保持线性。
- **代价（如实记录）**：在 v0.11.7 合入 `main` 之前，`main` 与本分支的共同祖先仍是
  v0.11.6。v0.11.7 与 v0.11.8 都**没有独立的 release 证据**——按 §0.5 的先例，本轮序列
  收口时只给末端版本打 tag。v0.11.7 的 28 步发布门（需 Chrome + 150 张视觉基线 + 约
  40 分钟）**尚未跑过**。
- 处置：**接受**（与 §0.2 / §0.5 同型的流程代价）。若将来要求每个版本都有独立 tag 与
  release 证据，重估触发：在对应提交上 `--out <version>/gates-final.txt` 重跑。

### 0.7 v0.11.9 建点偏离：未从 `main` 新建（record）

- 计划要求「每次开发从 `main` 新建 `branch-vMAJOR.MINOR.PATCH`」。实际从 `branch-v0.11.8`
  的 HEAD 新建 `branch-v0.11.9`。
- **等价性论证**（与 §0.2 / §0.6 同型）：`main` 当前停在 v0.11.6，尚未含 v0.11.7 / v0.11.8。
  v0.11.9 的锁分层必须建立在 v0.11.8 的索引调优之上（`incremental_vacuum` / 预编译语句 /
  `index_file_with` 都是它要保留的语义），从 HEAD 建分支与「先合入再开分支」逐字节等价。
- **代价（如实记录）**：v0.11.7 / v0.11.8 / v0.11.9 都**没有独立的 release 证据**；按 §0.5 的
  先例，本轮序列收口时只给末端版本打 tag。
- 处置：**接受**。

### 0.8 v0.11.10 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.9` 的 HEAD 新建 `branch-v0.11.10`（与 §0.2 / §0.6 / §0.7 同型）。
- **等价性论证**：v0.11.10 的并行 parse 必须建立在 v0.11.9 的锁分层之上（`read_parts` /
  `long_op_parts` / 锁外自由函数是它要保留的语义），从 HEAD 建分支与「先合入再开分支」
  逐字节等价。
- **代价**：v0.11.7–v0.11.10 都**没有独立的 release 证据**；按 §0.5 的先例，本轮序列收口时
  只给末端版本打 tag。
- 处置：**接受**。

### 0.9 v0.11.11 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.10` 的 HEAD（`f2217d0`）新建 `branch-v0.11.11`（与 §0.2 / §0.6 / §0.7 /
  §0.8 同型）。
- **等价性论证**：v0.11.11 的冗余消除必须建立在 v0.11.10 的解析器与导出管线之上，从 HEAD
  建分支与「先合入再开分支」逐字节等价。
- **代价**：v0.11.7–v0.11.11 都**没有独立的 release 证据**；按 §0.5 的先例，本轮序列收口时
  只给末端版本打 tag。
- 处置：**接受**。

### 0.10 v0.11.12 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.11` 的 HEAD（`b6ebee4`）新建 `branch-v0.11.12`（与 §0.2 / §0.6 / §0.7 /
  §0.8 / §0.9 同型）。
- **等价性论证**：v0.11.12 的前端冗余消除与 v0.11.11 的内核改动互不依赖，从 HEAD 建分支
  与「先合入再开分支」逐字节等价。
- **代价**：v0.11.7–v0.11.12 都**没有独立的 release 证据**；按 §0.5 的先例，本轮序列收口时
  只给末端版本打 tag。
- 处置：**接受**。

### 0.11 v0.11.13 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.12` 的 HEAD（`91cce6a`）新建 `branch-v0.11.13`（与 §0.2 / §0.6 / §0.7 /
  §0.8 / §0.9 / §0.10 同型）。
- **等价性论证**：v0.11.13 是本轮序列的**末端版本**，其契约订正与资产决定建立在 v0.11.10–12
  的实测之上（分档预算的四个数字全部来自本轮重测），从 HEAD 建分支与「先合入再开分支」
  逐字节等价。
- **代价**：v0.11.7–v0.11.12 无独立 release 证据；v0.11.13 跑完整 28 步发布门并打 tag。
- 处置：**接受**。

### 0.12 v0.11.14 建点偏离：未从 `main` 新建（record）

- 从 `main` 的 HEAD（`ec5e4d9`，即 v0.11.13 的合入提交）新建 `branch-v0.11.14`。
- **等价性论证**：本版是对 v0.11.13 收口时暴露的发布门自检缺陷的补丁修复，从 `main` 的
  HEAD 建分支与「先合入再开分支」逐字节等价（`main` 此时就是 v0.11.13 的合入结果）。
- **代价**：v0.11.14 跑完整 28 步发布门并打 tag；v0.11.13 的 gates.txt 保留为历史证据
  （它记录的是当时门禁的真实输出，含那 3 行嵌套标题）。
- 处置：**接受**。

### 0.13 v0.11.15 建点偏离：未从 `main` 新建（record）

- 从 `main` 的 HEAD（`9b596ba`，即 v0.11.14 的合入提交）新建 `branch-v0.11.15`。
- **等价性论证**：本版是对 v0.11.10–v0.11.13 验收中反复踩到的假回归问题的补丁修复，
  从 `main` 的 HEAD 建分支与「先合入再开分支」逐字节等价。
- **代价**：v0.11.15 跑完整 28 步发布门并打 tag。
- 处置：**接受**。

### 0.14 v0.11.16 建点偏离：未从 `main` 新建（record）

- 从 `main` 的 HEAD（`aac9954`，即 v0.11.15 的合入提交）新建 `branch-v0.11.16`。
- **等价性论证**：本版是补 v0.11.12 未做的前端 memo 化，从 `main` 的 HEAD 建分支与
  「先合入再开分支」逐字节等价。
- **代价**：v0.11.16 跑完整 28 步发布门并打 tag。
- 处置：**接受**。

### 0.15 v0.11.17 建点偏离：未从 `main` 新建（record）

- 从 `main` 的 HEAD（`f4b9506`，即 v0.11.16 的合入提交）新建 `branch-v0.11.17`。
- **等价性论证**：本版是纯文档订正（debt G15 定案 + v0.11.16 result.md 追加 + roadmap
  §1.3 登记），无行为变化，从 `main` 的 HEAD 建分支与「先合入再开分支」逐字节等价。
- **门禁取舍**：按铁律 10 的分层，纯文档改动由 `changed-tier.sh` 路由到 commit 层
  （debt G10 记为「接受」）；**未跑 28 步发布门**——本次改动不含行为与视觉契约，跑它
  40 分钟不提高质量。
- 处置：**接受**。

### 0.16 v0.11.21 建点偏离：未从 `main` 新建（record）

- 从 `branch-v0.11.20` 的 HEAD（`81b1b16`）新建 `branch-v0.11.21`（与 §0.2 / §0.6 同型）。
- **等价性论证**：v0.11.20 的列表呈现与缩进尚未合入 `main`；v0.11.21 的 Markdown 写入安全必须建立在同一棵树上（`linkCompletion.ts` / `tableGrid.ts` / `dialect.ts` 的行号与上下文），从 HEAD 建分支与「先合入再开分支」逐字节等价。
- **代价**：v0.11.20 与 v0.11.21 都还没有独立 release 证据；按 §0.5 先例，序列收口时只给末端版本打 tag。本版仍按计划跑完整 release 门。
- 处置：**接受**。

## A 类 · 契约违反型（42 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| A0 | ~~**索引体积预算在真实形状下不达标**~~ | `scripts/gen-vault.mjs`（`--links sparse\|dense`）；`crates/iris-core/src/index.rs`（scale 断言只覆盖 25KB/篇语料）；`crates/iris-core/benches/m0.rs`（`index_size` / `index_size_live`）；spec §4.1「`.iris/` 索引体积」行 | **已修**（v0.11.13）：spec §4.1 由单一 `< ×3` 改为**按语料形状分档**（≥10KB/篇 <×3.0 · 1–10KB/篇 <×3.5 · <1KB/篇 <×6.5），口径限定为主库逻辑字节、不含 WAL，并写明小库因固定开销（约 300KB）不适用 ratio。**没有靠调夹具让它变绿**：真实形状 2k sparse 仍是 3.17× > 3.0×，这正是分档的理由；分档值按四种形状的实测留约 10% 余量（2.68/3.0 · 3.17/3.5 · 5.92/6.5）。同时订正本条记的过期数字：`dogfood/m3` 的 2.93×（v0.11.7）实测为 **6.62×**（12 篇 / 48.8KB 文本 / 324KB 索引，固定开销主导）；`benches/m0` 的「13.11× 含 WAL」现为 12.80×。**残余**：保存路径不截断 WAL（只有 `rebuild` 末尾截断），m0 语料连续保存后 `.iris/` 合计可达主库的 2.2 倍——已在 spec §4.1 写明 WAL 不计入预算 |
| A1 | **P0**：编辑器文本选区不可见——`.cm-selectionBackground` 用 `--raised`，浅色下 `--raised` = `--paper` | `src/editor/DocEditor.tsx:183-185`；`src/design/tokens.css:38` / `:46` 同值 | **已修**（v0.10.2 S3-1） |
| A2 | ⌘K 选中行不可见 | `src/shell/CommandPalette.module.css:52` | **已修**（v0.10.2 S3-2） |
| A3 | ⌘P 选中行不可见 | `src/shell/QuickOpen.module.css:53`（v0.11.19 起并入 `UnifiedSearch.module.css`） | **已修**（v0.10.2 S3-2） |
| A4 | 搜索结果选中行不可见 | `src/shell/SearchPanel.module.css:69`（v0.11.19 起并入 `UnifiedSearch.module.css`） | **已修**（v0.10.2 S3-2） |
| A5 | 表格选中单元格不可见 | `src/editor/editor.css:273` | **已修**（v0.10.2 S3-2） |
| A6 | 补全弹窗选中项不可见 | `src/editor/DocEditor.tsx:361` | **已修**（v0.10.2 S3-2） |
| A7 | `PropertiesPanel` 添加菜单 hover 1.01:1 | `src/shell/PropertiesPanel.module.css:268` | **已修**（v0.10.2 S3-3） |
| A8 | ⌘K 行 hover 1.01:1 | `src/shell/CommandPalette.module.css:48` | **已修**（v0.10.2 S3-3） |
| A9 | ⌘P 行 hover 1.01:1 | `src/shell/QuickOpen.module.css:49`（v0.11.19 起并入 `UnifiedSearch.module.css`） | **已修**（v0.10.2 S3-3） |
| A10 | 搜索结果行 hover 1.01:1 | `src/shell/SearchPanel.module.css:65`（v0.11.19 起并入 `UnifiedSearch.module.css`） | **已修**（v0.10.2 S3-3） |
| A11 | 导出格式 chip hover 1.01:1 | `src/shell/ExportDialog.module.css:46` | **已修**（v0.10.2 S3-3） |
| A12 | 视图工具条按钮 hover 1.01:1 | `src/shell/ViewPane.module.css:81` | **已修**（v0.10.2 S3-3） |
| A13 | 表格数据行 hover 1.01:1 | `src/shell/ViewPane.module.css:213` | **已修**（v0.10.2 S3-3） |
| A14 | 看板卡 hover 1.01:1 | `src/shell/BoardPane.module.css:100` | **已修**（v0.10.2 S3-3） |
| A15 | 单元格编辑器 chip hover 1.01:1 | `src/shell/CellEditor.module.css:84` | **已修**（v0.10.2 S3-3） |
| A16 | `.ghost` 按钮 hover（paper 专用）1.01:1 | `src/shell/components/Button.module.css:92` | **已修**（v0.10.2 S3-3） |
| A17 | `.secondary` 按钮双面使用，paper 上 hover 空操作 | `src/shell/components/Button.module.css:64` | **已修**（v0.10.2 S3-3，改走边框色） |
| A18 | 块 ID 徽记把 `--hover` 当 **静态底色** 用 | `src/editor/DocEditor.tsx:216` | **已修**（v0.10.2 S3-3） |
| A19 | 反链当前项 hover 零反馈（后置同特异度规则吃掉） | `src/shell/BacklinksPanel.module.css:117` vs `:122` | **已修**（v0.10.2 S3-4） |
| A20 | 大纲当前项 hover 零反馈 | `src/shell/BacklinksPanel.module.css:256` vs `:262` | **已修**（v0.10.2 S3-4） |
| A21 | 设置导航当前项 hover 零反馈 | `src/shell/SettingsPanel.module.css:60` vs `:66` | **已修**（v0.10.2 S3-4） |
| A22 | 视图分区选中项 hover 零反馈 | `src/shell/FileTree.module.css:456` vs `:462` | **已修**（v0.10.2 S3-4） |
| A23 | toast 退场用 `--ease`（ease-out），契约要求 `--ease-in` | `src/App.module.css:299`；`docs/spec.md:387` | **已修**（v0.10.2 S4-1） |
| A24 | 侧栏筛选框无焦点环（`outline: none` 与全局规则同特异度、模块后注入胜出） | `src/shell/FileTree.module.css:112`；`tokens.css:30`；`src/main.tsx:3` | **已修**（v0.10.2 S3-8） |
| A25 | callout 渲染泄漏原始类型关键字（`提示 note 提示`） | `src/editor/longformViews.ts` callout 徽记 | **已修**（v0.10.2 S3-11） |
| A26 | 右栏 tab 激活态 2px 墨线逃过规则 16（拆成 `border-bottom-color` 声明） | `src/shell/BacklinksPanel.module.css:54`；`check-design-consistency.sh:978` | **已修**（v0.10.2 S3-5 + 规则 16b） |
| A27 | **CM6 基础主题盖过 editor.css 的单类行规则**：`.ͼN .cm-line { padding: 0 2px 0 6px }` 特异性 (0,2,0)，盖过 `.cm-ink-quote` / `.cm-ink-code-first` / `.cm-ink-code-last` / `.cm-ink-hr` / `.cm-ink-h1/h2/h3` / `.cm-ink-para-end` 的 (0,1,0)——§3.5「引用：左内边距 `--sp-3`」「代码块：`--sp-2` 内边距」「分割线：上下各 1.5em」「列表：左内边距 1.5em」「段距 0.75em」「标题上下边距」在真实浏览器里从未生效（jsdom 不算样式，单测发现不了） | `src/editor/editor.css`；`@codemirror/view` 基础主题 `.cm-line`；实测计算样式 `padding: 0px 6px`（v0.11.20 视觉回归调试态） | **已修**（v0.11.20）：全部行级 `padding` 规则的选择器加 `.cm-line`（列表 / 引用 / 代码块首末行 / 分割线 / 标题三档 / 段落末行），实测计算值：段落末行 `pb=12.75px`（0.75em）、h1 `pb=19.125px`（0.75em×1.5em 字号）、引用 `pl=12px`（`--sp-3`）、分割线 `pt/pb=25.5px`（1.5em）；`listRender.test.ts` 按选择器逐个守住（含「不得回退成单类」反向断言）。列表行的 `padding-bottom` 仍取 0.25em（项间距）——`.cm-line.cm-ink-li` 规则在 `.cm-line.cm-ink-para-end` 之后，同特异度后者胜出 |

| A28 | **交叉引用 span 在实体后漂移**：`scan_crossrefs` 用解码后文本下标 + 节点起点算绝对字节坐标；comrak 合并 Text 节点并把实体解码为更短文本，实体后的 `[@fig:a]` 坐标整体前移，导出 `apply_replacements` 只拦重叠 → 静默改错字节 | `crates/iris-core/src/parser.rs` `collect_dialect_inlines` / `scan_crossrefs`；`crates/iris-core/src/export/filter.rs` `apply_replacements`；`tests/corpus/m3-inline-spans.json` | **已修**（v0.11.21）：Text 节点改扫源切片，端点为 sourcepos +1；导出与语料双侧锁 span |
| A29 | **转义交叉引用/脚注引用被当成真引用**：`\[@fig:a]` 在 CommonMark 下是字面方括号，内核/编辑器仍解析；内核 span 还偏一，导出残留 `]` | `crates/iris-core/src/parser.rs` `scan_crossrefs`；`src/editor/dialect.ts` `XREF`/`FN_REF`；`tests/corpus/m3-inline-spans.json` | **已修**（v0.11.21）：按 `[` 前连续反斜杠奇偶跳过；`\\[@` 仍是真引用 |
| A30 | **HTML 合并表命名实体二次转义**：`tableGrid.decodeEntities` 只认 6 个命名实体，`&copy;` 解析后仍是字面，结构命令把 `&` 转成 `&amp;` → 写盘 `&amp;copy;`，不可逆 | `src/editor/tableGrid.ts`；`src/editor/tableCellInline.ts`；`src/editor/htmlEntities.ts` | **已修**（v0.11.21）：表格与单元格共用完整 HTML5 命名实体解码，数字实体越界/NUL fail-closed；往返测试锁二次重写稳定 |

| A31 | **多行公式块被拆成段落/列表**：comrak 只把单段落首尾 `$$` 当 Math，含空行或 `- b` 的多行公式不产 Math 块，`^id` trailer 静默丢失；编辑器仍渲染公式 | `crates/iris-core/src/parser.rs` `is_math_block` / `NodeValue::MathBlock`；`src/editor/longform.ts` / `blockIds.ts` | **已修**（v0.11.22）：启用 comrak `math_dollars` + `math_dollars_block`；编辑器 math-block ranges 与 blockIds **同源**；`m3-math-blocks.json` 双侧对拍 |
| A32 | **表题注在段落续行两侧相反**：内核多行段落直接 `return None`，编辑器按行计数 | `src/editor/dialect.ts` 表题注判定；`crates/iris-core/src/parser.rs` `parse_table_caption` | **已修**（v0.11.22）：`LineInfo.paraOpenBefore` 要求题注行自成段落；结构语料加续行用例 |
| A33 | **跨行行内代码第二行仍扫方言**：编辑器按单行掩码，`` `代码\n[@fig:a]` `` 在第二行渲染交叉引用 | `src/editor/dialect.ts` `maskInlineCode` | **已修**（v0.11.22）：全文 `inlineCodeRanges` + 按行掩码；结构语料加跨行用例 |
| A34 | **导出 HTML 表子集外构造静默丢内容**：`<caption>`/`<colgroup>`/内嵌标签/属性被剥掉；命名实体只解少量、`&#0;` 产 NUL | `crates/iris-core/src/export/filter.rs`；`src/editor/tableGrid.ts`；`src/editor/htmlEntities.ts` | **已修**（v0.11.22）：导出侧子集闸门显式失败；Rust 用 `entities` 全表，数字实体越界/NUL 失败；`html_table_full_named_entities...` 锁定 |

| A35 | **v0.11.22 回归：未闭合反引号 run 终止全篇代码掩码**：`inlineCodeRanges` 在无等长闭合串时 `break`，其后合法代码片段不再掩码；正是 A33 要消除的分叉 | `src/editor/dialect.ts` `inlineCodeRanges`；`src/editor/__tests__/inlineCodeRanges.test.ts` | **已修**（v0.11.23）：未匹配 run 只跳过自身；转义反引号按 CommonMark 只跳 1 字符（Lezer 不能当 oracle）；`m3-dialect-structure` 加转义 run 双侧用例 |
| A36 | **行内公式与 comrak 分叉**：闭 `$` 后数字、单 `$` 空白、`$$$` run 的判定与 comrak `scan_to_closing_dollar` 不一致 | `src/editor/longform.ts` 第三遍扫描；`crates/iris-core/src/parser.rs` comrak 选项 | **已修**（v0.11.23）：按 comrak 规则重写编辑器行内扫描；`$x$5` / `$$ x $$` / `$$$x$$$` 双侧测试 |
| A37 | **单行 `$$x$$` 块归属与 spec 细则冲突**：spec 写块级只认单独 `$$` 行，实现/块 ID 仍按 Math 块 | `docs/spec.md` §2.7；`m3-math-blocks.json` | **已修**（v0.11.23）：spec 明确「独占段落（可带 trailer）且整行仅一个 `$$…$$` 展示式」是 Math 块；补单行、trailer、两个 display、段落中间用例 |
| A38 | **HTML 表属性 tokenizer 两侧不一致**：`colspan = 2` / `colspan="1 2"` 在编辑器与导出结论相反 | `crates/iris-core/src/export/filter.rs`；`src/editor/tableGrid.ts` | **已修**（v0.11.23）：同一 tokenizer 规则、值只允许 ASCII 数字；双侧测试 |
| A39 | **容器内 Math 块 / 跨行行内 Math 两侧未对齐**：comrak 在 `> $$`、列表内 `$$` 产 MathBlock，编辑器 `findLongformRanges` 只按裸行扫描；`$a\nb$` comrak 产 Math，编辑器行内扫描遇换行停止 | `src/editor/longform.ts`；`crates/iris-core/src/parser.rs`（comrak math 选项） | 推后续补丁：先定容器/跨行契约，再让编辑器 ranges 支持容器前缀与跨行（inline widget 跨行需先验证 CM6 约束） |
| A40 | **行内代码不能跨块边界**：`inlineCodeRanges` 已处理跨空行，但仍会把跨围栏/标题/列表边界的反引号配对（pre-existing） | `src/editor/dialect.ts` `inlineCodeRanges` | 推后续补丁：与 A3 共用 GFM 树的 InlineCode 边界，或显式记录块边界；当前属性测试只覆盖空行 |

| A41 | **v0.11.23 后剩余非阻塞 Math 边界**：缩进 trailer `$$x$$\n  ^abcde` 两侧不一致；容器内 fenced math（`> $$`/列表内）内核 MathBlock、编辑器无 range；无管道表头单列表/脚注定义内 link-ref 等 Lezer 与 comrak 扩展差异；fenced math 在段落行后 + trailer 的 blockIds 徽记丢失；`inlineCodeRanges` 仍只以空行判块边界 | `src/editor/longform.ts` / `blockIds.ts` / `dialect.ts`；`crates/iris-core/src/parser.rs` | 推后续补丁；发布不阻塞，但需按 A39/A40 记录并补语料 |

## B 类 · 文档漂移型（23 必须修 + 8 建议修）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| B1 | 视觉基线张数 **60**（8 处写 59；`accept-visual-baseline.sh:5,421` 的算式 34×2=68 却写 44） | `roadmap.md:75`/`:76`、`decisions.md:533`/`:567`、`visual-regression.mjs:312`、`accept-visual-baseline.sh:5-6`/`:421`、`measure-chrome.mjs:7`、`accept-chrome-geometry.sh:9` | **已修**（v0.10.1 D1） |
| B2 | 测试数 **658 passed / 1 skipped (659)**（2 处写 655） | `measure-chrome.mjs:7`、`accept-chrome-geometry.sh:9` | **已修**（v0.10.1 D1） |
| B3 | 内核模块 **18**（`architecture.md:157` 写 17；`glossary.md:40` 自带过期副本） | `architecture.md:59`/`:157`、`glossary.md:40`、`lib.rs:6-23` | **已修**（v0.10.1 D1） |
| B4 | 命令标题：`commands.rs:274`「切换源码模式」vs `commands.md:27`「源码模式切换」 | 同左 | **已修**（v0.10.1 D1；规则 7 机械拦后续漂移） |
| B5 | 命令里程碑 6 条漂移（`folder.create` / `view.create` / `view.addRow` / `export.docx` / `export.pdf` / `export.typst`） | `commands.md:20`/`:37`/`:38`/`:41-43` vs `commands.rs:169`/`:379`/`:394`/`:427`/`:444`/`:461` | **已修**（v0.10.1 D1） |
| B6 | `view.create` 参数缺 `row_type?` | `commands.md:37` vs `commands.rs:382-386`；同文件 `:332` 自相矛盾 | **已修**（v0.10.1 D1） |
| B7 | `editor.focusMode` 在文档登记但 registry 不存在 | `commands.md:28` vs `commands.rs::registry()` | **已修**（v0.10.1 D1：移入「计划中（未注册）」表） |
| B8 | `app.openSettings` 描述仍四项（spec/commands 已五项） | `commands.rs:130` | **已修**（v0.10.2 S1-6） |
| B9 | `--dur-exit` = 120ms（4 处写 160ms） | `App.tsx:2700`、`BacklinksPanel.tsx:42`、`design/README.md:97`、`m1a/results.md:107` | **已修**（v0.10.2 S4 + v0.10.1 D1；`m1a/results.md` 历史档案不改） |
| B10 | 字号**六档**（`roadmap.md:72`/`:123` 写七档） | 同左；`roadmap.md:166` 自述已订正但只改了 `:165` | **已修**（v0.10.1 D1） |
| B11 | M3e 已收口（`roadmap.md:78` 仍写「进行中」） | `m3e/README.md:3`、tag `v0.9.0` | **已修**（v0.10.1 D1） |
| B12 | 当前里程碑 **M3f**（注释写 M3e；`docs/README.md:39` 推荐阅读指 M3e；`m3f/README.md:25` 把已完成项列为待办） | `check-doc-sync.sh:32` vs `:33`、`docs/README.md:39`、`m3f/README.md:25` | **已修**（v0.10.1 D1） |
| B13 | `visual-baseline-win32/` 已删（两处暗示仍存在） | `roadmap.md:75`、`design/README.md:346` | **已修**（v0.10.1 D1） |
| B14 | 字体三项承诺 **15 处指向 v0.10.0、0 处承接**，且同时被 M4 认领 | `spec.md:265`/`:382`/`:491`、`platforms.md:51`/`:53`、`tokens.css:120-121`、`design/README.md:233`/`:345`、`decisions.md:524`/`:533`、`m3e/README.md:16`/`:29`、`m3e/results.md:29`/`:77`、`m3e/acceptance.md:16`；对照 `roadmap.md:167`（v0.10.0 = M3f）、`:94`（字体归 M4） | 本轮修（D1；历史档案不改写，改期记此处） |
| B15 | `platforms.md:53` 引用 `m3e/results.md` **§4**（实际是 §6） | 同左 | **已修**（v0.10.1 D1） |
| B16 | spec §6 正向缺口：`:360` 的 v0.10.0「区域线必须与相邻面直接相邻」在 §6 无对应行 | `spec.md:360` vs `:496` | **已修**（v0.10.1 D1；规则 8 机械拦后续漂移） |
| B17 | spec §6 反向缺口：`:494`③ 声明的 `--sidebar-w`/`--panel-w` 在 `:361` 正文不存在 | 同左 | **已修**（v0.10.1 D1） |
| B18 | `--hairline` → `--quote-bar` 改名只在引用条落地，代码块与 hr 未落地 | `spec.md:492`⑤ vs `:371`/`:375` | **已修**（v0.10.1 D1） |
| B19 | 标题行高 spec 1.4 vs mockup 1.25；`editor.css:483-485` 注释自称「一致」 | `spec.md:369`、`editor.css:488`、`mockups/shared.css:151-153` | 本轮修（D1 改 mockup 并订正契约措辞；代码注释见 §0.3） |
| B20 | 门禁报错文案指向不存在的 token（`--border` / `--view-toolbar-h` 定义数 0） | `check-design-consistency.sh:15`/`:648`/`:668`/`:651`/`:669` | **已修**（v0.10.1 D1） |
| B21 | 孤立文档：`docs/m0/perf.md`、`docs/m3/handover-v0.6.2.md`（内容过期） | 同左 | **已修**（v0.10.1 D1） |
| B22 | 引用不存在的路径（5 项） | `visual-baseline-win32/`、`gates-final.txt`、`docs/m3f/{plan,acceptance,results}.md`、`docs/m3e/plan.md`、`benches/` | **已修**（v0.10.1 D1） |
| B23 | IPC 目录缺 `command_execute` / `command_list` / `asset_url`（26 个只列 20） | `commands.md:64-85` vs `src-tauri/src/main.rs:50-77` | **已修**（v0.10.1 D1） |
| B24 | spec §3.5 内部：主题化 3 项 vs 设置面板 5 项 | `spec.md:389` vs `:390` | **已修**（v0.10.1 D1） |
| B25 | 29 个历史文档无归档 banner（规则 4 只覆盖 4 个 archive 目录） | `check-doc-sync.sh:235`；`docs/m0/*.md` 11 个、`m1a`/`m1b`/`m2`/`m3`/`m3c`/`m3d`/`m3e` 若干 | 本轮修（D1：给 `docs/m0/` 与 `m3c`/`m3d`/`m3e` 的入口文档补 banner；规则 4 扩到这些路径） |
| B26 | `docs/README.md` 阶段表自身不一致（M2 行不链 results / evidence） | `docs/README.md:25` | **已修**（v0.10.1 D1） |
| B27 | 证据目录 README 覆盖不齐（12 个版本目录无 README） | `docs/m3/evidence/` | **已关闭**（v0.11.18：对象随历史证据删除消失，见 docs/README 维护规则 8） |
| B28 | spec 用内核函数名指代 IPC（`read_doc` / `write_doc` vs `doc_read`） | `spec.md:47`/`:426`/`:495` | **已修**（v0.10.1 D1） |
| B29 | 重复维护：基线张数 49 处/19 文件、28 步 30+ 处/15 文件、焦点环 4 处、字体承诺 15 处、右栏退出时长 4 处 | 见各文档 | 本轮修（D1：改为引用本台账/单一出处；`design/README.md:107` 的自律推广为维护规则 9） |
| B30 | 证据目录硬编码 `docs/m3`（M3c/M3d/M3e/M3f 证据全堆在 `docs/m3/`） | `scripts/lib/evidence-out.sh:33` | 本轮修（D1：改为从 `CURRENT_MILESTONE_DIR` 推导） |
| B31 | 规则 4/8 只查名字不查值；`all_defined` 含组件局部 token | `check-design-consistency.sh:326-330`、`:45-46`、`:1039-1040`；`FileTree.module.css:151`、`editor.css:88-145` | **已修**（v0.10.1 D3 规则 4b） |
| B32 | 规则 1b / 5b / 规则 3 的 TS 侧 / 规则 9-12 的 TS 侧无 `expect_fail`；15 条规则无 `expect_pass` | `check-design-consistency.sh:1431-1554` 实测 37 `expect_fail` + 9 `expect_pass` | **已修**（v0.10.1 D3） |
| B33 | `lib/changed-tier.sh --self-test`（34+1 断言）无人调用 | `scripts/lib/changed-tier.sh:84-152` | **已修**（v0.10.1 D3） |
| B34 | 门禁规则 16 结构盲区 | `BacklinksPanel.module.css:54`（`.tab` 的 `border-bottom-color` 拆写）、`:127`（`border-left-style: dashed`）、`ViewPane.module.css:225`（`box-shadow` 画 1px 线） | 本轮修（D3）：规则 16b 扩 `border-*` 拆写并**按基线边框 ≥2px 区分结构线与控件边框**（`.tab` 命中并登记待修，S3-5 收口）；`box-shadow` 画线经评估**不纳入**——它同时用于控件斜面、表格行 hover 下划线与焦点/光标环，按值判会全部误报，见 ADR-0034 |
| B35 | `CHECKED_PROPS` 只 28 个属性；`outline-offset` 11 处硬编码 vs 2 处 token；浮层边距 `32px` 8 文件 12 处 | `check-design-consistency.sh:238-250` | 本轮修（D3 登记 + 存量豁免；S3-7 收口 outline-offset） |
| B36 | `GATES_ALLOW_SKIP=1` 静默 `return 0`；「28 步全绿零 SKIP」DoD 在 SKIP 时实际不成立 | `gates.sh:482-485`；`m3e/acceptance.md:56`、`roadmap.md:76`/`:88` | 接受（`ok=gates-with-skips` 已让汇总行显式区分；证据头 `dirty/skipped` 可审计） |
| B37 | 已入库证据早于当前脚本（`v0.9.1/gates.txt` 记 39 条夹具，脚本现有 46 条） | 同左 | 接受（证据是历史快照，不重写） |
| B38 | 规则 4/8 值盲区：92 个 token 约 60+ 个值无人查（含 `--text-secondary` ≥4.5:1、`--border-control` ≥3:1、`--focus-outline`、`--dur-*`、尺度类） | `tokens.css` | 推 0.11.0（与 `--focus-outline` 值改一起做） |
| B40 | **帧预算（keydown→paint）无任何测量**，趋势记录也未实现 | spec §4.2 已统一为「目标线：记录趋势，不阻断」（v0.11.4 消歧）；全仓 `paint` / `PerformanceObserver` / `first-paint` / `element-timing` / `long-animation-frame` / `INP` 零命中。v0.11.0 加的 `assert p95 < 16` 拿输入延迟（keydown→rAF）冒充帧预算，已于 v0.11.3 移除 | 待 release 构建可测后补 keydown→paint 采样（双 rAF 或 `PerformanceObserver` paint 条目），按趋势记录 |
| B41 | **黄金样例 PDF 未随 `typst-template.typ` 的字体栈变更重生成** | 入库 `expected/fixture.pdf` 的 `/CreationDate` 是 2026-12-05、嵌入字体只有 NotoSansSC-Thin / NewCMMath / DejaVuSansMono（无 NotoSerifSC）；区间内唯一变化的黄金产物是 `fixture.docx`，字节数 46263 → 46263 不变。字体就位时黄金对拍必红、字体未就位时整体 SKIP | 字体就位后跑 `bash scripts/accept-m3-export.sh --update` + 人工复核入库 `fixture.pdf` / `fixture.pdf.txt` |
| B42 | 随包字体的**打包端到端未实测** | `bundledFonts.ts` 用 `resourceDir()` → 绝对路径 → `convertFileSrc`；`tauri.conf.json` 的 scope 改 `$RESOURCE/fonts/**`（tauri 在 `Scope::new` 里对每条 scope 调 `manager.path().parse()`，会展开 `$RESOURCE`）。机制本身读的是锁定版本 tauri 源码，但**打包 .app 里的实际加载未验证**（本机无法打包）；dev 下 `bundle.resources` 不生效，字体仍回退系统衬线 | 打包后实测 `asset://` 响应码 + `document.fonts` 实际加载；Windows 随 v1.1 |
| B43 | `check-doc-links.sh` 不覆盖**反引号内**的仓库路径 | 脚本先剥掉行内代码再匹配 `](target)`，反引号里的 `scripts/…` / `docs/…` 完全在检查面之外（v0.11.4 靠人工发现 `docs/m4` 验收清单引用 3 个不存在的文件） | **不直接加门禁**：规划文档合法引用未来产物（如 `docs/m4/evidence/v0.11.4/gates.txt`），一刀切「路径必须存在」会产假阳性。需先区分「验收清单（必须存在）」与「计划（可以不存在）」两类文档 |
| B44 | 规则 26 名不符实：对拍的是脚本基线而非 spec §3.5 | `check-design-consistency.sh` 的 `expected_fs` / `expected_dur` 是硬编码字典；失败信息已订正为「脚本基线=…」（v0.11.4），但判据本身未改 | 见 G5：真正的 §3.5 解析对拍 |
| B45 | `platforms.md:56` 承诺的「字体加载失败时在状态栏提示」零实现 | `bundledFonts.ts` 只 `console.warn`；`src/` 与 `crates/` 无任何字体回退的状态栏文案 | 需新增状态栏提示（用户可见能力面，属小版本） |
| B46 | M4 验收清单的三件交付物不存在 | `scripts/manual-acceptance-v0.11.0.mjs` / `docs/m4/results.md` / `docs/m4/evidence/v0.11.0/` 全部不存在；`docs/m4/README.md` §4 与 `plan.md` §4 已改为显式标注「未交付 / 未完成 / 进行中」（v0.11.4） | M4 验收前补齐 |
| B39 | `CHECKED_PROPS` 只 28 个属性的扩项范围 | `check-design-consistency.sh:238-250`；`outline-offset` 11 处硬编码、`width/height/max/min` 20+ 处字面量、浮层边距 `32px` 12 处 | 本轮只扩 **`outline-offset`**（有 `--focus-offset` token 可走，9 条存量已登记豁免，S3-7 收口）；`width/height/max/min` **推 0.11.0**——尺寸阶梯 token 尚不存在，现在加门禁只会产出 20+ 条无意义的具名豁免，判据等 M4 建尺寸阶梯后再立 |

## C 类 · 结构型（34 项，记台账不动）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| C1 | `App.tsx` 3328 行 / 53 `useState` / 49 `useCallback` / 25 `useEffect` / 14 项职责 | `src/App.tsx:141-238`、`:2748` | 推 M5 |
| C2 | 前端 9 个 >500 行文件 | `FileTree.tsx` 1320、`dialect.ts` 1274、`longformViews.ts` 1235、`ViewPane.tsx` 908、`blockIds.ts` 844、`DocEditor.tsx` 804、`tableGrid.ts` 747、`tableViews.ts` 706、`PropertiesPanel.tsx` 512 | 推 M5 |
| C3 | Rust 13 个 >500 行文件（`index.rs` 3808、`view.rs` 2592、`parser.rs` 2372、`commands.rs` 2305、`session.rs` 2183） | 同左 | 推 M5 |
| C4 | 层级方向无门禁（editor↔shell↔ipc 三条双向值依赖） | `longformViews.ts:29`、`ViewPane.tsx:16`、`exportAssets.ts:8`；`check-boundaries.sh:9-13` | 推 M5（先加门禁再拆） |
| C5 | 5 组命令分支零测试；`view.create` 的 v0.9.0 缺陷无回归测试 | `App.tsx:2398`/`:2374`/`:2409`/`:2455`/`:1092`/`:2461` | 推 M4 |
| C6 | 19 个模块零测试（含 `motion.ts`、`recentVaults.ts`、`BoardPane.tsx`、`usePropertiesPanel.ts`） | 见 `PLAN-v0.10.1-v0.10.2.md` 附录 C（已删，git tag `v0.10.1`） | 推 M4 |
| C7 | `SettingsPanel.test.tsx` 几何断言空转 | `SettingsPanel.test.tsx:47-53` | 推 M4 |
| C8 | `ViewPane` 列宽防抖落盘竞态无测试 | `ViewPane.tsx:188`、`:389` | 推 M4 |
| C9 | `Registry.plugins_enabled` 只写不读 | `properties.rs:708`（写 `:790`/`:988`） | 接受（ADR-0007/0011 的接缝，v1 后启用） |
| C10 | `Actor::Plugin` 零生产构造 | `model.rs:14` | 同上 |
| C11 | `CommandVisibility` 从不校验 | `commands.rs:570`、`ipc.rs:149-158` | 同上（S1 用它为分组依据，不改内核语义） |
| C12 | ~~`snapshot_from_entries` / `view_rows` 死函数~~ | `properties.rs:1126`、`index.rs:1788` | **部分修 + 部分订正**（v0.11.8）：`snapshot_from_entries` 确为死函数（0 处引用）已删；**`view_rows` 不是死函数**——`grep` 命中 15 处，多为 `view_rows_for` / `view_rows_cache` / `idx_documents_view_rows` 索引名与测试名，本条把它与 `snapshot_from_entries` 并列记为死函数是**过期事实**，已订正 |
| C13 | 10 个零引用 TS export | `icons.tsx:97/105/125/143/151/159/167/186`、`longformDecor.ts:199`、`longformViews.ts:546` | **已清**（v0.10.2 S3-13） |
| C14 | 4 个零引用 binding（`Actor` / `CommandRequest` / `IpcError` / `PropertyValue`） | `src/ipc/bindings/` | 接受（ts-rs 镜像，删除会与漂移门禁脱钩） |
| C15 | `CALLOUT_TYPES` 三份拷贝无对拍 | `editor/dialect.ts:134`、`parser.rs:897`、`m3_corpus.rs:27` | 推 0.11.0（加规则 24） |
| C16 | `COLUMN_MIN/MAX` 两侧各写 | `ViewPane.tsx:61-62`、`view_state.rs:19-20` | 推 0.11.0（加对拍） |
| C17 | Pandoc 版本 6 处硬编码；`export-pins.json` 未被真正对拍 | `export/mod.rs:28`/`:83`/`:93`、`tests/export_pipeline.rs:28`、`tests/m3_dod_report.rs:22` | 本轮修（D3 规则 9） |
| C18 | UI 文案重复（`先打开一篇文档` × 9、`先打开一个文件夹` × 3、3 种同义说法、`保存未完成` 4 变体） | 见 PLAN §2.5 | **已修**（v0.10.2 S1-9） |
| C19 | `StatusBar.tsx:55` 硬编码绕过 `indexErrorText()`，测试固化偏离 | `StatusBar.tsx:55`、`copy.ts:36-40`、`StatusBar.test.tsx` | **已修**（v0.10.2 S1-9） |
| C20 | 3 处注释与实现不符 | `breakpoints.ts:4-6`、`export/mod.rs:7`、`longformViews.ts:545` | **已修**（v0.10.2 S4） |
| C21 | `LEGACY_ALLOW` 15 条中 6 条挂账 4 个版本（5 份 `2px solid var(--danger)` + `.tab` + 页边注 + 嵌入块） | `check-design-consistency.sh:265-305` | **已收口**（v0.10.2 S3-12：抽 `--error-bar`；另 3 条复核后保留并更新理由） |
| C22 | `blockIds.ts:178` 已知缺口自 v0.4.1 挂账 6 个版本 | 同左 | 接受（铁律 6 的已知偏差，需独立里程碑） |
| C23 | 第三断点 `720px` 只在 CSS + 门禁，不在 `breakpoints.ts` | `SettingsPanel.module.css:345`、`check-design-consistency.sh:202` | 本轮修（D1：`720` 登记为「设置面板专属断点」并写进 `breakpoints.ts` 注释 + 规则 2 白名单说明） |
| C24 | 44 个脚本无自动化调用方；`accept-phase-bc.sh` 零执行点 | `scripts/` | 推 M4（版本收口时归档） |
| C25 | `dogfood/` 150 文件已跟踪，与验收语料耦合 | `.gitignore`、5 处脚本 | 接受 |
| C26 | `check-boundaries.sh` 只扫 `src/`（Rust 侧零网络无断言、`src-tauri/` 不在范围、R3 缺 `sendBeacon`/`EventSource`/`WebRTC`） | `check-boundaries.sh:165`、`:9-13` | **部分修**（v0.11.4）：新增 **R5** 断言 `crates/iris-core/src` 零网络客户端（铁律 2）；此前记的「已修（扫描面扩到 src/crates/src-tauri/.github）」在代码里从未存在。**仍待**：`src-tauri/` 与 `.github/` 不在范围（前者合法依赖 tauri 自带 reqwest，后者是 CI 配置——由依赖评审把关）；R3 仍缺 `sendBeacon` / `EventSource` / `WebRTC` |
| C28 | **窗口化假设等高行**：`ROW_PITCH = ROW_H + 1`（33px）写死在 `FileTree.tsx`，spacer 与键盘滚动都按它算；`--row-h` / `--sp-px` 任一改动即整体失配。v0.11.4 删掉的死规则 `.folder[data-depth="0"]:not(:first-child) { margin-top: var(--sp-1) }` 正是「一级文件夹间距」意图——它自 v0.11.2 起就是死的（每行被 `.rowWithGuides` 包裹，depth 0 行是 wrapper 的唯一子元素），150 张基线是在它死掉的状态下拍的 | 恢复间距须先让窗口化支持非等高行（按行实测高度累加），并重拍 150 张基线 |
| C27 | `check-evidence-writes.sh` 只扫 `scripts/` | `check-evidence-writes.sh:45` | 本轮修（D3：扫描面扩到 `src/`、`crates/`、`.github/`） |
| C29 | 表格列对齐（`:---` / `:---:` / `---:`）编辑器不解析也不渲染，导出（Pandoc）保留——两侧不一致 | `src/editor/tableGrid.ts`（只有 `isDelimiterRow`，无对齐解析）、`src/editor/tableViews.ts` | 不做（v0.11.20 用户裁定「其余缺口不补」，[ADR-0039](decisions.md)）；触发：用户开始用对齐列、或导出与编辑器不一致造成困惑时再评估 |
| C30 | 内核丢弃有序列表信息：`NodeValue::List` 的 `NodeList`（有序 / 无序、起始号、`.` / `)` 分隔符、松散 / 紧凑）整块不读，块模型无法区分列表类型（导出不受影响，Pandoc 读原文） | `crates/iris-core/src/parser.rs:888`（`NodeValue::List(_) => self.walk_children(node)`） | 不做（v0.11.20）；触发：需要按列表类型检索 / 视图筛选 / 由内核生成导出时 |
| C31 | 列表项块身份两侧口径不同：内核把 `ListItem` 当文本块且 `text` 含标记；编辑器 `TEXT_BLOCK_RE` 不含 `ListItem`，靠项内 `Paragraph`——是否造成块边界漂移未对拍 | `crates/iris-core/src/parser.rs:406-411`（`is_text_block` 含 `ListItem`）、`src/editor/blockIds.ts:41`、`:293`；`tests/corpus/block-id-transactions.json` 零列表用例 | 待对拍（不在 v0.11.20 范围）；触发：对拍发现块边界或 ID 落点不一致时按铁律 6 修 |
| C32 | 导出黄金样例不含列表，三件套对拍不覆盖列表 | `tests/golden/m3-export/fixture.md`（零列表行） | 不做（v0.11.20 导出零改动）；触发：导出过滤器改动列表相关逻辑时 |
| C33 | 表格源码内 Tab / Shift+Tab 无单元格导航（v0.11.20 起 Tab 在编辑区被缩进命令吞掉，表格内也不跳格） | `src/editor/tableViews.ts`、`src/shell/CellEditor.tsx`（无 Tab 处理） | 不做（v0.11.20 用户裁定）；触发：表格编辑效率成为高频抱怨时 |
| C34 | `[[wikilink]]` 读取识别与写回标准链接未实现；v0.11.21 只保证已闭合原文不被剥离 | `src/editor/linkCompletion.ts`；`crates/iris-core/src/parser.rs`（comrak wikilinks 未开）；`docs/roadmap.md` 1.x 迁移 | 推 1.x 迁移命令；触发：迁移器开工或用户要求立即读取/转换 |

## 门禁覆盖盲区（8 项零覆盖 + 缺口）

| # | 契约 | 现状 | 处置 |
|---|---|---|---|
| G0 | **spec §4.1 性能预算在 28 步发布门里零测量**（v0.11.7 新增）：`gates.sh --tier release --list` 的 28 步无任何 perf 项；`cargo test` 中 `scale_20k_docs_500mb_budget`、`search_2k_p95_budget`、全部 `view_query_*_p50_p95` 均 `#[ignore]`；`benches/m0` 的 `save_30k` / `save_id_2k` 两个 p95 断言因步骤是 `cargo bench --no-run` **从未在门禁里执行过**；GUI 三项最后入库证据是 v0.8.0（`profile=debug`、`prewarmed=yes`），v0.9.0–v0.11.6 共 11 个版本无 perf 证据，而 spec §4.1 写「每次发布记录全部预算数值」 | `scripts/gates.sh:503`（原 `cargo bench --no-run`）；`docs/m4/evidence/`（v0.9.0+ 无 perf 证据） | **部分清偿**（v0.11.7）：新增 `scripts/perf-headless.sh` 折进既有「基准可编译」步骤（步骤名与 28 步总数不变，`--self-test` 全过；实跑 exit 0、零 `^warning:` 行），真跑 bench + 2k `view_perf` 五项 + `search_2k_p95_budget`。**残余**：20k 三项与 GUI 三项仍不在门禁内（跑数分钟 / 需显示会话与辅助功能权限），保持为显式验收脚本；步骤名「基准可编译」不再字面准确（现在编译并执行） |
| G0b | **无 `limit` 视图形态零覆盖**（v0.11.7 新增）：spec §4.1 明写「`limit: 200` 与无 `limit` 两种形态分别记录」，但 `view_perf.rs` 全部视图都带 `limit: 200`；`view.rs::MAX_VIEW_ROWS`（5000）与 `session.rs:1562-1568` 的截断分支**没有任何测试触达** | `crates/iris-core/tests/view_perf.rs`、`crates/iris-core/src/session.rs:1554-1568` | **已修**（v0.11.7）：加 `view_query_no_limit_2k/20k_p50_p95`（2k → 2000 行 `truncated=false`；20k → 5000 行 `truncated=true`）。实测 20k 无 limit p95 54.0ms，是 `limit: 200` 形态（13.5ms）的 4 倍——暴露截断发生在投影**之后**的浪费 |
| G0c | **`view_query_backlinks_2k/20k_p50_p95` 是死代码**（v0.11.7 新增）：两个用例自 v0.5.0 起存在，`#[ignore]` reason 声称「由 `scripts/perf-views.sh` [--full] 显式运行」，但 `perf-views.sh` 与 `nightly.yml` 都不调用它们 | `crates/iris-core/tests/view_perf.rs:234` / `:260`；`scripts/perf-views.sh` | **已修**（v0.11.7）：已在 `perf-views.sh` 与 `perf-headless.sh` 接线。实测 2k cold 8.67ms / 20k cold 99.5ms（记录线 200ms） |
| G0d | **`perf-gui.sh` 的 `--no-prewarm` 是死代码**（v0.11.7 新增）：主 arg loop 对未知 flag 直接 `exit 2`，且循环末尾的 `shift` 已把 `"$@"` 清空，到解析 `PREWARM` 时什么都不剩 → 证据里的 `prewarmed=` 永远写 `yes`，`docs/m3/results.md:56` 记的「部分闭合」并不成立 | `scripts/perf-gui.sh`（原 `:21-42` / `:89-92`） | **已修**（v0.11.7）：`--no-prewarm` 纳入 arg loop |
| G0e | **nightly 规模门跑 debug 口径**（v0.11.7 新增）：`nightly.yml` 的 `scale_20k_docs_500mb_budget` 未加 `--release`，而 `search_2k_p95_budget`（同文件）与 `perf-views.sh` 都是 release；入库的 20k 建索引 93.5s 来自 release（`perf-search.sh`）——同一预算在门禁与证据里用两种口径 | `.github/workflows/nightly.yml:54-55` | **已修**（v0.11.7）：补 `--release` |
| G1 | 命令注册表 ↔ `docs/commands.md`（铁律 9） | 零检查；`commands.md:311` 自陈纯人工 | 本轮修（D3 规则 7） |
| G2 | 命令 title/description 文案质量 | 只断言非空（`commands.rs:1032`） | 本轮修（D3 规则 7 的术语黑名单） |
| G3 | 事件登记 ↔ `commands.md` | 零检查（`event.rs:38` 自陈漂移已发生） | 推 0.11.0（规则 25） |
| G4 | 平台承诺（铁律 7） | 只查过期措辞（规则 2） | 推 M4 |
| G5 | spec §3.5「界面尺度 / 字体栈 / 光标 / elevation / 装饰层 / CJK / 主题化 / 设置面板」 | 零检查（尺度值 44/32/30/38/120–230 无人查） | **部分清偿**（v0.11.4）：规则 26 只对拍**脚本硬编码的基线字典** ↔ tokens.css（字号六档 + 动效三档），**不是** spec §3.5 ↔ tokens.css——`spec_src` 只做整份 spec.md 的子串存在性检查。38 与 120–230 仍无断言。规则 27（随包字体族名 ↔ `--font-*` 栈）与规则 8b（setProperty ↔ CSS `var()` 消费者）是本轮新增的两条真对拍。真正的 §3.5 解析对拍仍待 |
| G6 | `.iris/` 写入面白名单（铁律 1） | 只有 E1 脚本验证「删 `.iris` → 重建 → hash 不变」 | 推 0.11.0 |
| G7 | spec §6 变更记录完整性 | 零检查 | 本轮修（D3 规则 8） |
| G8 | 导出依赖三处版本对拍 | 零检查（`mod.rs:7` 自称同源但读字面量） | 本轮修（D3 规则 9） |
| G9 | `mock-ipc.mjs` ↔ 注册表 | 零检查（3/7 条标题已不一致） | 本轮修（D3 规则 23） |
| G10 | 只跑 commit 层的路径（`docs/**`、6 个 `check-*.sh`、31 个 `accept-*.sh`、7 个 `perf-*.sh`）无行为验证 | `changed-tier.sh:30-52` | 接受（分层设计如此；改动风险由人工评审承担） |
| G11 | 自检夹具缺口（B32）与 `changed-tier.sh --self-test` 无人调用（B33） | 同左 | **已修**（v0.10.1 D3） |
| G12 | **commit 层有未声明的外部依赖，干净 runner 上必红**：`cargo clippy --locked --all-targets` 在 workspace 上会编译 `iris-app`，而 tauri-codegen 校验 `bundle.resources` 的 `../deps/fonts`——`deps/` 是 gitignore 的随包物，`ci.yml:82-88` 的 deps 缓存挂在 `if: behavior == 'true'` 且**在 commit 层之后**，所以任何 commit-only 变更（纯文档 / 纯脚本）在干净 runner 上都在这一步 exit 1。铁律 10 称 commit 层「纯机械、秒级、**不含任何可 SKIP 的步骤**」，实际有未声明的外部依赖。**实测**：`deps/` 不存在时报 `resource path ../deps/fonts doesn't exist` 后 build failed | `gates.sh` 的 `cargo clippy` 步、`src-tauri/tauri.conf.json` 的 `bundle.resources`、`ci.yml:82-88` | **已修**（v0.11.6）：commit 层收窄为 `cargo clippy -p iris-core --locked --all-targets`。收窄同时让 commit 层真正「秒级」（全 workspace clippy 要编译整个 Tauri 壳）。**残余（如实记录）**：`src-tauri`（`ipc.rs` / `main.rs` / `audit.rs` 三个薄胶水文件）的 clippy **lint** 不被任何层覆盖，只剩 behavior 层「Tauri 构建（debug --no-bundle）」的编译检查。不能新增 behavior 步骤补上——那会让 release 从 28 步变 29 步，破坏「28 步一步不动」的活断言。若将来要补：把 `cargo clippy -p iris-app` 折进既有「Tauri 构建」步骤（步骤名不变、步数不变），代价是该步骤的 `--strict` 零 warning 断言会同时覆盖 clippy 与 tauri build 两段输出 |
| G15 | **`FileTree` 的 `entries` prop 不能稳定化**（v0.11.16 新增，v0.11.17 定案）：把 `fileEntries.filter(...)` 包成 `useMemo` 后，侧栏某一行的背景色发生确定性偏移 `rgb(232,228,220)` → `rgb(212,208,201)`（像素数相同，各 7306），`19-hover-selected-view` 4/5 复现。**v0.11.17 追加的证据**：带 memo 时**同一轮连拍的两张截图自己就不一致**（1.011%，一条 510×64 的侧栏行带），不带 memo 时 4 次 × 3 视口全部逐字节相同；而 DOM、class、11 行的几何签名（top/height/背景/box-shadow/aria-selected）在两种配置下**逐字相同**，几何在 600ms 内完全不变——**差异在绘制/合成层，不在 React** | `src/App.tsx`（`entries` prop）、`src/shell/FileTree.tsx`、`scripts/visual-regression.mjs:467-478` | **已定：不做**。收益是省一次 `fileEntries.filter()`，而 v0.11.12 消掉逐击键重渲染之后 App 已很少重渲染；代价是一个未解释的侧栏重绘。**收益与代价不对等**。`memo(FileTree)` 与 FileTree 的 10 个 `useCallback` 一并搁置（它们必须配合 `entries` 稳定才有效）。**给后人**：别用 DOM 探针重做这个——`elementFromPoint` / 祖先链 / 伪元素 / 全树行签名 / 几何时序采样都试过，全部定位不到；要查得用 paint 事件级的工具。**在此之前不要给 `entries` 加 memo** |
| G13 | **M4 DoD「连续一周只使用 Iris」未达成**：`docs/m4/dogfood.md` 只有第 1 天（2026-12-10，即功能开发当天），「发现问题 / 改进点」两栏均为「无（待记录）」，汇总五维全为「待评」 | `docs/m4/dogfood.md`、`docs/roadmap.md:96` | 补齐 7 天真实使用日志；ADR-0036 / ADR-0037 的全部重估触发都以 dogfood 反馈为条件，M4 内无法验证 |
| G14 | ~~**perf 脚本无机器负载守卫，会产出假回归**~~ | `scripts/perf-views.sh`、`scripts/perf-gui.sh`、`scripts/perf-release-blackbox.sh`、`scripts/lib/evidence-out.sh` | **已修**（v0.11.15）：`evidence-out.sh` 加两个共享函数——`evidence_loadavg_line`（把 1/5/15 分钟负载写进证据头，**不拦任何东西**，读者能看出这次是否干净）与 `evidence_guard_machine_idle`（1 分钟负载超过核数一半时拒绝跑，`IRIS_ALLOW_BUSY=1` 显式接受，阈值可用 `IRIS_PERF_LOAD_MAX` 调整）；三条 perf 脚本全部接线。**此前记的「没改脚本，因为那会动发布门的命令」是错的**：门禁唯一调用的 perf 脚本是 `perf-headless.sh`（「基准可编译」步骤），这三条在 28 步里出现次数为 0，只在 `gates.sh` 注释里被提到。**残余（如实记录）**：负载信号有噪声（本机实测 20k 视图 p95 随起始负载单调上升：2.24 → 6.167ms、2.65 → 6.393ms、2.92 → 6.662ms，但区间重叠），硬阈值只能兜底明显饱和的情况；**能证伪「回归」的只有同一时刻的 A/B 对照**（v0.11.13 的 20k 视图比 v0.11.9 入库证据高 10–21%，但把 v0.11.10 的树切过来同刻重测数字一致——差值来自机器状态漂移，与负载无关，见 v0.11.13 result.md §6） |

## ADR 重估触发（37 个 ADR 的 46 条触发，逐条判定；ADR-0030 含两条，ADR-0034–0037 各三条）

> 判定：**未触发**（条件不成立）/ **已触发·已兑现**（条件成立且已有版本兑现）/ **已触发·未处置**（条件成立但未做）。

| ADR | 触发条件（摘要） | 判定 | 说明 |
|---|---|---|---|
| 0001 | 信创用户需求 + 有人愿承担 Linux 维护 | 未触发 | `platforms.md` 仍只承诺 macOS / Windows |
| 0002 | Typst 1.0 发布或破坏性升级；CJK/表格无法绕过 | 未触发 | typst 0.15.1（`export-pins.json`） |
| 0003 | 插件运行时落地、多窗口、共享 vault 竞态 | 未触发 | 插件运行时排 v1 后 |
| 0004 | 系统性 ID 错配且语料无法收敛 | 未触发 | 语料全绿 |
| 0005 | 必须支持符号链接别名；平台归一化改变 | 未触发 | |
| 0006 | Windows 发布前需 ACL 承诺；元数据丢失报告 | 未触发 | v1.1 前 |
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
| 0026 | v1.1 真机 8 向缩放/最大化异常 | 未触发 | v1.1 未开始 |
| 0027 | v0.7.0 发现 §3.1/§3.5 条款不可实现；M4 dogfood 暴露语法呈现问题 | 未触发 | |
| 0028 | M4 dogfood 暴露语法问题；v0.44 条款不可实现 | 未触发 | |
| 0029 | 需要「整篇文档级」章节编号开关；关闭态与 `{-}` 分歧 | 未触发 | 应用级开关已够 |
| 0030 | 高密度视图失去结构感；**字体随包受阻** | **已触发·已兑现** | ① 高密度视图：数据表格专属结构线已于 v0.11.0 开（spec §6 v0.48⑤ / ADR-0036）；② 字体随包：v0.11.0 已交付（`export-pins.json` 两款 + `bundle.resources`），v0.11.4 补齐屏内消费（规则 27）与运行时注册。**残余**见 B42（打包端到端未实测） |
| 0031 | 补丁被用来装小版本能力（判据被绕过）；`branch-` 前缀与 CI glob 冲突 | **已触发·已收口** | v0.9.1 曾未合入/未打 tag；2026-12-10 四个版本线性合入并打 tag（见 §0.1） |
| 0032 | 改用 PR 流程；CI 恢复视觉回归信号 | 未触发 | CI 仍不跑 release 层 |
| 0033 | 数据表格单开一类结构线 | 未触发 | 沿用 ADR-0030 的重估点 |
| 0034 | 规则 22 豁免清单两次版本内未下降；规则 7 术语黑名单误拦合法描述；**M4 完成设计语言修订后规则 22 白名单须随新 token 语义重写** | **已触发·已兑现**（第三条） | v0.11.0 的 ADR-0036 决定「规则 22 `HOVER_OK` 按底面重写」；前两条未触发 |
| 0035 | dogfood 反馈浅色读不出层级；**M4 保留 hover 提亮极性则规则 22 改按底面白名单**；**字体随包在 M4 受阻则回 ADR-0030 字体条款** | **已触发·已兑现**（后两条） | ② v0.11.0 改压暗极性 + 规则 22 按底面；③ v0.11.0 的 `eb1720b` 记过字体下载受阻，v0.11.1 经镜像取得，v0.11.4 补齐屏内消费。第①条未触发（dogfood 只有 1 天） |
| 0036 | dogfood 反馈压暗 hover 不够明显；第三层面在深色下失衡；数据表格列线在窄屏太密 | 未触发 | 三条全部以 dogfood 反馈为条件，而 `docs/m4/dogfood.md` 只有第 1 天且汇总五维全为「待评」——**本 ADR 的重估触发在 M4 内无法验证** |
| 0037 | dogfood 反馈删除需要撤销；⌘F 与 ⌘⇧F 语义分界混淆；视图空态引导入口不够醒目 | 未触发 | 同 ADR-0036：三条全部以 dogfood 反馈为条件，M4 内无法验证。**注**：`doc.delete` 的 ⌘K 入口已在 v0.11.4 归入 `PALETTE_HIDDEN_IDS`（面板给不出 path/expectedHash） |

## 已接受的债（不再追踪）

| 项 | 理由 |
|---|---|
| 4 个零引用 binding | ts-rs 完整镜像；删除会与「bindings 漂移」门禁脱钩 |
| `Actor::Plugin` / `plugins_enabled` / `CommandVisibility` 未消费 | ADR-0007 / ADR-0011 刻意冻结的插件接缝；`architecture.md:167`「立边界，不建运行时」 |
| `LEGACY_ALLOW` 剩余 9 条 | 语义必要（visually-hidden `-1px`、透明占位、虚线环、3px callout 色条等） |
| 已入库证据早于当前脚本（B37） | 证据是历史快照，按维护规则 8 不重写 |
| `m3e/results.md` / `m1a/results.md` 中的过期数字（B9 / B14） | 历史档案，不重写；改期事实记本台账 |
| `dogfood/` 已跟踪 | 被 5 处验收脚本强依赖，迁移需独立评估 |
| 只跑 commit 层的路径（G10） | 门禁分层是 ADR-0032 的设计取舍 |
| `blockIds.ts:178` 已知缺口（C22） | 铁律 6 的已知偏差，需独立里程碑 |

## v0.10.2 收口记录（2026-12-09）

- **纸面层 18 处 token 空操作全部修复**：6 处选中 → `--shell`（`.cm-selectionBackground` → `--selection`）、12 处 hover → `--shell`（`.secondary` 改走边框色）、4 处选中项 hover 零反馈（把 hover 规则移到选中规则之后）。
- **规则 22/16b/4b 的 PENDING_FIX 清单清零**（19 条全部命中过再删除；机制保留）。
- **焦点环**：9 处 `outline-offset: -2px` → `--focus-offset-inset`；筛选框补 `:focus-visible`；顶栏与面板 tab 指示线 `--ink` → `--text-secondary`。
- **LEGACY_ALLOW**：4 条 `2px solid var(--danger)` 收口为 `--error-bar`；`.tab` / 页边注 / 嵌入块 3 条复核后保留（理由已更新）；9 条 outline-offset 豁免删除。
- **命令面板**：6 条死入口隐藏、按命名空间分组、内部组折叠、`index.rebuild/verify` 加确认、`table.*` 上下文灰显、34 条文案去内核术语（PENDING_COPY 清零）。
- **能力面入口**：顶栏全文检索 / 导出按钮（**v0.11.19 撤销**：搜索并入统一搜索、导出移编辑区右缘悬浮列，[ADR-0038](decisions.md)）；视图落点选择弹窗；文件行修改时间（**v0.11.19 撤销**：日期列让位完整文件名，排序菜单不变，[ADR-0038](decisions.md)）；筛选框语法提示（v0.11.19 随行内筛选框撤销，语法并入统一搜索文档区）；状态栏去重复篇数。
- **动效**：toast 退场 `--ease-in`；光标闪烁 `--dur-caret` + `--ease-caret`（减少动态效果下常亮）。
- **注释失真**：`breakpoints.ts` / `export/mod.rs` / 两处 160ms 全部订正。
- **已完成**：60 张视觉基线重拍（`--update` → UPDATED=60）+ `--threshold 0` 复验 OK=60（证据 `docs/m3f/evidence/v0.10.2/visual-baseline.txt`）；PLAN §8.2 手工验收 15 项机械化为 16 条断言全部 PASS（`manual-acceptance.txt`）；`gates --tier release` 28 步 failed=0 skipped=0（`gates.txt` 入库）。
- **仍待**：`width/height` 尺寸阶梯（B39）与设计语言修订（ADR-0035）推 0.11.0。
