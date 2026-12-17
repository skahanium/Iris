# v0.12.16 验收结论（M5.5 · B7 第一批：交互修补）

> 状态：**已完成**。
> 结论只引用证据文件与可复核事实，不手抄无法复现的数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| 块分隔 | 折叠为零高的块分隔行**不再被光标落入**：方向键 / 词级移动 / 指针定位跨过它；删除语义零改动 | [block-gap-caret.md](block-gap-caret.md)；`blockGap.test.ts` 18 条、`blockIds.test.ts` 36 条 |
| 空白文档 | 实质空白（磁盘仅 ASCII 空白）且文件名仍是自动生成默认名的文档，关闭标签即物理删除；退出时 best-effort | [blank-doc.md](blank-doc.md)；`blankDoc.test.ts` 12 条、`App.test.tsx` +3 |
| 契约 | spec §3.5「块分隔」补「光标不会停留在被折叠的分隔行上」；§3.2「文档标签」新增「关闭时销毁空白文档」；§6 登记（v0.50 行） | [ADR-0052](../../../decisions.md)；`check-doc-sync` / `check-doc-links` 通过 |
| 视觉 | 全量 154 张基线 0.000% 变化，未重拍 | [visual-before-after.md](visual-before-after.md) |
| 债务 | 新增 A74（文首 / 文末空行只能单向前推）、A75（手动创建的空 `未命名.md` 也会被销毁）、A76（门禁在 CPU 争用下两处时间敏感用例偶发失败） | [debt.md](../../../debt.md) |

## 语义变化（有意）

- **块分隔**：第一行末按 → 直接到下一块首、下一块首按 ← 回到上一块末；文首 / 文末到头时该方向键
  无操作（A74）。选区跨越、程序化定位、编辑后光标恰好落在空行上仍展开——契约与兜底不变。
  实现用**纯选择集事务守卫**而非 `EditorView.atomicRanges`：后者实测会把分隔边界的
  Backspace / Delete / 词删从 `A\nB` 变成 `AB`（破坏列表项 / 标题结构并绕过 ID 仲裁）。
- **空白文档**：关闭标签时可能删除文件（默认名 + 磁盘仅 ASCII 空白）。已改名、磁盘有内容、
  读盘或删除失败一律保留；无确认、无提示、不进回收站。

## 门禁

- commit 层 18 步：`failed=0 skipped=0`。
- behavior 层 9 步：`failed=0 skipped=1`（跳过项为可选的 GUI 性能步骤，见 gates.txt）。
- release 层 28 步：见 [gates.txt](gates.txt)。
- 性能：2k 搜索与 30k 解析 / IR 构建预算全绿（`search_2k_p95_budget`、`parse_and_ir_cost_on_30k_doc`）；
  守卫只对**纯选择集事务**生效且在 `tr.docChanged` 处早退，不进入输入路径。

## 已知残余

- A74 / A75 / A76（见上）。
- 真实应用是 WKWebView：用户截图里的**第二条竖线**在无头 Chrome 中只复现到「光标层滞后一帧」
  （旧坐标 + 新坐标同帧），原生 caret 是否同时可见未在无头环境证实——ADR-0052 已登记为重估触发。
