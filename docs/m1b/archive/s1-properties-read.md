# M1b S1 · 属性读取与类型注册表

> **归档说明（v0.3.1）**：本文是 M1b 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M1b · 依赖：S0 · 规模：M（3–4 天） · 状态：**S1 交付完成，待评审确认**
> 总纲：[plan.md](../plan.md) · 契约：[spec §2.5](../../spec.md) · 命令：[commands.md](../../commands.md)

## 1. 目标

把 frontmatter 从“被跳过的文本”变成可查询的结构：八类属性可读、类型注册表可加载、索引 schema v4 可重建；本步只读，不改任何 vault 文件。

## 2. 做与不做

### 做

- 新增内核属性模块，解析 YAML frontmatter 的严格子集与顶层键 span。
- 读取 vault 根 `iris.yaml` 的类型注册表；支持 `key: text` 与 `{type,label?,options?}`；未知键保留，malformed 告警。
- schema v4：`properties` 规范化表 + 索引；重建/增量维护；新键 ordinal 追加到末尾。
- 只读 IPC `properties_get` / `types_get`；TS 绑定。
- 八类值的归一化与坏数据隔离。

### 不做

- 不实现 `property.set`（S2）、属性面板（S3）。
- 不写 `iris.yaml`，不做注册表编辑 UI。
- 不做 FTS（S4）、rename（S5）。

## 3. 前置条件

- S0 的 spec/commands/ADR 与语料通过评审。
- 当前分支 `v0.3.0`，版本 0.3.0。
- 现有 `parser::split_frontmatter` 的定界行为不改；本步只在其上增加结构化读取。
- schema 版本不一致沿用“删库重建”，不写迁移脚本（索引可丢弃）。

## 4. 施工步骤

### 4.1 属性解析

- 新增 `properties` 模块（名称以实现为准）：
  - 输入：磁盘文本（已去 BOM、LF 归一）与 `body_offset`；
  - 输出：`{key: PropertyValue}`、每个顶层键的 span、frontmatter 错误；
  - 值类型：text / number / date / checkbox / select / multi_select / note_ref / note_refs；
  - `null` 视为“键存在但无值”，读取时归一为 `null`；删除语义在 S2。
- 严格子集：
  - 顶层 mapping；键为字符串；
  - 标量或字符串元素的列表（单层 flow/block）；
  - 锚点/别名/自定义 tag/多行块保留原文但标记 `unsupported`，S2 拒绝写回；
  - 坏 YAML 返回 `frontmatter_error`，不阻断正文索引（沿用 M1a 行为）。
- 顶层键 span 只记录字节范围，不依赖 YAML 库的序列化输出。

### 4.2 类型注册表

- 读取 `vault/iris.yaml`：
  - `dialect`、`types`、`plugins.enabled`；未知键保留在内存快照；
  - `types.<name>.properties.<key>` 为八类之一，或 `{type,label?,options?}`；select 必须有 `options`；
  - `label` 可选，缺失时 UI 回退键名；声明顺序记录到 `property_order`，供面板/视图展示；重复键/非法类型/缺失 options 产生扫描警告。
- malformed/缺失 `iris.yaml`：vault 仍打开；`types_get` 返回空注册表或错误状态；S2 的类型化写入禁用，面板提示配置 `iris.yaml`。
- 注册表变化：打开 vault 时读取；`iris.yaml` 变动经 watcher 重新加载（不写文件）；既有属性行不迁移，读取时按新注册表重新校验并标未知/非法。

### 4.3 schema v4 与索引

- `documents` 保持现状；新增：
  - `properties(doc_id, key, type, value_json, ordinal)`；
  - 需要的查询索引（按 doc、按 key）；
  - FTS 表留到 S4，避免 S1 一次改太多。
- `index_file` 解析 frontmatter 后写属性行；重建/增量同一路径。
- 坏 frontmatter：文档仍入库，属性为空 + `parse_error`/warning；不得让整库失败。
- 未知类型：属性行照常写入，`type` 标记未知；只读展示。

### 4.4 只读 IPC

- `properties_get(doc)` 固定返回：
  - `doc`、`type`（笔记 `type` 属性，可为 null）、`properties:[{key,type,value}]`、`warnings`；
  - 不含 `raw` 可选字段；原始 YAML 只在 S2 写回器内部使用。
  - 索引不可用返回 `INDEX_UNAVAILABLE`；坏 frontmatter 返回可展示错误。
- `types_get()` 返回注册表快照或错误；不依赖索引。
- 前端只在 `src/ipc/commands.ts` 封装；生成 TS 绑定。

### 4.5 测试

- 八类值各一条；注释/顺序读回；未知键；锚点/多行标记 unsupported。
- 坏 YAML、未闭合 frontmatter、CRLF、NFD 文件名。
- 2k 单文档属性读取只记录观测值，对照 16ms 目标线；不引用不存在的硬门槛；索引体积记录。
- 重建两次属性行一致；重建不修改 vault hash。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E2 | 八类解析、坏数据隔离、未知类型、malformed iris.yaml |
| 索引 | schema v4 重建/增量一致；vault 零写入 |
| IPC | `properties_get` / `types_get` 有 Rust/TS 绑定与错误码 |
| 性能 | 2k 单文档属性读取记录并对照 16ms 目标线；索引体积仍 <文本 ×3 |
| 门禁 | fmt/clippy/test、typecheck（如动前端）、check-version/boundaries |

## 6. 风险与退出

- **风险**：YAML 子集边界不清，S2 写回时才发现注释/锚点无法处理。
- **缓解**：S1 就把 span 与 `unsupported` 标记暴露到测试；S2 只消费已知安全结构。
- **退出**：只读 IPC 稳定，S2 可以在不重新解析 YAML 的前提下做单键写回。
