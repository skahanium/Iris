# M3 S4 · 题注、Callout 与脚注渲染

> **归档说明（v0.5.0）**：本文是 M3 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M3 · 依赖：S1 · 规模：M（4–6 天） · 状态：**完成（2026-12-05）**；渲染/测试/证据齐备（实施记录见 §7）
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md) §2.7/§3.1/§3.5 · 设计：屏 9（长文组件）

## 1. 目标

把 S1 解析出的长文结构渲染出来：callout 卡片、图/表题注与自动编号、交叉引用「图 1」「2.3 节」与跳转、脚注页边注与悬停。样式走「砚」token，窄屏按 §3.5 退化。

## 2. 做与不做

### 做

- callout 卡片（按 S0 冻结类型清单）；未知类型退化引用块并标注。
- 图/表题注样式与自动编号显示；编号取 S1 解析层计数（与导出同源）。
- 交叉引用渲染与点击跳转（同文档锚点；悬空显示快照 + 标记）。
- 脚注：页边注 + 悬停预览；≤880px 窄屏退化为文末脚注。
- 标记显隐（spec §3.1）：题注/callout 语法标记光标进出显隐。

### 不做

- 不碰表格组件（S5）与导出 UI（S6）；不改解析语义（S1 冻结）。
- 不做脚注自定义编号/多流/尾注切换；不做题注样式编辑器（编号样式 v1 固定）。
- 不做批注/评论系统；页边槽本步只承载脚注。

## 3. 前置条件

- S1 验收通过：五扩展解析与编号计数可用；一致性语料绿。
- S0 屏 9 评审结论已回写 design README（callout/题注/页边脚注的密度与状态）。

## 4. 施工步骤

### 4.1 Callout 卡片

- `> [!type] 标题` 渲染为卡片（类型图标/标题/正文）；类型清单按 S0 冻结，样式走 token（无阴影堆叠、无玻璃拟态）。
- 未知类型：退化引用块 + 标注提示；源码模式显示原文；标记显隐按 §3.1。

### 4.2 题注与编号

- 图题注（`![题注](img){#fig:id}`）与表题注（`Table: … {#tbl:id}`）渲染为题注样式；编号显示取 S1 计数（图/表独立计数）。
- 缺 ID 的题注只显示文本（不编号）；`{-}` 口径对标题生效，题注按 S0 细则。

### 4.3 交叉引用

- `[@fig:id]` / `[@tbl:id]` / `[@sec:id]` 渲染为「图 1」「表 2」「2.3 节」（样式含朱砂链接色，用量克制）。
- 点击跳转到目标块；悬空显示快照/目标名 + 标记（§3.4 口径）；编号变化即时刷新（消费同一计数）。

### 4.4 脚注

- `[^1]` 引用渲染为上标标记；页边槽显示脚注内容（spec §3.5）；悬停预览全文。
- 窄屏（≤880px 或页边槽不可用）退化为文末脚注列表，双向跳转。
- 脚注定义块遵循块 ID trailer 规则；编辑脚注正文不破坏引用配对。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| callout | 卡片渲染/未知类型退化/标记显隐；截图证据 |
| 题注 | 图/表题注样式 + 自动编号与 S1 计数一致 |
| 交叉引用 | 渲染「图 1」「2.3 节」；点击跳转；悬空标记 |
| 脚注 | 页边注 + 悬停；窄屏退文末；E1 含窄屏截图 |
| 门禁 | fmt/clippy/test、typecheck/lint/test、check-version/boundaries |

## 6. 风险与退出

- **风险**：编号显示与导出漂移；页边脚注在窄屏/长文下挤压正文。
- **缓解**：编号单一来源（S1 计数）；窄屏退文末（契约既定）；E1 截图对照屏 9 基线。
- **退出**：验收全过；长文在编辑器内「所见」完整，S6 导出彩排的「所得」有对照。

## 7. 实施记录（2026-12-05）

**架构（`src/editor/longformViews.ts` + `dialect.ts` 补 span）**

