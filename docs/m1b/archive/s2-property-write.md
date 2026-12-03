# M1b S2 · property.set 写回

> **归档说明（v0.3.1）**：本文是 M1b 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M1b · 依赖：S1 · 规模：M（3–4 天） · 状态：**S2 交付完成，待评审确认**
> 总纲：[plan.md](../plan.md) · 契约：[spec §2.5](../../spec.md) · 命令：[commands.md](../../commands.md)

## 1. 目标

让一个属性可以安全地写回磁盘：只改被编辑的顶层键，保留注释、顺序、未知键与行尾；冲突、非法值和坏 frontmatter 都显式失败，不产生半截 YAML。

## 2. 做与不做

### 做

- 单键 span 写回器：替换/插入/删除一个顶层键。
- `property.set(doc, key, value, expectedHash)` 命令与参数校验。
- 按类型注册表校验八类值；未知类型/不支持结构拒绝。
- 写后更新索引与属性查询；返回新 hash。
- E2 与磁盘测试（注释/顺序/mode/mtime）。

### 不做

- 不做属性面板（S3）、批量编辑、frontmatter 源码编辑器。
- 不写 `iris.yaml` 注册表。
- 不做 rename/move（S5）。

## 3. 前置条件

- S1 的 `properties` 解析、span、`unsupported` 标记、`properties_get` 已稳定。
- S0 已定稿：`null` 删除键；空串/空列表保留为空值。
- `write_doc` 的 mode/mtime/预期 hash 语义沿用 v0.2.6。

## 4. 施工步骤

### 4.1 span 写回器

- 输入：原文本、frontmatter span、目标键 span、新值序列化、行尾。
- 规则：
  - 只改目标键的 value span（含 block list 时整段替换）；
  - 键不存在：在闭合 `---` 或 `...` 前插入 canonical `key: value`；
  - `null`：删除该键及其独占行，保留相邻注释位置；
  - 其他键、注释、空行、顺序按原字节保留；
  - CRLF/LF 按原文写回。
- 不支持：目标键是锚点/别名/多行块/自定义 tag；返回 `INVALID_FRONTMATTER`，不写盘。
- text 值含 `\n`/`\r` 拒绝 `INVALID_PROPERTY`；面板单行输入不产生多行 YAML。

### 4.2 值与类型校验

- 八类值到 YAML 的 canonical 形态（细则以 `tests/corpus/m1b-properties.json` 为黄金契约）：
  - text/date/select/note_ref：字符串；可能被读成数字/布尔/null/date 或含 `#`、前导空白等歧义时加双引号；
  - number：JSON number；
  - checkbox：boolean；
  - multi_select/note_refs：字符串列表（flow 形态 `[a, b]`）。
- 按 `iris.yaml` 类型注册表校验：
  - 属性必须在类型定义中；select 值必须在 options；
  - `type` 键豁免“已声明属性”检查，值必须是注册表类型；这是无类型笔记进入注册表的唯一入口；注册表为空/缺失时 `type` 写入同样拒绝并提示配置 `iris.yaml`；
  - note_ref 路径必须安全、NFC 归一、不带 `%` 编码；允许目标暂不存在；
  - 未知类型/未知属性/非法值返回 `INVALID_PROPERTY`。
- `expectedHash` 必填；冲突返回 `WRITE_CONFLICT`，不覆盖。

### 4.3 命令与索引

- `property.set` 走命令注册表；参数类型严格（非字符串/数组/数字/布尔/ null 按 spec 返回 `INVALID_PARAMS`）。
- 计算新全文，调用 `write_doc`（保留 mode/mtime/原子写）；写后：
  - 更新索引中的文档属性；
  - 返回 `{hash, key, value}`；
  - 不广播 `doc.changed`（自写过滤沿用现有语义）。
- 活动文档：若目标是当前活动文档，写前 `ensureSaved`，写后 `readDoc` → `attachDoc` 重挂缓冲与协调器 hash；CM6 撤销栈重置，面板用单步撤销提示补偿。非活动打开标签无缓冲，无需重挂。
- 失败路径：hash 冲突、只读、写失败、坏 frontmatter、unsupported 结构、含换行 text 都要有稳定错误码；失败时活动缓冲保持原样。

### 4.4 测试

- 注释/顺序/未知键在写回后逐字节保留（除目标值）。
- 八类值写入/读回；`null` 删除；空串/空列表。
- 锚点/多行目标键拒绝；坏 frontmatter 拒绝；`...` 闭合插入正确；text 含换行拒绝。
- 活动文档写后缓冲/hash 同步；不做时自动保存回滚属性（回归测试）。
- 外部修改导致 hash 冲突；只读目录失败；写失败不产生临时半文件。
- 写后 mode 0600 保持，mtime 前进。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E2 | 八类写回、注释/顺序保留、null 删除、冲突/非法值/只读 |
| 类型引导 | 无 `type` 笔记可写 `type`；非法类型值拒绝 |
| 活动缓冲 | 写活动文档后缓冲/hash 同步；自动保存不回滚 |
| 磁盘 | 失败时原文件 hash 不变；成功时只有目标键变化 |
| 命令 | `property.set` 参数/返回/错误码与 commands.md 一致 |
| 安全 | 不支持结构显式拒绝；无静默 YAML 重排 |
| 门禁 | fmt/clippy/test、check-version/boundaries |

## 6. 风险与退出

- **风险**：YAML 序列化细节（引号、缩进、列表）破坏原格式。
- **缓解**：只替换值 span，不用库输出整段 YAML；语料覆盖引号/中文/空值。
- **退出**：S3 可以直接调用 `property.set`，无需了解 YAML 细节。
