# M3 S3.5 · 视觉缺陷修复（不改契约）

> **归档说明（v0.5.0）**：本文是 M3 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M3 · 依赖：S3 · 规模：M · 状态：**已完成（2026-12-05）**
> 总纲：[plan.md](../plan.md) · 契约：[spec.md](../../spec.md) §3.5（v0.37）· 设计：[design/README.md](../../design/README.md)
> 定位：插在 S3 与 S4 之间。S4/S5 都写明「样式走「砚」token」，若不先修基线，它们会在破基线上固化问题。

## 1. 目标

把「实现与已写契约冲突」与「明确 bug」一次修完，让后续 S4（题注/callout/脚注）与 S5（表格组件）建在正确基线上。

**准入判据（严格）**：只做「实现与已写契约/已写文档冲突」或「明确 bug」。**不新增 token、不新增动效能力、不改 spec §3.5 既有条款**。凡需要新增语义 token、elevation、动效语言、共享组件层的一律推到 v0.6.0（M3b）。

**唯一例外**：A2-16 的 520px 紧凑档属 `docs/spec.md:11`「本文未覆盖的情况：先补本文，再写实现」——已在 spec v0.37 补条款后再实现。该偏离的取舍见 [ADR-0021](../../decisions.md)（自定的收口规则让位于仓库既有规则，且只新增未覆盖条款、不改动 §3.5 任何既有条款）。

## 2. 做与不做

### 做

- **A0 前置解阻**：`testSetup.ts` 补 `matchMedia` 桩（jsdom 完全没有）；`linkHover.test.ts` 的 `className` 严格相等放宽；`onLongformRendered` 的 5 个 `querySelectorAll` 改 data-attribute 驱动（类名可随基线调整而 E1 证据不失效）；建立视觉回归基建并用当前状态建基线。
- **A1 编辑器**：补全弹窗 CSS 特异度击穿（3 条覆盖此前全是死代码）；mermaid 换 `theme: "base"` + `themeVariables` 映射墨/纸/发丝（消除全应用唯一一处紫色）；`EditorView.theme` 提到模块级 + 按主题声明 `dark`（修 StyleModule 泄漏与深色下 base theme 注入 light 值）；tooltip z-index 收敛；选区色统一；7 处 `--muted` 当正文改 `--text-secondary`；硬编码字号/圆角/间距回 token；`--hairline` 当背景色改 `--state-hover`；补 `aria-readonly`。
- **A2 壳层**：
  - 明确 bug：`.dbItem` hover 覆盖 selected（特异度）；选中行 / cursor 行无 hover 反馈（三元丢基础类）；tab 激活指示线沿圆角弯成弧形；`--danger` 死 token（永远渲染 `#b33`）与 6 处死 fallback；深色阴影变白色光晕；表格 sticky 表头分隔线滚动消失 / 列宽手柄常驻竖线 / 单元格左内边距为 0 / `data-editable` 无样式 / 文件树分隔条 1px 落半像素；搜索面板每次按键清空列表闪烁；`input[type=search]` 原生外观；`AppErrorBoundary` 整页替换。
  - 契约合规：`--hairline` alpha、深色 `--accent`（3.37–4.04:1 → 5.43/4.92/4.53:1）、13 处 `--muted`、3 处 9/9.5px 字号、14 处 <24px 触摸目标、滚动条样式、`::placeholder`、`accent-color`、原生控件重置。
  - 图标：unicode 字符（`▦ ＋ ⋯ × ▲▼ ⚠`）换真 SVG；补 6 个缺失图标；线宽统一为恒定 1.25px（此前 12/16/20px 渲染出 0.85/1.13/1.42px 三种粗细）。
  - 状态与文案：加载/空/错误三态拆分；属性面板「点此添加」改为指向真实入口；术语统一（库 / vault / 文件夹）；删除路线图文案与状态栏调试指标；toast 语义变体（错误 = 朱砂左线 + 图标 + `role="alert"`）。
  - 响应式：520px 紧凑档；880px 收敛为单一来源 + 对拍测试；三组件补 `@media`。
  - a11y 与交互：⌘K `scrollIntoView`；⌘P stale 依赖；palette 鼠标位移阈值；Esc 键盘陷阱；Modal `inert` 引用计数 + 捕获阶段 keydown（修 PathDialog `stopPropagation` 打穿 focus trap）；`aria-activedescendant` + option `id`；空态 `role`；⌘K 渲染 `shortcut` chip；palette footer；文件行操作菜单的键盘入口（ContextMenu / Shift+F10）。
  - BoardPane + CellEditor 迁 CSS Module（保持全部 data/role/行为契约），删全部死 fallback。
