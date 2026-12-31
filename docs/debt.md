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

## A 类 · 契约违反型（开放 4 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| A54 | **GFM 符合度无外部看守**：语料 expected 由内核自生成，发布门无 Markdown 检查（步数与顺序见 `AGENTS.md` 铁律 10） | [decisions.md](decisions.md) ADR-0051 | **延后（ADR-0051）**：固定夹具 + 注册表完备性 + 双侧 IR 对拍继续承担看守，外部 oracle 明确不引入；M6-3（v0.13.0）把已知差异清单写进 spec §2.7.1；v0.15.0 阶段 4 复核：补齐 49 篇中文 / 边界共享语料、非空 `diagnostics` 对拍、人工冻结断言集（`tests/frozen/zh-boundary.json`，不受 `IRIS_UPDATE_*` 覆盖）与 filter → 真实 Pandoc 3.14 → Typst / docx 端到端产物门禁，内部看守加强但外部 oracle 仍不引入。触发：第二维护者 / GFM 升级争议；复核点：下一次 GFM 符合度复核 |
| A71 | **外部 URL 点击打开未兑现**：spec §2.7.1 写「可点」，v0.12.14 起内部目标可跳转、外部 URL 只悬停不打开（用户裁决：不引入系统 opener 能力） | `src/editor/linkDisplay.ts`（`linkActivationExtension`）；`docs/spec.md` §2.7.1 点击口径 | **延后（v0.12.14）**：理由——打开外部 URL 需要系统 opener 能力，与「核心零网络 / 能力只属于插件」的铁律 2 与 I5 决策耦合，需先定能力边界；代价收益——放弃一键打开外链的便利，换取不引入新的系统能力面；可观测触发——用户明确要求打开外链，或插件能力面（I5）落地；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A74 | **文首 / 文末空行只能单向前推**：块分隔光标守卫（v0.12.16）在文首空行上只能把光标推向前进方向、文末空行只能推向后退方向，于是「文首按 ←」「文末按 →」成为无操作 | `src/editor/blockGapCaret.ts`（`gapTarget`）；`src/editor/typography.ts` | **延后（v0.12.16）**：理由——零高行没有可停靠的落点，推向另一侧是唯一自洽的选择；代价收益——到头时该方向键不移动（与「文档开头 / 结尾」的心智一致）；可观测触发——用户要求在文首 / 文末空行上停靠编辑；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A75 | **手动创建的空 `未命名.md` 也会被销毁**：关闭标签的判定是「默认名 + 磁盘仅 ASCII 空白」，无从区分文件由外壳创建还是用户手动创建 | `src/shell/blankDoc.ts`（`isUntitledPath` / `isBlankText`）；`src/App.tsx`（`discardBlank`） | **接受（v0.12.16）**：理由——内容为空意味着没有数据损失，且名字与自动生成口径完全一致；代价收益——放弃「来源可区分」，换取判定可跨重启成立（记录来源的方案在重启后必然丢失）；可观测触发——用户反馈空白文档被误删；复核点——出现误删反馈时改为记录自动创建来源（vault 内可再生标记） |

