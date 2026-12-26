---
kind: record
owner: skahanium
review_when: 债务条目新增、闭合或判定时
---

# 技术债台账

> 本文回答：哪些技术债仍开放、证据在哪、处置是什么。
> 本文不回答：决策理由与重估触发（见 [decisions.md](decisions.md)）；现行契约（见 [spec.md](spec.md)）。

- 唯一维护处（[README.md](README.md) 维护规则 9）。其余文档的「已知残余」一律引用本文件，不复述。
- 字段：**编号 · 一句话 · 证据（文件:行号）· 处置**。仍开放的条目在 A / B / C / G 四表；已了结的只留编号锚点（末节），细节在 git 历史。
- **历史即删**（维护规则 8）：已修条目的证据、修复内容与实测数字不再堆在台账里；需要时 `git show` / `git log -S` 检出。编号锚点保留——`docs/` 与源码注释里仍有按编号的引用。
- **ADR 的重估触发与判定不在此表**：每条 ADR 的四行单元（决定 / 现行文本 / 重估触发 / 状态）在 [decisions.md](decisions.md)。
- 分类判据：**A 类 · 契约违反型**（契约写了、实现没达标）· **B 类 · 文档漂移型**（同一事实多处各写一遍）· **C 类 · 结构型**（规模 / 边界 / 死资产；记台账，不在补丁内动）· **G 类 · 门禁覆盖盲区**。

