# M1b S0 · 契约与语料

> **归档说明（v0.3.1）**：本文是 M1b 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M1b · 依赖：M1a v0.2.6 · 规模：S（2–3 天） · 状态：**S0 交付完成，待评审确认**
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md) · 命令：[commands.md](../../commands.md)
> 设计依据：[设计屏 5](../../design/mockups/5-properties.html)、[design README](../../design/README.md)

## 1. 目标

在写任何 M1b 功能代码前，把属性、搜索、改链的契约、命令参数、ADR、语料和属性面板设计冻结。S0 结束时，S1–S5 可以只按文档施工，不再临时决定数据语义。

## 2. 做与不做

### 做

- spec 升 v0.23：§2.4 改链语义、§2.5 属性/label/frontmatter 写回边界、§3.1 活动缓冲自写、§3.2 `tag:` 移 M2、§4.1 FTS/短查询、§4.2 属性读取目标线、§6 变更记录。
- commands 冻结：`property.set`、`doc.rename`、`doc.move`、`links.rewrite`、`search.fullText`；补只读 IPC `properties_get`、`types_get`、`search_full_text`。
- ADR：类型注册表身份/迁移（含 label）、FTS5 与文件真相一致性、插件 caller/capability 契约（ADR-0011 细化 ADR-0007）。
- 语料：frontmatter、八类属性、rename、搜索；golden JSON 与解析测试先入库。
- 设计屏 5 评审：tab 顺序、字段密度、类型控件、label、添加/删除字段、rating 数值输入、空值/非法值、窄屏右栏收起。

### 不做

- 不写 `metadata`/FTS/rename 实现；不改前端面板。
- 不做 `iris.yaml` 编辑 UI、视图 DSL、导出。
- 不实现插件运行时或 caller/capability 代码。

## 3. 施工步骤

### 3.1 spec

- §2.4：rename/move 后链接如何重写；部分失败如何报告；同文档 `#^id` 是否不动；`doc.rename`/`doc.move` 成功 + `partial` 返回。
- §2.5：frontmatter 严格子集、八类属性、`label`、`null` 删除键、空值/换行语义、坏 YAML/未知类型、`type` 引导写、`iris.yaml` 只读边界、`---`/`...` 闭合。
- §3.1：活动文档自写必须 `ensureSaved → 写 → readDoc/attachDoc`；CM6 撤销栈取舍；被改链波及的活动文档同样处理。
- §3.2：`tag:` 从 M1b 移到 M2；M1b 只交付文件名 `all:` 与 ⌘⇧F 全文搜索。
- §4.1：FTS 块行范围、标题走 documents、≥3 字符 2k/20k <50ms、1–2 字符 2k <100ms/20k 记录、索引体积。
- §4.2：单文档属性读取 P95 <16ms 目标线（不升硬门槛）。
- §6：登记 v0.23；与 M1a v0.22 的差异逐条可追溯。

### 3.2 commands 与只读 IPC

- `property.set(doc, key, value, expectedHash)`：值类型、返回 `{hash, key, value}`、错误码；`type` 键特殊规则。
- `doc.rename(path, newName)` / `doc.move(path, newFolder)`：名称/目录校验、冲突、返回 `{path, partial, rewritten, failed}`。
- `links.rewrite(oldPath, newPath)`：内部命令，返回 `rewritten/failed` 或 `PARTIAL_REWRITE`；幂等。
- `search.fullText(query, limit?)`：公共命令；只读 IPC `search_full_text` 同语义；UI 用 IPC、插件用命令，共享实现。
- `properties_get(doc)` 固定返回 `{doc,type,properties:[{key,type,value}],warnings}`；`types_get()` 返回注册表快照或错误；不注册为命令。
- 事件：沿用 `doc.changed` / `docs.changed` / `links.changed`；如需 `properties.changed` 先在 spec 说明，不临时加。

### 3.3 ADR

- ADR-0009：类型注册表身份与迁移；属性定义支持 `label`、`types` 只读、未知键保留、malformed 降级。
- ADR-0010：FTS5 与文件真相；块行存储/contentless 形态、标题走 documents、索引可丢弃、短查询回退。
- ADR-0011：插件 caller/capability 契约冻结；明确是 ADR-0007 的细化，M1b 只记录，不实现。

### 3.4 语料

- `crates/iris-core/tests/fixtures/frontmatter/`：注释、顺序、未知键、锚点、多行、坏闭合、CRLF；八类值各一份。
- `crates/iris-core/tests/fixtures/rename/`：同目录、跨目录、相对路径、同文档块引用、`#`/`%` 文件名、大小写/NFC 冲突。
- `crates/iris-core/tests/fixtures/search/`：中英混排、标题命中、代码块、1–3 字符查询。
- `tests/corpus/` 增加 M1b golden JSON；解析器/索引器共享同一语料，防止 Rust 与编辑器语义漂移。

### 3.5 设计屏 5

- 评审 tab 顺序 `大纲/反链/属性`、字段行高、label/键名层级、类型控件、添加/删除字段、rating 数值输入、空值、非法值、≤880px 右栏收起。
- 明确属性面板是右侧栏 tab，不新增独立窗口；M1b 不做右栏堆叠。
- 评审记录回写 [design/README.md](../../design/README.md)；不在 S0 写组件。

## 4. 验收

| 项 | 通过条件 |
|---|---|
| spec | v0.23 评审通过，§6 有登记 |
| commands | 五个命令 + 三个只读 IPC 参数/返回/错误冻结 |
| ADR | 0009–0011 接受或明确否决 |
| 语料 | 文件入库，Rust 解析测试可读；golden 可执行 |
| 设计 | 屏 5 评审记录与实现边界明确 |
| 门禁 | `check-version.sh 0.3.0`、`check-boundaries.sh`、`git diff --check` |

S0 不产生 E1 证据；它产生的是后续步骤的契约与测试输入。

## 5. 风险与退出

- **风险**：契约写得太细导致 S1 无法落地；或语料只覆盖 happy path。
- **缓解**：每条契约至少配一条反例；语料先于实现；发现矛盾先改 spec 再写代码。
- **退出**：上述验收全过；S1 可以只依赖文档和语料开工。