## B 类 · 文档漂移型（开放 8 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| B36 | `GATES_ALLOW_SKIP=1` 时 SKIP 不计入失败 | `xtask gates`（默认 SKIP 返回 **3**，不静默通过；`IRIS_ALLOW_SKIP=1` 才放行） | **接受（v0.12.20 B7c 复核）**：理由——默认 SKIP 返回 3，只有显式 `GATES_ALLOW_SKIP=1` 才放行；代价/收益——CI 偶发 SKIP 仍可放行，换取不把环境噪声当失败；可观测触发——证据出现 `skipped>0` 仍被当绿；复核点——下一次门禁分层复核（M5.5 已收口） |
| B37 | 已入库证据早于当前脚本 | 证据是历史快照 | **接受（v0.12.20 B7c 复核）**：理由——按维护规则 8 不重写已入库证据；代价/收益——老证据与现脚本口径可能不同，换取历史可追溯；可观测触发——需要用旧证据复核新结论；复核点——下一次证据入库口径复核（M5.5 已收口） |
| B39 | **尺寸阶梯 token 仍不存在**（`width/height/max/min` 无 token 可走） | `src/design/tokens.css`（只有 `--sp-*` / `--lh-*` / `--fw-*` / `--row-h` / `--control-*`）；`xtask design-check`（尺寸阶梯无 token 判据） 不含这些属性 | **延后（v0.12.20 B7c 复核）**：理由——现有尺寸由 `--sp-*` / `--control-*` 表达，新增完整 `width/height` token 阶梯属设计语言扩展；代价/收益——无 token 可走，换取不新增一层未充分消费的 token；可观测触发——出现控件尺寸漂移或设计评审要求统一尺寸阶梯；复核点——下一阶段设计语言立项时 |
| B42 | 随包字体的**打包端到端未实测** | `src/shell/bundledFonts.ts:25-38`；`src-tauri/tauri.conf.json:31,39-42` | **延后（v0.12.20 B7c 复核）**：理由——需打包后 Windows 真机验收，平台发布未立项；代价/收益——打包端 `asset://` 与 `document.fonts` 加载未被实测，换取不伪造跨平台证据；可观测触发——Windows 真机验收立项或字体加载反馈；复核点——平台发布立项时 |
| B43 | `xtask doc-check` 的链接检查不覆盖**反引号内**的仓库路径 | `xtask doc-check` 的链接检查（先剥行内代码再匹配 `](target)`） | **不做（v0.12.20 B7c 复核）**：理由——规划文档合法引用未来产物，一刀切「路径必须存在」会产假阳性，需先区分「验收清单」与「计划」两类文档；代价/收益——反引号内断链无机械看守，换取不误杀计划引用；可观测触发——反引号内路径造成实际断链/评审误判；复核点——需要文档类别标注时另立 |
| B45 | `docs/platforms.md` §4 承诺的「字体加载失败时在状态栏提示」零实现 | `src/shell/bundledFonts.ts` 只 `console.warn`；`src/` 与 `crates/` 无字体回退的状态栏文案 | **延后（v0.12.20 B7c 复核）**：理由——补状态栏提示属新增用户可见能力面，需小版本；代价/收益——字体失败仅控制台告警，换取不越补丁契约面；可观测触发——字体加载失败反馈成为用户问题或状态栏入口设计落定；复核点——下一功能批次 |
| B50 | **散文状态行与 tag 事实的漂移无门禁**：规则 27 只覆盖 roadmap §1.3 的分支名列（`xtask doc-check` 规则 27 只覆盖 roadmap §1.3 的分支名列），`docs/README.md` / 根 `README.md` / 当前里程碑 README 的散文状态行不在检查面 | 本轮实测漂移（行号为订正前）：`docs/README.md:25-26`（已交付只到 v0.12.13、M5.5 区间写 –v0.12.14）、`docs/m5/README.md:3/35/36`（状态行仍写「v0.12.16 进行中」、已交付只到 v0.12.13、退役义务重编入 `8/9/13`）、`docs/m5/plan.md:1/42`（标题 –v0.12.16、B7 证据列写 `v0.12.16/result.md`）、`docs/m5/hardening.md:14`（范围末尾写 v0.12.16）、根 `README.md:7`（已交付只到 v0.12.13）；`docs/m5/**` 已按规则 8 删除，检出：`git show 1c5224b^:docs/m5/<path>` | **接受残余（v0.12.20 B7c 复核）**：上述漂移已订正；机械断言不做——理由：散文解析脆弱、误报风险高于收益；代价/收益：接受散文状态行仍可能漂移，换取不引入脆弱正则；可观测触发：再次出现同类漂移并造成评审误判；复核点——下一阶段收口复核 |
| B51 | **文档三分类没有「用户文档」类**：用户手册、迁移指南、发布流程三篇按 `kind: contract` 承载，但契约类的更新语义（只能更正）与写作约束（「必须 / 不得」须配反例、不写实现细节）面向的是契约条款，不是操作说明 | [writing.md](writing.md) §1 三分类表；[manual.md](manual.md)、[migration.md](migration.md)、[release-process.md](release-process.md) 的 frontmatter | **登记**：现状——三篇用户文档已按 contract 落地并进 D1 / D4 校验，写作时刻意避开「必须 / 不得」；处置——不改 writing.md 与 D1 的 kind 白名单（M6 门禁预算：零新增 doc-check 规则）；代价——用户文档的更新语义与契约类混用，「只能更正」对操作说明偏严；可观测触发——用户文档数量增长到需要独立生命周期（如随版本重写、允许整篇推翻），或 doc-check 升级 kind 枚举；复核点——下一次 writing.md 修订 |