## A 类 · 契约违反型（开放 11 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| A41 | **v0.11.23 后剩余非阻塞 Math 边界**：缩进 trailer `$$x$$⏎  ^abcde` 两侧不一致；容器内 fenced math 内核有 MathBlock、编辑器无 range；无管道表头单列表 / 脚注定义内 link-ref 等 Lezer 与 comrak 扩展差异；fenced math 在段落行后 + trailer 的 blockIds 徽记丢失 | `src/editor/longform.ts` / `blockIds.ts` / `dialect.ts`；`crates/iris-core/src/parser.rs` | **部分修 + 其余声明不做**：已修（v0.13.0 M6-3）——段落行后 fenced math + trailer 的 blockIds 徽记（blockScan math 判定合并）；已修（v0.13.0 复检）——容器内整行 `$$` 的开 / 闭 / 未闭合口径与掩码区判定（见 A39 锚点）。声明不做（spec §2.7.1「已知差异」）——只有前导管道、无尾随管道的单列表（Lezer 不识别，需改 grammar）；脚注定义内 link-ref 的两侧 IR 形状差异；容器内 math 吞掉后续围栏时的 IR 掩码 / owner 差异。复核点：M6-3 收口（[ADR-0058](decisions.md)） |
| A54 | **GFM 符合度无外部看守**：语料 expected 由内核自生成，发布门无 Markdown 检查（步数与顺序见 `AGENTS.md` 铁律 10） | [decisions.md](decisions.md) ADR-0051 | **延后（ADR-0051）**：固定夹具 + 注册表完备性 + 双侧 IR 对拍继续承担看守，外部 oracle 明确不引入；M6-3（v0.13.0）把已知差异清单写进 spec §2.7.1。触发：第二维护者 / GFM 升级争议；复核点：M6-3 收口（[ADR-0058](decisions.md)） |
| A71 | **外部 URL 点击打开未兑现**：spec §2.7.1 写「可点」，v0.12.14 起内部目标可跳转、外部 URL 只悬停不打开（用户裁决：不引入系统 opener 能力） | `src/editor/linkDisplay.ts`（`linkActivationExtension`）；`docs/spec.md` §2.7.1 点击口径 | **延后（v0.12.14）**：理由——打开外部 URL 需要系统 opener 能力，与「核心零网络 / 能力只属于插件」的铁律 2 与 I5 决策耦合，需先定能力边界；代价收益——放弃一键打开外链的便利，换取不引入新的系统能力面；可观测触发——用户明确要求打开外链，或插件能力面（I5）落地；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A74 | **文首 / 文末空行只能单向前推**：块分隔光标守卫（v0.12.16）在文首空行上只能把光标推向前进方向、文末空行只能推向后退方向，于是「文首按 ←」「文末按 →」成为无操作 | `src/editor/blockGapCaret.ts`（`gapTarget`）；`src/editor/typography.ts` | **延后（v0.12.16）**：理由——零高行没有可停靠的落点，推向另一侧是唯一自洽的选择；代价收益——到头时该方向键不移动（与「文档开头 / 结尾」的心智一致）；可观测触发——用户要求在文首 / 文末空行上停靠编辑；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A75 | **手动创建的空 `未命名.md` 也会被销毁**：关闭标签的判定是「默认名 + 磁盘仅 ASCII 空白」，无从区分文件由外壳创建还是用户手动创建 | `src/shell/blankDoc.ts`（`isUntitledPath` / `isBlankText`）；`src/App.tsx`（`discardBlank`） | **接受（v0.12.16）**：理由——内容为空意味着没有数据损失，且名字与自动生成口径完全一致；代价收益——放弃「来源可区分」，换取判定可跨重启成立（记录来源的方案在重启后必然丢失）；可观测触发——用户反馈空白文档被误删；复核点——出现误删反馈时改为记录自动创建来源（vault 内可再生标记） |
| A77 | **GFM tagfilter 零实现**：comrak 1.2.0 已移除该扩展，编辑器不渲染 DOM，导出侧无契约 | `crates/iris-core/src/parser.rs` comrak 选项 | **不做（v0.13.0 M6-3 判定）**：tagfilter已写进 spec §2.7.1「已知差异」，编辑器按原文呈现、导出以 Pandoc / Typst 为准；不再作为开放缺陷。复核点：下一次 GFM 符合度复核 |
| A78 | **单波浪线删除线两侧分叉**：GFM 允许 1–2 个 `~`，comrak 判 Strikethrough，lezer 只认 `~~` | `src/editor/markdownParser.ts`（`gfmParser`）；`crates/iris-core/src/parser.rs`（strikethrough 开） | **不做（v0.13.0 M6-3 判定）**：单波浪线删除线已写进 spec §2.7.1「已知差异」，编辑器按原文呈现、导出以 Pandoc / Typst 为准；不再作为开放缺陷。复核点：下一次 GFM 符合度复核 |
| A79 | **`_www.a.com` 自动链接两侧分叉**：comrak 认（GFM 允许 `*_~([` 前缀），lezer 因 `\w` 含下划线不认 | `src/editor/markdownParser.ts`；`crates/iris-core/src/parser.rs`（autolink 开） | **不做（v0.13.0 M6-3 判定）**：`_www.` 自动链接已写进 spec §2.7.1「已知差异」，编辑器按原文呈现、导出以 Pandoc / Typst 为准；不再作为开放缺陷。复核点：下一次 GFM 符合度复核 |
| A80 | **实体判据编辑器比 comrak 宽**：`&notanentity;` 被 lezer 包成 `Entity`，comrak 视为字面文本 | `src/editor/htmlEntities.ts`；`src/editor/markdownParser.ts` | **不做（v0.13.0 M6-3 判定）**：实体判据已写进 spec §2.7.1「已知差异」，编辑器按原文呈现、导出以 Pandoc / Typst 为准；不再作为开放缺陷。复核点：下一次 GFM 符合度复核 |
| A81 | **引用块 / 列表内表格编辑器无组件**：GFM 允许容器内表格，编辑器只渲染顶层表格 | `src/editor/dialect.ts`（顶层判定）；`src/editor/tableView.ts` | **不做（v0.13.0 M6-3 判定）**：容器内表格已写进 spec §2.7.1「已知差异」，编辑器按原文呈现、导出以 Pandoc / Typst 为准；不再作为开放缺陷。复核点：下一次 GFM 符合度复核 |
| A82 | **列表项末行 trailer 的 block_id 两侧不一致**：编辑器 `pushItemSegment` 用 `findTerminalId` 取段末行 ID，列表项内单独一行 `  ^abcde` 也算；内核列表项只认行内 ID（`- a ^abcde` 有、`- a` 后续行 `  ^abcde` 无） | `src/editor/blockScan.ts::pushItemSegment`；`crates/iris-core/src/parser.rs`（visit_item / find_inline_id） | **登记（v0.13.0 复检发现，先于 M6-3 存在）**：理由——改列表项 ID 语义会动 blockIds 仲裁与既有语料，超出本轮复检范围；可观测触发——用户在列表项末行写 `^id` 时徽记与内核块表不一致，或双语料新增该样本；复核点：M6-4 / M6-5（v0.13.1） |


