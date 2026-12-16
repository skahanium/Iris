# v0.12.14 视觉变更记录（B6a 呈现正确性）

> 纪律：[ADR-0028](../../../decisions.md)「先查根因，不重拍掩盖」——本批每一类像素变化都
> 对应一条有意的呈现改动；**未受影响的状态一张未重拍**（对拍仍 OK 的 82 张保持原基线）。

## 触发改动的三类来源

| 来源 | 视觉变化 | 对应项 |
|---|---|---|
| A51 门控 | `[[知识图谱]]` / `[[强化学习基础]]` 等解析不出的链接由「假链接」（隐藏括号 + 染色）改为**原文呈现**；mock 新增的无定义引用 `[无定义][missing]` 同理 | A51 |
| A50 呈现 | mock 新增的 `<https://…>` / 裸 URL / 邮箱按链接呈现（`role=link` + `tabindex` + `cm-link-text` 染色）；未解析引用式图片 `![示意图][noref]` 呈现为 alt + 「引用定义缺失」占位 | A50 / A51 |
| C29 / A52 / 围栏渲染器 | S5 文档新增的列对齐表（左 / 中 / 右逐列 `text-align`）、表后紧跟的 `---`（按分割线隐藏标记，不再被当 Setext 下划线整行折叠）、`iris` 围栏折叠为一行摘要 | C29 / A52 / 围栏渲染器 |

## 重拍清单（对拍超阈值的 72 张 = 16 个状态 × 视口/主题）

- 默认文档 `文献/注意力机制.md` 的状态：`03-editor`、`04-editor-longform`、`05-panel-outline`、
  `06-panel-backlinks`、`07-panel-properties`、`14-panel-error`、`16-link-completion`、
  `17-hover-selected-doc`、`21-panel-render-error`、`27-export-form`、`28-export-progress`、
  `29-export-error`、`30-property-type-confirm`、`34-heading-numbering-on`、`35-sidebar-no-views`
  （wide / large / medium，light / dark）
- `文献/S5表格.md` 的状态：`26-s5-table-widget`（wide / large / medium，light / dark）

变化幅度：默认文档状态 0.20%–0.83%（`16-link-completion` 最大，因为补全面板与正文同时变化），
`26-s5-table-widget` 0.38%–0.48%。

## 保持原基线（未重拍）

`01-empty`、`02-vault`、`08-settings`、`09-palette`、`10-unified-search`、`11-unified-search-query`、
`11b-unified-search-anchor`、`12-view-table`、`13-view-board`、`15-narrow-panel-blocked`、
`19-hover-selected-view`、`20-toast`、`22-cell-editing`、`23-s4-longform-views`、`24-s4-footnotes-narrow`、
`25-s4-fn-preview`、`31-new-folder-dialog`、`32-relocate-dialog`、`33-source-mode`（源码模式一律原文，
A51 不改其像素）——对拍均 OK。

## 抽检

- `26-s5-table-widget.wide.png`：对齐表三列分别左 / 中 / 右对齐；表后 `---` 标记隐藏（与普通分割线一致）。
- `27-export-form.wide.png`（before/after 对照）：`[[知识图谱]]` 由假链接改为原文呈现，其余像素不变。
