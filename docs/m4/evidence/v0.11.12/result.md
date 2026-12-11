# v0.11.12 前端冗余 · 结果

> 对照 [v0.11.11](../v0.11.11/result.md)。本版本**零行为变化**：不新增命令、不改数据
> 模型、不改任何预算阈值、不改用户可见能力面。
>
> **20k 与 GUI 性能对照不在本版做**，留到序列收口（v0.11.13）统一测一次。

## 0. 改了什么（6 项，全部经视觉回归确认零渲染变化）

| 文件 | 改动 | 为什么是冗余 |
|---|---|---|
| `src/editor/autosave.ts` | `setStatus` 幂等：状态等价时不分配、不回调 | `noteChange` 在**每次编辑**时都调 `setStatus({ kind: "dirty" })`，此前无条件新建对象并回调 `onStatus` → `App.tsx` 的 `setDocStatus` 拿到新引用必然重渲染，**每个击键触发一次全量重渲染** |
| `src/shell/fuzzy.ts` | `new Intl.Segmenter` 提到模块级单例 | 构造参数是常量，而 `fuzzyFilter` 每击键对**每个候选**各调一次 `normalizeWithMap`（2 万篇 = 2 万次构造） |
| `src/editor/markerHide.ts` / `htmlBlocks.ts` | `claimedRanges` 导出共享 + `makeClaimedBy` 游标 | `htmlBlocks.ts:126-136` 是 `markerHide.ts:176-191` 的**逐字复制**（四 accessor + frontmatter），且逐 item 做 `claimed.some(...)` 线性扫；两份会随任一侧改动而漂移 |
| `src/editor/dialect.ts` | `maskInlineCode` 无反引号时提前返回 | 掩码只在反引号片段内部写空格，无反引号时 `split("")` + `join("")` 必返回原串；绝大多数行不含反引号 |
| `src/editor/longformViews.ts` | `lastView` 在 `marginPlugin.destroy()` 里置 null | 模块级单槽此前只在 updateListener 赋值、从不清理，编辑器卸载后仍持有最后一个 EditorView（含 DOM 与 state） |
| `src/editor/tableViews.ts` | `colWidthCache` 套用同仓既有有界范式 | 键按表块文本算、跨文档切换不失效，此前整个会话只增不减；同文件 `longformViews.ts:547` 已有 `ASSET_CACHE_LIMIT = 256` + 超限 clear 的做法 |

## 1. 门禁

```
gates.sh --tier commit    18 步  failed=0 skipped=0
gates.sh --tier behavior   9 步  failed=0 skipped=1（黄金样例对拍：pypdf 不可用，既有环境条件）
视觉回归（150 张基线）    OK=150  exit 0
```

2k 无头性能（behavior 层自带，逐版回归检查）：

| 指标 | v0.11.11 | v0.11.12 | 预算 |
|---|---|---|---|
| `index_2k_cold`（3000 篇含链接） | 0.508s | 0.512s | — |
| `save_30k` p95 | 17.8ms | 16.4ms | < 100ms ✓ |
| `save_id_2k` p95 | 15.5ms | 14.9ms | < 100ms ✓ |
| `save_hub_1000_inbound` p95 | 23.6ms | 21.0ms | < 100ms ✓ |
| `view_query_2k` p95 | 0.64ms | 0.64ms | < 50ms ✓ |
| `search_2k` p95 长 / 短 / 混合 | 0.77 / 0.65 / 1.09ms | 0.80 / 0.68 / 0.93ms | < 50ms ✓ |

全部达标，波动在既有噪声范围内（`save_*` 为 10 样本）。本版**不宣称改善**——前端改动不进
这条无头路径，真正的收益（逐击键重渲染消失）要到 v0.11.13 的 GUI 输入 P95 才量得到。

## 2. 视觉回归

```
node scripts/visual-regression.mjs      # 150 张基线，不带 --update
[vr] 汇总：OK=150        exit 0
```

**基线未重拍。** 六项改动都是「返回逐字节相同的结果」或「去掉无人消费的状态」，渲染零变化。

## 3. 砍掉的三项（附实测理由）

本版原计划还有三项，**全部因视觉回归失败而剔除**——不是收益不够，是它们会让基线偏离，
而我解释不到可以据此重拍 150 张基线的程度。

| 砍掉的 | 实测 |
|---|---|
| `memo(FileTree)`（行组件 `FolderRow`/`FileRow` 自 v0.11.4 起已 memo，但 FileTree 自身没包） | `03-editor` **7/8 视口**偏离基线（wide 0.886% / narrow 1.902% / medium 1.085%…）；去掉它即 0.000%。可复现两次 |
| `treeEntries` / `treeWarnings` / `docPaths` 三个 `useMemo` | `12-view-table` / `13-view-board` / `19-hover-selected-view` / `30-property-type-confirm` 共 **8 个状态**偏离（最大 1.771%）；只回退 `App.tsx` 即全部 OK |
| FileTree 的 10 个内联回调改 `useCallback` | 与 `memo(FileTree)` 同命运——没有 memo 它们是惰性的，留着等于留一层无消费者的间接 |

**两者同源**：`FileTree` 与属性面板是按「prop 每次渲染都是新的」写的（`entries` 此前是每次
`.filter()` 出来的新数组）。稳定化之后子组件 `useEffect` / `useMemo` 的触发节奏变了，渲染
随之偏移。已排除脏数据：`setVault` / `setFileEntries` / `setViewPaths` 全部新建对象，无
原地变异。

**代价（如实记录）**：`docPaths` 每次渲染要 `.map()` 全库（2 万篇 = 2 万个字符串）这条
省不掉。但 `autosave` 幂等化之后 App 已不再逐击键重渲染，该 map 的实际频次大幅下降。

**已由 v0.11.16 推进**（见 [v0.11.16 result.md](../v0.11.16/result.md)）：隔离实验定位到
**只有 `treeEntries`（稳定 `entries` prop）是成因**——`treeWarnings` / `docPaths` 各自单独上时
3/3 全过、已落地；差异是侧栏某行背景色的确定性偏移 `rgb(232,228,220)` → `rgb(212,208,201)`
（像素数相同），已排除 `rows` 的 memo / JS hover 状态 / 脏数据，机制仍未查明（记为 debt G15）。

**留给后人的一句话**：想给这两个组件做 props 稳定化，先查清它们的 effect 依赖「prop 每
次都是新的」这件事——否则会撞上同一个坑。

## 4. 明确不做

`longform.ts:46` 的 `split("")` 换 `Uint16Array`：长度不变量承重（掩码后的偏移直接当文档
偏移写进 `out`），而验证它要一次 GUI 测量循环——正是本轮推到序列收口的那件事。

## 5. 已知残余

- v0.11.7–v0.11.12 都**没有独立的 release 证据**；按 debt §0.5 的先例，本轮序列收口时
  只给末端版本打 tag。