## B 类 · 文档漂移型（开放 8 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| B36 | `GATES_ALLOW_SKIP=1` 时 SKIP 不计入失败 | `xtask gates`（默认 SKIP 返回 **3**，不静默通过；`IRIS_ALLOW_SKIP=1` 才放行） | **接受（v0.12.20 B7c 复核）**：理由——默认 SKIP 返回 3，只有显式 `GATES_ALLOW_SKIP=1` 才放行；代价/收益——CI 偶发 SKIP 仍可放行，换取不把环境噪声当失败；可观测触发——证据出现 `skipped>0` 仍被当绿；复核点——M5.5 收口（v0.12.20）复核保留 |
| B37 | 已入库证据早于当前脚本 | 证据是历史快照 | **接受（v0.12.20 B7c 复核）**：理由——按维护规则 8 不重写已入库证据；代价/收益——老证据与现脚本口径可能不同，换取历史可追溯；可观测触发——需要用旧证据复核新结论；复核点——M5.5 收口（v0.12.20）复核保留 |
| B39 | **尺寸阶梯 token 仍不存在**（`width/height/max/min` 无 token 可走） | `src/design/tokens.css`（只有 `--sp-*` / `--lh-*` / `--fw-*` / `--row-h` / `--control-*`）；`xtask design-check`（尺寸阶梯无 token 判据） 不含这些属性 | **延后（v0.12.20 B7c 复核）**：理由——现有尺寸由 `--sp-*` / `--control-*` 表达，新增完整 `width/height` token 阶梯属设计语言扩展；代价/收益——无 token 可走，换取不新增一层未充分消费的 token；可观测触发——出现控件尺寸漂移或设计评审要求统一尺寸阶梯；复核点——下一阶段设计语言立项时 |
| B42 | 随包字体的**打包端到端未实测** | `src/shell/bundledFonts.ts:25-38`；`src-tauri/tauri.conf.json:31,39-42` | **延后（v0.12.20 B7c 复核）**：理由——需打包后 Windows 真机验收，平台发布未立项；代价/收益——打包端 `asset://` 与 `document.fonts` 加载未被实测，换取不伪造跨平台证据；可观测触发——Windows 真机验收立项或字体加载反馈；复核点——平台发布立项时 |
| B43 | `xtask doc-check` 的链接检查不覆盖**反引号内**的仓库路径 | `xtask doc-check` 的链接检查（先剥行内代码再匹配 `](target)`） | **不做（v0.12.20 B7c 复核）**：理由——规划文档合法引用未来产物，一刀切「路径必须存在」会产假阳性，需先区分「验收清单」与「计划」两类文档；代价/收益——反引号内断链无机械看守，换取不误杀计划引用；可观测触发——反引号内路径造成实际断链/评审误判；复核点——需要文档类别标注时另立 |
| B45 | `docs/platforms.md` §4 承诺的「字体加载失败时在状态栏提示」零实现 | `src/shell/bundledFonts.ts` 只 `console.warn`；`src/` 与 `crates/` 无字体回退的状态栏文案 | **延后（v0.12.20 B7c 复核）**：理由——补状态栏提示属新增用户可见能力面，需小版本；代价/收益——字体失败仅控制台告警，换取不越补丁契约面；可观测触发——字体加载失败反馈成为用户问题或状态栏入口设计落定；复核点——下一功能批次 |
| B46 | M4 验收清单的三件交付物不存在 | `scripts/manual-acceptance-v0.11.0.mjs` / `docs/m4/results.md` / `docs/m4/evidence/v0.11.0/` 全部不存在 | **作废**（M4 按 §0.18 以 v0.11.23 收口）：需求并入 `docs/m5/` 验收档案 |
| B50 | **散文状态行与 tag 事实的漂移无门禁**：规则 27 只覆盖 roadmap §1.3 的分支名列（`xtask doc-check` 规则 27 只覆盖 roadmap §1.3 的分支名列），`docs/README.md` / 根 `README.md` / 当前里程碑 README 的散文状态行不在检查面 | 本轮实测漂移（行号为订正前）：`docs/README.md:25-26`（已交付只到 v0.12.13、M5.5 区间写 –v0.12.14）、`docs/m5/README.md:3/35/36`（状态行仍写「v0.12.16 进行中」、已交付只到 v0.12.13、退役义务重编入 `8/9/13`）、`docs/m5/plan.md:1/42`（标题 –v0.12.16、B7 证据列写 `v0.12.16/result.md`）、`docs/m5/hardening.md:14`（范围末尾写 v0.12.16）、根 `README.md:7`（已交付只到 v0.12.13）；`docs/m5/**` 已按规则 8 删除，检出：`git show 1c5224b^:docs/m5/<path>` | **接受残余（v0.12.20 B7c 复核）**：上述漂移已订正；机械断言不做——理由：散文解析脆弱、误报风险高于收益；代价/收益：接受散文状态行仍可能漂移，换取不引入脆弱正则；可观测触发：再次出现同类漂移并造成评审误判；复核点——下一阶段收口复核 |

