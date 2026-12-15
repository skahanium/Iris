# M5.5 收口与硬化：范围、基线、债务与退出

> 契约：[spec.md](../spec.md)（v0.50）· [commands.md](../commands.md) · [roadmap §M5.5](../roadmap.md) · [debt.md](../debt.md) · ADR-0047 / ADR-0048 / ADR-0049 / ADR-0050（[decisions.md](../decisions.md)）
> 本文件是 **M5.5 的阶段宪章与基线**：回答「范围到哪、怎么算完、用什么量、债怎么管、哪些不做」。批次与验收在 [plan.md](plan.md)；进度状态在 [m5/README.md](README.md) 与 [roadmap §1.3](../roadmap.md)。**本文件不复述 debt 条目，也不写版本状态行。**

## 1. 定位

- M5.5 是 **M5 的子阶段（0.12.x 补丁序列）**，不是新里程碑。M5 已交付 v0.12.0 / v0.12.5 / v0.12.6；v0.12.1–v0.12.4 未发布退役（ADR-0047）。
- M5.5 做两件事：**M5 契约收口**（编辑器只读 IR、双侧语料、呈现正确性、视图/属性接入）+ **审计硬化**（索引首开/锁边界/CRLF/watcher、前端重渲染/IPC/第二真相、GPU 合成层卫生、门禁与债务）。
- 版本从 v0.12.7 起；全部补丁级、无新用户能力面；唯一新增只读 IPC 为 M5 已承诺的 `view.note_model`。M5.5 收口时 M5 一并关闭，随后按维护规则 8 删除 `docs/m5/`。

## 2. 范围与退出判据

**范围**：`v0.12.7` 盘账与基线 → `v0.12.8` IR 构建器 → `v0.12.9` 装饰层迁移/输入性能 → `v0.12.10` 首开/CRLF/watcher → `v0.12.11` 长任务锁边界 → `v0.12.12` 前端/GPU 卫生 → `v0.12.13` M5 呈现与视图收口 → `v0.12.14` 契约/门禁/债务与验收。细节见 [plan.md](plan.md)。

**退出判据**：

1. M5 契约义务完成，或经 ADR 明确延后并带可观测触发；`v0.12.1–4` 退役说明完整。
2. 性能硬门槛不回归；20k 首次打开、3 万字输入延迟、帧预算有基线/对照证据；不以结构指标冒充体验指标。
3. A/B/G 类待修债务清零或转接受/延后；C 类保留触发；每条闭合/接受有证据或四元组。
4. 文档/门禁全绿；无重复事实；`roadmap`/`README`/`debt`/`decisions`/`evidence` 对齐。
5. 下一阶段入口确定；`docs/m5/` 按规则 8 删除，`CURRENT_MILESTONE_DIR` 与 `docs/README` 同步。

## 3. 基线（v0.12.6 / 2026-12-15）

> 口径：release、单机同夹具、记录 OS/arch/commit/loadavg；输入延迟（keydown→rAF）与帧预算/绘制（keydown→paint）**分开记**；不合格的代用指标不得冒充。B0 重新实测后更新本节与 `evidence/v0.12.7/`。

**已有证据（只作对照，不作当前版本判定）**：

- 2k 无头（[v0.12.5 gates](evidence/v0.12.5/gates.txt)）：`index_2k_cold` 504ms（3000 篇，rebuild）；`save_30k` p95 14.6ms；`save_hub_1000_inbound` p95 20.7ms；`file_list` p95 26.5ms；`search_2k` p95 1.44–2.29ms；`view_query_2k` p95 0.71–2.38ms；`parse_doc` 30k P50 3.78ms、IR 0.86ms。**该次 loadavg=9.40，数字仅作趋势。**
- B0 实测（2026-12-15，Windows x86_64，release，20k 小文档语料 / 20,001 篇）：`open_20k=23.35s`、`verify_20k=1.80s`（`view_perf::open_20k_and_verify_baseline`）；这是 20k 首开/全量 verify 的首个基线，**不是** 20k/500MB 的 rebuild 口径。首开仍走串行 `reconcile`，B3（v0.12.10）以它为 before/after。
- GUI 三项（v0.11.8 记录，[roadmap](../roadmap.md)）：输入 P95 22.0ms/50ms、冷启动 887ms/1000ms、内存 149.5MB/600MB。**不是 v0.12.x 证据，需 B0 重测。**
- 20k：v0.11.10 rebuild 51.3s、FTS 下限约 45.7s；v0.12.0 加入 IR 后未复测；**20k 首次打开/对账/verify 无发布证据**。
- 帧预算（keydown→paint）：**当前无任何测量**（B40）；现有 `perf-gui.sh` 的 keydown→rAF 是输入延迟，不是帧预算。
- 静态事实：v0.12.6 编辑器常态路径 9 处全文 `toString()`、含 `$` 文档最多 5 次全量 `gfmParser.parse`；R7 旧白名单 10 文件；这些由 v0.12.8/9 收敛。

**B0 要补齐的测量**：

