# v0.12.12 验收结论（M5.5 B5 前端渲染/IPC/第二真相 + GPU 卫生）

> 状态：**已完成**。版本与 tag 状态以 [roadmap §1.3](../../../roadmap.md) 为准。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 本批完成

### 1. A · 大纲光标偏移下沉（`currentOffset`）

- `currentOffset` 从 App state 移除，改为 `src/shell/outlineOffset.ts` 的极小 store（按 App 实例 `createOutlineOffsetStore`）：App 的 `handleSelectionChange` 只在「右栏打开且在大纲 tab」时写 offset，其它情况写 `null`（值相同不通知）；`BacklinksPanel` 用 `useSyncExternalStore` 自己订阅。
- 面板打开 / 切回大纲 tab 时用当前选区初始化；切文档重置。测试：`src/shell/__tests__/outlineOffset.test.ts`、`BacklinksPanel.test.tsx` 适配；`src/__tests__/App.test.tsx`「B5 A」两条（面板关闭连续选区变化 Profiler 增量 0；大纲高亮随选区更新且 App 外壳不因选区重渲染）。
- 证据：[app-render-count-before.txt](app-render-count-before.txt)（3 次提交）→ [app-render-count-after.txt](app-render-count-after.txt)（0 次）。

### 2. E · A69 `docRevision` 第二真相（闭合 A69）

- `App` 增 `docRevision` 与唯一替换入口 `commitEditorText`（5 处 `setEditorText` 收口：外部自动重载 / 清空 / attach / 清空选择 / doc.reload）；`DocEditor` 在 `text` 与上次相等时仍按 revision 差异整块替换缓冲，同 text 同 revision 不清用户输入。`returnToView` 在 `ensureSaved` 后用 `editorViewRef` 最新缓冲同步 `editorText` 再切回 `ViewPane`。
- 测试：`src/editor/__tests__/DocEditor.test.tsx`（等值文本 + revision）；`src/__tests__/App.test.tsx`「B5 E」（等值外部重载覆盖脏缓冲；视图源码模式编辑 → 返回表格显示最新文本）。
- 行号：`src/App.tsx:226,270,858`；`src/editor/DocEditor.tsx:461,766`。

### 3. F · A70 异步 `attachDoc` 会话复检（闭合 A70）

- `attachDoc` 增可选 `expected` 会话参数（`undefined` = 不设防；首行 `docSession.ref.current !== expected` 即 return）；await 前捕获会话的调用点：reattachIfNeeded、freezeCurrentBlock、syncPropertyWrite（setPropertyAndSync 的 callback）、createDoc、saveAsCopy、selectDoc（另有 navSeq 守卫）；`doc.reload` 原 seq+path+coordinator 守卫保持。
- 语义：stale 只跳过 UI 侧 `attachDoc`（不 dispose 当前 coordinator、不 setSelected/setEditorText）；磁盘/索引写与成功 toast 保留。
- 测试：`src/__tests__/App.test.tsx`「B5 F」两条 deferred（block.freeze 在途、属性写回在途时切到 b.md，resolve 后仍在 b、缓冲为 beta、b 的 coordinator 未 dispose）。
- 行号：`src/App.tsx:983`（守卫）。

### 4. C/D · 链接派生引用稳定 + `refreshDanglingLinks` 并发/合并

- `src/shell/linkRefs.ts`：`sameStringSet` / `sameStringMap` / `sameLinkViewMap`（含 `content`）；App 用函数式 setState 在内容相等时复用旧引用（空集/空 Map 也复用）。
- `src/shell/danglingRefresh.ts`：generation 令牌调度器——同文档在飞时只置 pending（≤1 在飞 + ≤1 尾随）；切文档立即开新轮、旧轮按 gen 丢弃；`missingAssets` 与 `invalidLinks` 用 `Promise.allSettled` 并行（失败按空 Map）；嵌入内容读取固定并发 ≤4；只有当前轮可 apply/onError。App 的 `refreshDanglingLinks` 改为 `scheduler.request(doc)`，删除 `danglingSeqRef` 的逐处手写检查。
- 测试：`src/shell/__tests__/danglingRefresh.test.ts`（6 条：10 连突发 2 轮、并行、嵌入并发 ≤4、切档丢弃旧结果/旧错误、失败降级）；`linkRefs.test.ts`；`App.test.tsx`「B5 C」（links.changed 后四个 facet 引用不变）。
- 证据：[ipc-counts.txt](ipc-counts.txt)（同 deps、同 10 触发：无合并 10 条 linksForSource → scheduler 2 条）。**口径订正（v0.12.13）**：before 臂不是把旧实现回放一遍，而是「每次触发各起一条独立管线」的**等价模型**（旧实现的 4 段顺序 await 每次调用都会真的发出 `linksForSource`，seq 守卫只丢结果、不省 IPC）；它证明的是「合并后 IPC 次数从 N 降到 2」，不是旧代码的实测读数。