- **A3 视觉回归**：headless Chrome + mock IPC 的内环脚本（32 状态 × 2 视口，逐像素对拍）；真实应用 + WKWebView 的发布门脚本（窗口级截图 + marker 断言）。
- **A4 文档**：本文件；plan/README 加 S3.5；design README 追加 v0.5.0 节；spec v0.37；修 `docs/README.md` 的 spec 版本笔误。

### 不做

- 不新增语义色 token、elevation 层级、字重/图标尺寸/控件尺寸 token、动效 enter/exit token（v0.6.0）。
- 不新增动效能力：浮层退场、左栏宽度过渡、caret rotate、列表增删、骨架屏/spinner/进度条（v0.6.0）。
- 不引入共享 `<Button>` / `<IconButton>` / `<Tooltip>` 组件层（v0.6.0）。
- 不兑现 spec §3.5 的排版契约（标题 1.5/1.3/1.15、段距 0.75em）——需要 `@codemirror/language` 新增直接依赖与行级 decoration，属 v0.6.0。
- 不做 S4（题注/callout/脚注/交叉引用渲染）与 S5（表格组件）。
- 不动 `docs/commands.md`（纯视觉改造不涉及命令与事件；宿主 UI 豁免见 commands.md §宿主 UI）。
- 不改字体（`--font-prose` 依赖系统字体，macOS 落 Songti SC、Windows 落 SimSun；`docs/platforms.md:49` 已承诺随包捆绑思源子集，属 M4）。

## 3. 前置条件

- S3 验收通过（公式/mermaid 编辑器渲染 + SVG 预渲染通道）。
- **A0-4 视觉回归基线先建**：用改动前的状态建基线，A 阶段结束时更新——否则 19 个 CSS module 的改动漏改/改坏只能靠人眼发现。

## 4. 施工步骤

### 4.1 A0 · 前置解阻（必须先做）

1. `src/testSetup.ts` 补 `window.matchMedia` 桩（实测 jsdom 完全没有；`useMediaQuery` 有 typeof 守卫所以既有测试通过，但任何直接读 `matchMedia` 的代码会炸）。**刻意不补 `ResizeObserver`**：`FileTree.tsx:143` 依赖 `typeof ResizeObserver === "undefined"` 走 600px 回退，加桩会改变既有行为。
2. `src/editor/__tests__/linkHover.test.ts` 的 `expect(dom.className).toBe("cm-link-card")` 放宽为 `toContain`。
3. `DocEditor.tsx` 的 `onLongformRendered` 改用 `[data-longform][data-longform-state]` 计数（`longformDecor.ts` 的 widget 同时写 data-attribute）；marker 契约的五项字段名与语义不变。
4. 视觉回归基建（见 §4.4）建基线。

### 4.2 A1 · 编辑器

- 补全弹窗：`.cm-tooltip-autocomplete > ul` → `.cm-tooltip.cm-tooltip-autocomplete > ul`（`@codemirror/autocomplete` 的 base theme 生成 0,3,1 特异度，CM6 主题只提升样式表顺序不提升特异度 → 原选择器 0,2,1 的三条覆盖全是死代码）。
- mermaid：`theme: "base"` + `themeVariables` 从 CSS 变量读墨/纸/发丝；新增 `mermaidTheme.test.ts` 逐项对拍 `tokens.css`，防止 jsdom 兜底表漂移。
- `EditorView.theme` 提到模块级（此前在 `useEffect` 里，每次切文档新建一份 StyleModule，`@codemirror/view` 全文无 `unmount`）；建 light/dark 两份实例 + Compartment + MutationObserver 按 `data-theme` 重配。
- 其余按 §2「A1 编辑器」清单。

### 4.3 A2 · 壳层

按 §2「A2 壳层」清单。BoardPane / CellEditor 迁移必须保持的行为契约见各自文件头注释（`data-view-board` / `data-testid="view-board"` / `data-board-column` / `data-board-card` / `role="alert"` / 卡片 `draggable` + `tabIndex` + `role="button"` + `aria-label` / 列宽 220 固定 / 列序 / `nextValue()` 的 multi_select 语义 / CellEditor 的挂载 focus + Enter 提交（排除 multi_select·note_refs）+ Esc 取消 + 全部 keydown `stopPropagation` + `committedRef` + 两个 datalist id）。

