# v0.12.16 · 块分隔光标不落入（证据）

> 结论只引用本目录与仓库内的可复核事实，不手抄无法复现的数字。

## 1. 问题与实测复现

文档 `第十三条　公务员应当具备下列条件：\n\n（一）具有中华人民共和国国籍；`（渲染视图、段首缩进开），
无头 Chrome 驱动真实应用代码（`scripts/visual-regression/mock-ipc.mjs` + `states.mjs` 的 `DRIVER_SOURCE`）：

| 操作 | 空行 class / 高度 | 第二行 y |
|---|---|---|
| 初始 / 光标在第一行末 | `cm-ink-block-gap` / **h0** | 111 |
| 第一行末按 → | `cm-activeLine` / **h31** | 111 → **142** |
| 再按 →（到第二行首） | 回到 `cm-ink-block-gap` / h0 | 111 |
| 第一行末按 ↓ | 仍 h0（落到第二行同列） | 111 |

六种文档形态（普通段 / 空行带空格 / 两个空行 / 空行后接标题 / 列表内 / 带 frontmatter）行为一致。

**第二条竖线**（用户截图）：左方向键后逐帧 dump——

| 时刻 | 空行 | `.cm-cursor` |
|---|---|---|
| +0ms | 已展开 h31 | 仍在**旧坐标** `left:56px`（第二行行首的缩进位置） |
| +16ms | h31 | 新坐标 `left:22px`（空行行首） |

即「布局先变、光标层晚一帧」。无头 Chrome 里只看到一条（CM6 `hideNativeSelection` 把
`.cm-content` / `.cm-line` 的 `caret-color` 设为 transparent）；真实应用是 WKWebView，
原生 caret 是否同时可见**未在无头环境证实**，登记为重估触发（ADR-0052）。

## 2. 根因

- `src/editor/typography.ts` `isBlockGapLine`：顶层块间空行折叠为 0 高；**任何选区 range 触碰该行即展开**。
- CM6 垂直移动按坐标走，0 高行没有盒 → 跳过；**水平 / 词级移动与指针定位走逻辑位置** → 落上去 → 触发展开。
- ADR-0045 决定 B 的后果写明「光标不会掉进看不见的行」，实现只对上下方向键成立 → 实现与决策意图不符（缺陷），
  且正是 ADR-0045 的重估触发条件。

## 3. 方案选择（实测否决两条）

jsdom + 仓库 node_modules 的 CM6 探针，文档 `A\n\nB`（空行光标位置 = 2）：

| 机制 | 右移@1 | 左移@3 | Backspace@3 | Delete@1 | 词删@3 |
|---|---|---|---|---|---|
| 无原子（现状） | head=2（落进空行） | head=2 | `A\nB` | `A\nB` | `A\nB` |
| 原子 = 分隔整体 `[1,3]` | head=3 ✅ | head=1 ✅ | **`AB`** ❌ | **`AB`** ❌ | **`AB`** ❌ |
| 原子 = 两个相邻单换行 | head=2 ❌ | head=2 ❌ | `A\nB` | `A\nB` | — |

- 分隔整体原子：移动修好，但 `@codemirror/commands` 的 `deleteBy` 把落在原子内的端点扩到原子边界 →
  分隔边界的 Backspace / Delete / 词删把两块挤成一行（列表项、标题结构被破坏，且绕过
  `mergeBlockBackward` 的 ID 仲裁）；要保删除语义需再接管 7 个删除命令。
- 相邻单换行原子：空行位置正好是公共边界，`skipAtomicRanges` 只在**严格内部**外推 → 移动完全不跳。

**选定**：`src/editor/blockGapCaret.ts` 的纯选择集事务守卫（`EditorState.transactionFilter`）——
只拦不改文档的事务，把落在可折叠分隔行上的折叠光标推到行进方向边界；非空选区不动；
文档变更事务（删除、输入法组合、编辑后光标留在被清空的行上）一律放行 → **删除语义零改动**。

两个 CM6 契约坑（均实测并写进文件头）：
- `transactionExtender` **改不了选择集**（运行时固定用 `tr.changes` / `tr.selection` 重建事务）；
- `transactionFilter` 的**放行值是 `tr` 本身**——返回 `null` 会被 `asArray(null) → []` 当成空 spec 重放，
  实测装上守卫后所有 dispatch 静默失效（变更与选择集全丢）。

守卫只读 `startState`（不在过滤器里额外物化整份新状态），仅对 `tr.reconfigured` 事务放行。

## 4. 实现

- `typography.ts`：拆出 `isCollapsibleGapLine`（与选区无关的判据，含 frontmatter 排除）供守卫复用；
  `isBlockGapLine` 叠加「选区未触碰」作为兜底（选区跨越 / 程序化定位 / 编辑后光标落在空行上仍展开）。
- `blockGapCaret.ts`：`blockGapCaretGuard`；文首空行只能前进、文末空行只能后退（到头时该方向键无操作）。
- `DocEditor.tsx`：与 `typography` / `drawSelection` 同级装上。
- `blockIds.ts`：导出 `carryAnnotations`（time / userEvent / addToHistory / remote / isolateHistory）。

## 5. 修复后实测（同一套无头探针，真实应用代码）

**左方向键路径**（第二行首按 ←，逐帧 dump）：

| 时刻 | 空行 | `.cm-cursor` |
|---|---|---|
| 按键前 | `cm-ink-block-gap` **h0** | x=327（第二行行首，缩进位） |
| +0ms / +16ms / +50ms / +200ms | **始终 `cm-ink-block-gap` h0** | x=616, y=71（**上一块末**） |

空行不再被撑开、内容不位移；**没有布局突变，光标层也就没有滞后帧**，全程只有 1 个 `.cm-cursor`。

**右方向键路径 × 六种文档形态**（第一行末按 →）：普通段 / 空行带空格 / 空行后接标题 / 带 frontmatter
四种的空行全部保持 `cm-ink-block-gap` **h0**，光标落到下一块首（第二行 y 不变，仍是 111）；
「两个空行」形态光标落到**第二个**（本来就不折叠的）空行；「列表内」形态的空行本就不可折叠
（loose list），行为不变。每个形态的 `.cm-cursor` 都只有 1 个。

## 6. 验证

- `src/editor/__tests__/blockGap.test.ts` 18 条全绿：方向键不落入、词级不落入、程序化定位被推走、
  文首 / 文末到头、选区跨越仍展开、源码模式 / preserveRaw 不介入、文档变更兜底、既有折叠判据全部保留。
- 全量前端单测：`Test Files 88 passed | 2 skipped`，`Tests 967 passed | 3 skipped`。
- 删除语义零改动：`blockIds.test.ts` 36 条 + 全量 Rust 语料（`gates --tier behavior`）。

## 7. 残余

- A74：文首 / 文末空行只能单向前推（到头时该方向键无操作）。
- 真机（WKWebView）若仍见两条竖线 → 原生 caret 可见，单独处理光标层与原生 caret 的同步（ADR-0052 重估触发）。