### 5. G · 测试钩子门控（G22）

- `src/ipc/testHooks.ts` 增模块级 `enabled`：成功的 `testConfig(hook=true)` 才打开，`testMarker` 未启用直接 return（不再 invoke）。Rust 侧 `test_hook_enabled` 真门不动。
- `scripts/check-boundaries.sh` 新增 **R8**：`invoke(... test_marker|test_config)` 只允许 `ipc/testHooks.ts`；自检正反夹具各一；未新增 gate 步骤。`docs/debt.md` G22 已修。
- 测试：`src/ipc/__tests__/testHooks.test.ts`（未启用零 invoke、hook=false 关闭、hook=true 放行、再次关闭、invoke 失败不冒泡）。

### 6. B · G15 FileTree 身份稳定化 + Profiler A/B

- 先建 `src/shell/__tests__/b5Profile.test.tsx`（`IRIS_B5_PROFILE=1`）：20k entries、20 次父级重渲染、同一次运行三臂（fresh / 仅稳定 entries / 完整稳定化=entries+全部回调+memo(FileTree)）。结论见 [filetree-profiler.txt](filetree-profiler.txt)：仅稳定 entries 收益很小（内因是 `folders` 默认新数组导致 FileTree 内部 memo 不命中），完整稳定化把每次提交的树重建降到近零。
- 落地：`App.tsx` 的 `treeEntries` useMemo + 10 个回调 useCallback（`selected`/`runCommand` 用 ref 取最新值）；`FileTree` 包 `memo(FileTreeImpl)`；`treeWarnings` deps 收窄到 `vault?.warnings`；`UnifiedSearch` 复用 `treeEntries`。
- **v0.11.16 的视觉漂移根因**：复跑 `19-hover-selected-view`（large/medium 漂移，wide 不漂）后，逐像素 bbox 与基线颜色对比显示漂的是「知识图谱」文件行的 hover 底；但 DOM 探测（`innerRect`/`elementFromPoint`/`:hover` chain/`getComputedStyle`）显示指针在 db view 行、该行无 hover。真实 `mouseover` 日志只有 `db:文献库.md` 一次。定位为**截图旧帧伪影**：hover 移动后页面无新帧调度，`Page.captureScreenshot` 采到上一帧（文档/状态完全正确）。在 `scripts/visual-regression.mjs` 截图前强制 `requestAnimationFrame`×2 后，17/18/19 与 19 的 3 个视口全部 **0.000%**，未重拍任何基线。属测量装置修复，不是产品回归。
- 测试：`b5Profile.test.tsx`（env 门控）、既有 FileTree/App 测试全过；视觉 17/18/19 零差异。

### 7. H · GPU 合成层卫生（ADR-0050 P1；口径见 ADR-0050 v0.12.12 澄清）

