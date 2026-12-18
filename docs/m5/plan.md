# M5.5 计划：0.12.x 收口与硬化（v0.12.7–v0.12.20）

> 契约：[spec.md](../spec.md)（v0.50）· [commands.md](../commands.md) · [roadmap §M5 / §M5.5 / §1.3](../roadmap.md) · [debt.md](../debt.md) · [hardening.md](hardening.md)（范围 / 基线 / 债务政策 / 退出）· ADR-0047 / ADR-0048 / ADR-0049 / ADR-0050（[decisions.md](../decisions.md)）
> 本文件是 **M5.5 唯一现行计划**；进度状态见 [m5/README.md](README.md) 与 [roadmap §1.3](../roadmap.md)，基线数字见 [hardening.md](hardening.md) 与 [evidence/](evidence/)，债条目与触发见 [debt.md](../debt.md)。本文件不复述基线数字、不写债条目细节。

## 1. 目标与非目标

**目标**：在 `v0.12.x` 内完成两件事——① 把 M5 尚未交付的契约义务做完或经 ADR 明确延后；② 按审计结论完成收益最高的性能、并发、前端与渲染硬化，并清理已确认的文档/代码债。M5.5 与 M5 一并收口。

**非目标**：

- 不开新里程碑（不新建 M6 / v0.13）、不新增用户能力面；不改变数据模型、文件格式、命令公共语义、导出映射。
- 不拆 `Session`、不引 DI/状态框架/连接池、不换 FTS 引擎、不做整篇保存的块级增量 diff、不做完整异步/取消/actor/插件/多窗口。
- 不做 WebGL/WebGPU 编辑器、不做着色器/装饰动效、不做 `backdrop-filter`/全局 `will-change`；GPU 只做测量与合成层卫生（ADR-0050）。
- 不追求 debt 清零、100% 解耦、100% 测试覆盖；不做无测量支撑的微优化与按行数拆文件。
- 原 v0.12.4 的「外部 13 类块级 oracle」延后；不伪造覆盖报告/dogfood/证据。

## 2. 版本重编与证据规则

- `v0.12.1–v0.12.4` 未发布、退役；不创建 tag、不写 §1.3 行、不补证据（ADR-0047）。它们的内容按第 3 节重编，不丢失。
- 新版本从 `v0.12.7` 起，全部为补丁级；每版一条 `branch-v0.12.x`：从 `main` 新建 → 合入 →（合入后补打 annotated tag，不阻塞合入）→ 删分支（AGENTS.md）。
- M5 的 v0.12.0 / v0.12.5 / v0.12.6 保持不动；`v0.12.0` 及更早的 tag 事实在 B0 以远端为准核实，文档与 tag 事实不得矛盾。
- 每个新 tag 至少落 `docs/m5/evidence/vX.Y.Z/result.md`；行为/性能批必须有 release `gates.txt` 或明确标注的等价证据；纯文档/工具批可只用 commit/behavior 证据并写 `result.md`。证据可在合入后、补打 tag 前补交（tag 不阻塞合入）。不覆盖已入库证据（`evidence-out` 守卫）。
- 纯文档/规则/门禁/CI 改动可直接在 `main` 提交（不新建版本分支、不 bump、不 tag、不写 evidence；commit 门禁照跑）——见 AGENTS.md 版本纪律例外。
- 证据里的结论只引用证据文件，不手抄；性能对比必须同机、同夹具、遵守负载守卫，必要时 A/B 交替。
- **验收证据按改动风险取用（默认档，v0.12.10 起）**：纯文档/规则只跑 commit 门禁；代码改动跑 commit + 对应测试；触及渲染/编辑器才跑视觉回归（可用 `--only` 只跑受影响状态）；触及解析/输入才跑 3 万字计数与 perf；触及内核跑 Rust 测试/语料；触及导出跑黄金样例。发布点（tag）才要求该次验收的原始输出与 `result.md`。
- 证据捕获的脏树守卫（`evidence_code_dirty`）只把源码/配置/测试/门禁路径算作脏；`docs/**` 与根 `*.md` 的改动不算（v0.12.10 起），跑完视觉/perf 后可直接补证据与状态文档。

## 3. 批次表