## C 类 · 结构型（开放 26 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| C1 | `App.tsx` 3629 行 / 25 `useState` / 63 `useCallback` / 27 `useEffect` | `src/App.tsx`；`src/shell/usePanelState.ts`、`src/shell/useDocumentState.ts`、`src/shell/useViewState.ts` | **部分修（v0.13.1 M6-5）**：面板域（panelOpen/panelTab/链接派生数据/preserveRaw/propertyWriting）、文档域（vault/selected/openTabs/editorText/docStatus/navLock/…）、视图域（viewPaths/viewItems/viewRefresh/viewSourceMode/viewUndo/弹窗）状态已下沉三个 shell hook；App 只剩跨域编排（命令/事件/布局/外观/toast），`useState` 55 → 25（计数口径同本行：只数调用行，不含 import 与注释）。行数基本持平（3629）：下沉的是状态声明，不是回调与副作用——「不整体重写」；后续触发：Profiler 证明 App 重渲染仍是瓶颈时，再下沉命令域 |
| C2 | 前端 **15** 个 >500 行文件 | `App.tsx` 3629、`ir.ts` 1603、`FileTree.tsx` 1467、`ViewPane.tsx` 979、`DocEditor.tsx` 912、`longformViews.ts` 856、`markerHide.ts` 601、`dialectScan.ts` 599、`dialect.ts` 566、`linkDisplay.ts` 545、`tableGridModel.ts` 541、`longformWidgets.ts` 540、`tableViewsRender.ts` 515、`UnifiedSearch.tsx` 514、`PropertiesPanel.tsx` 513 | **部分修（v0.13.1 M6-5）**：`dialect.ts` / `longformViews.ts` / `blockIds.ts` / `tableGrid.ts` / `tableViews.ts` 五个文件按「识别、装饰、组件」内聚拆分，原文件保留为门面 re-export；拆分新增的模块文件（dialectScan / dialectText / dialectTypes / longformWidgets / blockIdReconcile / blockIdCommands / tableGridModel / tableGridOps / tableViewsUi / tableViewsRender / tableViewsCommands）同样计入本行实测；>500 行文件实测 14 → 15（拆分前旧列表漏了 App.tsx / ir.ts / linkDisplay.ts 3 个，本次一并订正；拆出的层有 4 个仍 >500），继续按真实边界拆、不按行数拆；触发：触碰某文件时按同一内聚口径继续拆 |
| C3 | Rust **15** 个 >500 行文件（src 侧） | `index/mod.rs` 4693、`session.rs` 2771、`view.rs` 2767、`parser.rs` 2715、`commands.rs` 2512、`export/filter.rs` 2073、`properties.rs` 1961、`write.rs` 1230、`vault.rs` 1120、`syntax/build.rs` 1067、`watcher.rs` 1042、`syntax/registry.rs` 761、`resolver.rs` 724、`view_state.rs` 711、`export/mod.rs` 596 | M5.5：不按行数拆；仅按 B2/B3/B4 的真实边界（IR/索引/锁）处理；M6-1 拆分后 index/mod.rs 4693 行（>500 行文件仍 15 个）；**M6-5 未动 Rust**（范围是前端外壳解耦），行数按 2026-12 实测更新，仍 15 个 |
| C4 | 层级方向门禁已加、**拆分未做** | `xtask boundaries`（R6 跨层 import，v0.11.13 落地） | M5.5 B7a（v0.12.18）：判据已加固并分栏（值 / 类型依赖，见 G19）；**值依赖已清零**（v0.13.1 M6-5，见 C43），类型依赖 7 条仍在登记；不搬大模块 |
| C5 | 命令分支测试**部分覆盖**：`view.addRow` / `doc.rename` / `doc.move` / `folder.create` 已有；`view.create` / `doc.delete` / `export.*` 仍零测试 | `src/__tests__/AppViewCommit.test.tsx:139,170`、`src/__tests__/App.test.tsx:375,383,1438-1450` | 推 M4（补剩余 3 组） |
| C6 | 零测试模块**部分收口**：`motion.ts` / `recentVaults.ts` 已有测试；`BoardPane.tsx` / `usePropertiesPanel.ts` 仍无 | `src/shell/__tests__/motion.test.ts`、`recentVaults.test.ts` | 推 M4 |
| C8 | `ViewPane` 列宽防抖**已覆盖**、**竞态仍无测试** | `src/shell/__tests__/ViewPane.test.tsx:280-308`（`it("C8：列宽防抖合并…")`） | 推 M4（补落盘期间再调宽 / 卸载后落盘 / 响应乱序） |
| C9 | `Registry.plugins_enabled` 只写不读 | `crates/iris-core/src/properties.rs` | **已修（v0.13.2 M6-6）**：内核插件入口每次分发重读当前 vault 的 `plugins_enabled`；未启用、缺失或损坏配置一律拒绝，宿主路径不读它。围栏加载器的准入快照由宿主构造，M6-8 接入运行时后与内核结论同源——M6-8G 起 `plugin_admission` 快照经外壳 `loadFenceRendererRegistryFromAdmission` / `statusBarSlotsFromAdmission` 实际消费（内核生成、外壳不自建），尾句闭环 |
| C10 | `Actor::Plugin` 零生产构造 | `crates/iris-core/src/model.rs` | **已修（v0.13.2 M6-6）**：内核插件入口的写路径从调用身份产生 `Actor::Plugin`，`doc.delete` 经既有 `expectedHash` 闸门落地；请求参数不能指定写入者。尚无插件运行时，故无外部调用方 |
| C11 | `CommandVisibility` 从不校验 | `crates/iris-core/src/commands.rs`；`src-tauri/src/ipc.rs` | **已修（v0.13.2 M6-6）**：插件分发在 `when` 与处理分支前校验可见性、显式可达性与能力，拒绝为结构化错误；宿主仍可执行全部命令。这不代表插件运行时或沙箱已实现 |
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
| C39 | **`parser ↔ syntax::build ↔ properties` 生产环；索引路径白算 IR** | `crates/iris-core/src/parser.rs:108-109,193-204`、`crates/iris-core/src/syntax/build.rs:15,826`、`crates/iris-core/src/properties.rs:134`；30k parse P50 3.78ms / IR 0.86ms | **待修（M5.5 B1/B3 按实测决定）**：索引/rename/session 不消费 `parsed.syntax`；若 20k rebuild 回退明显，拆 core parse 与按需 IR；不为此搬大模块；M6-1 修（[ADR-0058](decisions.md)）：`ParsedDoc.syntax` 要么被消费要么不构建，生产环改单向；已修（v0.13.0 M6-1：白算 IR 消除、生产环单向、index 拆分） |
| C43 | **R6 值依赖已清零（v0.13.1 M6-5）**：跨层运行时值 import 0 条 | `crates/xtask/src/boundaries.rs` 的 `R6_ALLOW_VALUE = &[]`（6 条 → 0） | **已修（v0.13.1 M6-5）**：`errorText` 下沉 `src/shared/errorText.ts`；`NARROW_MAX` / `motionMs` / 资源解析 / `[[` 补全命令 / `linkCandidates` / mermaid 渲染器由 `App.tsx` 根组件注入（`LongformViewsOptions` / `LinkCompletionDeps` / `collectExportAssets(render)` 等构造参数）；`R6_ALLOW_TYPE` 7 条不动；新增跨层值依赖不得重新登记——先下沉 shared 或改 App 注入（architecture §3「外壳模块边界」） |
| C44 | **`tableCellInline.ts` 已改消费 IR 片段入口（v0.13.1 M6-5）**：不再自建第二解析器 | `src/editor/tableCellInline.ts` 改用 `parseInlineFragment`（`editor/ir.ts`）；`R7_LEZER_PARSER_ALLOW = &["editor/markdownParser.ts"]`（2 → 1） | **已修（v0.13.1 M6-5）**：单元格内联改走 IR 构建器的片段入口，R7 白名单仅剩唯一 parser 定义处；片段语义独立于文档树（`parseInlineFragment` 自建入口，不反查文档树）；已知差异 4 类：`[文字](target.md)` 片段 link_inline vs 文档树 embed；`# 标题` / `- 列表项` / `> 引用` 片段出块、构造文档树不出；`[[双链]]`、`[文字][ref]` 两者都无构造 |

