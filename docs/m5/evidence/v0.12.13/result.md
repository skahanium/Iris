# v0.12.13 验收结论（M5.5 B5 复核修补）

> 状态：**已完成**。版本与 tag 状态以 [roadmap §1.3](../../../roadmap.md) 为准。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 起因

v0.12.12（B5）合入并打 tag 后，按 [plan.md](../../plan.md) 的 B5 验收项逐条自查：对照每个子项的
diff、逐个 `attachDoc`/`setEditorText` 调用点、复核 result.md 的每条断言与证据文件。自查发现
**两处 B5 自己引入的回归**、一处门禁可绕过、两处证据/测量缺口；按版本纪律（`src/**` 改动必须
走版本分支）新开本补丁版本，B6/B7 顺延到 v0.12.14/v0.12.15。

## 修补

### 1. 成功轮复位 `preserveRaw`（B5-D 回归）

- 症状：同一文档内「索引瞬时失败 → 下一次刷新成功」后，`preserveRaw` 一直是 `true`——链接、
  frontmatter、页边注全部按原文渲染，直到切档才恢复。旧实现在 `linksForSource` 成功后立刻
  `setPreserveRaw(false)`；调度器重构后 `onApply` 漏了这一步。
- 修补：`src/App.tsx` 的 `onApply` 首行 `setPreserveRaw(false)`（值相同时 React 自动 bail out，
  不产生额外渲染）。
- 回归用例：`src/__tests__/App.test.tsx`「B5 复核 · preserveRaw 在成功轮复位」——`linksForSource`
  全部 reject → 断言 facet 为 `true` → 改回 resolve 并发 `links.changed` → 断言 facet 回到
  `false`。**先红后绿**：未修补时断言 `expected true to be false`。

### 2. 缓冲已等于权威文本时不重放整块事务（B5-E 回归）

- 症状：`docRevision` 令牌本是为「prop 等值但缓冲被改脏」（A69）准备的，但换文 effect 只看
  `text !== lastEmitted || revision 变了` 就整块 `dispatch`。等值重载且缓冲干净时也会重放：
  撤销栈被 `historyComp.reconfigure(history())` 清掉、光标被甩走、多发一次选区通知（大纲高亮
  跟着跳）。
- 修补：`src/editor/DocEditor.tsx` 在替换前比较 `view.state.doc.toString() !== text`——一致则
  只更新 `appliedRevisionRef`/`lastEmitted`，不 dispatch。A69 的保证不变（缓冲脏 ⇒ 内容不同 ⇒
  仍替换）；文档切换由父层 `key` 重建，不依赖这里的撤销栈重置。
- 回归用例：`src/editor/__tests__/DocEditor.test.tsx`「缓冲已等于权威文本 + docRevision 递增：
  不重放事务（撤销栈与光标保持）」。**先红后绿**：未修补时 `expected +0 to be 2`（光标被重置）。

### 3. 两条新增 exhaustive-deps 警告（B5-B 遗留）

`src/App.tsx` 新增的两个 FileTree 回调补上稳定依赖（`docSession.ref` / `setToast`），`pnpm lint`
回到 45 warning——与 B5 之前的基线一致（用 `git show aeb2bb1:src/App.tsx` 临时文件实测 45）。
稳定引用进 deps 不影响 `memo(FileTree)` 命中。

### 4. R8 收紧为命令名字面量（门禁可绕过）

原 R8 只匹配「`invoke` 与命令名在同一行」：`const cmd = "test_marker"; invoke(cmd)` 与跨行
`invoke(\n "test_config")` 都能绕过（只影响 `src/ipc/**`——R1 已禁止该目录外直接 `invoke`）。
改为按**命令名字面量**判定，自检补两枚反例夹具（别名、跨行），正例保持放行。生产 src 里这两个
名字目前只出现在 `ipc/testHooks.ts`。

### 5. 证据与测量补记

- `ipc-counts` 的 before 臂改标 `before_model` 并在 [v0.12.12 result](../v0.12.12/result.md) 订正
  口径：它是「每次触发各起一条独立管线」的**等价模型**，不是旧代码的实测读数
  （[ipc-counts.txt](ipc-counts.txt)）。
- 导出进度条 `width`→`scaleX` 的几何差实测入档：[progress-geometry.txt](progress-geometry.txt)。
  视觉状态 `28-export-progress` 的 `pct` 恒为 0，154 张门禁覆盖不到中间值；单独实测 40%/85%
  分别为 24/16 个设备像素（3px 高的圆角被横向压扁），不到画面的 0.001%，低于 0.1% 阈值——保留
  transform，判定可接受。

### 6. G23 记账（与 B5 无关）

`src/editor/__tests__/blockIds.test.ts:131` 用墙钟断言（800 块文档单次仲裁 `<100ms`）：三路并发
跑整套时 9/9 次失败（204–271ms），见 [blockids-load-flake.txt](blockids-load-flake.txt)。本批只
记账（[debt.md G23](../../../debt.md)），不改测试——它不属于 B5 范围，且改成计数断言需要单独
设计口径。

## 验证

- 两条新回归用例先红后绿（失败断言见上）；`pnpm test` 全量、`pnpm typecheck`、`pnpm lint`
  （0 error；45 warning 与 B5 前基线一致）。
- `bash scripts/check-boundaries.sh --self-test`（含新增别名/跨行夹具）与实跑均通过。
- 门禁：[gates-commit.txt](gates-commit.txt) 18 步 · [gates-behavior.txt](gates-behavior.txt) 9 步 ·
  [gates.txt](gates.txt) 28 步（含 154 张视觉回归）。
- 未跑 `perf-gui`：本批改动不触输入/渲染热路径（成功轮多一次 `setState`、换文少一次事务），
  按 plan 的「验收证据按改动风险取用」不重复采集；v0.12.12 的帧基线仍是当前有效证据。

## 闭合与残余

- **闭合**：v0.12.12 的两处自引入回归（`preserveRaw` 复位、多余整块事务）、R8 别名/跨行绕过、
  B5-B 遗留的两条 lint 警告、scaleX 几何差的测量缺口、`ipc-counts` 口径。
- **残余**：G23（`blockIds` 墙钟断言）转 v0.12.15 / B7；B6 顺延到 v0.12.14。
