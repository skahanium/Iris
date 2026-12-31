---
kind: transient
owner: skahanium
review_when: 步 3 合入 main 后，或方案体系调整时
---

# 步 3 · 「索引与维护」页签（v0.16.3）

本文回答：这一步新增哪个页签、复用哪些既有状态与动作、验收什么、哪些不做。
本文不回答：命令清单页签（见步 4）；契约条款本体（见 [spec.md](../spec.md)）。

## 1. 目标与结论

新增「索引与维护」页签，把索引状态、解析错误清单与「全量重建 / 全量校验」两条长任务入口从命令面板的内部命令和状态栏浮层搬到设置里。
数据全部来自 App 既有状态（`indexInfo`、`parseErrors`、`longTask`），动作复用 `startIndexTask` 与 `cancelLongTask`；不新增 IPC、不新增命令、不新增偏好键。

## 2. 依据

- `src/App.tsx` 的 `indexInfo`（`indexStatus()`）、`parseErrors`（`indexErrors()`，清单长度即计数）、`longTask`（`{id,label,runId,done,total,cancelling}`）、`startIndexTask(id, label)` 与 `cancelLongTask()`。
- `startIndexTask` 已有「已有任务在跑则拒绝」、`CANCELLED` / `TIMED_OUT` 分支与 `finally` 回查真实状态；`cancelLongTask` 走 `cancelCommand(runId)`，`accepted: false` 时提示「已进入提交或已完成」。
- 确认弹窗与文案现在写在 `runCommand` 的 `index.rebuild` / `index.verify` 分支里；设置页需要同一套确认，不能复制第二份文案。
- `IndexStatus` 字段：`state`（`indexing` / `ready` / `unavailable`）、`done` / `total`、`docs`、`blocks`、`parse_errors`、`reason?`、`verified_docs`、`verify_partial`。
- `Indexer::status()` 恒返回 `verified_docs: 0` 与 `verify_partial: false`，因此 `index_status` 的这两个字段不展示；`blocks` 是内核词汇，状态栏在 v0.9.0 已刻意不显示，设置页不重新引入。
- `index_status` 与 `index_errors` 都要求已开库（`session.read_parts()?`），无库时 App 的 `indexInfo` 为 `null`。
- `index.verify` 的返回值带真实 `verified_docs`（该路径 `budget = None` 不限时，`verify_partial` 恒为 false），但 `startIndexTask` 目前只读 `value?.docs`。
- 状态栏已有「解析错误 N 条」浮层，计数与列表同源；设置页是同一份 `parseErrors` 的第二处呈现，不新建数据源。

## 3. 范围

- 新页签「索引与维护」，nav 键 `nav-index`。
- 状态分组：索引状态（`索引中 done/total` / `索引完成` / `索引不可用` 加 `reason`）与已索引文档数；无库时整段不渲染，只留一句「打开 vault 后可查看索引状态」。
- 维护分组：「全量重建索引」与「全量校验索引与文件一致」两个按钮，回调由 App 注入；回调先弹与 `runCommand` 同一套确认，再调 `startIndexTask`。运行中显示进度（`longTask.done` / `total`）与「取消」按钮，两个入口同时置灰禁用。
- 解析错误分组：按 `parseErrors` 渲染路径与信息，只读；0 条时整段不渲染。
- 可选：校验完成后展示本次 `verified_docs`，需 `startIndexTask` 保留命令返回值。文案只写「本次比对内容 N 篇」，不写「一致 / 无差异」（内核不返回不一致篇数），并注明该数只含大小与修改时间未变的文档；实现时若给不出不误导的文案，这一项不做。

## 4. 非目标

- 不展示 `index_status` 的 `verified_docs`、`verify_partial` 与 `blocks`。
- 不做单条解析错误的修复动作，不做校验结果持久化，不做定时校验。
- 不改 `runCommand` 既有分支的语义，只把确认弹窗抽成共用函数。
- 不在设置页轮询索引状态，数据由 App 既有刷新链路驱动。

## 5. 契约与文档登记

1. `docs/spec.md` §3.5 补「索引与维护」页签条款（状态 / 维护 / 解析错误三组，只读与动作边界）；`docs/spec-history.md` 追加 `v0.66` 一行。
2. `docs/spec.md` 头部指针与 `docs/README.md`、根 `README.md` 的指针同步。
3. `docs/manual.md` 的「索引可疑怎么办」补设置页入口（现在只写命令面板两条）。
4. `docs/commands.md` 不改：`index.rebuild` 与 `index.verify` 仍是内部命令，语义不变。

## 6. 测试与验收

- `SettingsPanel.test.tsx`：无库不渲染索引段；有库渲染状态与两个入口；点击入口只调注入回调；`longTask` 存在时显示进度与取消并禁用入口；解析错误按 `parseErrors` 渲染，0 条不渲染列表。
- `src/__tests__/App.test.tsx`：设置页点「全量重建索引」→ 确认 → `index.rebuild` 被执行；运行中再点被拒绝；取消时 `command_cancel` 带同一 `runId`。
- 手工：重建期间关闭再打开设置仍显示进度；取消后状态栏回到真实状态。

## 7. 视觉基线

- 新增状态 `08c-settings-index`（viewports wide 与 narrow，light，ready 指向 `[data-settings-control="nav-index"]`）。
- 重拍 `08-settings` 的 4 张（nav 多一项）。
- 重拍 `08b-settings-files` 的 2 张与 `36-settings-plugins` 的 2 张（nav 多一项；v0.16.4 审视轮补拍）。
- 更新 `docs/design/README.md` 的状态数与基线张数，跑 `--threshold 0` 复验。

## 8. 门禁与分支

- 分支：`branch-v0.16.3`（补丁），五处版本号同步，roadmap §1.3 加行并写「进行中」。
- 提交层 `gates --tier commit`；合入前 `gates --tier behavior` 与 `verify-merge`。

## 9. 风险与回滚

- 确认文案若复制第二份必然漂移：抽成共用函数，`runCommand` 与设置页共用同一处。
- 设置面板是模态浮层，`dialogConfirm` 叠在其上已由插件页「立即卸载全部」验证可用。
- 关闭面板不会中止任务（`longTask` 在 App）：页面需写明这一点，避免用户以为关掉面板就停了。
- 回滚：单步独立分支，合入前失败可直接弃用分支。

## 10. 完成判据

- 页签落地，状态、维护、解析错误三组可用且无死控件。
- 索引口径与状态栏一致（计数取清单长度，不取 `parse_errors`）。
- 单测、集成测试、基线与门禁全绿，文档登记齐备。