- 渲染层与 `longformDecor`（公式/mermaid）同构：光标进入结构即显源码、离开即渲染；装饰只读不改字节。
- `dialect.ts` 扩展为带 span 的语义层（标题/图片/表题注/callout 区域/脚注定义与引用/交叉引用各有字符区间），新增 `images`（含无 `{#fig:id}` 的普通图片）与 `footnoteRefs`；`m3-dialect-structure.json` 94 例双侧对拍不受影响（`toShape` 只比语义字段）。
- **callout 用行装饰画卡片**（不是块替换）：与嵌套的公式/mermaid 块替换零冲突，光标在卡内编辑时卡片结构不跳变；`> ` 前缀与 `[!type]` 标记随光标显隐（spec §3.1）。未知类型退化引用块 + 「未知：type」标注。
- **图题注用行内 widget**（不用 block 替换：CM6 要求块替换整行对齐，图可能嵌在句中）；独占整行时行装饰居中。插图经只读 IPC `asset_url` 解析绝对路径 → `convertFileSrc` 显示；解析失败退「〔插图不可用〕」。无 `{#fig:id}` 的普通图片渲染图 + 无编号题注（语料 `fig-caption-no-id` 的 render 形态）。
- 交叉引用渲染「图 N」「表 N」「N.N 节」；`{-}` 目标渲染标题文字；悬空渲染 `id（目标已删除）`（与导出侧同口径）；点击/Enter 跳转目标（键盘可达）。
- 脚注：上标标记（重复引用同号）；定义块样式化并把 `[^label]:` 换成「注 N」徽记；**页边注层**（右窄槽 116px、11px 次要色、编号朱砂）+ 自持悬停预览；≤880px 或页边槽宽度不足 → 文末脚注列表（双向跳转）。页边注层内容与定位分离：内容在构造/update 渲染（不读布局），定位只在 `requestMeasure({read, write})` 里读（CM6 禁止在 update 阶段读布局）。
- 标题自动编号（`1` / `1.1`）：解析层计数，非语法标记恒显。

**IPC（铁律 9）**：新增只读 IPC `asset_url`（`docs/commands.md` 已登记）：vault 相对附件路径 → 绝对路径，走 `path::resolve_read_target`（§2.9 边界）。

**Marker**：`longform_views_rendered`（10 项：callout / callout_unknown / figure / table_caption / heading_number / crossref / crossref_dangling / footnote_marker / margin_note / footnote_end），DOM 侧走 `data-longform` + `data-longform-state="rendered"`（与 S3 同约定）。

**测试**：`longformViews.test.ts` 18 项（编号与题注、交叉引用与跳转、脚注标记与文末列表、callout 卡片与标记显隐、悬停预览、源码模式、语料渲染一致性 5 例）；全量前端 48 文件 486 passed。

**E1（`scripts/accept-m3-s4.sh`，真实应用）**：宽屏段 `longform_views_rendered` 十项断言全过
（callout 2 / callout_unknown 1 / figure 1 / table_caption 1 / heading_number 1 /
crossref 5 / crossref_dangling 1 / footnote_marker 3 / margin_note 2 / footnote_end 0）；
窄屏段（窗口 800×560）断言 `margin_note=0 / footnote_end≥1`（matchMedia 断点切换生效）。
两段均为窗口级截图（CGWindowID）+ M2 三件套（markers / summary / vault 前后 sha256），
证据 `docs/m3/evidence/v0.5.0/m3-s4-{wide,narrow}.png` 等。人工核对（对照屏 9）：
callout 卡片（发丝描边 + 左色条 + 类型标签 + 标题行）、图注「图 1 · …」、表注「表 1 · …」、
交叉引用朱砂链接色与悬空「gone（目标已删除）」、脚注上标与右页边槽「注 N · 内容」、
窄屏文末脚注列表——均符合。

