# v0.12.20 验收结论（M5.5 · B7c 债务收口 + 收口修复）

> 状态：B7c 与本轮收口修复完成；**发布门 28 步全绿零 SKIP**，原始输出见 [gates.txt](gates.txt)
> （`head=5770639` · `dirty=no` · `bash=GNU bash 3.2.57` · `failed=0 skipped=0 ok=gates`）。
> 分支 `branch-v0.12.20` 未合入 `main`、未打 tag（本轮决定不补 tag）。
> 结论只引用证据文件与可复核事实（[docs/README 维护规则 1/9](../../../README.md)）。
> 本文件位于按维护规则 8 即将删除的 `docs/m5/`；删除后内容保存在 git 提交历史中。

## 本轮复核发现的阻断级问题与修复

| 问题（复核实测） | 修复 | 证据 |
|---|---|---|
| `scripts/check-doc-sync.sh`（自 c698dd8）与 `scripts/check-boundaries.sh`（自 cc61967）在 macOS 系统 bash 3.2.57 下 `bash -n` 即失败——根因是**命令替换内嵌 quoted heredoc**（heredoc 体含字面反引号 / 混合引号时 bash 3.2 词法器失配，bash 4/5 正常）。commit 层 4 步全红；CI `branch-v0.12.18/19/20` 三条 run 全红或被取消 | 11 个 `PYRULE*`、PYG6、check-doc-links 的 2 个 `PY` 抽成 `scripts/lib/{doc_sync_rules,iris_writes_scan,doc_links_scan}.py`；`gates.sh:294` 同类构造改临时文件；新增 `scripts/lib/shell_portability.py`（`bash -n` 全 scripts + 门禁路径禁止命令替换内 heredoc）并接进 gates 预检与 `--self-test`；头部记 bash 版本 | [gates.txt](gates.txt) 头部 `bash=` 与预检段；CI run `50141653645` / `50141653469` 的失败日志（修复前） |
| 本文件此前声称「最终干净树 `gates.sh --tier commit` 的完整原始输出记录在收口提交信息与最终报告」——提交信息里没有、仓库里也没有该文件 | 改为引用真实落盘的 [gates.txt](gates.txt)（release 28 步原始输出） | [gates.txt](gates.txt) |
| 无里程碑 fail-closed 切得不完整：6 个 `accept-*` 在参数解析前调用 `evidence_version_dir`（连 `--help` / 显式 `--out` 都 exit 2，`nightly.yml` 的 6 个 `--out` 步骤必然失败）；`--self-test` 把「段名序列 ↔ 已入库 gates.txt」永久跳过并打印「自检通过」；`--out docs/m5/...` 可重建已删里程碑目录 | 参数解析与脏树守卫前移，仅在未给 `--out` 时推导里程碑目录；新增 `scripts/lib/gates-release-steps.txt` 步骤名快照并**无条件**对拍；`evidence-out.sh` 在无当前里程碑时拒绝任何 `docs/m*/evidence`，有里程碑时只放行其自身子树 | `bash scripts/accept-m3-render.sh --help` rc=0；`gates.sh --self-test` 输出含快照对拍；`gates.sh --tier release --out docs/m2/evidence/v0.4.0/gates.txt` rc=2 |

## 重要级修复（摘要）