## C 类 · 结构型（开放 22 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| C1 | `App.tsx` 3964 行 / 32 处 `useState`（12 直接调用 + 20 泛型）/ 73 `useCallback` / 30 `useEffect` | `src/App.tsx`；`src/shell/usePanelState.ts`、`src/shell/useDocumentState.ts`、`src/shell/useViewState.ts` | **部分修（v0.13.1 M6-5）**：面板域（panelOpen/panelTab/链接派生数据/preserveRaw/propertyWriting）、文档域（vault/selected/openTabs/editorText/docStatus/navLock/…）、视图域（viewPaths/viewItems/viewRefresh/viewSourceMode/viewUndo/弹窗）状态已下沉三个 shell hook；App 只剩跨域编排（命令/事件/布局/外观/toast），`useState` 55 → 25（v0.13.1 口径：只数调用行，不含 import 与注释；2026-12-26 实测 32 处 = 12 直接调用 + 20 泛型）、`useCallback` 63 → 73、`useEffect` 27 → 30；行数 3629 → 3964（M6-7 事件接线与 M6-8 插件 / 安全模式 / 设置页落地后增长；下沉的是状态声明，不是回调与副作用——「不整体重写」）；后续触发：Profiler 证明 App 重渲染仍是瓶颈时，再下沉命令域；v0.16.0 后实测（2026-12-30，仅记录，未拆分）：App.tsx 4040 行 / 34 处 `useState`（14 直接调用 + 20 泛型）/ 74 `useCallback` / 32 `useEffect`；v0.16.2 后实测（2026-12-31）：App.tsx 4074 行 / 34 处 `useState`（14 直接调用 + 20 泛型）/ 77 `useCallback` / 32 `useEffect`（新增最近库移除 / 清空与布局恢复三个回调）；v0.16.3 后实测（2026-12-31）：App.tsx 4081 行 / 34 处 `useState`（14 直接调用 + 20 泛型）/ 78 `useCallback` / 32 `useEffect`（新增共用确认函数 `confirmAndStartIndexTask`）；v0.16.4 后实测（2026-12-31）：App.tsx 4095 行 / 34 处 `useState`（14 直接调用 + 20 泛型）/ 78 `useCallback` / 32 `useEffect`（审视修复：清空最近库改用当前存储、取消被拒清回 `cancelling`）；v0.16.5 后实测（2026-12-31）：App.tsx 4106 行 / 35 处 `useState`（14 直接调用 + 21 泛型）/ 79 `useCallback` / 32 `useEffect`（新增 `allCommands` 与共用 `applyCommandList`）；v0.16.6 后实测（2026-12-31）：App.tsx 4129 行 / 35 处 `useState`（14 直接调用 + 21 泛型）/ 80 `useCallback` / 32 `useEffect`（新增 `clearUiPrefsAndReload`，`uiPrefCount` 按需计算）；v0.16.7 后实测（2026-12-31）：App.tsx 4175 行 / 39 处 `useState`（16 直接调用 + 23 泛型）/ 81 `useCallback` / 32 `useEffect`（新增类型注册表四项状态与 `refreshTypeRegistry`）；v0.16.8 后实测（2026-12-31）：App.tsx 4175 行 / 39 处 `useState`（16 直接调用 + 23 泛型）/ 81 `useCallback` / 32 `useEffect`（本轮 App.tsx 无改动，沿用 v0.16.7 实测） |
| C2 | 前端 **17** 个 >500 行文件（不含 `__tests__`；含测试文件 24 个） | `App.tsx` 3964、`ir.ts` 1612、`FileTree.tsx` 1467、`ViewPane.tsx` 979、`DocEditor.tsx` 948、`longformViews.ts` 856、`markerHide.ts` 601、`dialectScan.ts` 599、`dialect.ts` 566、`SettingsPanel.tsx` 549、`linkDisplay.ts` 545、`tableGridModel.ts` 541、`longformWidgets.ts` 540、`tableViewsRender.ts` 515、`PropertiesPanel.tsx` 513、`UnifiedSearch.tsx` 509、`longform.ts` 504（2026-12-26 实测） | **部分修（v0.13.1 M6-5）**：`dialect.ts` / `longformViews.ts` / `blockIds.ts` / `tableGrid.ts` / `tableViews.ts` 五个文件按「识别、装饰、组件」内聚拆分，原文件保留为门面 re-export；拆分新增的模块文件（dialectScan / dialectText / dialectTypes / longformWidgets / blockIdReconcile / blockIdCommands / tableGridModel / tableGridOps / tableViewsUi / tableViewsRender / tableViewsCommands）同样计入本行实测；>500 行文件实测 14 → 15（v0.13.1，拆分前旧列表漏了 App.tsx / ir.ts / linkDisplay.ts 3 个，一并订正）→ 17（2026-12-26：M6-8 新增 `SettingsPanel.tsx` 549 与 `longform.ts` 504，`App.tsx` 3629 → 3964、`ir.ts` 1603 → 1612、`DocEditor.tsx` 912 → 948）；继续按真实边界拆、不按行数拆；触发：触碰某文件时按同一内聚口径继续拆；v0.16.1 拆分设置面板（2026-12-31 实测）：`SettingsPanel.tsx` 583 → 191 行（薄壳），新增 `src/shell/settings/SettingsAppearance.tsx`（244）、`SettingsPlugins.tsx`（190）、`SettingsAbout.tsx`（34）；`SettingsPanel.tsx` 撤下 >500 行清单，>500 行文件 17 → 16（`App.tsx` 记 4040、仍 >500；其余沿用 2026-12-26 实测，未全量复测）；v0.16.2 实测（2026-12-31）：`App.tsx` 4074、`SettingsPanel.tsx` 227、新增 `settings/SettingsFilesVault.tsx` 152，>500 行文件仍 16；v0.16.3 实测（2026-12-31）：`App.tsx` 4081、`SettingsPanel.tsx` 272、新增 `settings/SettingsIndex.tsx` 147，>500 行文件仍 16；v0.16.4 实测（2026-12-31）：`App.tsx` 4095、`SettingsPanel.tsx` 273、`SettingsIndex.tsx` 168、`SettingsAppearance.tsx` 228、`SettingsFilesVault.tsx` 160，>500 行文件仍 16；v0.16.5 实测（2026-12-31）：`App.tsx` 4106、`SettingsPanel.tsx` 289、新增 `settings/SettingsCommands.tsx` 78，>500 行文件仍 16；v0.16.6 实测（2026-12-31）：`App.tsx` 4129、`SettingsPanel.tsx` 314、`SettingsAbout.tsx` 129、`SettingsPlugins.tsx` 207、新增 `reload.ts` 8，>500 行文件仍 16；v0.16.7 实测（2026-12-31）：`App.tsx` 4175、`SettingsPanel.tsx` 334、新增 `settings/SettingsTypeRegistry.tsx` 127，>500 行文件仍 16；v0.16.8 实测（2026-12-31）：App.tsx 4175（沿用）、SettingsPanel.tsx 334 → 509（重新进入 >500 行清单）、新增 settings/search.ts 63，SettingsAppearance.tsx 313、SettingsPlugins.tsx 287、SettingsFilesVault.tsx 211、SettingsIndex.tsx 213、SettingsAbout.tsx 145、SettingsCommands.tsx 84；本轮全量复测（不含 `__tests__`）前端 >500 行文件 **18** 个：证据清单 17 个未含 `typography.ts` 514，`SettingsPanel.tsx` 509 重新入列（较近几轮增量所述 16 为 +2；含测试文件 27 个），以本次全量实测为准并订正行头口径 |
| C3 | Rust >500 行文件：`crates/iris-core/src` **17** 个 + `crates/xtask/src` **6** 个 | iris-core：`index/mod.rs` 4969、`commands.rs` 4071、`session.rs` 3766、`view.rs` 2767、`parser.rs` 2715、`properties.rs` 2503、`export/filter.rs` 2073、`plugin/gateway.rs` 2018、`write.rs` 1542、`plugin/manifest.rs` 1224、`vault.rs` 1186、`watcher.rs` 1073、`syntax/build.rs` 1067、`export/mod.rs` 878、`syntax/registry.rs` 761、`resolver.rs` 724、`view_state.rs` 711；xtask：`design.rs` 3822、`doccheck.rs` 2203、`perf.rs` 1903、`boundaries.rs` 1337、`design_tests.rs` 863、`gates.rs` 617（2026-12-26 实测） | 不按行数拆；仅按 B2/B3/B4 的真实边界（IR/索引/锁）处理；M6-1 拆分后 index/mod.rs 4693 行（当时仍 15 个），M6-7 / M6-8 落地后 iris-core 增至 17 个（新增 `plugin/gateway.rs`、`plugin/manifest.rs`）；`crates/xtask` 的 6 个此前不在本行口径内，本次一并纳入（xtask 是规则面，按 ADR-0054 由脚本迁入）；行数按 2026-12-26 实测更新 |
| C4 | 层级方向门禁已加、**拆分未做** | `xtask boundaries`（R6 跨层 import，v0.11.13 落地） | M5.5 B7a（v0.12.18）：判据已加固并分栏（值 / 类型依赖，见 G19）；**值依赖已清零**（v0.13.1 M6-5，见 C43），类型依赖 7 条仍在登记；不搬大模块 |
| C5 | 命令分支测试**部分覆盖**：`view.addRow` / `doc.rename` / `doc.move` / `folder.create` 已有；`view.create` / `doc.delete` / `export.*` 仍零测试 | `src/__tests__/AppViewCommit.test.tsx:139,170`、`src/__tests__/App.test.tsx:375,383,1438-1450` | 登记（原推 M4，M4 已收口未补；下一次外壳测试批次再补） |
| C6 | 零测试模块**部分收口**：`motion.ts` / `recentVaults.ts` 已有测试；`BoardPane.tsx` / `usePropertiesPanel.ts` 仍无 | `src/shell/__tests__/motion.test.ts`、`recentVaults.test.ts` | 登记（原推 M4，M4 已收口未补；下一次外壳测试批次再补） |
| C8 | `ViewPane` 列宽防抖**已覆盖**、**竞态仍无测试** | `src/shell/__tests__/ViewPane.test.tsx:280-308`（`it("C8：列宽防抖合并…")`） | 登记（原推 M4，M4 已收口未补；下一次外壳测试批次再补落盘期间再调宽 / 卸载后落盘 / 响应乱序） |
| C14 | 4 个零引用 binding | `src/ipc/bindings/` | 接受（ts-rs 镜像，删除会与漂移门禁脱钩） |
| C24 | **脚本无自动化调用方**：`scripts/` 只剩视觉回归工具链，其中 `scripts/test-visual-cdp-timeout.mjs`（`cdp.mjs` 超时逻辑的单测）需手动 `node` 跑，无门禁 / `package.json` / CI 调用方 | `scripts/test-visual-cdp-timeout.mjs`、`scripts/visual-regression/cdp.mjs:3`、[design/README.md](design/README.md)「视觉回归」节 | **接受（2026-12-26 订正）**：原证据（32 个非 archive 脚本、真零执行点 `perf-release-blackbox.sh`、`scripts/archive/` 已归档 30 个）已随 v0.12.21 大清理失效；剩余 1 个手动单测脚本，理由——只验证 cdp 超时分支、秒级跑完，接进门禁的收益低于多一个常驻步骤；代价/收益——该单测不进 CI，超时逻辑回归靠手动跑；可观测触发——cdp 超时逻辑再次改动或视觉回归出现超时误判；复核点——下一次视觉回归工具链改动 |
| C25 | `dogfood/` 146 文件已跟踪（真实语料 + 可复现证据，与验收语料耦合） | `.gitignore`；v0.12.21 大清理后引用它的脚本已删，现无脚本调用方 | **接受（v0.14.0 M6 收口补理由）**：理由——`dogfood/` 是历史验收的原始材料与黄金语料来源（M3 真实长文、导出金样、视觉基线），已入库的文件是证据不是资产债，删除会打断 `git show <tag>` 与金样对拍的可追溯；代价/收益——保持仓库体积与验收语料耦合，换取证据链完整、金样可复现；可观测触发——仓库体积成为实际障碍（克隆 / CI / 打包），或金样迁出 `dogfood/`；复核点——下一次仓库体积或语料治理 |
| C28 | **窗口化假设等高行**：`ROW_PITCH = ROW_H + 1`（33px）写死 | `src/shell/FileTree.tsx:65,68,573-574,739-742,1077-1078`；视觉基线张数见 [design/README.md](design/README.md)「视觉回归」节 | M5.5 B5：仅当 Profiler/视觉 A/B 证明有必要时动；否则保留现状（非等高行的收益不足） |
| C30 | 内核丢弃有序列表信息（`NodeList` 整块不读） | `crates/iris-core/src/parser.rs:903` | 不做（v0.11.20）；触发：需要按列表类型检索 / 视图筛选 / 由内核生成导出时 |
| C33 | 表格源码内 Tab / Shift+Tab 无单元格导航 | `src/editor/listIndent.ts:336`（全局绑定）；`src/editor/tableViews.ts` 无 Tab 处理 | 不做（v0.11.20 用户裁定）；触发：表格编辑效率成为高频抱怨时 |
| C34 | `[[wikilink]]` 读取识别与写回标准链接未实现；v0.11.21 只保证已闭合原文不被剥离 | `crates/iris-core/src/parser.rs:674-677`（comrak wikilinks 未开，且 `collect_links` 只处理 Link/Image）；`src/editor/linkDisplay.ts` 零 wikilink 分支 | 推 1.x 迁移命令（ADR-0040）；触发：迁移器开工或用户要求立即读取/转换 |
| C35 | 折叠后的块分隔空行**不能点击、也不会被上下方向键停留**（0 高行没有可命中的高度，光标不会掉进看不见的行；段间空白靠块首 Backspace 合并或源码模式编辑） | `src/editor/editor.css` 的 `.cm-ink-block-gap`；`src/editor/typography.ts::isBlockGapLine` | 接受（v0.12.5，ADR-0045）；触发：用户要求“鼠标点进段间空行”或需要可见的空行作为留白时，评估“显示块分隔空行”开关或 1px 命中区 |
| C36 | **loose list 项间空行不折叠**（与顶层空行不同，它是列表结构；折叠会抹掉 tight / loose 的呈现差异） | `src/editor/typography.ts::isBlockGapLine`（两侧节点跨行即不折） | 保守不做（v0.12.5）；触发：用户要求“列表项之间也只显示一行”时，先确认 loose 语义呈现是否可接受 |
| C37 | **段内硬换行无键位**（v0.15.0 口径更新）：`Shift+Enter` 是段内单换行（`soft_break`），编辑器与导出均保留真实换行（[ADR-0066](decisions.md)）；硬换行仍要行尾 `\` 或两空格，且 §3.1 要求标记可见 | `src/editor/blockIds.ts` 的 Enter 绑定；`@codemirror/lang-markdown` 的 Enter 命令会吃掉尾随空格 | 不做硬换行快捷键（v0.12.5 决定，v0.15.0 仅修订导出换行口径）；触发：用户要求硬换行键位 → 另立键位决策 |

| C46 | **内核 async 化未立项**：`Session` 全部公开方法仍是同步签名、0 个 `async fn`（长任务的超时与取消点已在 M6-7 落地，不再是本条缺口） | `docs/architecture.md` §7.1（S11 落地状态）、§7.2「内核 async 化」行；[ADR-0049](decisions.md)；`crates/iris-core/src/run.rs` | **已修（v0.13.3 M6-7）**：长任务（`export.*` / `index.rebuild` / `index.verify` / `app.openVault`）带取消令牌与预算超时，提交点前抢占终态零副作用；事件带 `runId`，外壳有取消入口，两条常驻断言钉住终态与零副作用。**余项**：内核签名仍同步，async 化未立项（M6-8 已收口，插件沙箱限流未随之落地）；复核点——下一次内核 async 化或插件限流立项 |
| C47 | **产品化缺口（部分收口）**：用户手册、迁移指南、issue 模板、发布流程、项目许可决定已在 M6-10 补齐；**签名与公证的实操仍未做**（需发布门槛立项） | [manual.md](manual.md)；[migration.md](migration.md)；[release-process.md](release-process.md)；`.github/ISSUE_TEMPLATE/`；[LICENSE](../LICENSE)（ADR-0063）；[roadmap.md](roadmap.md) §2 必要条件 | **部分修（v0.13.5 M6-10）**：手册 / 迁移指南 / 发布流程三篇 `kind: contract` 文档与两类 issue 模板已落地，许可维持专有并写入 LICENSE 与 ADR-0063；余项——签名与公证的实操归发布门槛立项（[ADR-0053](decisions.md)）；可观测触发——发布门槛立项；复核点——下一次发布门槛讨论 |
| C48 | **GFM 边角无外部看守**：Math 容器 / 跨行边界、tagfilter、引用块 span、脚注定义内 link-ref、leading-pipe 单列表维持已知差异（A39–A41、A77–A81）；单波浪线、实体判据、引用内表格、未引用脚注、列表内 Setext 与 A82 已在 v0.15.0 阶段 1 对齐 | `tests/corpus/`（v0.15.0 新增 49 篇中文 / 边界语料）、`tests/frozen/zh-boundary.json`、spec §2.7.1「已知差异」、[roadmap.md](roadmap.md) §1.2 | 登记（M6 方向：GFM 符合度）；先补语料再动实现；v0.15.0 阶段 4 复检：单波浪线 / 实体 / 引用表 / 未引用脚注 / 列表内 Setext 已对齐并有共享语料与冻结断言看守；余项维持 spec §2.7.1 明文已知差异，外部 oracle 仍不引入（A54 / ADR-0051 不变） |
| C49 | **保存路径不截断 WAL**：连续保存后 `.iris/` 合计可达主库的 2.2 倍（`benches/m0` 语料实测）；spec §4.1 的索引体积口径不含 WAL，故不计入 ratio 预算 | `crates/iris-core/src/write.rs::write_doc`（保存路径无检查点）；`crates/iris-core/src/index/mod.rs:679`（`rebuild` 末尾 `wal_checkpoint(TRUNCATE)`）；`crates/iris-core/benches/m0.rs` 语料；[spec.md](spec.md) §4.1「`.iris/` 索引体积」 | **接受（登记，2026-12-26）**：理由——WAL 是瞬态，`rebuild` 末尾 `wal_checkpoint(TRUNCATE)` 会搬回主库；代价/收益——连续保存期间磁盘占用可短暂达主库 2.2 倍，换取保存路径不额外做检查点；可观测触发——大库连续保存出现磁盘压力反馈，或 ratio 口径改为含 WAL；复核点——下一次索引体积口径复核 |
| C50 | **随包第三方许可文本未纳入 `export-deps` 校验或复制**：`xtask export-deps` 只校验 zip / 可执行文件的 sha256 与 `pandoc --version` 首行，**不校验也不复制** OFL-1.1（Noto Sans SC / Noto Serif SC）与 GPL-2.0（Pandoc）的许可文本；安装包可能缺少分发所要求的许可全文 | `crates/xtask/src/export_deps.rs`；[THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md) §1「打包义务」；`src-tauri/tauri.conf.json` 的 `bundle.resources` | **登记**：现状——本地构建与开发模式不对外分发，义务尚未到期；处置——任何对外发布前扩展 `export-deps`（校验 + 复制到 `deps/` 并随 `bundle.resources` 入包）或在打包脚本显式复制，二者选一并写进 [release-process.md](release-process.md) §7；可观测触发——发布门槛立项（ADR-0053）、首次对外分发 dmg；复核点——下一次 `export-deps` 或打包流程改动 |

## 门禁覆盖盲区（开放 8 项）

| # | 契约 | 现状 | 处置 |
|---|---|---|---|
| G0 | spec §4.1 性能预算在发布门里零测量（步数与顺序见 `AGENTS.md` 铁律 10） | `xtask perf`（实跑 bench + 2k `view_perf` 五项 + `search_2k_p95_budget` + parse_perf + crash/disk-full）；`xtask scale`（20k 记录项）；`xtask perf --gui`（GUI 三项与帧预算） | **已有装置、不进发布门（v0.13.4 M6-9）**：20k 由 `xtask scale --out` 记录并留档（缺省 `target/iris-evidence/scale-<tree>.txt`；`--compare` 对拍两次测量）；GUI 三项（冷启动 / 常驻内存 / 输入 P95）与帧预算 `paint_p95_ms` 由 `xtask perf --gui` 手动可复现测量并留档（opt-in、不进发布门、不进 CI；[ADR-0057](decisions.md)「不设 GUI 性能自动门」不变）；2k 五项与 bench 仍在 behavior 层。理由——重测量与机器相关的 GUI 判定不进每版发布门；代价/收益——20k 与 GUI 需手动跑，换取不把重测量引入发布门步骤；可观测触发——性能硬门槛回归争议或 20k / GUI 场景成为验收焦点；复核点——下一次性能测量立项；环境注记——本机首跑 `xtask perf --gui` 曾遇 `E0463 can't find crate for tokio_macros` / `tauri_macros` / `serde_derive` 等；真因是 `target/release/deps` 里残留**损坏的 proc-macro dylib**（`dlopen: mis-aligned LINKEDIT string pool`），rustc 加载失败即报「找不到 crate」，与 M6-9 改动无关。处置：删掉这些 dylib 与对应 `target/release/.fingerprint/<pkg>-*`（或 `cargo clean -p <pkg> --release`）后重跑 |
| G4 | 平台承诺（铁律 7）只查过期措辞 | `xtask doc-check`（规则 2 已删——平台承诺只查过期措辞）；`docs/platforms.md` 在检查面内但只查措辞 | **延后（M5.5 不扩门禁）**：需要真实平台承诺漂移事件再评估；基线已覆盖 spec §4 平台口径 |
| G10 | 只跑 commit 层的路径无行为验证 | （v0.12.21 已删：CI 重写为三 job，不再有变更集路由——见 ADR-0054） | **接受（v0.12.20 B7c 复核）**：理由——门禁分层是 ADR-0054 的设计取舍，改动风险由人工评审承担；代价/收益——纯 commit 路径不自动跑行为验证，换取秒级反馈；可观测触发——commit 层路径连续引入行为回归；复核点——下一阶段复核分层路由 |
| G13 | **连续一周只使用 Iris 的 dogfood 未达成** | M4：`git show v0.11.23:docs/m4/dogfood.md` 只有第 1 天；M5.5：`git show 1c5224b^:docs/m5/dogfood.md` 仅 1 条开档记录；M6-10：未安排连续使用周期，无新增记录 | **PARTIAL / 接受（v0.12.20 M5.5 收口；v0.13.5 M6-10 复核仍达成）**：理由——M4、M5.5 均未达成，M6-10 期间未安排连续一周的真实使用，不能补写、不能伪造；可判定口径（供后续里程碑复用）——连续 7 个自然日、每天至少一次真实编辑会话（非测试语料），逐日记日期 / 场景 / 缺口，缺一天即记「未达成」；代价/收益——接受连续使用证据缺失，换取记录如实；可观测触发——后续里程碑要求 dogfood 证据，或维护者开始连续使用；复核点——下一次阶段收口 |
| G25 | **spec §4.1「20k 视图查询记录线」与门禁口径不一致**：`view_perf.rs` 三个 20k 用例断言 `cold` / `p95` < 200ms，`xtask scale` 任一失败即整体失败（CI heavy job 每周跑），但 spec 与用例注释仍称「记录线」；M4 计划里的「视图查询 20k 转硬门槛」无兑现记录 | `crates/iris-core/tests/view_perf.rs`（三个 20k 用例）；`crates/xtask/src/perf.rs`（`run_scale` 用例表）；`.github/workflows/ci.yml`（heavy job） | **登记（不改契约；v0.13.4 M6-9 已补测量与记录）**：是否转为硬门槛须另立 ADR；在此之前不改 spec 措辞，也不把 heavy 层断言当作每版发布门（G0 结论不变）。M6-9 把 20k 三项与 `scale_20k_docs_500mb_budget` 统一进 `xtask scale` 的记录项（tier=record，含 verdict 与数值，两次测量用 `--compare` 对拍）；断言与阈值一行未改，`xtask scale` 任一失败仍整体失败 |
| G26 | **E1 测试钩子路径零自动化覆盖**：`IRIS_TEST_HOOK=1` 的自动开档 / 采样路径（`test_config` / `test_marker` / `onPerf*`）没有任何自动化回归；v0.13.4 实测发现 test-hook effect 被 deps churn 取消后**静默失效**（库开成功但不发 `vault_opened` / `doc_opened` / `editor_ready`），只能靠手工复现与 GUI 装置实测发现 | `src/App.tsx`（test-hook effect）；`src/ipc/testHooks.ts`；`crates/xtask/src/perf.rs`（`perf --gui`） | **接受（v0.13.4）**：理由——钩子只在 `IRIS_TEST_HOOK=1` 下生效、不进生产路径，自动化回归需引入窗口级驱动；代价/收益——接受该路径可能再次静默失效，换取不为测试钩子引入常驻断言与 CI 负担；可观测触发——钩子路径再次静默失效，或 E1 / GUI 验收脚本化立项；复核点——下一次 E1 验收或 GUI 测量立项 |
| G27 | **spec §4.1「硬门槛项回归 >10% 阻断发布」无自动实现**：门禁只断言预算阈值本身；`xtask perf --out` 留档、`--compare` 机械对拍 verdict 段零 diff，数值漂移只记录并标 `drift_over_10pct`、**不判失败**；无基线比对、无夜间检查红 | [spec.md](spec.md) §4.1「回归规则」；[architecture.md](architecture.md) §8「性能」；`crates/xtask/src/perf.rs`（模块头与 `--help`） | **登记（2026-12-26 订正）**：spec 与 architecture 的措辞已改为「由人工对比证据判定」，原「阻断发布并使夜间检查红」的承诺无实现；是否转为自动阻断须先定基线（上一次发布记录？同一 tree？）并另立 ADR；在此之前不把重测量引入发布门（[ADR-0057](decisions.md) 与 G0 结论不变）；可观测触发——硬门槛回归争议出现，或发布门要求自动回归判定；复核点——下一次性能门禁立项 |
| G28 | **`event_bridge_fans_out_to_subscribed_plugin_mailbox_only` 存在时序竞态**：测试连发两条 `index.ready` 后断言 `n == 1`（合并为一条），但 `emit_event` 只入队、合并发生在插件线程消费时——若线程在两条之间已消费邮箱，`n` 为 2。生产语义允许（合并是尽力而为），全量 `gates --tier behavior` 时因 CPU 争抢偶发红（v0.13.5 M6-10 合入门禁实测 1 次；单跑稳定绿） | `src-tauri/src/ipc.rs`（测试 `event_bridge_fans_out_to_subscribed_plugin_mailbox_only`）；`crates/iris-plugin-host` 的事件邮箱合并逻辑 | **登记**：现状——测试把「尽力合并」断言成「必然合并」；处置——修测试（断言 `n` ∈ {1, 2} 且 `last` 为最新载荷，或改为可控时钟 / 同步点），不动生产语义；归行为面改动，不在文档阶段修；可观测触发——下一次 behavior 层偶发红落在该测试；复核点——下一次触碰 `src-tauri/src/ipc.rs` 的测试 |

