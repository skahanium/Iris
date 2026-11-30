# M1b S4 · FTS5 与搜索面板

> 所属：M1b · 依赖：S1 · 规模：M（4–5 天） · 状态：未开工
> 总纲：[plan.md](plan.md) · 契约：[spec §4.1](../spec.md) · 命令：[commands.md](../commands.md)

## 1. 目标

交付可用的全库搜索：SQLite FTS5 trigram 索引块文本与标题，⌘⇧F 浮层输入即时出结果，点击打开文档并定位块；2k/20k 首次结果满足预算。

## 2. 做与不做

### 做

- schema v5 FTS5 虚拟表：块文本 + 文档标题；保存/监听/重建增量维护。
- 查询构造：≥3 标量走 FTS5；1–2 标量 `LIKE` 回退并标注；特殊字符转义。
- 只读 IPC `search_full_text` + 公共命令 `search.fullText`。
- ⌘⇧F 浮层：输入、结果、键盘上下/Enter、空态/错误态；打开文档并定位块。
- E3 2k/20k 预算；E1 搜索/定位证据。

### 不做

- 不做属性查询/视图 DSL（M2）、正则搜索、替换、全库高亮。
- 不做搜索历史、保存查询、插件搜索。
- 不用外部搜索引擎或网络。

## 3. 前置条件

- S1 schema v4 的属性表与索引重建路径稳定；S4 在其上把 schema 升到 v5。
- S0 已定稿搜索返回形状、短查询口径与预算。
- 现有 ⌘P QuickOpen 的浮层/焦点语言可复用，不重写。

## 4. 施工步骤

### 4.1 FTS 索引

- `search_fts(doc_id UNINDEXED, title, body, tokenize='trigram')` 或等价结构；正文按块文本拼接，标题单独列。
- `index_file` 在同一事务中更新：先删旧行，再插入新行；坏文档清空 FTS 行但保留文档错误。
- 重建/损坏恢复：从 vault 重扫重建；不修改任何文件。
- 索引体积：只索引块文本 + 标题，不索引 frontmatter、Markdown 标记；记录 2k/20k 体积。

### 4.2 查询

- `search_full_text(query, limit=50)`：
  - 去首尾空白；空查询返回空；
  - ≥3 个 Unicode 标量：FTS5 `MATCH`，标题加权，bm25 排序；
  - 1–2 个标量：`LIKE '%q%'` 回退，结果标 `short_query=true`；
  - 特殊字符（`"` `*` `:` `-` 等）按字面处理，不让用户输入变成 FTS 语法。
- 返回：`path`、`title`、`address`（块地址，标题命中可为 null）、`snippet`（纯文本）、`ranges`（匹配区间）、`score`、`short_query`。
- 同一文档多块命中按块返回；同块去重；限制结果数，UI 显示“前 N 条”。

### 4.3 搜索面板

- ⌘⇧F 打开浮层；输入防抖 120–200ms；Esc 关闭；上下选择；Enter 打开。
- 结果行：标题 + 路径 + snippet，匹配区间用 `<mark>`（React 文本，不 innerHTML）。
- 点击/Enter：打开文档，使用 `address` 定位块；定位失败时打开文档并提示。
- 空态/无结果/索引不可用/短查询提示；窄屏不横向滚动。

### 4.4 性能

- E3：2k 与 20k vault 首次结果 <50ms（≥3 字符）；记录 P50/P95。
- 短查询单独记录，不冒充 FTS 达标。
- 20k 索引体积 <文本 ×3；超预算先裁字段，再考虑 tokenizer。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E3 | 2k/20k 查询预算；索引重建不写 vault；体积记录 |
| E1 | 真实应用 ⌘⇧F 搜索、结果打开、块定位；截图/marker |
| 正确性 | 中英混排、标题命中、代码块、特殊字符、1–3 字符 |
| 交互 | 键盘全流程、空态/错误/短查询提示、窄屏 |
| 测试 | Rust FTS/查询测试 + 前端组件/集成；`accept-m1b-search.sh` |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：trigram 对 1–2 字符中文无索引；20k 索引体积/查询变慢。
- **缓解**：短查询 LIKE 回退并标注；只索引块文本；预算破线时先限制结果数/裁标题列。
- **退出**：搜索面板可用且预算有证据；S5 可复用索引做改链。