**视觉回归**：状态 `23-s4-longform-views`（宽屏，含页边注）/ `24-s4-footnotes-narrow`
（窄屏，文末列表）/ `25-s4-fn-preview`（宽屏，悬停预览）；因 S4 渲染改变了既有编辑器
状态观感（callout 卡片、脚注标记），基线已全量重建（35 项状态×视口组合），
连跑两遍全量对拍 0.000% 变化（确定性验证）。

**实现中修掉的五个真缺陷**（E1 截图人工核对暴露）：
1. **页边注堆在编辑器左上角**：CM6 6.43 的 ViewPlugin **没有 `measure()` 方法**（写了不会被调），
   布局读取必须走 `view.requestMeasure({read, write})`；已改为 MeasureRequest 模式，
   并在构造期补一次 rAF 重测、监听滚动重定位。
2. **窗口跨断点不切换模式**：`modeChanged` 从未被触发——已加 matchMedia change 监听
   → dispatch → 装饰重建（窄屏文末列表 / 宽屏页边注切换）。
3. **重复引用的页边注重复内容**：改为「一注一条」锚定首次引用（屏 9 / 与导出
   「页底不重复内容」同口径）。
4. **悬停预览落不到标记旁**：`hoverTooltip` 的 `posAtCoords` 对行内替换 widget 的命中
   判定不可靠 → 改自持实现（`closest('.cm-fn-marker')` + MeasureRequest 定位）。
5. **预览元素掉到编辑器左下角**：`.cm-fn-preview` 漏 `position: absolute`，样式替换
   静默失败后以 static 流落位 → 补定位属性（自持实现的一部分）。

**视觉回归 flake 排查中修掉的真缺陷**（同一状态两种截图、0.9%–1.5% 假阳性 diff）：
1. **图注图片加载在滚动之后改变布局**：`img.complete` 对**尚无 src** 的元素返回 true，
   等待方按 complete 放行会在 `resolveAsset`（异步 IPC）回来后被图片加载的布局位移
   打个措手不及（行剖面实测正文整体位移 82px）→ 图注在图片落定（load / error /
   不可用）前保持 `data-longform-state="pending"`，settleScroll / 全局稳定化 /
   DocEditor 计数同一口径等待；另加图片固有尺寸缓存（widget 重建按 width/height
   属性预留占位，CLS）。
2. **滚动落点在布局稳定前就定位**：字体换入、图片解码都会改变行高，一次性
   `scrollIntoView` 的落点随后作废（状态 04 的注释早已写明，23/24/25 漏了同款等待）
   → 动作统一为 `settleScroll`：字体/图片/pending 落定后自校准滚动（目标落点连续
   三次不变才通过）。
3. **E1 计数断言依赖 sleep 时序**：图注 pending→rendered 会补报第二条 marker，只读
   wait_marker 后的那一次会误判 figure=0 → 断言改 `wait_counts` 轮询达标。

**测试钩子**：新增 `IRIS_TEST_SCROLL_TO`（渲染稳定后把目标滚入视口，E1 截图把脚注行
与页边注带入画面）；`test_config` / `TestConfig` / `App.onReady` 三处接线。

**E1 期间顺手修的 runner 缺陷**（`scripts/visual-regression.mjs`）：CDP 错误信息带方法名；
`{ wait }` 等无 `js` 动作不再被 `evaluate(undefined)` 拒绝；mock-ipc 的模板字符串
双反斜杠约定（`\n` 才能在生成源码里保留转义）。

**已知残余**（记 architecture §7.2）：

- 页边注不做碰撞以外的排版（长脚注内容会越出槽宽换行）；悬停预览为文本级（不含富文本/公式）。
- 标题 `#` 与 `{#sec:id}` 等语法标记的显隐不在 S4 范围（§3.1 的其余标记，S4 只做
  题注/callout）；frontmatter 在正文区可见为既有行为。
- `{-}` 标题的交叉引用渲染标题文字时未剥 Setext 下划线（与导出同一 `headingPlainText`
  口径，仅在引用块内 Setext 场景有显示瑕疵）。
- 图片 title 含未转义 `)`、跨行代码片段等 4 条镜像边界见 architecture §7.2（与本步渲染无关）。
