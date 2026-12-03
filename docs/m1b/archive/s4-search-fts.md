# M1b S4 · FTS5 与搜索面板

> **归档说明（v0.3.1）**：本文是 M1b 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M1b · 依赖：S1 · 规模：M（4–5 天） · 状态：**S4 实现、E1 与 2k/20k 性能门禁通过，待评审确认**
> 总纲：[plan.md](../plan.md) · 契约：[spec §4.1](../../spec.md) · 命令：[commands.md](../../commands.md)

## 1. 目标

交付可用的全库搜索：SQLite FTS5 trigram 索引块正文，标题匹配走 documents；⌘⇧F 浮层输入即时出结果，点击打开文档并定位块；2k/20k 首次结果满足预算。

## 2. 做与不做

### 做

- schema v5 FTS5 external-content 块表：`search_fts(text)`，`content='blocks'`、`content_rowid='id'`、`tokenize='trigram'`、`detail=none`；rowid = `blocks.id`，正文不复制；标题走 `documents.title`，不重复进 FTS；保存/监听/重建增量维护。
- 查询构造：≥3 标量用 FTS5 trigram 索引的 `LIKE` 下推取候选（不转义通配符，避免关闭索引），SQL `instr` 复核字面；1–2 标量用 `LIKE` 扫描（转义通配符）回退并标注；空格/标点按字面。
- 只读 IPC `search_full_text` + 公共命令 `search.fullText`，共享同一实现；UI 用 IPC、插件用命令。
- ⌘⇧F 浮层：输入、结果、键盘上下/Enter、空态/错误态；打开文档并定位块。
- E3 2k/20k 预算；E1 搜索/定位证据；独立 `perf-search.sh --strict`。

### 不做

- 不做属性查询/视图 DSL（M2）、`tag:` 文件树过滤（S0 移 M2）、正则搜索、替换、全库高亮。
- 不做搜索历史、保存查询、插件搜索。
- 不用外部搜索引擎或网络。

## 3. 前置条件

- S1 schema v4 的属性表与索引重建路径稳定；S4 在其上把 schema 升到 v5。
- S0 已定稿搜索返回形状、短查询口径与预算。
- 现有 ⌘P QuickOpen 的浮层/焦点语言可复用，不重写。

## 4. 施工步骤

### 4.1 FTS 索引

- FTS 表一行一个块（仅 `text` 列，external-content 指向 `blocks`）；`detail=none` 不存位置，换取 20k 规模下可接受的索引体积；代价是不支持 phrase，查询改用 LIKE 下推 + `instr` 精确复核（避免 `ESCAPE` 关闭 trigram 索引）。
- 标题匹配用 `documents.title`（20k 行内 `LIKE`/NOCASE），不重复写入 FTS；结果与正文合并去重。
- `index_file` 在同一事务中更新：先删该文档旧块行，再插入新块行；坏文档清空 FTS 行但保留文档错误。
- 重建/损坏恢复：从 vault 重扫重建；不修改任何文件。
- 索引体积：只索引块正文，不索引 frontmatter、Markdown 标记、标题副本；记录 2k/20k 体积。

### 4.2 查询

- `search_full_text(query, limit=50)`：
  - 去首尾空白；空查询返回空；
  - ≥3 个 Unicode 标量：FTS5 trigram 索引上的 `LIKE` 下推（`%query%`，不转义 `%`/`_`）取候选，SQL `instr` 精确复核字面；标题单独匹配并置顶；正文在有限候选窗口内按命中密度排序；
  - 1–2 个标量：`LIKE` 扫描（转义通配符）回退，结果标 `short_query=true`；
  - 空格与标点按字面；不拼接 FTS 查询语法，无操作符注入。
- 固定返回：`{path, title, address: string|null, snippet: string, ranges: Array<{start,end}>, score: number, short_query: boolean}`；`ranges` 为 UTF-16 半开区间 `[start,end)`，相对 `snippet`。
- 同一文档多块命中按块返回；同块去重；限制结果数，UI 显示“前 N 条”。

### 4.3 搜索面板

- ⌘⇧F 打开浮层；输入防抖 120–200ms；Esc 关闭；上下选择；Enter 打开。
- 结果行：标题 + 路径 + snippet，匹配区间用 `<mark>`（React 文本，不 innerHTML）。
- 点击/Enter：打开文档，使用 `address` 定位块；定位失败时打开文档并提示。
- 空态/无结果/索引不可用/短查询提示；窄屏不横向滚动。

### 4.4 性能

- E3：≥3 字符在 2k 与 20k 首次结果 <50ms，记录 P50/P95。
- FTS 查询不调用 `bm25()`：`detail=none` 下 bm25 每次查询扫描整张 docsize 表，20k 实测 >200ms；改为有限候选窗口内按命中密度排序（标题仍置顶）。
- 1–2 字符：2k <100ms 硬门槛；20k 只记录，不判缺陷；结果标 `short_query`。
- 20k 索引体积 <文本 ×3；external-content 只存块正文，稀疏块 ID 用部分索引（不跑 FTS `optimize`：合并段会先写新段，文件高水位反而破线）。
- `perf-search.sh --strict` 独立断言上述数值；不混入 GUI strict。
- 2026-12-01 release 实测：2k P95 长查询 0.74ms / 短查询 0.64ms / 多段 0.97ms；20k P95 长查询 2.80ms / 多段 2.91ms；20k 短查询 872ms（仅记录）；索引 1.39GB / 文本 516MB = 2.70×。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E3 | ≥3 字符 2k/20k <50ms；1–2 字符 2k <100ms、20k 记录；索引重建不写 vault；体积记录 |
| E1 | 真实应用 ⌘⇧F 搜索、多段查询、结果打开、块定位；截图/marker |
| 正确性 | 中英混排、标题命中、代码块、特殊字符、1–3 字符 |
| 交互 | 键盘全流程、空态/错误/短查询提示、窄屏 |
| 测试 | Rust FTS/查询测试 + 前端组件/集成；`accept-m1b-search.sh` |
| 证据 | `docs/m1b/evidence/v0.3.0/`：search markers/截图、`m1b-search-perf.txt`（2k + `--full` 20k） |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：trigram 对 1–2 字符中文无索引；20k 块数/索引体积大，宽泛词命中集可达数百万块。
- **缓解**：短查询 LIKE 扫描并标注；external-content `detail=none` 只索引块正文；稀疏块 ID 部分索引；查询取有限候选窗口，避免全命中集排序。
- **退出**：搜索面板可用且预算有证据；S5 不依赖 FTS，改链用 links 表与路径身份。
