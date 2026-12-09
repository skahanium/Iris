# M3 结果档案（v0.5.0）

> **归档说明**：本文件是 M3 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-12-06 · 性能、残余与 M4 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：[evidence/v0.5.0/](evidence/v0.5.0/)；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/` 证据。

## 1. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 导出预算 docx（3 万字 + 20 图，release，5 轮中位数） | < 5000ms（spec §4.1） | **194ms**（min 179 / max 230；S2 首测 174ms） | E3 |
| 2 | 导出预算 PDF（同上） | < 10000ms（spec §4.1） | **198ms**（min 196 / max 205；S2 首测 181ms） | E3 |
| 3 | 3 万字正文插入 P95（debug，5 轮×100 击键） | < 50ms（硬门槛） | **p95 max 24ms**；widget 开销 0.0% | E3 |
| 4 | 3 万字公式内编辑 P95（debug，5 轮×109 击键） | < 50ms；R4 回归线 10% | **p95 max 25ms**；开销 0.0%（三轮 16.7% → 10.0% → 0.0%，噪声级） | E3 |
| 5 | 光标移动对照（debug，400 样本） | 记录 | p50 5ms / p95 6–7ms；采样已生效 | E3 |
| 6 | 2k vault 冷启动（debug 测试钩子，热缓存） | < 1s（spec §4.1） | **PARTIAL**：886ms（热缓存）；重建后首次冷缓存 **1144ms 超预算**，且全仓无该次测量的原始证据文件。spec §4.1 要求 release 构建且未授权热缓存口径，故不记 PASS（对齐 [M1b acceptance](../m1b/acceptance.md) 的「debug strict 不冒充 release」先例） | E3 |
| 7 | 常驻内存 / 30k 击键 P95 | < 600MB / 记录 | 135MB / 23ms | E3 |
| 8 | 导出黄金回归（三件套对拍） | 铁律 8 | 现场 PDF vs 基线归一空白后零 diff；typst/docx 文本层零 diff | E2 |
| 9 | 视觉回归 | 确定性 | v0.5.0 时 **26 状态 / 36 张基线图**（14 wide-only、2 narrow-only、10 双视口）；**v0.5.1 扩到 29 状态 / 39 张**（增导出浮层三态）；**v0.5.2 扩到 32 状态 / 42 张**（增 3 个主按钮状态）；**v0.6.0 S7 扩到 55 张**（10 个状态额外跑 dark，13 张——深色此前从未被视觉验证）并**冻结 mock 的 `Date`**——此前 `16-link-completion` 因状态栏 save-state 的墙钟时间在两次运行间抖动 0.042% / 0.031%，「连续两轮 0.000%」的声称不成立；但**不是零容差可复现**（v0.6.0 S2 实测 4 轮零容差 3 清 1 抖 0.003%，见 §3 第 15 行） | E1/E3 |
| 10 | DoD 报告导出（E1，真实应用，debug） | 无手工修补 | docx 50KB / PDF 169KB、3 页；人工抽检逐项通过 | E1 |

说明：

- 导出预算为 **release** 构建（`perf-export.sh`）；S7 复测见 `export-budget-s7.txt`，S2 首测见 `export-budget.txt`，均远低于预算。
- 长文输入延迟为 **debug** 构建（`longform-input-latency-s7.txt`，字段 `profile=debug`）。本机 release 应用构建受 proc-macro dylib 装载问题阻塞（`mis-aligned LINKEDIT string pool`，S3 起记录），**release 口径的长文延迟仍待补测**；硬门槛按 debug 数字判定，不冒充 release。
- 冷启动/内存/击键引用 S3.5 的 `perf-gui.txt`；release GUI 冷启动未在本次复测。
- 视觉回归状态数从 S3.5 的 32 扩到 S5 的 36（S4/S5 新增长文组件与表格状态）；确定性以「连续两轮全量 0.000%」判定。

## 2. DoD 与内容

- **DoD 报告**：`dogfood/m3/report-final.md`（`status: 定稿`）导出 docx + PDF，无需手工修补；覆盖面：图 1、表 1–3（表 2 合并单元格）、块公式/行内公式、脚注、callout、mermaid、交叉引用、块锚点与跨文档块嵌入。人工抽检逐项见 [m3-s7-manual-check.md](evidence/v0.5.0/m3-s7-manual-check.md)。
- **黄金样例**：`tests/golden/m3-export/` 三件套终检全绿；S7 自检把「表题注 + HTML 合并表」加入 fixture，锁住 Typst `<tbl:…>` label 分支（此前缺失，真实报告首验会炸 PDF）。
- **表格组件**：全量路径（ADR-0017 四判据全过），R3 关闭；合并往返/升格降格/撤销/IME 架构规避见 S5 文档与 E1。
- **导出 UI**：屏 10 三态（常规/进度/失败）+ 命令面板/菜单入口；失败态给可执行修复指引；vault 零写入。
- **真实材料**：S0 长文与 S7 报告均为真实选题/真实写作产物（非 curated acceptance corpus），但**不是连续个人 dogfood**（M4 才是第一次）；不把真实材料冒充个人日常使用证据。

## 3. 残余与边界

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 口径 | 真实个人 dogfood 未进行 | M4 连续一周 dogfood |
| 2 | 环境 | Windows 未实测 | platforms 承诺 v1.1 |
| 3 | 环境 | release 应用构建受本机 proc-macro dylib 装载问题阻塞 | 换机/修复工具链后补跑 release 长文延迟；导出预算 release 已达标 |
| 4 | 边界 | 表格单元格内公式在编辑器中显示 `$…$` 源码（S5 明确不做公式单元格）；导出映射正确 | M3c（v0.7.0）收口：单元格内联子集入 spec §2.7.1；公式仍不渲染但须显式提示 |
| 5 | 观感 | mermaid 导出 SVG 跟随应用主题；深色主题导出到浅色 PDF 的对比度未验证 | M4 深色收口 |
| 6 | 观感 | PDF 中 mermaid 标签字号随整图缩放偏小（可读，非缺字） | 如需放大，走 mermaid `fontSize`/图宽策略（M4+） |
| 7 | 边界 | 页边注长内容越出槽宽；悬停预览纯文本 | M4 |
| 8 | 工具 | pypdf CJK 抽取带字间空格（比对已归一）；Noto VF BaseFont 名为 Thin（渲染粗细正常） | 工具升级时复核 |
| 9 | 缺口 | 视图行集静态导出、无头/CLI 导出、图片宽度/对齐、表格公式单元格 | architecture §7.2；M4+ / v1.x |
| 10 | 口径 | S0/S7 的 dogfood 为真实材料写作/导出取证，非 GUI 日常使用；数据丢失类未覆盖 | M4 GUI dogfood 补 |
| 11 | 门禁 | `AppErrorBoundary .primary` 无视觉覆盖：顶层边界在 `main.tsx`，要触发需新 mock 模式让三个 `ScopedErrorBoundary` 之外的区域抛错，风险大于收益 | v0.6.0 S11 评估；该按钮由设计门禁 + `AppErrorBoundary.test.tsx` 覆盖 |
| 12 | 证据 | 8 个 `accept-*.sh` / `perf-*.sh` 只记 `head=`、无脏树守卫（`gates.sh` 有）；`accept-visual-baseline.sh` 连 `head=` 都没有 | **v0.6.0 S11 已闭合**：`lib/evidence-out.sh` 新增 `evidence_meta_lines`（head/branch/tree/dirty 四行）与 `evidence_guard_clean_tree`（脏树 exit 2，`IRIS_ALLOW_DIRTY=1` 显式接受）；8 脚本全部接入。**订正计划里的一处误判**：`accept-visual-baseline.sh:329` 的 `export IRIS_EVIDENCE_FORCE=1` 不是自绕过——它在 `if [ "$FORCE" -eq 1 ]` 内，即用户显式传 `--force` 才生效 |
| 13 | 证据 | `accept-m3-s5.sh` 仍走 `IRIS_TEST_TABLE_OPS` 钩子（`App.tsx` 直接 `dispatch(tableUiEffect)` + `runTableAction`，绕开 DOM） | **部分闭合**：S11 修掉 `blocks[0]` 硬编码（新增 `op.table` 序号，vault 有 2 个表时此前只操作第 0 个）。**改走真实 DOM 事件有意推迟**：真实拖选/键盘已由 `tableViews.test.ts`（19 项，含负向验证）覆盖，E1 的 `table_ops` 是**额外**的端到端路径；改它要重写 `table_op` marker 契约 + `accept-m3-s5.sh` 的断言，而 E1 是表格唯一的端到端证据——盲改会让它从「能跑但绕开 DOM」变成「可能跑不起来」，更糟 |
| 14 | 门槛 | spec §4.1 的 **release 冷启动硬门槛**目前没有任何脚本能直接判定 | **部分闭合**：`perf-gui.sh` 新增 `--no-prewarm`（跳过 `write_loop --open-once` 索引预热）并在 summary 记 `prewarmed=yes|no`。**仍不闭合的部分**：这只去掉**索引**预热——OS 页缓存的冷热另算，真要冷盘缓存需先 `sudo purge`；且 `perf-release-blackbox.sh` 自述「不是纯 kernel 冷启动硬门槛」、输出路径仍写死 `docs/m1a/evidence/v0.2.3/`。本文件记的 1144ms 冷缓存仍无原始证据文件 |
| 16 | 证据 | 32 个视觉状态里只有 1 个有 E1（真实应用 + WKWebView）覆盖：`accept-visual-baseline.sh` 是**单状态**脚本，只等 `editor_ready` / `longform_rendered` / `appearance_effective` 三个 marker，不枚举 `states.mjs`。v0.5.2 新增的 3 个主按钮状态（30/31/32）因此只有 headless 覆盖 | v0.6.0 S11 评估；headless 内环仍是逐像素对拍，E1 缺口是既有结构性的（多数状态都没有） |
| 17 | 证据 | v0.5.0 的 24 份 E1/E3 证据 `head=` 指向 7 个不同提交（04bb9c5×8 / 3b8f28a×6 / f176651×2 / cb1cdb8×2 / c122b4a×2 / bff851b×2 / 3eb7477×2），**都不是 v0.5.0 tag（e0cab35）**——审计者按 head= 复现会得到与验收结论不同的对象 | **未闭合**：在 tag `v0.5.0` 的 worktree 上重跑需 GUI + 辅助功能/录屏权限，且重跑得到的是「v0.5.0 时代的证据」（不含 v0.5.1–v0.6.0 的修复）。前向已由 S11 的脏树守卫 + `tree=`/`dirty=` 保证不再产生新债 |
| 15 | 口径 | v0.5.1 声称的「视觉回归连续两轮 0.000%」不成立：`16-link-completion` 因状态栏 save-state 的墙钟时间在两次运行间抖动 0.042% / 0.031%。v0.5.2 冻结 mock 的 `Date` 后墙钟抖动消失，但 v0.5.2 / v0.5.3 声称的「零容差连跑两轮均 OK=42」是**基于两轮幸运样本的过度声称**。v0.6.0 S2 实测 4 轮零容差：3 轮全清、第 4 轮 `16-link-completion` 差 0.003%（96 像素，补全弹窗左缘亚像素位置）。加 `getAnimations().finish()` 收尾后模态浮层的偶发抖动（0.002–0.004%）消失，补全弹窗的亚像素抖动仍在。**v0.6.0 S6 再补一条**：基线对**捕获条件**敏感——dev server 冷启动后的首帧与后续帧有 0.002–0.05% 的**文字抗锯齿**差异（`07-panel-properties` 0.043% / `21-panel-render-error` 0.029%），裁图放大对比后**视觉上完全相同**。实测两次连续 `--update` 只差 1 张（`16-link-completion`），说明 `--update` 本身自洽、差异来自冷/热启动。**操作口径：`--update` 后必须零容差复验，不通过就再 `--update` 一次**（已实测收敛）。抖动量比默认阈值 0.1% 小 2.3–40 倍，门禁判定不受影响，但 `07-panel-properties` 的余量只有 2.3 倍 | **v0.6.0 S10 已闭合**：装 `drawSelection()` 后光标成为真 DOM 元素，CM6 的 tooltip 定位不再回退到不稳定的测量——**连续 3 轮零容差均 OK=55**，`16-link-completion` 的 0.003% 抖动消失。根因：原生 caret 没有可测量的 DOM 盒，CM6 定位补全弹窗时用的坐标在两次运行间有亚像素差。（冷/热启动的文字抗锯齿差异仍在，见本行前半段） |

## 4. M4 输入

- **编辑器语法体系（已移出）**：语法标记显隐 / 强调契约 / 标准 Markdown 构造清单 / HTML 注释与原生 HTML / GFM 对齐 / 围栏高亮 / 表格单元格内联，已从 M4 移出并归 M3c（v0.7.0，[ADR-0027](../decisions.md)）。
- **真实个人 dogfood**：连续一周使用 Iris（M1a–M3 均为 curated/真实材料验收），按「数据丢失 / 慢 / 导出坏」三类优先修。
- **深色主题与导出**：深色主题下 mermaid 导出 SVG 的对比度、PDF 模板与深浅色的关系；主题 token 与 `EditorView.theme` 的深色声明收口。
- **表格公式单元格**：已改归 M3c（v0.7.0）——单元格内联子集已入 spec §2.7.1，公式仍不渲染但须显式提示（[ADR-0027](../decisions.md)）。
- **长文性能**：16ms 帧预算发布门；公式内编辑区间增量重算（R4 趋势项）；release 长文延迟补测。
- **导出**：视图行集静态导出（ADR-0018 缺口）、无头/CLI 导出（R9）、图片宽度/对齐、PDF/A 与 PDF/UA 评估。
- **视觉/交互**：动效 120–200ms、减少动态效果、可访问性、截图回归、CJK/页边槽/字体栈细节；字体/强调色/段首缩进设置项。
- **注册表编辑 UI**：ADR-0019 后移 M4+，按真实阻塞痛点重估。

## 5. 合入与 tag

- `v0.5.0` 分支（自 `main` 的 `545c8a4` 新建）S0–S7 提交后以 `--no-ff` 合入 `main`，合并提交打 annotated tag `v0.5.0`；合入后删除同名分支（AGENTS.md 版本纪律）。
- 合并提交：`cac0553eb9f4d962a7ded6e2ceb97e76c61b9881`（`merge v0.5.0：M3 长文与导出（S0–S7）`，双亲 `545c8a4` + `4a6549e`）；tag 对象：`e0cab3528bf590b0a0ecce880f4506d8f9668c30`。
- 合入后删除 `refs/heads/v0.5.0`，消除 `refname 'v0.5.0' is ambiguous`；分支内容已在 `main` 与 tag 中。
- 旧 tag（`v0.4.x` 及更早）不动。

## 6. v0.5.1 收口补丁（2026-12-06）

- **范围**：修 S4–S7 审视确认的全部缺陷（4 条 P0 + 装饰层性能与正确性 + 设计 token 门禁 + 视觉对齐 + 可访问性 + 导出 UI 契约 + 证据链与 CI 治理）。不做 M4（`v0.9.0`）的新增打磨。
- **决策**：[ADR-0023](../decisions.md)（把 S3.5 的硬纪律变成门禁，立即硬失败 + 同分支清完存量）、[ADR-0024](../decisions.md)（mermaid `htmlLabels` 退回编辑器侧）。
- **验收**：见 [acceptance.md](acceptance.md) §6；施工文档 [archive/v0.5.1-closure.md](archive/v0.5.1-closure.md)。
- **两条审查结论经实测不成立，未做无谓改动**（已记入代码注释与测试）：
  1. 未知 callout 大小写漂移——TS `CALLOUT_LINE = /^\[!([a-z0-9]+)\]/` 对 `[!NOTE]` 给 **0** 个 callout，Rust `parse_callout_head` 的 `is_ascii_lowercase() || is_ascii_digit()` 也返回 `None`，两侧口径一致；
  2. 相邻 callout 区域互相吞并——`quoteParaStart` 要求 `!paraOpenBefore`，同段落内的后续行不是段落起点，第二行只是第一个 callout 的正文；不同段落由空行分隔，而空行已经会终止区域延伸。
- **一处方案调整**：`FigureWidget` 刻意不给 `estimatedHeight`——图片高度取决于自然尺寸，而 asset URL 是异步解析的，getter 里拿不到；用常量 260 试过，猜测值会改变 CM6 的高度估算与视口范围，实测让 9 项渲染测试失败。题注 / 文末列表 / 表格块的估值能从实际数据推导（行数 / 项数），已保留。
- **v0.5.1 期间的已知残余**：
  - `main` 领先 `origin/main` 且 tag `v0.5.0` 未推送——发布前必须推。
  - M3 的 E1 证据（`docs/m3/evidence/v0.5.0/`）的 `head=` 仍指向被测代码入库之前的提交；`gates.sh` 的脏树守卫只防未来，**历史证据需在 tag `v0.5.0` 上重跑才能绑定**。
  - `accept-m3-s5.sh` 的 E1 仍走 `IRIS_TEST_TABLE_OPS` 钩子（`App.tsx` 直接 `dispatch(tableUiEffect)` + `runTableAction`，绕开 DOM）；S1-3 修好真实交互后，改为走真实 DOM 事件与多表定位。
