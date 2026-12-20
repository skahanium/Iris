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

## A 类 · 契约违反型（开放 13 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| A39 | **容器内 Math 块 / 跨行行内 Math 两侧未对齐**：comrak 在 `> $$`、列表内 `$$` 产 MathBlock，编辑器只按裸行扫描；`$a⏎b$` comrak 产 Math，编辑器行内扫描遇换行停止 | `src/editor/longform.ts:144-210` / `:251`；`crates/iris-core/src/parser.rs`（comrak math 选项） | **延后（v0.12.19 B7b，写四元组）**：理由——容器/跨行 Math 契约未定，inline widget 跨行需先验证 CM6 约束；代价/收益——改动跨解析与装饰层，本批收益低于回归风险；可观测触发——用户编辑容器内/跨行 Math 时报告错位，或语料加入对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后，不随 B7b 扩范围；M6-3 收口（[ADR-0058](decisions.md)）；M6-3（v0.13.0）：补实现未做，留待后续（本轮预算不足）；部分修（v0.13.0 M6-3）：跨行行内 Math 已统一（longform 段内跨行 + 语料 math-multiline-inline）；容器内 `> $$` / 列表内 `$$` 仍未对齐（comrak 产 display Math closed:false，编辑器无）；M6-3 复核 probe：`> $$`/`- $$` 多行形态 comrak 给两个 `Math{display:true,closed:false}`（span 是两个 `$$` 记号本身）；TS 不发 Math——longform 块级扫描把该行 `$$` 当未闭合 fence 掩码，且 IR math payload 恒 `closed:true`；M6-3 复核 probe 2：`> $$\n> x\n> $$\n` Rust 是 Math 2..13 closed:true；TS math-display 2..13 但 tex 含 `> ` 前缀（"> x\n>"）且 kind 为 display，不是 math-block；已修（v0.13.0 M6-3）：引用块内多行 `> $$\n> x\n> $$` 判 math-block 且 tex 剥掉 `>` 前缀（语料 math-blockquote-block，双侧对拍通过）；列表缩进形态与无前缀 `> $$\nx\n$$`（closed:false）仍留债；已修（v0.13.0 M6-3）：列表项内多行 $$ 块（ListItem 段落以 $$ 起止 → math-block，语料 math-list-block）；无前缀 `> $$\nx\n$$`（closed:false）仍留债；M6-3 probe 3（未闭合 display Math）：顶层 `$$\nnever closed\n` → Rust Math 0..15 closed:false（跨整块）；`$$` → 0..2 closed:false；`a $$ b` → 无。TS 的 math payload 恒 closed:true 且装饰层只按 kind 渲染，要统一需补 closed 建模 + 装饰层跳过 closed:false；已修（v0.13.0 M6-3）：顶层未闭合 display Math 的 closed:false 已统一（LongformRange.closed + IR payload closed + 装饰/blockScan 跳过 closed:false；语料 math-unclosed-block）；已修（v0.13.0 M6-3）：引用块内单独一行 `$$`（无 `>` 续行）按 comrak 发 closed:false 的 Math 块（2..4、7..9）；注：该源 blockquote 节点 span 仍与 Rust 不同（Lezer 0..9 vs comrak 0..4），未入语料 |
| A40 | **行内代码不能跨块边界**：`inlineCodeRanges` 只以**空行**判块边界，仍会把跨围栏/标题/列表边界的反引号配对 | `src/editor/dialect.ts:216-265`（`:233-241` 注释只提空行） | **延后（v0.12.19 B7b，写四元组）**：理由——需要 GFM 树 InlineCode 边界或显式块边界，先与 A33 统一口径；代价/收益——跨树/块边界实现复杂，本批不扩范围；可观测触发——用户代码片段跨块边界被误配对，或 GFM 语料出现对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后；M6-3 收口（[ADR-0058](decisions.md)）；M6-3（v0.13.0）：补实现未做，留待后续（本轮预算不足）；已修（v0.13.0 M6-3）：longform 行内代码掩码改取 GFM 树 InlineCode 区间（跨标题 / 列表不再互配） |
| A41 | **v0.11.23 后剩余非阻塞 Math 边界**：缩进 trailer `$$x$$⏎  ^abcde` 两侧不一致；容器内 fenced math 内核有 MathBlock、编辑器无 range；无管道表头单列表 / 脚注定义内 link-ref 等 Lezer 与 comrak 扩展差异；fenced math 在段落行后 + trailer 的 blockIds 徽记丢失 | `src/editor/longform.ts` / `blockIds.ts` / `dialect.ts`；`crates/iris-core/src/parser.rs` | **延后（v0.12.19 B7b，写四元组）**：理由——发布不阻塞，需按 A39/A40 记录并补语料；代价/收益——Math 边界长尾差异，本批只收口 A 类明确违反；可观测触发——用户报告 Math 边界错位、或双语料新增对应样本；复核点——M5.5 收口（v0.12.20）复核仍延后并补语料；M6-3 收口（[ADR-0058](decisions.md)）；M6-3（v0.13.0）：补实现未做，留待后续（本轮预算不足）；M6-3 复核 probe：`$$x$$\n^abcde` 与 `$$x$$\n  ^abcde` 传 tree 时 TS 均判 math-block（早前未传 tree 的探针才出 math-display）；容器内 fenced math 仍无 range，无管道表头单列表 / 脚注定义内 link-ref 未处理；M6-3 复核（blockId 徽记，仍未修）：`段\n$$\nx\n$$\n^abcde\n` Rust 分块 paragraph 0..3 + math 4..11（block_id abcde），TS scanBlocks 只有一个 paragraph 块（0..4）且 trailers=[]；因 blockScan 的 math 判定要求「段落起点在 math 区间内」（node.from >= r.from），此处 lezer Paragraph 从 0 起。试改判定为「math 在段落内」→ blockIds / mathBlocks 两个既有测试红，已回滚；已修（v0.13.0 M6-3）：blockScan 的 math 判定合并（段落起点在 math 内 || math 在段落内）——`段\n$$\nx\n$$\n^abcde` 的 trailer 徽记恢复（abcde）；blockIds.test 加用例；M6-3 复核 probe（剩余项，未修）：`| a\n| ---\n| 1\n`（仅前导管道的单列表）Rust 产 Table、TS 产 paragraph（Lezer 不识别该形态，需改 grammar）；脚注定义内 link-ref 两侧 IR 形状不同（Rust 只 LinkReferenceDefinition；TS 是 footnote + embed/link_reference + link_reference_definition）；M6-3 收口：剩余两条（前导管道单列表 / 脚注定义内 link-ref）按 spec §2.7.1「已知差异」声明不做 |
| A54 | **GFM 符合度无外部看守**：语料 expected 由内核自生成，发布门无 Markdown 检查（步数与顺序见 `AGENTS.md` 铁律 10） | [decisions.md](decisions.md) ADR-0051 | **延后（v0.12.14，ADR-0051 修订 ADR-0043 决定 8）**：现有固定夹具 + 注册表完备性门禁 + 双侧 IR 对拍继续承担看守；外部 13 类块级 oracle 明确延后，不伪造覆盖报告。四元组见 ADR-0051（触发：第二维护者 / GFM 升级争议；复核点：M5.5 收口（v0.12.20）复核，仍延后）；M6-3 收口（[ADR-0058](decisions.md)）：改固定夹具、双侧对拍与已知差异清单；M6-3：已知差异清单写进 spec §2.7.1（固定夹具 + 双侧对拍 + 已知差异；不引入外部 oracle） |
| A71 | **外部 URL 点击打开未兑现**：spec §2.7.1 写「可点」，v0.12.14 起内部目标可跳转、外部 URL 只悬停不打开（用户裁决：不引入系统 opener 能力） | `src/editor/linkDisplay.ts`（`linkActivationExtension`）；`docs/spec.md` §2.7.1 点击口径 | **延后（v0.12.14）**：理由——打开外部 URL 需要系统 opener 能力，与「核心零网络 / 能力只属于插件」的铁律 2 与 I5 决策耦合，需先定能力边界；代价收益——放弃一键打开外链的便利，换取不引入新的系统能力面；可观测触发——用户明确要求打开外链，或插件能力面（I5）落地；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A73 | **mermaid 围栏口径三处分叉**：IR（Rust `syntax/build.rs` 与 TS `ir.ts`）用全等 `info == "mermaid"`，编辑器渲染与导出 `mermaid_body` 用前缀——` ```mermaid foo ` 在 IR 是 `code_fenced`、在编辑器与导出按 mermaid 处理 | `crates/iris-core/src/syntax/build.rs:258`；`src/editor/ir.ts:1103`；`crates/iris-core/src/export/filter.rs:143`；`src/editor/fenceRenderers.ts` | **延后（v0.12.14）**：注册表已按契约逐项登记匹配方式（`mermaid` 前缀 / `iris` 全等，spec §2.6 写死 iris 全等），未改 IR；理由——统一为前缀需改双侧 IR + 语料快照，超出 B6a 时间盒；代价收益——保留一处只影响 IR 消费方的口径差；可观测触发——出现依赖 `mermaid` 构造的 IR 消费方，或 GFM 升级争议；复核点——M5.5 收口（v0.12.20）复核，仍延后；M6-3 收口（[ADR-0058](decisions.md)）：统一到注册表口径；已修（v0.13.0 M6-3）：IR 统一为 mermaid 前缀匹配（Rust build.rs + TS ir.ts），导出与注册表同口径；语料加 mermaid-info-prefix |
| A74 | **文首 / 文末空行只能单向前推**：块分隔光标守卫（v0.12.16）在文首空行上只能把光标推向前进方向、文末空行只能推向后退方向，于是「文首按 ←」「文末按 →」成为无操作 | `src/editor/blockGapCaret.ts`（`gapTarget`）；`src/editor/typography.ts` | **延后（v0.12.16）**：理由——零高行没有可停靠的落点，推向另一侧是唯一自洽的选择；代价收益——到头时该方向键不移动（与「文档开头 / 结尾」的心智一致）；可观测触发——用户要求在文首 / 文末空行上停靠编辑；复核点——M5.5 收口（v0.12.20）复核，仍延后 |
| A75 | **手动创建的空 `未命名.md` 也会被销毁**：关闭标签的判定是「默认名 + 磁盘仅 ASCII 空白」，无从区分文件由外壳创建还是用户手动创建 | `src/shell/blankDoc.ts`（`isUntitledPath` / `isBlankText`）；`src/App.tsx`（`discardBlank`） | **接受（v0.12.16）**：理由——内容为空意味着没有数据损失，且名字与自动生成口径完全一致；代价收益——放弃「来源可区分」，换取判定可跨重启成立（记录来源的方案在重启后必然丢失）；可观测触发——用户反馈空白文档被误删；复核点——出现误删反馈时改为记录自动创建来源（vault 内可再生标记） |
| A77 | **GFM tagfilter 零实现**：comrak 1.2.0 已移除该扩展，编辑器不渲染 DOM，导出侧无契约 | `crates/iris-core/src/parser.rs` comrak 选项 | **延后**：理由——tagfilter 是 GFM 的安全过滤（禁 `<script>` 等），Iris 编辑器不渲染 DOM、导出走 Pandoc/Typst 各自过滤，当前无攻击面；代价/收益——引入需自实现过滤器并贯穿三端，收益低；可观测触发——出现原生 HTML 渲染或导出保真 HTML 的需求；复核点——下一次 GFM 符合度复核；M6-3 收口（[ADR-0058](decisions.md)）：写进 spec 声明不做并关闭；M6-3 判定：不做（spec §2.7.1「已知差异」已声明） |
| A78 | **单波浪线删除线两侧分叉**：GFM 允许 1–2 个 `~`，comrak 判 Strikethrough，lezer 只认 `~~` | `src/editor/markdownParser.ts`（`gfmParser`）；`crates/iris-core/src/parser.rs`（strikethrough 开） | **延后**：理由——lezer 的 `Strikethrough` 只认双波浪线，单 `~` 需自写扩展；代价/收益——为 GFM 边角形态引入自定义 grammar，收益低；可观测触发——用户报告 `~x~` 呈现与 GFM 不一致；复核点——下次 GFM 符合度复核；M6-3 收口（[ADR-0058](decisions.md)）：补实现或写进 spec 声明不支持；M6-3 判定：不做（spec §2.7.1「已知差异」已声明：只认 ~~x~~） |
| A79 | **`_www.a.com` 自动链接两侧分叉**：comrak 认（GFM 允许 `*_~([` 前缀），lezer 因 `\w` 含下划线不认 | `src/editor/markdownParser.ts`；`crates/iris-core/src/parser.rs`（autolink 开） | **延后**：理由——lezer 自动链接的 `_` 边界限制，属上游行为；代价/收益——自写/替换 autolink 扩展收益低；可观测触发——用户报告 `_www.` 链接不可点；复核点——下次 GFM 符合度复核；M6-3 收口（[ADR-0058](decisions.md)）：补实现或写进 spec 声明不支持；M6-3 判定：不做（spec §2.7.1「已知差异」已声明：_www. 不认） |
| A80 | **实体判据编辑器比 comrak 宽**：`&notanentity;` 被 lezer 包成 `Entity`，comrak 视为字面文本 | `src/editor/htmlEntities.ts`；`src/editor/markdownParser.ts` | **延后**：理由——lezer 的 Entity 节点范围宽于 HTML5 实体表，编辑器侧有 `known` 判定可挡呈现（A61 已修）；代价/收益——改 grammar 或再加一层过滤，收益低；可观测触发——出现实体误呈现；复核点——下次 GFM 符合度复核；M6-3 收口（[ADR-0058](decisions.md)）：以 HTML5 实体表收窄；M6-3 判定：以 HTML5 实体表为准（spec §2.7.1「已知差异」已声明；编辑器 known 判定已挡 A61） |
| A81 | **引用块 / 列表内表格编辑器无组件**：GFM 允许容器内表格，编辑器只渲染顶层表格 | `src/editor/dialect.ts`（顶层判定）；`src/editor/tableView.ts` | **延后**：理由——容器内表格需嵌套组件与嵌套表格的布局支持；代价/收益——改动大、收益低；可观测触发——用户在引用块 / 列表内写表格；复核点——下次 GFM 符合度复核；M6-3 收口（[ADR-0058](decisions.md)）：支持或显式声明不支持；M6-3 判定：不做（spec §2.7.1「已知差异」已声明：编辑器只渲染顶层表格） |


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

## C 类 · 结构型（开放 28 项）

| # | 项 | 证据 | 处置 |
|---|---|---|---|
| C1 | `App.tsx` 3466 行 / 55 `useState` / 49 `useCallback` / 26 `useEffect` | `src/App.tsx` | M5.5 B5：`currentOffset`/面板状态下沉、Profiler 后评估；不整体重写 |
| C2 | 前端 11 个 >500 行文件 | `FileTree.tsx` 1464、`dialect.ts` 1348、`longformViews.ts` 1236、`blockIds.ts` **1103**、`ViewPane.tsx` 966、`DocEditor.tsx` 833、`tableGrid.ts` 767、`tableViews.ts` 725、`markerHide.ts` 583、`UnifiedSearch.tsx` 514、`PropertiesPanel.tsx` 513 | M5.5：只随 B2/B5 触及的边界拆，不按行数拆 |
| C3 | Rust **15** 个 >500 行文件（src 侧） | `index.rs` 4914、`parser.rs` 2675、`view.rs` 2595、`session.rs` 2476、`commands.rs` 2419、`export/filter.rs` 2075、`properties.rs` 1947、`write.rs` 1220、`vault.rs` 1120、`syntax/build.rs` 1066、`watcher.rs` 942、`syntax/registry.rs` 761、`resolver.rs` 724、`view_state.rs` 711、`export/mod.rs` 596 | M5.5：不按行数拆；仅按 B2/B3/B4 的真实边界（IR/索引/锁）处理；M6-1 拆分后 index/mod.rs 4693 行（>500 行文件仍 15 个） |
| C4 | 层级方向门禁已加、**拆分未做** | `xtask boundaries`（R6 跨层 import，v0.11.13 落地） | M5.5 B7a（v0.12.18）：判据已加固并分栏（值 / 类型依赖，见 G19）；**值依赖未清零**，见 C43；不搬大模块 |
| C5 | 命令分支测试**部分覆盖**：`view.addRow` / `doc.rename` / `doc.move` / `folder.create` 已有；`view.create` / `doc.delete` / `export.*` 仍零测试 | `src/__tests__/AppViewCommit.test.tsx:139,170`、`src/__tests__/App.test.tsx:375,383,1438-1450` | 推 M4（补剩余 3 组） |
| C6 | 零测试模块**部分收口**：`motion.ts` / `recentVaults.ts` 已有测试；`BoardPane.tsx` / `usePropertiesPanel.ts` 仍无 | `src/shell/__tests__/motion.test.ts`、`recentVaults.test.ts` | 推 M4 |
| C8 | `ViewPane` 列宽防抖**已覆盖**、**竞态仍无测试** | `src/shell/__tests__/ViewPane.test.tsx:280-308`（`it("C8：列宽防抖合并…")`） | 推 M4（补落盘期间再调宽 / 卸载后落盘 / 响应乱序） |
| C9 | `Registry.plugins_enabled` 只写不读 | `crates/iris-core/src/properties.rs:708,790,988` | 接受（ADR-0007/0011 的接缝，首个对外发布后启用）；M6-6 兑现（[ADR-0058](decisions.md)）：`plugins_enabled` 被读取并影响加载 |
| C10 | `Actor::Plugin` 零生产构造 | `crates/iris-core/src/model.rs:14,23,56,65` | 同上；M6-6 兑现（[ADR-0058](decisions.md)）：`Actor::Plugin` 有生产构造点 |
| C11 | `CommandVisibility` 从不校验 | `crates/iris-core/src/commands.rs:570`；`src-tauri/src/ipc.rs`（零命中） | 同上；M6-6 兑现（[ADR-0058](decisions.md)）：`CommandVisibility` 在命令分发处校验 |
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
| C41 | **docx 文本层抽取对多行代码块不断行**：Pandoc 把围栏代码块写成同一段落内的 `<w:br/>`，`docx_text_layer` 只拼 `<w:t>` 不插行，`fixture-view.docx.txt` 里三行 `iris` 查询粘成一行（导出产物本身正确） | `crates/iris-core/tests/export_pipeline.rs`（`docx_text_layer`）；`tests/golden/m3-export/expected/fixture-view.docx.txt` | 推后续补丁：`docx_text_layer` 遇 `<w:br/>` 插行后重生成全部 `.docx.txt` 基线（三件套 + view）；触发：下次导出金样重拍 |
| C43 | **R6 值依赖未清零**（v0.12.18 B7a 收窄 C4）：`editor→shell` 的 `NARROW_MAX`（longformViews）/ `motionMs`（DocEditor）、`shell→editor` 的 `errorText`（ViewPane）、`ipc→editor` 的 `renderMermaidSvg`（exportAssets）、`editor→ipc` 的 `assetUrl` / `executeCommand` / `linkCandidates` 仍是运行时值依赖 | `check-boundaries.sh` 的 `R6_ALLOW_VALUE`（6 条） | **延后（v0.12.18）**：理由——清零需把值下沉到公共模块或改模块归属（`errorText` 在 `usePanelQueries.ts` 已有第二份实现），属搬模块而非补丁；代价与收益——接受三层仍有 6 条值依赖，换取不引入新抽象、不动模块边界；可观测触发——出现第二处消费同一值依赖，或层级方向造成真实缺陷（循环 import / 初始化顺序）；复核点——B7c 阶段验收；M6-1 清零（[ADR-0058](decisions.md)）：值下沉 `src/shared/`，R6 值依赖白名单归零；改判 M6-5（M6-1 收口：值下沉触及 design-check 对拍与 R4 平台 API 白名单，超出本阶段上限，按决策点顺延） |
| C44 | **`src/editor/tableCellInline.ts` 自建第二解析器（登记放行，待拆）** | `src/editor/tableCellInline.ts:14,18`：`import { GFM, parser as baseParser } from "@lezer/markdown";` / `const cellParser = baseParser.configure([GFM]);` —— 违反「语法识别单入口」（spec I11 / R7 精神），属**既有偏离**；`check-boundaries.sh` R7 将它（`src/editor/tableCellInline.ts`）与唯一 parser 定义处（`src/editor/markdownParser.ts`）一起具名登记放行，其余文件禁止从 `@lezer/markdown` 取 `parser` 或调用 `.configure(...)` 构造解析器 | **登记放行，待拆（v0.12.20 B7c）**：先加门禁再拆（同 C4 处置范式）——理由：本轮收口不做行为面改动，迁移单元格解析器需双侧语料与视觉复验；代价：「单入口」在表格单元格内联这一支上仍不成立；可观测触发：单元格内联语法与 IR/内核出现语义漂移，或下次触碰 `tableCellInline.ts` / R7 判据时；复核点：下一阶段收口复核（与 C4 同批复核）；M6-5 拆（[ADR-0058](decisions.md)）：改消费内核 IR，R7 白名单 2 减为 1 |
| C45 | **IME 模块级组合态可被迟到的异步事件翻转**：`src/shared/ime.ts` 的 `composing` / `compositionEndedAt` 是模块级 wall-clock 状态，`src/testSetup.ts` 的 beforeEach 只挡跨用例残留；本用例内迟到的 `compositionend` 仍会让 `Modal` 的 Esc 守卫（`event.isComposing` 或 `imeGraceActive()`）吞掉 Esc，表现为「单跑绿、全量偶发红」 | `src/__tests__/App.test.tsx`（v0.12.21 已在两处 Esc 派发前再归零）；CI run 50476250338 的 `pnpm test` 实测复发 | 延后：给 `ime.ts` 换可注入时钟，或统一给所有按 Esc 的用例加派发前归零（Modal / CommandPalette / UnifiedSearch / SettingsPanel / ViewPane / PropertiesPanel / ConflictDialog 共 7 个文件）；M6-9 修（[ADR-0058](decisions.md)）：`ime.ts` 换可注入时钟 |

| C46 | **内核异步 API 未立项**：`Session` 50 个公开方法、0 个 `async fn`；`CommandDescriptor.long_running` 只移出锁，无超时与取消点（[architecture.md](architecture.md) §7.1 S11） | `docs/architecture.md` §7.1（S11 尚未落地）；[ADR-0049](decisions.md) | 登记（M6 方向：内核管线与解耦）；立项须另立 ADR；M6-2 抽锁边界、M6-7 补异步 API 与取消点（[ADR-0058](decisions.md)）；M6 已立项（ADR-0058），原「立项须另立 ADR」已满足；M6-2 已抽锁边界（v0.13.0）：IndexHandle / lock_session，签名去锁类型、30 处 session 锁收敛 |
| C47 | **产品化缺口**：用户手册、迁移指南、issue 模板、发布流程、签名与公证、项目许可决定均未做（`LICENSE` 仍是 All rights reserved） | `LICENSE:3`；[roadmap.md](roadmap.md) §2 必要条件 | 登记（M6 方向：产品化）；发布门槛未立项（[ADR-0053](decisions.md)）；M6-10 补齐（[ADR-0058](decisions.md)）：手册、迁移指南、issue 模板、发布流程、许可决定；M6 已立项（ADR-0058） |
| C48 | **GFM 边角无外部看守**：Math 容器 / 跨行边界、tagfilter、单波浪线删除线、实体判据、容器内表格仍分叉（A39–A41、A77–A81） | 见本表 A 类对应行；[roadmap.md](roadmap.md) §1.2 | 登记（M6 方向：GFM 符合度）；先补语料再动实现；M6-3 收口（[ADR-0058](decisions.md)）：先补语料再动实现；M6 已立项（ADR-0058）；M6-3 收口（已知差异进 spec §2.7.1） |

## 门禁覆盖盲区（开放 5 项）

| # | 契约 | 现状 | 处置 |
|---|---|---|---|
| G0 | spec §4.1 性能预算在发布门里零测量（步数与顺序见 `AGENTS.md` 铁律 10） | `xtask perf`（实跑 bench + 2k `view_perf` 五项 + `search_2k_p95_budget` + crash/disk-full） | **接受残余（v0.12.20 B7c 复核）**：理由——2k 五项与 bench 已进发布门，20k 与 GUI 三项需专门测量装置；代价/收益——20k/GUI 不在每版发布门，换取不把重测量引入发布门步骤；可观测触发——性能硬门槛回归争议或 20k 场景成为验收焦点；复核点——下一阶段性能测量立项；M6-9 补 20k 与 GUI 可复现测量装置（不进发布门） |
| G4 | 平台承诺（铁律 7）只查过期措辞 | `xtask doc-check`（规则 2 已删——平台承诺只查过期措辞）；`docs/platforms.md` 在检查面内但只查措辞 | **延后（M5.5 不扩门禁）**：需要真实平台承诺漂移事件再评估；基线已覆盖 spec §4 平台口径 |
| G10 | 只跑 commit 层的路径无行为验证 | （v0.12.21 已删：CI 重写为三 job，不再有变更集路由——见 ADR-0054） | **接受（v0.12.20 B7c 复核）**：理由——门禁分层是 ADR-0054 的设计取舍，改动风险由人工评审承担；代价/收益——纯 commit 路径不自动跑行为验证，换取秒级反馈；可观测触发——commit 层路径连续引入行为回归；复核点——下一阶段复核分层路由 |
| G13 | **M4 DoD「连续一周只使用 Iris」未达成** | `git show v0.11.23:docs/m4/dogfood.md` 只有第 1 天；`git show 1c5224b^:docs/m5/dogfood.md` 仅 1 条开档记录 | **PARTIAL / 接受（v0.12.20 M5.5 收口）**：理由——M4 未达成，M5.5 期间仅 1 条开档记录，不能补写、不能伪造；代价/收益——接受连续使用证据缺失，保留如实记录；可观测触发——后续里程碑要求 dogfood 证据；复核点——下一阶段收口；M6-10 按可判定口径如实记录，不得补写或伪造 |
| G25 | **spec §4.1「20k 视图查询记录线」与门禁口径不一致**：`view_perf.rs` 三个 20k 用例断言 `cold` / `p95` < 200ms，`xtask scale` 任一失败即整体失败（CI heavy job 每周跑），但 spec 与用例注释仍称「记录线」；M4 计划里的「视图查询 20k 转硬门槛」无兑现记录 | `crates/iris-core/tests/view_perf.rs:1,183-186,245-250,370-375`；`crates/xtask/src/perf.rs:160-212`；`.github/workflows/ci.yml:164-165` | **登记（不改契约）**：是否转为硬门槛须另立 ADR；在此之前不改 spec 措辞，也不把 heavy 层断言当作每版发布门（G0 的「发布门零测量」结论不变）；M6-9 只补测量与记录 |

## 已了结条目（编号锚点，细节见 git 历史）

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