- **分支纪律**：v0.12.18/19/20 三条版本分支叠放（v0.12.19 建于 v0.12.18 tip、v0.12.20 建于 v0.12.19 tip），均未合入、无 tag → 记入 [debt.md](../../../debt.md) §0.19，处置为一次性合入 `main`。
- **状态行单一来源**：根 README 删逐版本枚举；roadmap §1.3 三行统一「实现完成，待门禁验收；未合入，未打 tag」；v0.12.19 行标题改「B7b 范围内 A 类处理完成」；v0.12.20 行删「已收口 / 最终证据」。
- **测试判据与台账**：A76 / G23 删「断言口径不变（不放宽）」的失实表述；800 块墙钟判据改由 `scripts/perf-headless.sh` 显式运行（`IRIS_PERF_TESTS=1`）；A19–A22 / A42–A48 改「已实现，待基线机视觉验收」。
- **A19–A22 级联修反**：`FileTree.module.css` 的 `.dbItem:hover`（0,2,0）此前覆盖 `.dbItemSelected`（0,1,0），选中项 hover 底色被改成 `--hover`；现 14 处选中态 `:hover` 显式重申选中底色 + cursor 环。设计门禁规则 23 同步改为级联安全判据（选中态选择器统一识别、豁免 CodeMirror 内部 `cm-*` 类），修复前真实仓库 12 处违规、修复后 0 处。
- **A43 / A45 修全**：`structuralClaims` 增 `model.tables`（表题注）；`linkDisplay` 把结构占位判定移到 `isImage` 门之前；`longformViews` 图片循环跳过结构占位区间（表题注自身 widget 不被抑制）；`structuralClaimRanges` 成为唯一模型层结构占位 accessor（WeakMap 缓存 + 二分），并写进 spec §3.1。
- **性能**：`blockIdsReplacedRanges` 优先读 `blockIdField` 已建好的 DecorationSet（此前每次选区变化多出 2 次全文档块装饰重建）。
- **门禁判据加固**（每条补负向夹具，`expect_fail` 另加失败归属关键字断言）：R4/R6/R7（`.mjs` 等扩展名、`require()`、非字面量动态 import fail-closed、目录 index 与大小写、`@lezer/*` 另起解析器、ir.ts 再导出别名）；28a/28b/28c 缺文件或 `python3` 缺失改 fail-closed（此前 `return 0`，删文件即可规避）、解析放宽与注释剥离；规则 28 否定式白名单与正向绑定词、递归扫描面；R5/R9/R10。
- **偶发红**：`pnpm test` 在发布门实跑中偶发失败（单跑绿、全量跑红）——根因是 `src/shared/ime.ts` 的模块级组合态与 `Modal` 的模块级 `inertDepth` 跨用例残留；新增 `resetImeStateForTests()` 并在 `src/testSetup.ts` 的 `beforeEach` 归零，`Modal.test.tsx` 的 `afterEach` 先跑完退场定时器并清掉全部 `#root`。全量连跑 5 次全绿。

## 门禁

- **发布门**：`MIMO_PYTHON=<pypdf 7.2.0 venv> bash scripts/gates.sh --tier release` → 28 步全绿零 SKIP（`failed=0 skipped=0 ok=gates`），原始输出 [gates.txt](gates.txt)。
- **分层**：commit 18 步 / behavior 9 步均全绿；`bash scripts/gates.sh --self-test` 通过（脚本可移植性预检 + 步骤名快照对拍 + 分层不变量）。
- **视觉回归**：154 张；因 v0.12.19 的选中态 hover/focus 环与本轮 A19–A22 此前从未跑过视觉回归，重拍 33 张（像素级比对确认，其余 121 张像素完全相同、未改），`node scripts/visual-regression.mjs --threshold 0` 复验 `OK=154`。
- **CI**：修复前 `branch-v0.12.18` run `50141653305`（cancelled）、`branch-v0.12.19` run `50141653645`（failure）、`branch-v0.12.20` run `50141653469`（failure）；修复后 push 触发 run `50248342941`（head `5770639`，macos-latest）**success**——提交层 18 步与行为层 9 步（按变更集路由）均全绿。

## 已知残余

- **C44**：`src/editor/tableCellInline.ts` 自建第二解析器（既有偏离），R7 具名登记放行，待拆。
- **A40**：跨块反引号配对仍延后（已加 characterization 用例钉住现状）。
- **B29**：`docs/m5/plan.md` 仍有 6 处「154 张 / 28 步」复述，随本阶段按规则 8 删档消失。
- **debt §0.19**：v0.12.18/19/20 分支叠放偏离，处置为一次性合入 `main`。
- **tag**：未打（本轮决定）。
- **性能**：20k 与 GUI 三项不在发布门内，本轮未复测；`perf-headless.sh` 覆盖 2k 与无头（含本轮接回的 800 块墙钟用例）。
- **非门禁路径脚本**：`accept-*` / `perf-*` / `archive/*` 仍有 21 处命令替换内 heredoc（提示级；`bash -n` 已覆盖真实破坏）。

## 明确不做

不补 tag；不新开版本分支；不改 28/18/9 步骤集合与顺序；不重写历史提交；不提前做 A40 / C44；不在未跑行为与视觉门禁时写「已收口」。