### 4.4 A3 · 视觉回归基建

- **内环** `scripts/visual-regression.mjs` + `scripts/visual-regression/{mock-ipc,states,png}.mjs`：零新增依赖（PNG 解码用 `node:zlib`，CDP 走 Node 内置 WebSocket）。32 状态 × 2 视口（1200×800 / 800×560），基线落 `docs/design/visual-baseline/`。**不进 `gates.sh`**（需 Chrome；按 `perf-gui.sh` 先例作为按需工具）。
  - 末态稳定化是全局的：等长文 widget **连续三次**脱离 pending（`MathWidget.toDOM` 不设初始内容，pending 态是空元素；单次「pending 为 0」可能是装饰还没建出来的假阴性）+ `document.fonts.ready`（KaTeX 字体未到位时公式先用回退字形）+ 两帧。
  - toast 是瞬态（2.5s + 120ms 淡出）：默认等它消失（稳态），单设 `20-toast` 状态显式保留。
- **发布门** `scripts/accept-visual-baseline.sh`：复用 `accept-m3-render.sh` 的 `CGWindowListCopyWindowInfo` + `screencapture -l` 窗口级截图与 marker 断言口径，补 headless Chromium 与真实 WKWebView 的渲染差异（architecture.md R8）。走 `scripts/lib/evidence-out.sh` 守卫。
- **断点单一来源** `src/shell/breakpoints.ts` + `breakpoints.test.ts`：CSS 无法读 JS 常量，测试逐个 grep CSS 的 `@media` 字面量防漂移。

### 4.5 A4 · 文档

spec v0.37（§3.5 补紧凑档 + §6 登记）→ 四份契约文档同步 → plan/README 加 S3.5 → design README 追加 v0.5.0 节 → 修 `docs/README.md` 的 spec 版本笔误。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| 门禁 | `pnpm typecheck` / `pnpm lint`（0 error）/ `pnpm test`（49 文件 474 passed + 1 skipped）/ `pnpm build` / `check-version.sh 0.5.0` / `check-boundaries.sh` / `check-doc-links.sh` / `check-doc-sync.sh`（spec v0.37）/ `check-evidence-writes.sh` |
| 视觉回归 | `node scripts/visual-regression.mjs` 32/32 OK，且**连续两轮全量**确定性通过 |
| 补全弹窗 | 截图证据：弹窗为无衬线 + 约 26px 行高 + 12% 底 + 2px 朱砂左线（修复前等宽 17.6px） |
| mermaid | 截图证据：纸色节点 + 墨色描边，无紫/黄 |
| 局部错误边界 | 截图证据：面板渲染期抛错时编辑器/文件栏/顶栏/状态栏全部可用，降级态含「重试」 |
| 单元格编辑态 | 截图证据：有边框/圆角/底色/focus 环（修复前裸原生控件） |
| 发布门 | `bash scripts/accept-visual-baseline.sh`（真实应用 + WKWebView）通过；证据 `docs/m3/evidence/v0.5.0/visual-baseline/`（vb-shell.png / vb-panel.png / vb-markers.jsonl / vb-summary.txt / vb-vault-{before,after}.sha256） |
| 性能 | 改动不引入新的重装饰；`perf-longform-input.sh` / `perf-gui.sh --strict` 无 >10% 硬门槛回归 |

## 6. 风险与退出

- **风险**：19 个 CSS module 的改动面广，漏改/改坏靠人眼。
  **缓解**：A0-4 先建基线；每批改动跑内环 diff。
- **风险**：全局 token 值变更（`--hairline` alpha、深色 `--accent`、阴影色）会让全部 32 张基线同时变化，掩盖真实回归。
  **缓解**：逐批改动 + 逐批 `--update`，每批抽看 `.actual.png` 确认只有预期变化。
- **风险**：`MathWidget` pending 态是空元素，截图可能截到空白公式。
  **缓解**：runner 全局等 widget 连续三次脱离 pending + 字体就绪；实测 4/4 确定性。
- **风险**：Modal 改捕获阶段后，palette 的 Esc 由 Modal 统一处理，可能与输入框原处理重复。
  **缓解**：palette 移除 `dismissOnEsc={false}` 与输入框 Escape 分支，Modal 侧加 IME 守卫（`event.isComposing || imeGraceActive()`）。
- **退出**：验收全过；S4/S5 在修正后的基线上开工；v0.6.0（M3b）承接需要改契约的部分（见 [design/README.md](../../design/README.md) 的 v0.6.0 待办节）。