| C46 | **内核 async 化未立项**：`Session` 全部公开方法仍是同步签名、0 个 `async fn`（长任务的超时与取消点已在 M6-7 落地，不再是本条缺口） | `docs/architecture.md` §7.1（S11 落地状态）、§7.2「内核 async 化」行；[ADR-0049](decisions.md)；`crates/iris-core/src/run.rs` | **已修（v0.13.3 M6-7）**：长任务（`export.*` / `index.rebuild` / `index.verify` / `app.openVault`）带取消令牌与预算超时，提交点前抢占终态零副作用；事件带 `runId`，外壳有取消入口，两条常驻断言钉住终态与零副作用。**余项**：内核签名仍同步，async 化随 M6-8 插件沙箱限流另立 |
| C47 | **产品化缺口**：用户手册、迁移指南、issue 模板、发布流程、签名与公证、项目许可决定均未做（`LICENSE` 仍是 All rights reserved） | `LICENSE:3`；[roadmap.md](roadmap.md) §2 必要条件 | 登记（M6 方向：产品化）；发布门槛未立项（[ADR-0053](decisions.md)）；M6-10 补齐（[ADR-0058](decisions.md)）：手册、迁移指南、issue 模板、发布流程、许可决定；M6 已立项（ADR-0058） |
| C48 | **GFM 边角无外部看守**：Math 容器 / 跨行边界、tagfilter、单波浪线删除线、实体判据、容器内表格仍分叉（A39–A41、A77–A81） | 见本表 A 类对应行；[roadmap.md](roadmap.md) §1.2 | 登记（M6 方向：GFM 符合度）；先补语料再动实现；M6-3 收口（[ADR-0058](decisions.md)）：先补语料再动实现；M6 已立项（ADR-0058）；M6-3 收口（已知差异进 spec §2.7.1） |