## 已了结条目（编号锚点，细节见 git 历史）

> 以下编号已了结，只留编号锚点：`docs/` 与源码注释里仍有按编号的引用，删号会打断它们。细节（证据、修复内容、实测数字）在 git 历史（`git log -S` / `git show`）。锚点行前缀用 `- **已修` 或 `- **已了结`（判定不做 / 作废等非「已修」归宿），`xtask doc-check` 的悬空编号检查认这两种前缀。

- **已修 · v0.13.4**：C41、C45
- **已修 · v0.15.0**：A82（列表项末行缩进独立 `^id` 行与内核 `find_inline_id` 同口径；共享语料 `zh-nested-list-tail-id.md` 与 `irSemantics.test.ts` 看守）
- **已了结（判定不做）· v0.15.0**：A41（余项均为 spec §2.7.1 明文已知差异：leading-pipe 单列表、脚注定义内 link-ref、容器内 Math 吞围栏；共享语料与冻结断言集覆盖其余形态）
- **已修 · v0.13.0**：A39（分批修 + 复检 150 例双侧对拍归零）、A40、A73、C39（生产环单向 + 白算 IR 消除 + index 拆分）
- **已了结（判定不做）· v0.13.0**：A77、A78、A79、A80、A81（GFM 已知差异已写进 spec §2.7.1；复核点：下一次 GFM 符合度复核）
- **已修 · v0.13.1**：C43（R6 值依赖清零）、C44（`tableCellInline` 改走 IR 片段入口）
- **已修 · v0.13.2**：C9、C10、C11（插件入口重读 `plugins_enabled` / `Actor::Plugin` 生产构造 / `CommandVisibility` 校验）
- **已修 · v0.15.2**：C51
- **已了结（未复现）· v0.15.2**：A83（2026-12-29 六场景复测未复现，无代码修复；复核点——下一次视图刷新改动；若再现先查事件监听注册时机与 watcher 是否在运行）
- **已了结（作废）**：B46（M4 验收清单三件交付物不存在，需求并入 `docs/m5/` 验收档案）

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