- 进度条：`StatusBar.module.css` / `ExportDialog.module.css` 的 width 过渡改 `transform: scaleX`（`transform-origin: left center`；内联 style 同步改）；ARIA 值不变；**侧栏宽度过渡按用户裁决保留**（`App.module.css`），属离散动作、必须真实布局变化，记于 ADR-0050 与 hardening §5。
- `FileTree.module.css` 从 transition 去掉 `box-shadow`（cursor ring 是状态不是动画）。
- 页边注（`src/editor/longformViews.ts`）：离屏改用 `visibility:hidden` 保持可测高度；`read` 阶段一次量全部高度与坐标，`write` 仅写样式（不再读 `offsetHeight`）；滚动用 rAF 合并（`schedulePosition`），destroy 取消；`renderContent` 以内容签名（notes + sourceMode/preserveRaw/mode）短路，viewport/geometry 变化只重新定位。纯函数 `stackMarginNotes` + `marginNotesLayout.test.ts`。
- 插图：唯一 `createElement("img")` 处设 `decoding="async"`。
- `content-visibility`：保留既有 `BoardPane.module.css` 卡片（真实长卡片流）；**BacklinksPanel 行候选测量后不加**——无可靠收益测量、且跨引擎（WKWebView/WebView2）风险，按 hardening §6「无测量支撑的微优化不做」记取舍；不给 CM6 编辑器加 `contain:paint`。零 `will-change` / `backdrop-filter`（全仓 grep 零命中）。

### 8. G16 复核（不新增代码）

`src/editor/linkHover.ts:24,34` 仍取 `editorModelOf(view.state)` 的 `model.raw`，无全文 `doc.toString()`；`linkHover.test.ts` 2/2 通过。结论：v0.12.9 的修复仍成立。

## 证据与门禁

- 视觉：`node scripts/visual-regression.mjs` 154 张；17/18/19 复跑 0.000%（详见 [gates.txt](gates.txt) 的视觉段；实际图 `.actual.png` 为 gitignore，不留库）。
- 提交层 / 行为层 / 发布层：见 [gates-commit.txt](gates-commit.txt)、[gates-behavior.txt](gates-behavior.txt)、[gates.txt](gates.txt)（9/9 behavior 无 SKIP；release 28 步含 154 视觉）。
- 帧基线：见 [perf-gui.txt](perf-gui.txt)（`ok=strict`；head/loadavg/夹具/样本数/已知偏差见文件头）。三次 strict 尝试见 [perf-gui-attempts.md](perf-gui-attempts.md)：release 构建后的首跑冷启动超预算被 strict 拒绝（未落 perf-gui.txt），同构建两次复跑通过；入库的是最后一次。保留失败记录，避免只报成功。
- 本批未改 Rust 源码、未改数据/spec 契约面。

## 交付后复核（v0.12.13 追加）

v0.12.12 合入后按 plan 的 B5 验收项逐条自查，发现并已在 **v0.12.13** 修补（详见 [v0.12.13/result.md](../v0.12.13/result.md)）：

- **B5-D 漏掉 `preserveRaw` 复位**：成功轮没有 `setPreserveRaw(false)`（旧实现在 `linksForSource` 成功后立刻复位）。同一文档内「索引瞬时失败 → 下一次成功」后，链接/frontmatter 会一直按原文渲染直到切档。
- **B5-E 多余事务**：`DocEditor` 只看 `text !== lastEmitted || revision 变了` 就整块替换；等值重载且缓冲干净时也会 dispatch，白丢撤销栈、把光标甩走、多发一次选区通知。
- **两条新增 exhaustive-deps 警告**（45 → 47），来自 B5-B 新增的两个 FileTree 回调。
- **R8 可被别名/跨行绕过**（只影响 `src/ipc/**`，R1 已禁止该目录外直接 `invoke`）。
- **GPU 卫生的 scaleX 几何差未入档**：视觉状态 `28-export-progress` 的 `pct` 恒为 0，154 张门禁覆盖不到中间值。实测（同一页面、wide 视口、DPR 2）40% 时新旧填充差 **24 个设备像素**、85% 时 **16 个**（`maxDelta` 102/67），全部落在 3px 高的进度条圆角上（`transform: scaleX` 把圆角横向压扁）；不到画面的 0.001%，低于 0.1% 阈值，判定为可接受并记录，不回退 transform。

## 闭合与残余

- **闭合**：A69（docRevision 第二真相）、A70（异步 attachDoc 会话复检）、G22（测试钩子机械门控）；**G15 重估并按 Profiler 收益落地**（含 v0.11.16 漂移的测量装置根因）；**G16 复核仍成立**。
- **残余**：无本批清单内残余。未把 v0.12.13（B6 呈现与视图收口）与 v0.12.14（B7 契约/门禁/债务与阶段验收）算入本批。