## 门禁覆盖盲区（开放 6 项）

| # | 契约 | 现状 | 处置 |
|---|---|---|---|
| G0 | spec §4.1 性能预算在发布门里零测量（步数与顺序见 `AGENTS.md` 铁律 10） | `xtask perf`（实跑 bench + 2k `view_perf` 五项 + `search_2k_p95_budget` + parse_perf + crash/disk-full）；`xtask scale`（20k 记录项）；`xtask perf --gui`（GUI 三项与帧预算） | **已有装置、不进发布门（v0.13.4 M6-9）**：20k 由 `xtask scale --out` 记录并留档（缺省 `target/iris-evidence/scale-<tree>.txt`；`--compare` 对拍两次测量）；GUI 三项（冷启动 / 常驻内存 / 输入 P95）与帧预算 `paint_p95_ms` 由 `xtask perf --gui` 手动可复现测量并留档（opt-in、不进发布门、不进 CI；[ADR-0057](decisions.md)「不设 GUI 性能自动门」不变）；2k 五项与 bench 仍在 behavior 层。理由——重测量与机器相关的 GUI 判定不进每版发布门；代价/收益——20k 与 GUI 需手动跑，换取不把重测量引入发布门步骤；可观测触发——性能硬门槛回归争议或 20k / GUI 场景成为验收焦点；复核点——下一次性能测量立项；环境注记——本机首跑 `xtask perf --gui` 曾遇 `E0463 can't find crate for tokio_macros` / `tauri_macros` / `serde_derive` 等；真因是 `target/release/deps` 里残留**损坏的 proc-macro dylib**（`dlopen: mis-aligned LINKEDIT string pool`），rustc 加载失败即报「找不到 crate」，与 M6-9 改动无关。处置：删掉这些 dylib 与对应 `target/release/.fingerprint/<pkg>-*`（或 `cargo clean -p <pkg> --release`）后重跑 |
| G4 | 平台承诺（铁律 7）只查过期措辞 | `xtask doc-check`（规则 2 已删——平台承诺只查过期措辞）；`docs/platforms.md` 在检查面内但只查措辞 | **延后（M5.5 不扩门禁）**：需要真实平台承诺漂移事件再评估；基线已覆盖 spec §4 平台口径 |
| G10 | 只跑 commit 层的路径无行为验证 | （v0.12.21 已删：CI 重写为三 job，不再有变更集路由——见 ADR-0054） | **接受（v0.12.20 B7c 复核）**：理由——门禁分层是 ADR-0054 的设计取舍，改动风险由人工评审承担；代价/收益——纯 commit 路径不自动跑行为验证，换取秒级反馈；可观测触发——commit 层路径连续引入行为回归；复核点——下一阶段复核分层路由 |
| G13 | **M4 DoD「连续一周只使用 Iris」未达成** | `git show v0.11.23:docs/m4/dogfood.md` 只有第 1 天；`git show 1c5224b^:docs/m5/dogfood.md` 仅 1 条开档记录 | **PARTIAL / 接受（v0.12.20 M5.5 收口）**：理由——M4 未达成，M5.5 期间仅 1 条开档记录，不能补写、不能伪造；代价/收益——接受连续使用证据缺失，保留如实记录；可观测触发——后续里程碑要求 dogfood 证据；复核点——下一阶段收口；M6-10 按可判定口径如实记录，不得补写或伪造 |
| G25 | **spec §4.1「20k 视图查询记录线」与门禁口径不一致**：`view_perf.rs` 三个 20k 用例断言 `cold` / `p95` < 200ms，`xtask scale` 任一失败即整体失败（CI heavy job 每周跑），但 spec 与用例注释仍称「记录线」；M4 计划里的「视图查询 20k 转硬门槛」无兑现记录 | `crates/iris-core/tests/view_perf.rs`（三个 20k 用例）；`crates/xtask/src/perf.rs`（`run_scale` 用例表）；`.github/workflows/ci.yml`（heavy job） | **登记（不改契约；v0.13.4 M6-9 已补测量与记录）**：是否转为硬门槛须另立 ADR；在此之前不改 spec 措辞，也不把 heavy 层断言当作每版发布门（G0 结论不变）。M6-9 把 20k 三项与 `scale_20k_docs_500mb_budget` 统一进 `xtask scale` 的记录项（tier=record，含 verdict 与数值，两次测量用 `--compare` 对拍）；断言与阈值一行未改，`xtask scale` 任一失败仍整体失败 |
| G26 | **E1 测试钩子路径零自动化覆盖**：`IRIS_TEST_HOOK=1` 的自动开档 / 采样路径（`test_config` / `test_marker` / `onPerf*`）没有任何自动化回归；v0.13.4 实测发现 test-hook effect 被 deps churn 取消后**静默失效**（库开成功但不发 `vault_opened` / `doc_opened` / `editor_ready`），只能靠手工复现与 GUI 装置实测发现 | `src/App.tsx`（test-hook effect）；`src/ipc/testHooks.ts`；`crates/xtask/src/perf.rs`（`perf --gui`） | **接受（v0.13.4）**：理由——钩子只在 `IRIS_TEST_HOOK=1` 下生效、不进生产路径，自动化回归需引入窗口级驱动；代价/收益——接受该路径可能再次静默失效，换取不为测试钩子引入常驻断言与 CI 负担；可观测触发——钩子路径再次静默失效，或 E1 / GUI 验收脚本化立项；复核点——下一次 E1 验收或 GUI 测量立项 |

