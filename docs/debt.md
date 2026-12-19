# 技术债台账

> 唯一维护处（`docs/README.md` 维护规则 9）。其余文档的「已知残余」一律改为引用本文件，不复述。
> 字段：**编号 · 一句话 · 证据（文件:行号）· 处置**。**仍开放**的条目在 A/B/C/G 四表；**已了结**的只留编号锚点（末节），细节在 git 历史。
> **历史即删（维护规则 8）**：已修条目的证据、修复内容与实测数字不再堆在台账里；需要时 `git show` / `git log -S` 检出。编号锚点保留——`docs/` 与源码注释里仍有按编号的引用。
>
> 分类判据：**A 类 · 契约违反型**（契约写了、实现没达标）· **B 类 · 文档漂移型**（同一事实多处各写一遍）· **C 类 · 结构型**（规模 / 边界 / 死资产；记台账，不在补丁内动）。

## A 类 · 契约违反型（开放 13 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| A39 | **容器内 Math 块 / 跨行行内 Math 两侧未对齐**：comrak 在 `> $$`、列表内 `$$` 产 MathBlock，编辑器只按裸行扫描；`$a⏎b$` comrak 产 Math，编辑器行内扫描遇换行停止 | `src/editor/longform.ts:144-210` / `:251`；`crates/iris-core/src/parser.rs`（comrak math 选项） | **延后（v0.12.19 B7b，写四元组）**：理由——容器/跨行 Math 契约未定，inline widget 跨行需先验证 CM6 约束；代价/收益——改动跨解析与装饰层，本批收益低于回归风险；可观测触发——用户编辑容器内/跨行 Math 时报告错位，或语料加入对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后，不随 B7b 扩范围 |
| A40 | **行内代码不能跨块边界**：`inlineCodeRanges` 只以**空行**判块边界，仍会把跨围栏/标题/列表边界的反引号配对 | `src/editor/dialect.ts:216-265`（`:233-241` 注释只提空行） | **延后（v0.12.19 B7b，写四元组）**：理由——需要 GFM 树 InlineCode 边界或显式块边界，先与 A33 统一口径；代价/收益——跨树/块边界实现复杂，本批不扩范围；可观测触发——用户代码片段跨块边界被误配对，或 GFM 语料出现对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后 |
| A41 | **v0.11.23 后剩余非阻塞 Math 边界**：缩进 trailer `$$x$$⏎  ^abcde` 两侧不一致；容器内 fenced math 内核有 MathBlock、编辑器无 range；无管道表头单列表 / 脚注定义内 link-ref 等 Lezer 与 comrak 扩展差异；fenced math 在段落行后 + trailer 的 blockIds 徽记丢失 | `src/editor/longform.ts` / `blockIds.ts` / `dialect.ts`；`crates/iris-core/src/parser.rs` | **延后（v0.12.19 B7b，写四元组）**：理由——发布不阻塞，需按 A39/A40 记录并补语料；代价/收益——Math 边界长尾差异，本批只收口 A 类明确违反；可观测触发——用户报告 Math 边界错位、或双语料新增对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后并补语料 |
| A54 | **GFM 符合度无外部看守**：语料 expected 由内核自生成，发布门无 Markdown 检查（步数与顺序见 `AGENTS.md` 铁律 10） | [decisions.md](decisions.md) ADR-0051 | **延后（v0.12.14，ADR-0051 修订 ADR-0043 决定 8）**：现有固定夹具 + 注册表完备性门禁 + 双侧 IR 对拍继续承担看守；外部 13 类块级 oracle 明确延后，不伪造覆盖报告。四元组见 ADR-0051（触发：第二维护者 / GFM 升级争议；复核点：M5.5 收口（v0.12.20）复核，仍延后） |
| A71 | **外部 URL 点击打开未兑现**：spec §2.7.1 写「可点」，v0.12.14 起内部目标可跳转、外部 URL 只悬停不打开（用户裁决：不引入系统 opener 能力） | `src/editor/linkDisplay.ts`（`linkActivationExtension`）；`docs/spec.md` §2.7.1 点击口径 | **延后（v0.12.14）**：理由——打开外部 URL 需要系统 opener 能力，与「核心零网络 / 能力只属于插件」的铁律 2 与 I5 决策耦合，需先定能力边界；代价收益——放弃一键打开外链的便利，换取不引入新的系统能力面；可观测触发——用户明确要求打开外链，或插件能力面（I5）落地；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A73 | **mermaid 围栏口径三处分叉**：IR（Rust `syntax/build.rs` 与 TS `ir.ts`）用全等 `info == "mermaid"`，编辑器渲染与导出 `mermaid_body` 用前缀——` ```mermaid foo ` 在 IR 是 `code_fenced`、在编辑器与导出按 mermaid 处理 | `crates/iris-core/src/syntax/build.rs:258`；`src/editor/ir.ts:1103`；`crates/iris-core/src/export/filter.rs:143`；`src/editor/fenceRenderers.ts` | **延后（v0.12.14）**：注册表已按契约逐项登记匹配方式（`mermaid` 前缀 / `iris` 全等，spec §2.6 写死 iris 全等），未改 IR；理由——统一为前缀需改双侧 IR + 语料快照，超出 B6a 时间盒；代价收益——保留一处只影响 IR 消费方的口径差；可观测触发——出现依赖 `mermaid` 构造的 IR 消费方，或 GFM 升级争议；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A74 | **文首 / 文末空行只能单向前推**：块分隔光标守卫（v0.12.16）在文首空行上只能把光标推向前进方向、文末空行只能推向后退方向，于是「文首按 ←」「文末按 →」成为无操作 | `src/editor/blockGapCaret.ts`（`gapTarget`）；`src/editor/typography.ts` | **延后（v0.12.16）**：理由——零高行没有可停靠的落点，推向另一侧是唯一自洽的选择；代价收益——到头时该方向键不移动（与「文档开头 / 结尾」的心智一致）；可观测触发——用户要求在文首 / 文末空行上停靠编辑；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A75 | **手动创建的空 `未命名.md` 也会被销毁**：关闭标签的判定是「默认名 + 磁盘仅 ASCII 空白」，无从区分文件由外壳创建还是用户手动创建 | `src/shell/blankDoc.ts`（`isUntitledPath` / `isBlankText`）；`src/App.tsx`（`discardBlank`） | **接受（v0.12.16）**：理由——内容为空意味着没有数据损失，且名字与自动生成口径完全一致；代价收益——放弃「来源可区分」，换取判定可跨重启成立（记录来源的方案在重启后必然丢失）；可观测触发——用户反馈空白文档被误删；复核点——出现误删反馈时改为记录自动创建来源（vault 内可再生标记） |
| A77 | **GFM tagfilter 零实现**：comrak 1.2.0 已移除该扩展，编辑器不渲染 DOM，导出侧无契约 | `crates/iris-core/src/parser.rs` comrak 选项 | **延后**：理由——tagfilter 是 GFM 的安全过滤（禁 `<script>` 等），Iris 编辑器不渲染 DOM、导出走 Pandoc/Typst 各自过滤，当前无攻击面；代价/收益——引入需自实现过滤器并贯穿三端，收益低；可观测触发——出现原生 HTML 渲染或导出保真 HTML 的需求；复核点——下一次 GFM 符合度复核 |
| A78 | **单波浪线删除线两侧分叉**：GFM 允许 1–2 个 `~`，comrak 判 Strikethrough，lezer 只认 `~~` | `src/editor/markdownParser.ts`（`gfmParser`）；`crates/iris-core/src/parser.rs`（strikethrough 开） | **延后**：理由——lezer 的 `Strikethrough` 只认双波浪线，单 `~` 需自写扩展；代价/收益——为 GFM 边角形态引入自定义 grammar，收益低；可观测触发——用户报告 `~x~` 呈现与 GFM 不一致；复核点——下次 GFM 符合度复核 |
| A79 | **`_www.a.com` 自动链接两侧分叉**：comrak 认（GFM 允许 `*_~([` 前缀），lezer 因 `\w` 含下划线不认 | `src/editor/markdownParser.ts`；`crates/iris-core/src/parser.rs`（autolink 开） | **延后**：理由——lezer 自动链接的 `_` 边界限制，属上游行为；代价/收益——自写/替换 autolink 扩展收益低；可观测触发——用户报告 `_www.` 链接不可点；复核点——下次 GFM 符合度复核 |
| A80 | **实体判据编辑器比 comrak 宽**：`&notanentity;` 被 lezer 包成 `Entity`，comrak 视为字面文本 | `src/editor/htmlEntities.ts`；`src/editor/markdownParser.ts` | **延后**：理由——lezer 的 Entity 节点范围宽于 HTML5 实体表，编辑器侧有 `known` 判定可挡呈现（A61 已修）；代价/收益——改 grammar 或再加一层过滤，收益低；可观测触发——出现实体误呈现；复核点——下次 GFM 符合度复核 |
| A81 | **引用块 / 列表内表格编辑器无组件**：GFM 允许容器内表格，编辑器只渲染顶层表格 | `src/editor/dialect.ts`（顶层判定）；`src/editor/tableView.ts` | **延后**：理由——容器内表格需嵌套组件与嵌套表格的布局支持；代价/收益——改动大、收益低；可观测触发——用户在引用块 / 列表内写表格；复核点——下次 GFM 符合度复核 |


## B 类 · 文档漂移型（开放 11 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| B36 | `GATES_ALLOW_SKIP=1` 时 SKIP 不计入失败 | `xtask gates`（默认 SKIP 返回 **3**，不静默通过；`IRIS_ALLOW_SKIP=1` 才放行） | **接受（v0.12.20 B7c 复核）**：理由——默认 SKIP 返回 3，只有显式 `GATES_ALLOW_SKIP=1` 才放行；代价/收益——CI 偶发 SKIP 仍可放行，换取不把环境噪声当失败；可观测触发——证据出现 `skipped>0` 仍被当绿；复核点——M5.5 收口（v0.12.20）复核保留 |
| B37 | 已入库证据早于当前脚本 | 证据是历史快照 | **接受（v0.12.20 B7c 复核）**：理由——按维护规则 8 不重写已入库证据；代价/收益——老证据与现脚本口径可能不同，换取历史可追溯；可观测触发——需要用旧证据复核新结论；复核点——M5.5 收口（v0.12.20）复核保留 |
| B39 | **尺寸阶梯 token 仍不存在**（`width/height/max/min` 无 token 可走） | `src/design/tokens.css`（只有 `--sp-*` / `--lh-*` / `--fw-*` / `--row-h` / `--control-*`）；`xtask design-check`（尺寸阶梯无 token 判据） 不含这些属性 | **延后（v0.12.20 B7c 复核）**：理由——现有尺寸由 `--sp-*` / `--control-*` 表达，新增完整 `width/height` token 阶梯属设计语言扩展；代价/收益——无 token 可走，换取不新增一层未充分消费的 token；可观测触发——出现控件尺寸漂移或设计评审要求统一尺寸阶梯；复核点——下一阶段设计语言立项时 |
| B40 | **帧预算（keydown→paint）无任何测量** | 此前全仓 `PerformanceObserver` / `first-paint` / `long-animation-frame` / `INP` 零命中；`scripts/perf-gui.sh` 注释自陈「全仓仍无任何采样」 | **已修（v0.12.11）**：真实 keydown→paint 由 Event Timing API（`name=keydown` 的 `event` entry `duration`）采样：`src/editor/perfPaint.ts:27`（helper；`durationThreshold=16ms`，仅 ≥16ms 有 entry，故为有下限的趋势值）、`src/editor/DocEditor.tsx:510`（仅测试构建挂 observer）、`src/App.tsx:3188`（`perf_paint` marker）、`scripts/perf-gui.sh:225`（p95 输出）。macOS release 基线机 `m5/evidence/v0.12.11/perf-gui.txt` 记录 `paint_p95_ms`（`source=event_timing`、样本数/`ok=strict`/head/loadavg 见文件头）；`frame_proxy` 仍单独保留且不冒充。§4.2 16ms 目标线只记趋势、不阻断 | 已复核（v0.12.11）；每次 release GUI 性能复测沿用同口径（WebKit 不支持 Event Timing 时输出 unavailable，不得回退代理冒充） |
| B42 | 随包字体的**打包端到端未实测** | `src/shell/bundledFonts.ts:25-38`；`src-tauri/tauri.conf.json:31,39-42` | **延后（v0.12.20 B7c 复核）**：理由——需打包后 Windows 真机验收，平台发布未立项；代价/收益——打包端 `asset://` 与 `document.fonts` 加载未被实测，换取不伪造跨平台证据；可观测触发——Windows 真机验收立项或字体加载反馈；复核点——平台发布立项时 |
| B43 | `check-doc-links.sh` 不覆盖**反引号内**的仓库路径 | `xtask doc-check` 的链接检查（先剥行内代码再匹配 `](target)`） | **不做（v0.12.20 B7c 复核）**：理由——规划文档合法引用未来产物，一刀切「路径必须存在」会产假阳性，需先区分「验收清单」与「计划」两类文档；代价/收益——反引号内断链无机械看守，换取不误杀计划引用；可观测触发——反引号内路径造成实际断链/评审误判；复核点——需要文档类别标注时另立 |
| B45 | `platforms.md:56` 承诺的「字体加载失败时在状态栏提示」零实现 | `src/shell/bundledFonts.ts` 只 `console.warn`；`src/` 与 `crates/` 无字体回退的状态栏文案 | **延后（v0.12.20 B7c 复核）**：理由——补状态栏提示属新增用户可见能力面，需小版本；代价/收益——字体失败仅控制台告警，换取不越补丁契约面；可观测触发——字体加载失败反馈成为用户问题或状态栏入口设计落定；复核点——下一功能批次 |
| B46 | M4 验收清单的三件交付物不存在 | `scripts/manual-acceptance-v0.11.0.mjs` / `docs/m4/results.md` / `docs/m4/evidence/v0.11.0/` 全部不存在 | **作废**（M4 按 §0.18 以 v0.11.23 收口）：需求并入 `docs/m5/` 验收档案 |
| B48 | **v0.12.7 的 GUI 三项与帧预算代理未在基线机取得数值**（冷启动到可输入、内存、3 万字输入 P95、`perf_frame`） | `scripts/perf-gui.sh` 仅支持 macOS（`osascript` / `ps -axo`）；本机 Windows 的 Tauri 构建因钉住的 arm64 Pandoc 不可用（[platforms.md](platforms.md)） | **已修（v0.12.9）**：macOS 基线机 release 口径 `bash scripts/perf-gui.sh --strict` 通过，原始输出 `m5/evidence/v0.12.7/perf-gui.txt`（`ok=strict`；head/loadavg/样本数见文件头）；输入 P95 由 CUA 注入（本机 osascript 被 TCC 拒绝 1002），见 `m5/evidence/v0.12.9/result.md` | 已复核（v0.12.9 输入性能批前）；B40 真实 keydown→paint 已于 v0.12.11 由 Event Timing 补上，`frame_proxy` 仍仅代理 |
| B49 | **TS IR 的脚注定义体与 comrak FootnoteDefinition 边缘不完全同构**：`[^n]:` 空首行 + 缩进内容被 TS 子解析为 `code_indented` 而 Rust 为 `paragraph`；定义体内的方言构造（交叉引用/脚注引用等）未投影 | `src/editor/ir.ts` 的脚注体子文档解析；B1 双侧语料只覆盖普通/多行纯文本与内联样式脚注体 | **已修（v0.12.9）**：子解析前按 comrak 容器前缀规范化（续行剥引用前缀 + 4 列/列表内容缩进），坐标双表回映；定义体公式/块 ID/引用定义/方言投影对齐；footnote span 起点对齐 `contentOffset`，嵌套引用/列表/HTML/列表续行修正；+16 条双侧语料（footnote 共 17 条）。残余 3 类曾登记于 `m5/ir-allowlist.md`；**已修（v0.12.11）**：IR-ALLOW-1/2/3 脚注定义边界 tail 已对齐（`src/editor/ir.ts:743` `pushFootnoteTails` + `:1333` `isFootnoteBoundaryNode`），3 条最小样例已入双侧语料（全语料 68 条）、Rust IR 快照重生成、TS 全量严格对拍通过，allowlist 清零；见 `m5/ir-allowlist.md` 与 `m5/evidence/v0.12.11/result.md` | 已复核（v0.12.11）；Lezer 支持 FootnoteDefinition 或 B2 迁移消费 tail 时再评估是否删重切代码 |
| B50 | **散文状态行与 tag 事实的漂移无门禁**：规则 27 只覆盖 roadmap §1.3 的分支名列（`xtask doc-check` 规则 27 只覆盖 roadmap §1.3 的分支名列），`docs/README.md` / 根 `README.md` / 当前里程碑 README 的散文状态行不在检查面 | 本轮实测漂移（行号为订正前）：`docs/README.md:25-26`（已交付只到 v0.12.13、M5.5 区间写 –v0.12.14）、`docs/m5/README.md:3/35/36`（状态行仍写「v0.12.16 进行中」、已交付只到 v0.12.13、退役义务重编入 `8/9/13`）、`docs/m5/plan.md:1/42`（标题 –v0.12.16、B7 证据列写 `v0.12.16/result.md`）、`docs/m5/hardening.md:14`（范围末尾写 v0.12.16）、根 `README.md:7`（已交付只到 v0.12.13） | **接受残余（v0.12.20 B7c 复核）**：上述漂移已订正；机械断言不做——理由：散文解析脆弱、误报风险高于收益；代价/收益：接受散文状态行仍可能漂移，换取不引入脆弱正则；可观测触发：再次出现同类漂移并造成评审误判；复核点——下一阶段收口复核 |

## C 类 · 结构型（开放 25 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| C1 | `App.tsx` 3466 行 / 55 `useState` / 49 `useCallback` / 26 `useEffect` | `src/App.tsx` | M5.5 B5：`currentOffset`/面板状态下沉、Profiler 后评估；不整体重写 |
| C2 | 前端 11 个 >500 行文件 | `FileTree.tsx` 1464、`dialect.ts` 1348、`longformViews.ts` 1236、`blockIds.ts` **1103**、`ViewPane.tsx` 966、`DocEditor.tsx` 833、`tableGrid.ts` 767、`tableViews.ts` 725、`markerHide.ts` 583、`UnifiedSearch.tsx` 514、`PropertiesPanel.tsx` 513 | M5.5：只随 B2/B5 触及的边界拆，不按行数拆 |
| C3 | Rust **15** 个 >500 行文件（src 侧） | `index.rs` 4914、`parser.rs` 2675、`view.rs` 2595、`session.rs` 2476、`commands.rs` 2419、`export/filter.rs` 2075、`properties.rs` 1947、`write.rs` 1220、`vault.rs` 1120、`syntax/build.rs` 1066、`watcher.rs` 942、`syntax/registry.rs` 761、`resolver.rs` 724、`view_state.rs` 711、`export/mod.rs` 596 | M5.5：不按行数拆；仅按 B2/B3/B4 的真实边界（IR/索引/锁）处理 |
| C4 | 层级方向门禁已加、**拆分未做** | `xtask boundaries`（R6 跨层 import，v0.11.13 落地） | M5.5 B7a（v0.12.18）：判据已加固并分栏（值 / 类型依赖，见 G19）；**值依赖未清零**，见 C43；不搬大模块 |
| C5 | 命令分支测试**部分覆盖**：`view.addRow` / `doc.rename` / `doc.move` / `folder.create` 已有；`view.create` / `doc.delete` / `export.*` 仍零测试 | `src/__tests__/AppViewCommit.test.tsx:139,170`、`src/__tests__/App.test.tsx:375,383,1438-1450` | 推 M4（补剩余 3 组） |
| C6 | 零测试模块**部分收口**：`motion.ts` / `recentVaults.ts` 已有测试；`BoardPane.tsx` / `usePropertiesPanel.ts` 仍无 | `src/shell/__tests__/motion.test.ts`、`recentVaults.test.ts` | 推 M4 |
| C8 | `ViewPane` 列宽防抖**已覆盖**、**竞态仍无测试** | `src/shell/__tests__/ViewPane.test.tsx:280-308`（`it("C8：列宽防抖合并…")`） | 推 M4（补落盘期间再调宽 / 卸载后落盘 / 响应乱序） |
| C9 | `Registry.plugins_enabled` 只写不读 | `crates/iris-core/src/properties.rs:708,790,988` | 接受（ADR-0007/0011 的接缝，首个对外发布后启用） |
| C10 | `Actor::Plugin` 零生产构造 | `crates/iris-core/src/model.rs:14,23,56,65` | 同上 |
| C11 | `CommandVisibility` 从不校验 | `crates/iris-core/src/commands.rs:570`；`src-tauri/src/ipc.rs`（零命中） | 同上 |
| C14 | 4 个零引用 binding | `src/ipc/bindings/` | 接受（ts-rs 镜像，删除会与漂移门禁脱钩） |
| C24 | 脚本无自动化调用方 | `scripts/` 非 archive 脚本 32 个；真零执行点仅 `perf-release-blackbox.sh`（其余三处引用都是注释） | 推 M4（版本收口时归档；`scripts/archive/` 已归档 30 个） |
| C25 | `dogfood/` 146 文件已跟踪，与验收语料耦合 | `.gitignore`、5 处脚本 | 接受 |
| C28 | **窗口化假设等高行**：`ROW_PITCH = ROW_H + 1`（33px）写死 | `src/shell/FileTree.tsx:65,68,573-574,739-742,1077-1078`；视觉基线张数见 [design/README.md](design/README.md)「视觉回归」节 | M5.5 B5：仅当 Profiler/视觉 A/B 证明有必要时动；否则保留现状（非等高行的收益不足） |
| C30 | 内核丢弃有序列表信息（`NodeList` 整块不读） | `crates/iris-core/src/parser.rs:903` | 不做（v0.11.20）；触发：需要按列表类型检索 / 视图筛选 / 由内核生成导出时 |
| C33 | 表格源码内 Tab / Shift+Tab 无单元格导航 | `src/editor/listIndent.ts:336`（全局绑定）；`src/editor/tableViews.ts` 无 Tab 处理 | 不做（v0.11.20 用户裁定）；触发：表格编辑效率成为高频抱怨时 |
| C34 | `[[wikilink]]` 读取识别与写回标准链接未实现；v0.11.21 只保证已闭合原文不被剥离 | `crates/iris-core/src/parser.rs:674-677`（comrak wikilinks 未开，且 `collect_links` 只处理 Link/Image）；`src/editor/linkDisplay.ts` 零 wikilink 分支 | 推 1.x 迁移命令（ADR-0040）；触发：迁移器开工或用户要求立即读取/转换 |
| C35 | 折叠后的块分隔空行**不能点击、也不会被上下方向键停留**（0 高行没有可命中的高度，光标不会掉进看不见的行；段间空白靠块首 Backspace 合并或源码模式编辑） | `src/editor/editor.css` 的 `.cm-ink-block-gap`；`src/editor/typography.ts::isBlockGapLine` | 接受（v0.12.5，ADR-0045）；触发：用户要求“鼠标点进段间空行”或需要可见的空行作为留白时，评估“显示块分隔空行”开关或 1px 命中区 |
| C36 | **loose list 项间空行不折叠**（与顶层空行不同，它是列表结构；折叠会抹掉 tight / loose 的呈现差异） | `src/editor/typography.ts::isBlockGapLine`（两侧节点跨行即不折） | 保守不做（v0.12.5）；触发：用户要求“列表项之间也只显示一行”时，先确认 loose 语义呈现是否可接受 |
| C37 | **段内硬换行无键位**：Shift+Enter 是软换行（导出并回一行）；硬换行要行尾 `\` 或两空格，且 §3.1 要求标记可见 | `src/editor/blockIds.ts` 的 Enter 绑定；`@codemirror/lang-markdown` 的 Enter 命令会吃掉尾随空格 | 不做（v0.12.5）；触发：用户要求“导出保留手动断行”→ 另立硬换行键位 / 导出映射决策 |
| C38 | **单 `Mutex<Indexer>` + 长任务持锁**：export 在 session 锁内跑 Pandoc/Typst；rebuild 全程持 index 锁；保存先拿 session 锁再等 index 锁；open_vault 持双锁对账 | 旧 `src-tauri/src/ipc.rs:125-170`、`crates/iris-core/src/session.rs:152-160,977-989,1881-1884`、`commands.rs:963-974` | **已修（v0.12.11，ADR-0049）**：`CommandDescriptor.long_running`（`commands.rs:33`；index.rebuild/verify、export.*、app.openVault）替代 `LONG_OPS`；`ipc.rs:133` 按元数据只锁内取 parts、锁外执行；`session.rs:381` `export_doc_with`、`:1972` `rebuild_index_with` 按批释放 index 锁、`:132/:150/:1951` openVault begin/run/finish 把对账移出 session 锁；进度经 `event.rs::with_progress_forwarder` 不在 index 锁内 emit（rebuild 批间直接 emit）。锁作用域测试：`session.rs::tests::open_vault_begin_exposes_state_and_progress_off_lock_thread`、`rebuild_index_with_releases_lock_between_batches`，`src-tauri/src/ipc.rs::tests::open_vault_reconcile_does_not_block_doc_read`、`export_runs_outside_session_lock`；不拆 Session/不引连接池。见 `m5/evidence/v0.12.11/result.md` / `m5/evidence/v0.12.11/gates.txt` | 已复核（v0.12.11）；后续多窗口/插件/真实取消需求出现时按 ADR-0049 重估 |
| C39 | **`parser ↔ syntax::build ↔ properties` 生产环；索引路径白算 IR** | `crates/iris-core/src/parser.rs:108-109,193-204`、`syntax/build.rs:15,826`、`properties.rs:134`；30k parse P50 3.78ms / IR 0.86ms | **待修（M5.5 B1/B3 按实测决定）**：索引/rename/session 不消费 `parsed.syntax`；若 20k rebuild 回退明显，拆 core parse 与按需 IR；不为此搬大模块 |
| C41 | **docx 文本层抽取对多行代码块不断行**：Pandoc 把围栏代码块写成同一段落内的 `<w:br/>`，`docx_text_layer` 只拼 `<w:t>` 不插行，`fixture-view.docx.txt` 里三行 `iris` 查询粘成一行（导出产物本身正确） | `crates/iris-core/tests/export_pipeline.rs`（`docx_text_layer`）；`tests/golden/m3-export/expected/fixture-view.docx.txt` | 推后续补丁：`docx_text_layer` 遇 `<w:br/>` 插行后重生成全部 `.docx.txt` 基线（三件套 + view）；触发：下次导出金样重拍 |
| C43 | **R6 值依赖未清零**（v0.12.18 B7a 收窄 C4）：`editor→shell` 的 `NARROW_MAX`（longformViews）/ `motionMs`（DocEditor）、`shell→editor` 的 `errorText`（ViewPane）、`ipc→editor` 的 `renderMermaidSvg`（exportAssets）、`editor→ipc` 的 `assetUrl` / `executeCommand` / `linkCandidates` 仍是运行时值依赖 | `scripts/check-boundaries.sh` 的 `R6_ALLOW_VALUE`（6 条） | **延后（v0.12.18）**：理由——清零需把值下沉到公共模块或改模块归属（`errorText` 在 `usePanelQueries.ts` 已有第二份实现），属搬模块而非补丁；代价与收益——接受三层仍有 6 条值依赖，换取不引入新抽象、不动模块边界；可观测触发——出现第二处消费同一值依赖，或层级方向造成真实缺陷（循环 import / 初始化顺序）；复核点——B7c 阶段验收 |
| C44 | **`src/editor/tableCellInline.ts` 自建第二解析器（登记放行，待拆）** | `src/editor/tableCellInline.ts:14,18`：`import { GFM, parser as baseParser } from "@lezer/markdown";` / `const cellParser = baseParser.configure([GFM]);` —— 违反「语法识别单入口」（spec I11 / R7 精神），属**既有偏离**；`scripts/check-boundaries.sh` R7 将它（`src/editor/tableCellInline.ts`）与唯一 parser 定义处（`src/editor/markdownParser.ts`）一起具名登记放行，其余文件禁止从 `@lezer/markdown` 取 `parser` 或调用 `.configure(...)` 构造解析器 | **登记放行，待拆（v0.12.20 B7c）**：先加门禁再拆（同 C4 处置范式）——理由：本轮收口不做行为面改动，迁移单元格解析器需双侧语料与视觉复验；代价：「单入口」在表格单元格内联这一支上仍不成立；可观测触发：单元格内联语法与 IR/内核出现语义漂移，或下次触碰 `tableCellInline.ts` / R7 判据时；复核点：下一阶段收口复核（与 C4 同批复核） |

## 门禁覆盖盲区（开放 5 项）

| # | 契约 | 现状 | 处置 |
|---|---|---|---|
| G0 | spec §4.1 性能预算在发布门里零测量（步数与顺序见 `AGENTS.md` 铁律 10） | `xtask perf`（实跑 bench + 2k `view_perf` 五项 + `search_2k_p95_budget` + crash/disk-full） | **接受残余（v0.12.20 B7c 复核）**：理由——2k 五项与 bench 已进发布门，20k 与 GUI 三项需专门测量装置；代价/收益——20k/GUI 不在每版发布门，换取不把重测量引入发布门步骤；可观测触发——性能硬门槛回归争议或 20k 场景成为验收焦点；复核点——下一阶段性能测量立项 |
| G4 | 平台承诺（铁律 7）只查过期措辞 | `xtask doc-check`（规则 2 已删——平台承诺只查过期措辞）；`docs/platforms.md` 在检查面内但只查措辞 | **延后（M5.5 不扩门禁）**：需要真实平台承诺漂移事件再评估；基线已覆盖 spec §4 平台口径 |
| G10 | 只跑 commit 层的路径无行为验证 | （v0.12.21 已删：CI 重写为三 job，不再有变更集路由——见 ADR-0054） | **接受（v0.12.20 B7c 复核）**：理由——门禁分层是 ADR-0032 的设计取舍，改动风险由人工评审承担；代价/收益——纯 commit 路径不自动跑行为验证，换取秒级反馈；可观测触发——commit 层路径连续引入行为回归；复核点——下一阶段复核分层路由 |
| G13 | **M4 DoD「连续一周只使用 Iris」未达成** | `docs/m4/dogfood.md` 只有第 1 天；`docs/m5/dogfood.md` 目前仅 1 条开档记录 | **PARTIAL / 接受（v0.12.20 M5.5 收口）**：理由——M4 未达成，M5.5 期间仅 1 条开档记录，不能补写、不能伪造；代价/收益——接受连续使用证据缺失，保留如实记录；可观测触发——后续里程碑要求 dogfood 证据；复核点——下一阶段收口 |
| G20 | **只读 IPC 表 / 事件 payload / registry→execute 完备性无机械对拍** | `src-tauri/src/main.rs:50-76` 的 27 个 handler、`docs/commands.md` 只读 IPC 表、`ipc.rs:812-853` 事件桥、`commands.rs:614-977` 静态 match；新增项需改 5 处 | **已修（v0.12.18 B7a）**：`scripts/check-doc-sync.sh` 规则 28a/28b/28c（挂进既有步骤，不新增发布门步骤；步数与顺序见 `AGENTS.md` 铁律 10）——28a 只读 IPC 表 ∪ 测试专用 IPC 表 ↔ `main.rs` 的 `generate_handler!`（实测 27 ↔ 27）；28b `ipc.rs::attach_event_bridge` 的事件名与 payload 键 ↔ commands.md 事件表（8 ↔ 8），前端 `listenKernel("…")` 订阅名 ⊆ 事件表（7 条）；28c `registry()` id ↔ `execute` 的 `match id` 臂（按 `|` 拆分，36 ↔ 36）。自检各含一致态 + 负向夹具。**未做**：参数键对拍（按收益取舍） |

## ADR 重估触发（57 个 ADR）

> 判定：**未触发**（条件不成立）/ **已触发·已兑现**（条件成立且已有版本兑现）/ **已触发·未处置**（条件成立但未做）。
> 「触发条件」列用分号分隔同一 ADR 的多条触发。

| ADR | 触发条件（摘要） | 判定 | 说明 |
|---|---|---|---|
| 0001 | 信创用户需求 + 有人愿承担 Linux 维护 | 未触发 | `platforms.md` 仍只承诺 macOS / Windows |
| 0002 | Typst 1.0 发布或破坏性升级；CJK/表格无法绕过 | 未触发 | typst 0.15.1（`export-pins.json`） |
| 0003 | 插件运行时落地、多窗口、共享 vault 竞态 | 未触发 | 插件运行时排首个对外发布后 |
| 0004 | 系统性 ID 错配且语料无法收敛 | 未触发 | 语料全绿 |
| 0005 | 必须支持符号链接别名；平台归一化改变 | 未触发 | |
| 0006 | Windows 发布前需 ACL 承诺；元数据丢失报告 | 未触发 | Windows 真机验收前（未立项） |
| 0007 | 插件运行时开工、多窗口、非宿主调用者 | 未触发 | |
| 0008 | 必须保留旧时间戳；对账改全量 hash | 未触发 | `index.verify` 是显式命令，不改常态对账 |
| 0009 | M2 注册表编辑 UI 开工；跨 vault 共享 | 已触发·已兑现 | 后移由 ADR-0013 / ADR-0019 承接 |
| 0010 | 20k 索引体积 ×3；短查询 20k 不可接受；正则/模糊/语义搜索 | 未触发 | 20k 预算实测过（`v0.4.1`） |
| 0011 | 插件运行时开工；非宿主调用者；多窗口 | 未触发 | |
| 0012 | 多跳关联 / 图遍历需求 | 未触发 | |
| 0013 | M3 评估；手编 `iris.yaml` 真实痛点 | 已触发·已兑现 | ADR-0019 承接（后移 M4+） |
| 0014 | 跨 vault 共享视图状态 | 未触发 | |
| 0015 | 一视图混合多行类型；多看板分组字段 | 未触发 | `group` 单字段 |
| 0016 | 期刊模板记法 / 必须用 Lua filter | 未触发 | 黄金样例覆盖 |
| 0017 | 长文表格频率超预期；CM6 表格成熟方案 | 未触发 | 表格全量路径已开（R3 关闭） |
| 0018 | 报告需要贴视图结果 | 未触发 | 视图块导出仍退化 |
| 0019 | 手编 `iris.yaml` 阻塞痛点；M4 dogfood 提出 | 未触发 | M4 未开始 |
| 0020 | 编译时间/体积瓶颈；独立发布无导出版内核 | 未触发 | `export-pdf` 特性仍在 |
| 0021 | v0.6.0 合并紧凑档与窄屏档为「响应式分档」；第三档评估 | 已触发·已兑现 | `spec.md:363-367`（v0.41 合并；<400px 裁定不做） |
| 0022 | 附件显示限单文件；Windows asset 行为不一致 | 未触发 | 按目录放行 |
| 0023 | `<Button>` 组件层落地后可收敛图标清单 | 已触发·已兑现 | v0.6.0 S4 删除手维护 `ICON_BUTTON_SELECTORS` |
| 0024 | mermaid `htmlLabels` 语义变化；新 foreignObject 形态 | 未触发 | |
| 0025 | v0.6.0 后 M4 发现某条 §3.5 不可实现 | 未触发 | |
| 0026 | Windows 真机 8 向缩放/最大化异常 | 未触发 | Windows 真机验收未立项 |
| 0027 | v0.7.0 发现 §3.1/§3.5 条款不可实现；M4 dogfood 暴露语法呈现问题 | 未触发 | |
| 0028 | M4 dogfood 暴露语法问题；v0.44 条款不可实现 | 未触发 | |
| 0029 | 需要「整篇文档级」章节编号开关；关闭态与 `{-}` 分歧 | 未触发 | 应用级开关已够 |
| 0030 | 高密度视图失去结构感；字体随包受阻 | 已触发·已兑现 | ① 数据表格专属结构线 v0.11.0 开；② 字体随包 v0.11.0 交付、v0.11.4 补屏内消费。残余见 B42 |
| 0031 | 补丁被用来装小版本能力；`branch-` 前缀与 CI glob 冲突 | 已触发·已收口 | v0.9.1 曾未合入/未打 tag；2026-12-10 四个版本线性合入并打 tag（见 §0.1） |
| 0032 | 改用 PR 流程；CI 恢复视觉回归信号 | 未触发 | CI 仍不跑 release 层 |
| 0033 | 数据表格单开一类结构线 | 未触发 | 沿用 ADR-0030 的重估点 |
| 0034 | 规则 22 豁免清单两次版本内未下降；规则 7 术语黑名单误拦合法描述；M4 完成设计语言修订后规则 22 白名单须随新 token 语义重写 | 已触发·已兑现（第三条） | v0.11.0 的 ADR-0036 决定「规则 22 `HOVER_OK` 按底面重写」；前两条未触发 |
| 0035 | dogfood 反馈浅色读不出层级；M4 保留 hover 提亮极性则规则 22 改按底面白名单；字体随包在 M4 受阻则回 ADR-0030 字体条款 | 已触发·已兑现（后两条） | ② v0.11.0 改压暗极性 + 规则 22 按底面；③ v0.11.1 经镜像取得字体、v0.11.4 补屏内消费。第①条未触发（dogfood 只有 1 天） |
| 0036 | dogfood 反馈压暗 hover 不够明显；第三层面在深色下失衡；数据表格列线在窄屏太密 | 未触发 | 三条全部以 dogfood 反馈为条件，而 `docs/m4/dogfood.md` 只有第 1 天且汇总五维全为「待评」——**本 ADR 的重估触发在 M4 内无法验证** |
| 0037 | dogfood 反馈删除需要撤销；⌘F 与 ⌘⇧F 语义分界混淆；视图空态引导入口不够醒目 | 未触发 | 同 ADR-0036。注：`doc.delete` 的 ⌘K 入口已在 v0.11.4 归入 `PALETTE_HIDDEN_IDS` |
| 0038 | 同屏两分区结果互相挤压 → 改文档/内容标签切换；「边输边筛树」被怀念 → 评估统一搜索文档分区加实时树内预览；命令面板砍项出现高频手发 → 修入口而非加回面板；文件行无日期影响「最近改了什么」的感知 → 评估在 ⋯ 菜单或状态栏补修改时间 | 未触发 | 四条均以 dogfood 反馈为条件（v0.11.19 统一搜索刚落地） |
| 0039 | 全角空格输入辅助被抱怨 → 加应用级开关而不是删掉辅助；Tab 吞掉造成键盘可达性问题 → 评估 Esc 后放行 Tab；需要中文序号列表 → 另开版本按 C 方案做方言扩展（先改 spec §2.7 并给齐三形态）；有序列表需要保留源序号 → 缩进/退层时同步重排源序号 | 未触发 | 四条均未收到反馈（v0.11.20 刚落地）；第 3 条与 C30 相关 |
| 0040 | 1.x 迁移命令开工，或用户要求立即读取/转换 wikilink | 未触发 | 见 C34 |
| 0041 | 用户需要 `<caption>` 保真时扩展 HCell/表模型；comrak math 行为升级时重跑语料 | 未触发 | 见 A34 / A41 |
| 0042 | 需要行内公式跨行渲染时，先解决 inline widget 跨行装饰限制；需要严格 HTML 属性保真时扩展 HCell | 未触发 | 见 A39 / A38 |
| 0043 | IR 重建 3 万字 P95 > 8ms 或输入延迟硬门槛回归；lezer / comrak 大版本改变语法树形状且语料无法消化；M5.5 B2 / v0.12.9 迁移出现无法解释的视觉差异；需要行内全量 oracle 或第二套解析引擎 | 未触发 | 见 A49–A54 / G18；v0.12.x 逐版判定 |
| 0044 | Pandoc 升级改变 `autolink_bare_uris` 边界口径（尤其 CJK 标点）；M5.5 B2 / v0.12.9 编辑器接入 IR 后 `www.` 呈现与导出口径分叉；frontmatter 严格子集扩展到能覆盖坏 YAML | 未触发 | 见 A55–A66 |
| 0045 | 用户要求导出保留段内手动断行；出现依赖「空行可见 / 可点击」的工作流；真机或视觉回归发现折叠造成光标 / 滚动异常 | 已触发·已兑现 | v0.12.16 真机反馈左右 / 词级 / 指针落入零高行；ADR-0052 以纯选择集事务守卫兑现意图（未改 block widget / 未整体回滚）；其余两条未触发 |
| 0046 | pnpm / Node 升级节奏加快导致 `packageManager` 频繁冲突；`__MACOSX` 目录在 file_list 中造成实际困扰 | 未触发 | Node 26 / pnpm 12.26.0 钉版与 `.npmrc` 仍一致；`__MACOSX` 未见实际困扰 |
| 0047 | M5 义务无法在 v0.12.1–4 交付，或版本顺序/文档体系冲突；M5 未收口而需新阶段 | 已触发·已兑现 | v0.12.7 开档：v0.12.1–4 退役重编为 M5.5（v0.12.7+） |
| 0048 | TS IR 与 Rust 无法在语料上对齐；视觉回归无法解释；需要第二解析入口 | 未触发 | 见 A66 / G17 / B2 |
| 0049 | 多窗口/插件/真实取消需求出现；锁测试证明批间一致性无法保持 | 未触发 | 见 C38 / M5.5 B4 |
| 0050 | 图谱/大图/PDF 预览业务立项；真实 GPU 渲染收益被证明 | 未触发 | 见 ADR-0050；M5.5 只做测量与合成层卫生 |
| 0051 | 出现第二维护者；出现 GFM 升级争议（lezer / comrak 行为差异无法由固定夹具判定） | 未触发 | B7c 复核仍无第二维护者或 GFM 升级争议；A54 继续延后 |
| 0052 | 需要把光标停在块分隔空行上（显示块分隔空行开关）；真机（WKWebView）仍见两条竖线；用户反馈空白文档被误删 | 未触发 | 三项触发截至 B7c 均未出现；v0.12.17 关窗热修未改判定 |
| 0053 | 用户决定立项 v1.0.0 / v1.1；出现对外分发硬需求（签名与公证、安装包分发、许可决定）；第二维护者加入需要 semver 承诺 | 未触发 | v1.0.0 与阶段序列解绑（ADR-0053）；每次阶段收口复核「是否有立项依据」 |
| 0054 | `crates/xtask` 行数超过它替代的脚本 + Python 行数；xtask 成为需频繁修改的业务逻辑 | 未触发 | 行数：xtask ~4k / 旧脚本 19k+；规则仍以「载体」为主 |
| 0055 | 需要验证 PDF 版式（字体嵌入、分页、断行）的回归；PDF 文本内容出现用户可见错乱 | 未触发 | pypdf 与 `fixture.pdf.txt` 已删；仅保留编译/非空/字体嵌入断言 |
| 0056 | spec §6 再次超过 30 行 | 未触发 | §6 现为每版本一行（v0.50 一行概括 v0.12.0–v0.12.21） |
| 0057 | 出现可稳定在 CI runner 上复现的 GUI 性能判据 | 未触发 | GUI 性能无自动门；人工发布前验收 |

## 已接受的债（不再追踪）

> 本表是 A/B/C/G 各表「接受 / 不做」条目的**索引**，不重复陈述理由；新增接受项须同时在主表登记。

| 项 | 主表条目 | 理由 |
|---|---|---|
| 4 个零引用 binding | C14 | ts-rs 完整镜像；删除会与「bindings 漂移」门禁脱钩 |
| `Actor::Plugin` / `plugins_enabled` / `CommandVisibility` 未消费 | C9 / C10 / C11 | ADR-0007 / ADR-0011 刻意冻结的插件接缝；`architecture.md:167`「立边界，不建运行时」 |
| `LEGACY_ALLOW` 剩余 9 条 | C21（已收口，保留 3 条复核后条目） | 语义必要（visually-hidden `-1px`、透明占位、虚线环、3px callout 色条等） |
| 已入库证据早于当前脚本 | B37 | 证据是历史快照，按维护规则 8 不重写 |
| `m3e/results.md` / `m1a/results.md` 中的过期数字 | B9 / B14 | 历史档案已随 v0.11.18 删除；改期事实记本台账 |
| `dogfood/` 已跟踪 | C25 | 被 5 处验收脚本强依赖，迁移需独立评估 |
| 只跑 commit 层的路径 | G10 | 门禁分层是 ADR-0032 的设计取舍 |
| `check-doc-links.sh` 不覆盖反引号内路径 | B43 | 规划文档合法引用未来产物；需先区分「验收清单」与「计划」两类文档 |
| `FileTree` 的 `entries` prop 不稳定化 | G15 | 收益与代价不对等；`memo(FileTree)` 与 10 个 `useCallback` 一并搁置 |
| `v0.12.6` 无独立 evidence | B47（已修；此项仍接受） | 历史缺口不回填假证据；v0.12.7+ 每版至少 `result.md` |
| GUI 三项与帧代理数值待 macOS 基线机 | B48 | 平台限制；v0.12.9 输入性能批复核前补齐，不伪造数值 |


## 已了结条目（编号锚点，细节见 git 历史）

> 以下编号已了结，按 [debt.md](debt.md) 的单处原则只留编号锚点：`docs/` 与源码注释里仍有按编号的引用，删号会打断它们。
> 细节（证据、修复内容、实测数字）在 git 历史（`git log -S` / `git show`）。

| 编号 | 状态 |
|---|---|
| A0 | 已修 · v0.11.13 |
| A1 | 已修 · v0.10.2 |
| A2 | 已修 · v0.10.2 |
| A3 | 已修 · v0.10.2 |
| A4 | 已修 · v0.10.2 |
| A5 | 已修 · v0.10.2 |
| A6 | 已修 · v0.10.2 |
| A7 | 已修 · v0.10.2 |
| A8 | 已修 · v0.10.2 |
| A9 | 已修 · v0.10.2 |
| A10 | 已修 · v0.10.2 |
| A11 | 已修 · v0.10.2 |
| A12 | 已修 · v0.10.2 |
| A13 | 已修 · v0.10.2 |
| A14 | 已修 · v0.10.2 |
| A15 | 已修 · v0.10.2 |
| A16 | 已修 · v0.10.2 |
| A17 | 已修 · v0.10.2 |
| A18 | 已修 · v0.10.2 |
| A19 | 已修 · v0.12.19 |
| A20 | 已修 · v0.12.19 |
| A21 | 已修 · v0.12.19 |
| A22 | 已修 · v0.12.19 |
| A23 | 已修 · v0.10.2 |
| A24 | 已修 · v0.10.2 |
| A25 | 已修 · v0.10.2 |
| A26 | 已修 · v0.10.2 |
| A27 | 已修 · v0.11.20 |
| A28 | 已修 · v0.11.21 |
| A29 | 已修 · v0.11.21 |
| A30 | 已修 · v0.11.21 |
| A31 | 已修 · v0.11.22 |
| A32 | 已修 · v0.11.22 |
| A33 | 已修 · v0.11.22 |
| A34 | 已修 · v0.11.22 |
| A35 | 已修 · v0.11.23 |
| A36 | 已修 · v0.11.23 |
| A37 | 已修 · v0.11.23 |
| A38 | 已修 · v0.11.23 |
| A42 | 已修 · v0.12.19 |
| A43 | 已修 · v0.12.19 |
| A44 | 已修 · v0.12.19 |
| A45 | 已修 · v0.12.19 |
| A46 | 已修 · v0.12.19 |
| A47 | 已修 · v0.12.19 |
| A48 | 已修 · v0.12.19 |
| A49 | 已修 · v0.12.0 |
| A50 | 已修 · v0.12.14 |
| A51 | 已修 · v0.12.14 |
| A52 | 已修 · v0.12.14 |
| A53 | 已修 · v0.12.14 |
| A55 | 已修 · v0.12.0 |
| A56 | 已修 · v0.12.0 |
| A57 | 已修 · v0.12.0 |
| A58 | 已修 · v0.12.0 |
| A59 | 已修 · v0.12.0 |
| A60 | 已修 · v0.12.0 |
| A61 | 已修 · v0.12.0 |
| A62 | 已修 · v0.12.0 |
| A63 | 已修 · v0.12.0 |
| A64 | 已修 · v0.12.0 |
| A65 | 已修 · v0.12.0 |
| A66 | 已修 · v0.12.8 |
| A67 | 已修 · v0.12.0 |
| A68 | 已修 · v0.12.10 |
| A69 | 已修 · v0.12.12 |
| A70 | 已修 · v0.12.12 |
| A76 | 已修 · v0.12.18 |
| B1 | 已修 · v0.10.1 |
| B2 | 已修 · v0.10.1 |
| B3 | 已修 · v0.10.1 |
| B4 | 已修 · v0.10.1 |
| B5 | 已修 · v0.10.1 |
| B6 | 已修 · v0.10.1 |
| B7 | 已修 · v0.10.1 |
| B8 | 已修 · v0.10.2 |
| B9 | 已修 · v0.10.2 |
| B10 | 已修 · v0.10.1 |
| B11 | 已修 · v0.10.1 |
| B12 | 已修 · v0.10.1 |
| B13 | 已修 · v0.10.1 |
| B14 | 已修 · v0.10.1 |
| B15 | 已修 · v0.10.1 |
| B16 | 已修 · v0.10.1 |
| B17 | 已修 · v0.10.1 |
| B18 | 已修 · v0.10.1 |
| B19 | 已修 · v0.10.1 |
| B20 | 已修 · v0.10.1 |
| B21 | 已修 · v0.10.1 |
| B22 | 已修 · v0.10.1 |
| B23 | 已修 · v0.10.1 |
| B24 | 已修 · v0.10.2 |
| B25 | 已修 |
| B26 | 已修 · v0.10.1 |
| B27 | 已修 · v0.11.18 |
| B28 | 已修 · v0.10.1 |
| B29 | 已修 · v0.12.20 |
| B30 | 已修 · v0.10.1 |
| B31 | 已修 · v0.10.1 |
| B32 | 已修 · v0.10.1 |
| B33 | 已修 · v0.10.1 |
| B34 | 已修 · v0.10.1 |
| B35 | 已修 · v0.10.1 |
| B38 | 已修 · v0.12.20 |
| B41 | 已修 · v0.11.4 |
| B44 | 已修 · v0.12.20 |
| B47 | 已修 · v0.12.7 |
| B51 | 已修 |
| C7 | 已修 |
| C12 | 已修 · v0.11.8 |
| C13 | 已修 · v0.10.2 |
| C15 | 已修 · v0.11.4 |
| C16 | 已修 · v0.12.20 |
| C17 | 已修 · v0.10.1 |
| C18 | 已修 · v0.10.2 |
| C19 | 已修 · v0.10.2 |
| C20 | 已修 · v0.10.2 |
| C21 | 已修 · v0.10.2 |
| C22 | 已修 · v0.11.2 |
| C23 | 已修 · v0.10.1 |
| C26 | 已修 · v0.12.20 |
| C27 | 已修 · v0.10.1 |
| C29 | 已修 · v0.12.14 |
| C31 | 已修 · v0.12.15 |
| C32 | 已修 · v0.12.0 |
| C40 | 已修 · v0.12.10 |
| C42 | 已修 · v0.12.18 |
| G0b | 已修 · v0.11.7 |
| G0c | 已修 · v0.11.7 |
| G0d | 已修 · v0.11.7 |
| G0e | 已修 · v0.11.7 |
| G1 | 已修 · v0.10.1 |
| G2 | 已修 · v0.10.1 |
| G3 | 已修 · v0.10.1 |
| G5 | 已修 · v0.12.20 |
| G6 | 已修 · v0.12.20 |
| G7 | 已修 · v0.10.1 |
| G8 | 已修 · v0.10.1 |
| G9 | 已修 · v0.10.1 |
| G11 | 已修 · v0.10.1 |
| G12 | 已修 · v0.11.6 |
| G14 | 已修 · v0.11.15 |
| G15 | 已修 · v0.12.12 |
| G16 | 已修 · v0.12.9 |
| G17 | 已修 · v0.12.9 |
| G18 | 已修 · v0.12.0 |
| G19 | 已修 · v0.12.18 |
| G21 | 已修 · v0.12.7 |
| G22 | 已修 · v0.12.12 |
| G23 | 已修 · v0.12.18 |
| G24 | 已修 · v1.0.0 |
