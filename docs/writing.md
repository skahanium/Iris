---
kind: contract
owner: skahanium
review_when: 写作规范或文档分类规则变更时
---

# 文档写作规范

本文回答：文档分几类、每篇头部写什么、正文怎么写。
本文不回答：有哪些文档、各自回答什么（见 [README.md](README.md)）；流程与版本纪律（见 [AGENTS.md](../AGENTS.md)）。

## 1. 三类文档

| 类别 | `kind` | 更新语义 | 规模控制 | 归属 |
|---|---|---|---|---|
| 契约类 | `contract` | 只能更正，禁止整篇否决；过期条款标「已作废，见 ADR-xxxx」并缩为一行 | 单篇 ≤600 行 | spec / architecture / platforms / commands / vision / glossary / design/README / AGENTS / README / 本文件 |
| 记录类 | `record` | 只增不改（历史不可篡改）；失效条目折叠为一行摘要 + 链接 | 定期压缩 | decisions / debt |
| 阶段类 | `transient` | 到期删除（不归档）；删除提交必须声明结论归宿 | 单篇 ≤300 行 | 里程碑计划、阶段目录 `docs/m*/` |

判断一篇文档属于哪类，只看一个问题：**它的内容会不会随时间失效？**
不会失效的契约条款是契约类；按时间追加、不可改写的事实是记录类；只服务于某个阶段的是阶段类。

## 2. 每篇文档的头部

标题之前写 YAML frontmatter，三个字段：

```
---
kind: contract | record | transient
owner: <负责人>
review_when: <触发条件，不是日期>
---
```

- `transient` 必须写 `review_when`，且条件满足后文档必须删除；D1 机械校验 frontmatter 齐备与 `kind` 合法，到期与否由维护者按 `review_when` 判定。
- 标题之后写两行导读：**本文回答** / **本文不回答**（指向去处）。「何时更新」只写在 frontmatter 的 `review_when` 里，不在正文重复。

## 3. 写作规范 8 条

1. 每节第一句给结论。读者只看首句就能判断要不要读下去。
2. 一句一事。超过 40 字必须拆句；不得在一句里同时给规则、例外和理由。
3. 主语明确，用主动语态：「阶段收口时删除该阶段文档」，不写「应当被删除」。
4. 术语只用 [glossary.md](glossary.md) 里的词。新词先进 glossary（一句话定义 + 一个例子），再使用。
5. 「必须 / 不得」只用于契约条款，且每条必须配一个反例（「以下情况算违反：…」）。说明用陈述句，建议用「应 / 宜」。
6. 交叉引用只给链接，不复述对方内容。
7. 契约类不写实现细节与历史叙述（「此前」「v0.xx 起」）；为什么这样选写进 [decisions.md](decisions.md)。
8. 表格只放短字段。需要解释的内容写成段落或列表。

## 4. 判据

- 阻断（`xtask doc-check`，规则编号 D1–D4）：
  - **D1 生命周期**：`docs/**/*.md` 必须有 frontmatter，`kind` 只允许三值，`owner` / `review_when` 非空。
  - **D2 ADR 完整性**：每条 ADR 有非空且无省略号的「决定」；状态只四种；`已被取代` 必须写 `取代：ADR-xxxx`；断号须在索引的「已删除」行声明。
  - **D3 悬空引用**：扫描面含 decisions.md 与 debt.md 自身；同一行写 `doc-check:ignore` 可显式豁免（只用于索引里声明已删除的编号）。
  - **D4 文档规模**：`contract` ≤600 行、`transient` ≤300 行。
- 报告（`xtask doc-report`，不阻断）：句长、历史叙述词、「必须」无反例、术语使用、跨篇重复数字。

报告里的项目不是门禁：先看趋势，口径稳定后再决定是否升级为阻断。