## 已了结条目（编号锚点，细节见 git 历史）

- **已修 · v0.13.4**：C41、C45
- **已修 · v0.13.0**：A39（分批修 + 复检 150 例双侧对拍归零）、A40、A73
> 以下编号已了结，只留编号锚点：`docs/` 与源码注释里仍有按编号的引用，删号会打断它们。细节（证据、修复内容、实测数字）在 git 历史（`git log -S` / `git show`）。

- **已修 · v0.11.13**：A0
- **已修 · v0.10.2**：A1、A2、A3、A4、A5、A6、A7、A8、A9、A10、A11、A12、A13、A14、A15、A16、A17、A18、A23、A24、A25、A26、B8、B9、B24、C13、C18、C19、C20、C21
- **已修 · v0.12.19**：A19、A20、A21、A22、A42、A43、A44、A45、A46、A47、A48
- **已修 · v0.11.20**：A27
- **已修 · v0.11.21**：A28、A29、A30
- **已修 · v0.11.22**：A31、A32、A33、A34
- **已修 · v0.11.23**：A35、A36、A37、A38
- **已修 · v0.12.0**：A49、A55、A56、A57、A58、A59、A60、A61、A62、A63、A64、A65、A67、C32、G18
- **已修 · v0.12.14**：A50、A51、A52、A53、C29
- **已修 · v0.12.8**：A66
- **已修 · v0.12.10**：A68、C40
- **已修 · v0.12.12**：A69、A70、G15、G22
- **已修 · v0.12.18**：A76、C42、G19、G20、G23
- **已修 · v0.10.1**：B1、B2、B3、B4、B5、B6、B7、B10、B11、B12、B13、B14、B15、B16、B17、B18、B19、B20、B21、B22、B23、B26、B28、B30、B31、B32、B33、B34、B35、C17、C23、C27、G1、G2、G3、G7、G8、G9、G11
- **已修**：B25、B51、C7
- **已修 · v0.11.18**：B27
- **已修 · v0.12.20**：B29、B38、B44、C16、C26、G5、G6
- **已修 · v0.12.11**：B40、C38
- **已修 · v0.11.4**：B41、C15
- **已修 · v0.12.7**：B47、G21
- **已修 · v0.12.9**：B48、B49、G16、G17
- **已修 · v0.11.8**：C12
- **已修 · v0.11.2**：C22
- **已修 · v0.12.15**：C31
- **已修 · v0.11.7**：G0b、G0c、G0d、G0e
- **已修 · v0.11.6**：G12
- **已修 · v0.11.15**：G14
- **已修 · v1.0.0**：G24
