# M2 S3 · 只读薄表格

> **归档说明（v0.4.0）**：本文是 M2 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M2 · 依赖：S2 · 规模：M（3–4 天，roadmap 第一步） · 状态：**完成（2026-12-03）**；窗口级 E1 通过（真实键鼠/截图/.iris/重启/窄屏）
> 总纲：[plan.md](../plan.md) · 设计：视图屏（S0 评审产出）、[design README](../../design/README.md)

## 1. 目标

打开 `type: view` 笔记即见薄表格：列 = `columns`，行 = 笔记；列宽记忆、排序为视图本地状态；空态/错态/窄屏齐全。只读——单元格编辑与行创建在 S5。

## 2. 做与不做

### 做

- 视图笔记渲染为表格（说明文字仍可见：视图=笔记）；行点击跳转笔记。
- 列宽拖拽 + 记忆（`.iris` 本地状态）；表头排序（本地状态，不改文件）。
- 空态/查询错态/索引不可用态；≤880px 窄屏（横向滚动/列收缩按 S0 评审）；键盘可达。
- E1：真实应用打开文献库视图、排序/列宽生效、截图 + `.iris`/vault 证据。

### 不做

- 不做单元格编辑、行创建（S5）；不做看板（S5）；不做 `group`（S5）。
- 不做 DSL 编辑 UI（`iris` 块源码仍可手写）；不做导出（M3）。
- 不重写属性面板/反链面板。

## 3. 前置条件

- S2 只读 IPC（`views_list`/`view_query`）与查询形状稳定。
- S0 视图屏设计基线（行高/列宽/排序指示/空态）已回写 design README。
- `.iris` 本地状态写入通道（S0 ADR-0014 定形态）可用。

## 4. 施工步骤

### 4.1 渲染

- `type: view` 文档在文档区渲染表格（占位方案按 S0 设计结论：编辑器上方/替换正文区/独立视图层）。
- 列头 = `columns`（label 来自注册表/键名规则复用）；行 = 查询行；行点击 `path` 跳转（复用既有导航）。
- 说明文字（`iris` 块外正文）按设计结论呈现（折叠/底部）。

### 4.2 列宽与排序

- 列宽拖拽 + 记忆（键 = 视图路径 + 列名）；排序点击表头切换 asc/desc/无，写本地状态（不改文件 `sort` 子句）。
- 文件 `sort` 子句 = 初始排序；本地排序覆盖显示（S0 评审定优先级展示）。

### 4.3 状态与交互

- 空态（零行）、查询错误（顶部就地显示，不影响其他视图）、索引不可用、加载态。
- 键盘：表头/单元格焦点顺序、Enter 跳转、Esc 取消排序拖拽；`aria-label`。
- 视觉：「砚」token；行高/密度按 S0 基线；不引入组件库皮肤。

### 4.4 测试

- 组件测试：渲染/空态/错态/列宽/排序/跳转。
- App 集成：打开视图 → 排序 → 本地状态持久（`.iris`）→ 重启保持。
- E1 脚本 `accept-m2-table.sh`；证据 `docs/m2/evidence/v0.4.0/`。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E1 | 真实应用打开文献库视图、排序/列宽生效；截图 + `.iris`/vault 证据 |
| 本地状态 | 列宽/排序持久且 `.iris` 删除可重建；vault 零写入 |
| 状态 | 空态/错态/索引不可用可见；查询错误不影响其他视图 |
| 键盘/窄屏 | 焦点可达、Enter 跳转；≤880px 按基线降级 |
| 测试 | 组件 + App 集成；`accept-m2-table.sh` |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：表格视觉与设计基线偏差；列多/行多时拥挤。
- **缓解**：S3 只消费 S0 评审结论；列多时列宽记忆 + 横向滚动（基线定）。
- **退出**：只读表格可用，S5 在其上加编辑/看板不改查询形状。

## 7. 实施记录（2026-12-03）

**代码**

