# v0.12.17 · 关窗健壮性热修（证据）

> v0.12.16 交付后的自查轮发现的三处，全部在 v0.12.16 新增的「退出时销毁空白文档」路径上。

## 1. 发现与修法

| # | 问题 | 影响 | 修法 |
|---|---|---|---|
| 1 | 退出销毁循环 `await` 在 `finally` 之前：读盘 / 删除的 IPC 一旦挂住，`close()` 永不执行 | **窗口关不掉**（v0.12.16 新引入的路径；既有脏文档路径同样形状，但那条只在脏时触发） | 销毁循环与 `DISCARD_BEFORE_QUIT_MS = 1500` 竞速，超时放行去关窗；剩余删除随进程退出自然中止（文件留着，下次启动仍可清理） |
| 2 | `finish()` 交出异步收尾后，外层 `finally` 立刻把 `closingRef` 复位 | 销毁进行中的二次关窗请求会重入（重复销毁 + 重复 `close()`；销毁本身幂等安全，影响小） | `handedOff` 标记：交出后不在外层复位，改由收尾结束（`finally`）复位，`close()` 真失败时用户仍能再次发起关窗 |
| 3 | `blankDoc.isDiscardable` 生产代码零调用方，只有测试用 | 死导出 + 规则出现第二处表述 | 删除；测试改用 `isUntitledPath && isBlankText` 组合（规则仍只由 `discardBlankDoc` 一处执行） |

## 2. 测试（此前关窗销毁路径零覆盖）

`src/__tests__/App.test.tsx` 新增 3 条：

1. **默认名空白标签被销毁后关窗**：建 `未命名.md` → 触发 `onCloseRequested` → `preventDefault` 被调用 → `doc.delete`（path 命中）→ `close()` 恰好 1 次。
2. **销毁读盘挂住也按时关窗**：`readDoc("未命名.md")` 永不 resolve → 仍 `close()` 恰好 1 次（`waitFor` 5s 内），且**没有**发出 `doc.delete`。
3. **无默认名标签且不脏 → 默认放行**：`preventDefault` / `saveBeforeClose` / `close` 均未被调用。

`src/shell/__tests__/blankDoc.test.ts` 12 条随死导出删除同步改写。

## 3. 门禁

- commit 层 18 步：`failed=0 skipped=0`。
- behavior 层 9 步：`failed=0 skipped=1`。
- release 层 28 步：见 [gates.txt](gates.txt)。
- 全量前端单测：`Test Files 88 passed | 2 skipped`，`Tests 970 passed | 3 skipped`。

## 4. 残余

- 超时放行后若删除未完成，文件会留在库里（下次启动时该标签已不在，但仍可被同一规则在下次关闭时清理——
  前提是用户再次打开它；否则它就是一个空文件，等同 v0.12.16 之前的状态，无数据损失）。
- B7 剩余义务（契约/门禁/债务与阶段验收）顺延到 v0.12.18，见 [roadmap](../../../roadmap.md) §1.3。
