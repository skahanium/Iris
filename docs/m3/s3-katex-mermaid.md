# M3 S3 · 公式与绘图

> 所属：M3 · 依赖：S0（可与 S1/S2 并行） · 规模：M（4–6 天） · 状态：**完成（2026-12-04）**；渲染/通道/对照全绿（实施记录见 §5）
> 总纲：[plan.md](plan.md) · 契约：[spec.md](../spec.md) §2.7/§2.8 · 架构：[architecture.md](../architecture.md) §3/§5

## 1. 目标

补齐公式与绘图的编辑器渲染：KaTeX 懒渲染、Mermaid 围栏实时渲染（本地打包），并打通导出用的 SVG 预渲染通道——编辑器与导出共用同一渲染器，v1 不引入第二套 JS 引擎。

## 2. 做与不做

### 做

- KaTeX widget：`$…$` / `$$…$$` 渲染，视口懒渲染；源码模式显示原文。
- Mermaid widget：围栏代码块实时渲染，本地打包（零网络）；未知围栏仍退化代码块。
- 导出 SVG 预渲染通道：外壳渲染 SVG → 导出命令资源通道（S0 冻结形态）→ 内核嵌入；失败显式。
- 3 万字含公式文档输入延迟对照（E3，硬门槛口径）。

### 不做

- 不改公式/mermaid 的磁盘形态（spec §2.7 冻结）；不预渲染公式为图片。
- 不做 MathJax、不自研渲染器；不做无头 mermaid 渲染（R9）。
- 不做图表编辑 UI（mermaid 源码即真相）；不做公式宏扩展。

## 3. 前置条件

- S0：屏 9（长文组件含公式/mermaid）评审结论回写；导出命令资源通道形态冻结。
- S2 可并行：导出嵌入点已定义（若 S2 未完，通道先按契约对接测）。
- KaTeX / mermaid 依赖引入即锁定版本；打包进前端产物（无 CDN）。

## 4. 施工步骤

### 4.1 KaTeX 渲染

- 行内 `$…$` 与块级 `$$…$$` widget：装饰层替换区间，视口外不渲染（R4）；光标进入显示源码（标记显隐，spec §3.1）。
- 解析失败就地显示原文 + 轻提示，不改写、不隔离；组合输入（IME）期间不重排。
- docx/PDF 导出走文本（OMML / Typst math），本步只管编辑器显示。

### 4.2 Mermaid 渲染

- mermaid 围栏实时渲染为 SVG widget；本地打包渲染器，编辑器与导出共用。
- 懒渲染 + 惰性实例化；渲染失败显示源码 + 错误提示，不落空图。
- 编辑源码时防抖重渲染；大文档视口外不实例化（R4）。

### 4.3 导出 SVG 预渲染通道

- 外壳按导出请求渲染 mermaid → SVG，经 S0 冻结的资源通道交给内核；内核在过滤器嵌入点消费（S2）。
- 渲染失败：导出显式中断并报错（不静默降级为空图/代码块）；资源与块的对应关系用块 ID/地址，不靠文本匹配。
- 对接测试：mock 资源走通 S2 管线；S2 未完则按契约先测通道两端。

### 4.4 性能对照

- 3 万字含公式/mermaid 文档输入延迟 P95 < 50ms（硬门槛）；击键到绘制目标线 <16ms 只记录。
- 对照基线（无公式文档）同场记录；widget 拖累超 10% 回归线即查（R4）。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| KaTeX | 行内/块级渲染正确；失败显示原文；源码模式原文可见 |
| Mermaid | 围栏渲染 SVG；失败显式；编辑重渲染不卡输入 |
| SVG 通道 | 外壳 SVG → 内核嵌入点走通；渲染失败显式中断导出 |
| 性能 | 3 万字输入延迟不破硬门槛（E3 记录） |
| 门禁 | fmt/clippy/test、typecheck/lint/test、check-version/boundaries |

## 6. 风险与退出

- **风险**：R4 widget 拖垮大文档；mermaid 渲染失败/慢；KaTeX 覆盖不足（少数宏）。
- **缓解**：视口渲染 + 惰性实例化；失败显式 + 源码兜底；宏缺口记录留 M4/后续，不阻塞 DoD。
- **退出**：验收全过；S2 嵌入点消费真实 SVG，S6 导出彩排可含公式与 mermaid。

## 7. 实施记录（2026-12-04）

**依赖（4.1/4.2 前置）**：`katex@0.16.22` / `mermaid@11.12.0` 精确锁定入 package.json（pnpm-lock，无 CDN；KaTeX CSS 由 Vite 处理本地字体）。

**识别层 `src/editor/longform.ts`**：行内 `$…$`（定界规则：`$` 后/前不得空白、不跨行——`$5 与 $10` 不误判）、块级 `$$…$$`（整行块对齐）、行中展示式 `$$…$$`、mermaid 围栏。围栏与行内代码等长掩码后扫描（偏移不漂移；mermaid 体对数学不可见）。与内核 S1 语义同口径。

**渲染与装饰**：`renderMath.ts`（KaTeX，失败返回原因）、`renderMermaid.ts`（本地 mermaid，同源缓存 + `validateMermaid`）；`longformDecor.ts` CM6 装饰——**CM6 规定 block 级替换装饰必须走 StateField**（ViewPlugin 会抛 `Block decorations may not be specified via plugins`，与 linkDisplay 同构）；视口懒渲染由 CM6 承担（toDOM 仅对可见区间）；标记显隐（光标/选区进入区间显示源码）；源码模式全原文；IME 靠 widget.eq() 保 DOM 稳定。失败态：公式原文 + title 轻提示；mermaid 红线提示 + 源码（屏 9 语言，`editor.css` 只消费 token）。

**导出 SVG 预渲染通道（4.3）**：`src/ipc/exportAssets.ts::collectExportAssets`（内核 `export_assets_get` 列围栏 → 外壳渲染 SVG → `assets` 提交；渲染失败/非 SVG **显式中断**；key=块地址，不靠文本匹配）；IPC 封装 `exportAssetsGet`/`exportDoc` + Tauri `export_assets_get`（tuple→`{key,source}` 在胶水层对齐）；KernelEvent 新变体补进事件桥。

**测试**：`longform.test` 6 项（定界/掩码/双围栏/展示式）、`longformDecor.test` 4 项（KaTeX/mermaid 成败、标记显隐、源码模式；mermaid 注入 mock——jsdom 无 getBBox）、`exportAssets.test` 4 项（通道组装/失败中断/非 SVG/零开销）；全量前端 365 passed、cargo 23 套件全绿。

**E1 渲染证据**（`scripts/accept-m3-render.sh`，真实应用 + 窗口截图）：`docs/m3/evidence/v0.5.0/m3-render-window.png`——目检确认行内/块级公式（Attention 大型显示）、mermaid SVG 卡片、坏公式显原文、坏图 Parse error 显式提示，全部符合屏 9。

**E3 输入延迟对照（4.4）**（`scripts/perf-longform-input.sh`，3 万字 keydown→rAF P95，debug）：基线 24.0ms / 含公式+mermaid **20.0ms**，widget 拖累 -16.7%（噪声级，无回归）；**硬门槛 50ms PASS**。证据 `longform-input-latency.txt`。

**门禁**：fmt/clippy（workspace 含 src-tauri）/typecheck/lint/build、check-version 0.5.0 / boundaries / doc-links / doc-sync 全绿。