| 版本 | 批次 | 对应 M5 | 范围（问题 / 债 ID 引用） | 验收 / 证据 |
|---|---|---|---|---|
| **v0.12.7** | B0 盘账与基线 | — | ADR-0047/0050；spec 版本指针订正；roadmap/M5 文档/README/架构/设计计数对齐；tag 事实核实；debt 盘账与新 ID；`hardening.md` 基线；20k 首开/verify 测量 + 帧预算 double-rAF 代理（真实 paint 待平台 trace）。**不改应用行为**。 | 文档/门禁全绿；基线证据记录平台/commit/loadavg；无产品行为变化；`v0.12.7/result.md` |
| **v0.12.8** | B1 编辑器 IR 构建器与双侧语料 | 原 v0.12.1 前半 | ADR-0048；TS IR 构建器（唯一允许解析原文的入口）；R7 换代（旧装饰白名单暂存）；Rust/TS 同语料断言。 | 双侧 IR 对拍；R7 自检证明仅构建器可 parse；无装饰层新增 parse；视觉/行为不回归；`v0.12.8/result.md` |
| **v0.12.9** | B2 装饰层迁移与输入性能 | 原 v0.12.1 后半 | 10 个装饰文件/StateField 改消费 IR；删手写扫描；R7 旧白名单清零；复核 A66（B1 已闭合）、闭合 G17；3 万字输入延迟与 parse/toString 计数断言；帧基线对比。 | `gfmParser.parse` 装饰层=0；每击键 count 达标；视觉 154 张零差异；输入 P95 不回归；`v0.12.9/result.md` |
| **v0.12.10** | B3 首开、CRLF 与 watcher/reconcile | — | 20k 空库/大增量首开走批量+并行；reconcile 去冗余全量链接 pass；CRLF 保存后索引 size 修复；watcher 复用已读 bytes/hash 并移 emit 出锁；rename 重复扫描按实测纳入/延后；闭合 A68、C40。 | 20k 首开/对账 before/after；incremental≡rebuild；CRLF 保存→重开不重索引；保存/查询预算不回归；`v0.12.10/result.md` |
| **v0.12.11** | B4 长任务锁边界 + B3/B40/IR 残余收口 | — | ADR-0049；`CommandDescriptor` 执行元数据替代 `LONG_OPS`；`export.*` 锁外；`index.rebuild` 按批释放 index 锁；开库对账不阻塞 `doc_read`；闭合 C38；锁作用域测试。同时收口：`reconcile_prefix` 批量化与进度出锁；B40 真实 keydown→paint（Event Timing）；IR-ALLOW-1/2/3 脚注 tail 清零。 | 导出中并发只读不阻塞；rebuild 期间保存不拖死其他 IPC；无死锁/毒化回归；`perf-gui.txt` 有 `paint_p95_ms`；IR allowlist 清零；视觉 154 零差异 + release 28 步全绿；`v0.12.11/result.md` |
| **v0.12.12** | B5 前端渲染/IPC/第二真相 + GPU 卫生 | — | `currentOffset` 仅大纲打开时更新/下沉面板状态；`FileTree` 身份稳定化 + Profiler A/B（重估 G15）；链接 Map/Set 引用稳定；`refreshDanglingLinks` 并发/合并；`docRevision` 修第二真相与回到视图陈旧；异步 `attachDoc` 复检；测试钩子门控；GPU 合成层卫生（`content-visibility`/`contain`、去 box-shadow/width 过渡、页边注布局抖动、图片 async；不加 `will-change`/`backdrop-filter`）；闭合 A69、A70，复核 G15/G16。 | React Profiler/提交次数、IPC 计数 before/after；视觉基线零差异或逐条 before/after；帧基线不回归；`v0.12.12/result.md` |
| **v0.12.13** | B5 复核修补（v0.12.12 交付后自查） | — | 成功轮复位 `preserveRaw`（B5-D 漏掉，旧实现在 `linksForSource` 成功后即复位）；`DocEditor` 在缓冲已等于权威文本时不重放整块事务（保撤销栈与光标，A69 保证不变）；两条新增 exhaustive-deps 警告；R8 由「invoke 与命令名同行」收紧为命令名字面量（别名/跨行不再绕过）；`ipc-counts` before 臂措辞改为等价模型；scaleX 圆角几何差实测入档；`blockIds` 墙钟断言在并发负载下必挂，记 G23。 | 两条新回归用例（先红后绿）；R8 自检含别名/跨行夹具；commit/behavior/release 门禁与 154 视觉；`v0.12.13/result.md` |
| **v0.12.14** | B6a 呈现正确性（B6 拆分前半） | 原 v0.12.2 | A50 自动链接按链接呈现（role/tabindex/悬停卡；内部目标点击跳转，外部 URL 仅悬停，A71 记账）；A51 引用式链接/图片按 IR 构造门控（未解析→原文；未解析引用式图片 alt + 显式提示）；A52 表格后紧跟 `---` 两侧对齐（GFM/comrak 口径 + spec 条款）；C29 表格列对齐解析/保留/写回/渲染 + 升格拒绝 + 列数由表头决定；围栏渲染器最小分派（`mermaid`/`iris`，未知 info 退化代码块）；A54 外部 oracle 延后（ADR-0051）。 | 新增语料/导出断言；`irCorpus` 68 例不回归；`b2InputCount` 不回归；视觉逐状态 before/after；`perf-gui --strict` 不回归；门禁全绿；`v0.12.14/result.md` |
| **v0.12.15** | B6b 视图接入与块身份（B6 拆分后半） | 原 v0.12.3 + 最小 v0.12.4 | A53 只读 IPC `view_note_model`（先登记 commands.md）+ 外壳 `viewNote.ts` 去手写扫描（以 `syntax::iris::scan` 为准）；C31 列表项块身份双侧对拍（语料加 `expected_blocks`）并按内核 `visit_item` 对齐编辑器；C32 视图笔记导出金样（typst 源 + docx 文本层，不进 PDF 三件套）；frontmatter 契约互引（含 `row_type` 保留键）。 | note model 双侧测试；块身份对拍；view 导出金样；12/13/22 视觉重拍；门禁全绿；`v0.12.15/result.md` |
| **v0.12.18** | B7a 门禁可靠性与完备性 | — | C42 视觉 runner CDP 统一超时 + 汇总后强制 `process.exit`；G23 / A76 墙钟断言改计数；G19：R4 收编 `api/core` / `api/event`（editor 直连 `convertFileSrc` 改经 ipc 封装）、R6 值/类型分栏并加固判据（单引号 / 动态 import / re-export）、R7 改按 `markdownParser` 导入点 + `gfmParser` 标识符（注释行豁免）；G23 墙钟断言移出默认门禁（`IRIS_PERF_TESTS=1`）；C4 值依赖逐条判定（不搬大模块，登记 C43）；G20 三项对拍（只读 IPC ↔ handler、事件名/载荷 ↔ 文档、registry ↔ execute 臂），全部挂进既有步骤、不新增 28 步。同日复核修复：规则 28 扩面到 17 个活文档 + platforms 发布门槛、R4 改 API 族登记、R6/R7 改 TS 语法树扫描、C42 超时校验 + CDP 夹具、A76 两处 waitFor 改确定性 DOM 断言。 | 门禁自检含新夹具（boundaries 与 doc-sync 规则 28 / 28a–c）；CDP 超时夹具输出 `cdp-timeout.txt`；commit + behavior 全绿、视觉 154 态零差异为**待满足项**（本机 cargo 镜像不可达、无 darwin 基线；已跑证据与缺口见 `v0.12.18/result.md`）；`v0.12.18/result.md` |
| **v0.12.19** | B7b A 类契约违反清零 | — | A19–A22 选中态 hover 零反馈（先补门禁判据再修）；A42 未引用脚注定义块不折叠；A43 公式/mermaid 层读模型结构占位（表格 / HTML / frontmatter，`structuralClaimRanges`）过滤；A44 光标进入判据统一 `state.selection.ranges`（先改 spec §3.1 并登记 §6）；A45 `linkDisplay` 让位读模型结构占位（表格 / HTML / frontmatter）；A46 行尾 ID 让位导出并入 `claimedRanges`；A47 围栏起始缩进 < 4；A48 行内代码掩码单一实现；A39 / A40 / A41 写四元组不实现。 | 逐条单测/语料；`irCorpus` 与 `b2InputCount` 不回归；受影响状态视觉 before/after + 全量对拍；`v0.12.19/result.md` |
| **v0.12.20** | B7c 债务收口、阶段验收与文档收口 | — | A/B/G 逐条判定修或转接受/延后（本批修 B29 / B38 / B44+G5 / G6 / C16 / C26，其余写四元组）；ADR 重估表复核并补 0045 / 0046 / 0051 / 0052（0053 已登记，同步修正表头与待补清单）；M5.5 总验收与最终证据；按规则 8 删除 `docs/m5/`；门禁切「无里程碑」fail-closed 模式（`CURRENT_MILESTONE_DIR=""`；`evidence_version_dir` 去掉 `docs/m3` 回退）；`docs/README` 与根 README 同步；下一阶段入口。 | 全量门禁 + 最终证据；A/B/G 待修清零或转接受/延后；M5.5 exit 清单；`v0.12.20/result.md` |