- `crates/iris-core/src/view_state.rs`：`.iris/view_state.json` 读写/合并；schema v1、列宽 60–800 钳制；缺失/坏 JSON/版本不符回默认；`.iris` 或状态文件为符号链接时拒绝写/不读；临时文件 + rename 原子写；单测覆盖合并/清除排序/坏文件/非法路径/符号链接。
- `crates/iris-core/src/commands.rs` + `session.rs`：内部命令 `view.state`（`viewPath/columns?/sort?/clearSort?`）与只读 `view_state_get`；列宽按列合并，`clearSort` 回到文件 `sort` 顺序；vault 文档零写入。
- `src-tauri` + `src/ipc/commands.ts`：`view_state_get` 命令、TS 封装 `viewStateGet`/`setViewState`、`ViewStateStore/ViewLocalState/ViewSort/SortDir` 绑定。
- `src/shell/viewNote.ts`：视图笔记展示解析（frontmatter/iris 摘要/说明文字/文件 sort）与稳定本地排序比较器。
- `src/shell/ViewPane.tsx` + `.module.css`：视图=笔记的表格页；列 = `columns`、行 = 查询行；注册表 label（缺失回退键名）；数值列右对齐；行高 32px；行点击/Enter 跳转；表头排序三态（asc → desc → 文件顺序）；列宽拖拽 + 键盘 ←/→ + Home 重置 + Esc 取消；空态/查询错态/IPC 错态/截断/看板 S3 降级提示；≤880px 表格横向滚动；`iris` 查询摘要折叠可展开；说明文字在表格下方；「编辑源码」复用文档编辑器（保存后返回表格）。
- `src/App.tsx`：`views_list` 识别 `type: view`；`index.ready`/`doc.changed`/`docs.changed`/`links.changed` 刷新清单并触发重查；行跳转复用 `selectDoc`。

**设计裁定**

- 数值列（全列非空值均为 number）右对齐；数组 `、` 连接、布尔「是/否」、空值「—」。
- 看板视图在 S3 以表格降级并显示 S5 提示；不做卡片/分组。
- 行级类型错误保留行，首列 `⚠` 标记并带 `aria-label`。
- 视图笔记可「编辑源码」：复用 CM6 文档编辑器，返回表格前 `ensureSaved`；不改变“视图=笔记”的真相层。

**测试与证据**

- Rust：`cargo test --workspace` 全绿；`view_state` 8 项 + `view.state` 命令往返/校验 + IPC filter。
- 前端：`viewNote.test.ts` 7 项、`ViewPane.test.tsx` 11 项、App 集成（打开视图→表格→编辑源码→返回→行跳转）。
- E1：`scripts/accept-m2-table.sh` 在解锁 Aqua 中执行：初始 `rating desc` 文件排序 → 表头点击到本地 `rating asc → desc`；真实拖拽标题列宽 220→300；`.iris/view_state.json` 写入 `title:300` + `rating/desc`；重启后保持；800×560 横向滚动 `558/1014`；行点击打开 `lit-000.md`；vault sha256 不变。证据 `docs/m2/evidence/v0.4.0/m2-table-*`（含 `m2-table-view.png` 初始、`m2-table-sorted.png` 排序+列宽后、`m2-table-narrow.png` 窄屏）。
- 门禁：fmt/clippy/test、typecheck/lint/test/build、check-version/boundaries、diff check 全过。

## 8. 自检修复（2026-12-03 · spec v0.29）

- **`collapse.query` 入 schema**：补 S0 三处承诺「折叠落 `.iris`」但格式漏字段的契约漏洞。`view.state`/`view_state_get` 增 `collapse`；ViewPane 查询摘要 `<details>` 折叠态持久化（默认折叠，屏 7 基线）。
- **非法列名报错**：`update_store` 对非法列名返回 `INVALID_PARAMS`（不再静默过滤，对齐 commands 冻结）；读盘路径仍清理坏键/钳制宽度。字段名校验放宽为 Unicode（与 DSL 同宽）。
- **警告展示**：ViewPane 渲染 `result.warnings`（状态提示），与 `errors`（alert）分离；未知布局等警告保留表格。
- **`.iris` 整目录删除可重建**：补 `deleted_iris_dir_rebuilds_from_default` 单测（含 vault 文档零变化断言）。
- **读盘清理测试**：`read_store_sanitizes_bad_keys_and_clamps_widths` 覆盖坏键丢弃/越界钳制/缺 collapse 回默认。
- **flaky 修复**：`fuzzy.test.ts` 2k 评分改预热 + 5 次取最小值；`audit_records_write_actor_hash` 读审计前 `drop(guard)` 触发 non_blocking flush，消除竞态。
