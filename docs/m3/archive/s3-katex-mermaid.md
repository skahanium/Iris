# M3 S3 · 公式与绘图

> **归档说明（v0.5.0）**：本文是 M3 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M3 · 依赖：S0（可与 S1/S2 并行） · 规模：M（4–6 天） · 状态：**完成（2026-12-04）**；渲染/通道/对照全绿（实施记录见 §5）
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md) §2.7/§2.8 · 架构：[architecture.md](../../architecture.md) §3/§5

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

**导出 SVG 预渲染通道（4.3）**：`src/ipc/exportAssets.ts::collectExportAssets`（内核 `export_assets_get` 列围栏 → 外壳渲染 SVG → `assets` 提交；渲染失败/非 SVG **显式中断**）；IPC 封装 `exportAssetsGet`/`exportDoc` + Tauri `export_assets_get`。**自检修复**：内核此前返回带围栏的整块原文且 key 用位置型块地址 → 外壳喂给 mermaid 必然失败、嵌入展开后 key 必然漂移；现返回**裸源码**、key 为**内容哈希**、清单基于展开稿，并新增跨侧语料 `tests/corpus/m3-mermaid.json`（Rust 与 TS 双侧消费）。事件桥是字符串名分发、无类型联合，`export.progress`/`export.done` 仍无订阅者——**UI 接线归 S6**。

**测试**：`longform.test` 6 项（定界/掩码/双围栏/展示式）、`longformDecor.test` 4 项（KaTeX/mermaid 成败、标记显隐、源码模式；mermaid 注入 mock——jsdom 无 getBBox）、`exportAssets.test` 4 项（通道组装/失败中断/非 SVG/零开销）；全量前端 365 passed、cargo 23 套件全绿。

**E1 渲染证据**（`scripts/accept-m3-render.sh`，真实应用 + 窗口截图）：`docs/m3/evidence/v0.5.0/m3-render-window.png`——目检确认行内/块级公式（Attention 大型显示）、mermaid SVG 卡片、坏公式显原文、坏图 Parse error 显式提示，全部符合屏 9。

**E3 输入延迟对照（4.4）**：首版脚本的「同长度两份 3 万字」不成立（基线 26,406 字符 vs 长文 14,319 字符，短 45.8%），因此「基线 24.0ms / 含公式 20.0ms、拖累 −16.7%、噪声级无回归」的结论**无效**（该对照没有检出回归的能力）。脚本已改为同一生成器、等长同构（各 30,000 字符 / 260 块 / 均含表格）、≥5 轮交替、含「公式内编辑」与「光标移动」两种口径、证据字段完整（date/head/machine/profile/每轮 n/p50/p95/max/判定），默认不覆盖证据（需 `--write-evidence`）。当前 `longform-input-latency.txt` 保留的是评审期间一次实测（22.00/22.00，debug）；release 构建在本机受 proc-macro dylib 装载问题阻塞，spec §4.1 的 release 口径待补。

**门禁**：fmt/clippy（workspace 含 src-tauri）/typecheck/lint/build、check-version 0.5.0 / boundaries / doc-links / doc-sync 全绿。

**自检修复（2026-12-05）**：

- **导出通道 P0**：见上（裸源码 + 内容哈希 key + 跨侧语料 + 不过 mock 的接缝测试）。
- **mermaid 静默失败**：`maxTextSize` 超限此前被 mermaid 静默换成占位图并「成功」返回 → 现显式 `maxTextSize` + 入口长度前置检查（永不进静默分支）。
- **图内指令**：`%%{init}%%` 的 `securityLevel` 等受保护键现**显式拒绝**（mermaid 11.12 自身已按 `secure` 静默丢弃该键，真实风险是静默忽略而非覆盖）。
- **缓存**：改 64 条 LRU，失败结果不入缓存，导出 `clearMermaidCache()`。
- **主题**：`initialize` 按 `data-theme` 传 `theme`，主题变化清缓存并让 widget 重建（此前固定 light 且切主题不刷新）。
- **装饰层重扫**：区间识别结果缓存进 StateField，仅 doc 变更重算；selection 变化只重排装饰（此前每次光标移动都全文档多遍扫描）。
- **显隐与高度**：改严格重叠判定 + 行内公式 `atomicRanges`（并覆写 `ignoreEvent` 让点击可进入源码）；mermaid widget 补 `estimatedHeight`。
- **`\$` 转义与围栏定界串**：补反斜杠转义判定；围栏闭合改为「同字符且不短于开栏」（CommonMark / comrak 口径，与内核一致）。
- **体积**：mermaid 与 KaTeX 改动态 `import()` + 空闲预加载，KaTeX 字体只保留 woff2——主 chunk gzip 420KB → 313KB，`index.html` 的 modulepreload 12 → 0，字体 1.1MB → 292KB。**冷启动（spec §4.1 <1s）未复测**，缺真实壳 + 2k vault 的端到端实测。
- **E1 证据**：`accept-m3-render.sh` 改为窗口级截图 + `longform_rendered` marker 五项计数（`DocEditor` 新增上报）+ M2 三件套口径，默认拒绝覆盖已有证据。

**自检修复二轮（2026-12-05）**：

- **E1 渲染证据重跑**：`accept-m3-render.sh --force` 通过——`longform_rendered` 五项机器断言（行内公式 2 / 块级公式 1 / mermaid SVG 1 / 公式失败态 1 / mermaid 失败态 1）、窗口级截图（CGWindowID）、vault 前后 sha256 一致。
- **输入延迟对照重跑**：等长同构（各 30,000 字符 / 260 块 / 均含表格）、5 轮交替、n=500–545/条件；正文插入口径 p95 中位数 21–22ms（widget 开销 0–5%）、公式内编辑 21ms（开销 16.7%，超 R4 的 10% 回归线，硬门槛 50ms PASS）、光标移动口径 400 样本；**debug 构建**（release 本机受阻，偏差已写入证据）。
- **冷启动实测**：`perf-gui.sh --strict` 通过——886ms（<1s）/ 135MB（<600MB）/ 击键 P95 23ms；重建后首次冷缓存启动 1144ms 亦记录在案。
- **光标移动采样**：DocEditor 改用捕获阶段 keydown + `selectionSet` 采样（此前挂在 `domEventHandlers` 的 keydown 晚于 CM6 keymap 的同步 dispatch，采不到样本）。
- **镜像边界二轮**：HTML 块（类型 1–7，与 comrak `scanners.re` 逐条对齐）、多反引号行内代码（含反斜杠转义）、引用块内列表续行、图片 src 括号、引用块内 Setext、BOM 契约全部收口，语料 64 → 94 例；仍余 4 条边界记 architecture §7.2。