> 顺延注记（2026-12-17）：B7 原定 v0.12.16，因该版本交付了两件计划外的用户实机缺陷修补（块分隔光标不落入、空白文档关闭即销毁，见 [ADR-0052](../decisions.md)）而顺延到 v0.12.17；同日 v0.12.16 自查又发现三处关窗健壮性问题（退出销毁可被挂起的 IPC 卡住、关窗重入窗口、一处仅测试使用的死导出），占用 v0.12.17 做热修。
>
> 拆分注记（2026-12-17）：B7 剩余义务按体量拆为三批——`v0.12.18` B7a 门禁可靠性与完备性、`v0.12.19` B7b A 类契约违反清零、`v0.12.20` B7c 债务收口与阶段验收。版本号顺延、不占 v0.12.1–4；顺序不变（§4 拆分规则）。B7b 若超出一个版本容量，按 §4 再顺延，B7c 随之顺延。

## 4. 依赖、拆分与顺序

- 依赖：B0 → 全部；B1 → B2；B2 → B6；B3 → B4；B7 最后。B5 与 B6 都依赖 B2，可交换，默认按上表执行。
- 拆分：B1/B2 或 B6 若超出一个版本容量，拆为两个版本，版本号顺延；顺序不变，不复用 v0.12.1–4。B5 若前端与 GPU 卫生互相拖累，可拆 GPU 卫生为独立补丁（仍须视觉/帧证据）。
- 每一批先更新 plan/debt/契约（如需要），再实现、测试、证据；不合入下一批的中间态。
- 发现新问题：阻塞当前批或契约/门禁违反 → 本批修；否则记入 `debt.md` 并标触发，不扩本批范围。