1. **20k 首次打开**：空库/已有索引两种，`Session::open_vault` 计时，记录 `reconcile` 与 `rebuild` 两条路径；同时记录 20k verify。B0 在 `view_perf` 增加 `open_20k_and_verify_baseline`（`perf-views.sh --full` 调用）；20k/500MB 仍由 `scale_20k_docs_500mb_budget` 单独观测。
2. **帧/绘制**：WebView2 用 CDP Performance/trace（或可复现的手动 trace），WKWebView 用 Web Inspector/Timelines；记录 keydown→paint 的 P50/P95 与样本数；与 keydown→rAF 分栏。B0 在 `DocEditor` 增加 **keydown→double-rAF 帧预算代理**（`perf_frame`，仅 `IRIS_TEST_PERF=1` 时采集，`perf-gui.sh` 输出 `frame_proxy_p95_ms`），**代理不是 paint**，不得声称帧预算达标；真实 paint 证据仍按上述平台工具补，`B40` 保持开启。
3. **当前 GUI 三项**：冷启动到可输入、内存、输入 P95，release 口径，记录平台/负载。
4. **20k 首开与 2k 基线**：同一机器、同一夹具；运行命令写入 `evidence/v0.12.7/result.md`。

**测量命令**：`bash scripts/perf-headless.sh`、`bash scripts/perf-views.sh --full`、`bash scripts/perf-gui.sh --strict`、`cargo test --release -p iris-core --lib scale_20k_docs_500mb_budget -- --ignored --nocapture`；帧/绘制按上条平台工具执行，脚本不得写死证据路径。

## 4. 债务政策

- **唯一台账**：技术债只写 [debt.md](../debt.md)；`plan.md` 只引用 ID；本文件不复述条目与根因。新增 ID 从下一可用号起（A68+ / B47+ / C38+ / G19+，以 B0 盘账时现有最大号为准）。
- **冻结**：M5.5 期间新债以 **A（契约违反）/ B（文档漂移）/ G（门禁盲区）** 为主；新 C 类（结构/性能）必须绑定本阶段某批次，或给出「可观测触发 + 代价/收益估计」，禁止「以后优化」空条目。
- **闭合**：每条闭合须有测试/提交/evidence/`file:line`；闭合后在主表压成一句并保留 ID 锚点；`result.md` 列出本批闭合 ID。
- **接受/延后**：必须写四元组——理由 / 代价与收益 / 可观测触发 / 复核点；写在 `debt.md`（或 ADR 重估触发），阶段收口复核一次，不搬运到其他文档。
- **盘账（B0）**：修正过期数字与状态（C1–C3、A65、ADR 表、architecture/design 计数、M5/roadmap 状态、tag 事实）；关闭纯文档债；逾期项逐条改已修/接受/延后/触发；不重写历史证据、不补造 dogfood/证据；`G13` 如实保留 PARTIAL 至收口。
- **不清零**：不追求全库 debt 清零；只处理 A/B/G + M5 相关 + 本阶段涉及的 C；其余 C 保留触发条件。
- **不设独立 audit/findings 文档**：审计结论由 `debt.md`（条目）+ `plan.md`（批次映射）+ 本文件（基线/口径）承担。

## 5. 渲染/GPU 边界

见 [ADR-0050](../decisions.md)。摘要：WebView 合成器自动 GPU 化是现状，Iris 的瓶颈在 CPU/布局；本阶段只做 **P0 测量**（B0）与 **P1 合成层卫生**（B5：`contain`/`content-visibility` 精准使用、替换 box-shadow/width 过渡、修页边注布局抖动、图片 `decoding="async"`、保持零全局 `will-change`，不给 CM6 编辑器乱加 `contain:paint`）。**不做** WebGL/WebGPU 编辑器、着色器/弹跳动效、`backdrop-filter`/vibrancy、GPU 占用率目标、发布版 `--disable-gpu`。WebGL2/WebGPU 只在未来图谱/大图/PDF 预览业务立项时按特性检测 + 回退评估；macOS 13 基线不依赖 WebGPU。

## 6. 平衡取舍与停止规则

- **停止规则**：每项须有可测收益或明确风险消除；收益小于成本、或无法在固定平台复现 → 记「不做/延后」，不继续磨；每批时间盒（目标 1–2 周），超时先缩范围，不扩成重写。
- **新增抽象**：至少两处使用，或替换一把真实锁/一段重复；不引 DI、状态框架、连接池、新状态库、新解析器、新 FTS 引擎；复杂度预算见 [architecture](../architecture.md) §6。
- **不新增门禁步骤**：只修数据、补现有门禁盲区、改现有脚本路径；不为文档体系造新脚本；文档只新增本文件一份；能用更新/删除解决的，不新建。
- **明确不做/延后**：新功能/新里程碑/插件运行时/多窗口/完整异步取消；拆 Session/连接池/FTS 重写/整篇保存块级 diff；WebGL/WebGPU 编辑器；`backdrop-filter`/着色器动效；外部 13 类 oracle；20k 短查询优化；debt 清零；100% 解耦/覆盖；无测量支撑的微优化；G15 视觉漂移根因（除非 Profiler 证明收益）。
- **触发复核**：明确不做项在阶段收口时复核一次；若触发出现，另立 ADR/批次，不顺手扩本批。

## 7. 单一事实来源与写入顺序

- 事实归属：契约 → `spec.md`/`commands.md`；边界/选型 → `architecture.md` + ADR；版本/状态 → `roadmap §1.3`；批次/验收 → `plan.md`；基线/测量 → 本文件 + `evidence/`；债 → `debt.md`；决策/不做 → `decisions.md`；真实使用 → `dogfood.md`。
- 写入顺序：ADR → spec（如需要）→ architecture/roadmap → debt → `m5/README` → `plan`/`hardening` → 根 README/`docs/README` → 代码/测试 → 证据；每批只更新本批涉及的文档。
- 状态行：`roadmap §1.3` 是版本状态唯一来源；`README`/`m5/README` 只做摘要并链接；`plan.md` 不写进度；`evidence/result.md` 只写结论并引用证据。