## 5. M5 关闭与 M5.5 退出

M5.5 在 B7 通过后结束，M5 一并关闭。退出清单：

1. M5 契约义务：编辑器 IR 迁移 + 双侧语料（v0.12.8/9）、呈现正确性（v0.12.14）+ 视图/属性接入（v0.12.15）完成；外部 13 类 oracle 等延后项有 ADR/债务记录与触发；`v0.12.1–4` 退役说明齐备。
2. 硬化：20k 首开、帧预算、锁边界、前端重复解析/第二真相、CRLF/watcher、GPU 卫生各有 before/after 与证据；硬门槛不回归。
3. 债务：A/B/G 待修清零或转接受/延后；C 类保留触发；每条闭合/接受有证据/四元组。
4. 文档/门禁：全绿；`docs/m5/README`、`plan`、`hardening`、`roadmap`、`debt`、`decisions` 对齐；无重复事实。
5. 收口：决定下一阶段；按维护规则 8 删除 `docs/m5/`，并同步 `CURRENT_MILESTONE_DIR`、`docs/README` 当前阶段表；若暂无下一阶段，在 `docs/README` 明示并调整门禁，不保留过期当前阶段。

## 6. 风险与明确不做

- 风险：tag 事实与远端不一致（B0 先核实）；TS IR 与 Rust 影子对拍/视觉零差异；R7 换代可能误放宽；锁边界改造死锁/竞态；B6 延后到硬化之后受前批改动影响；基线测量受负载影响；单人维护容量不足（按第 4 节拆分，不扩范围）。
- 明确不做/延后（范围级；四元组细则见 debt/ADR）：新功能/新里程碑/插件/多窗口/完整异步取消；拆 Session/连接池/FTS 重写/保存块级 diff；WebGL/WebGPU 编辑器、`backdrop-filter`/着色器动效、GPU 占用率目标；外部 13 类 oracle、20k 短查询优化、debt 清零、100% 解耦/覆盖、无测量支撑的微优化；G15 视觉漂移根因（除非 Profiler 证明收益）。
- 平衡规则见 [hardening.md](hardening.md) §6：每项须有可测收益或明确风险消除；收益不足/无法复现即不做；不新增门禁步骤；文档只新增 `hardening.md` 一份。
