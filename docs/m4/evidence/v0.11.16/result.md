# v0.11.16 前端数组 memo 化 · 结果

> 补丁级（契约面不变：零行为变化，不新增命令、不改数据模型、不改用户可见能力面）。
> 补 v0.11.12 因视觉回归失败而砍掉的 3 个 `useMemo`。原始输出见同目录 `gates.txt`。

**测量机**：Apple M2 / macOS 27.2.1 · rustc 1.94.0 · node v26.15.0 · pnpm 11.3.0
**被测树**：`head=b35268b` · `dirty=no` · 测量时 `loadavg=2.32/2.66/2.85`

## 0. 起因：v0.11.12 的「砍掉」根因未查明

v0.11.12 砍掉了 3 个 `useMemo` + `memo(FileTree)` + 10 个 `useCallback`，理由写的是
「解释不到可以据此重拍 150 张基线的程度」。那是**没查**，不是结论——既没判定是组件依赖
「prop 每次渲染都是新的」的真缺陷，也没判定是良性差异。本版做了隔离实验。

## 1. 隔离实验：成因是单个 prop

| 配置 | `19-hover-selected-view` 结果 |
|---|---|
| 三个 memo 全上 | **4/5 失败**（`@ medium 1.008%` / `1.013%`，`@ large 0.618%`） |
| 只稳定 `treeEntries` | **2/3 失败** |
| 只稳定 `treeWarnings` | **3/3 全过** |
| 只稳定 `docPaths` | **3/3 全过** |
| `main`（无 memo） | 18/18 全过（4 个状态 × 4–6 次） |

**`treeEntries` 是唯一成因**，`treeWarnings` / `docPaths` 无辜。

## 2. 差异是真实且确定的，不是抖动

差异像素 32184（0.621%），包围盒 `x[16..525] y[774..837]`（@2x，即 CSS x 8–262、y 387–418）
——**侧栏里的一行**。取该行颜色：

```
基线 : 主要色 rgb(232,228,220) × 7306 px
实际 : 主要色 rgb(212,208,201) × 7306 px
```

**像素数完全相同、颜色整体偏移 -20/-20/-19**——整行背景，不是文字差异。百分比在相同
(状态, 视口) 上逐字复现（`@ large 0.620%` 两次完全一致），失败是 4/5 而非偶发——**不是抖动**。

## 3. 已排除的三个假设

| 假设 | 实验 | 结论 |
|---|---|---|
| `rows` 的 `useMemo`（`:413`，依赖里没有 `selected`） | 保持 `entries` 稳定、去掉 `rows` 的 memo | 仍 **3/4 失败** → 排除 |
| JS hover 状态 | `grep onMouseEnter/onMouseOver/setHover` | **零命中**，是纯 CSS `:hover` → 排除 |
| 脏数据（原地变异） | `setFileEntries` / `setViewPaths` / `setVault` | 全部新建对象，无原地变异 → 排除 |

## 4. 机制未查明（如实记录）

已知但不足以解释的两点：

- `--hover: rgba(0, 0, 0, 0.15)`（`tokens.css:110`）是**半透明叠层**，而观测到的偏移是
  基线更亮、实际更暗，方向与「叠层有没有生效」一致，但量值对不上简单的 0.15 叠加。
- harness 只发**一次** `Input.dispatchMouseEvent`（`visual-regression.mjs:467`），随后固定
  `delay(500)`（`:543`），没有「等动画结束」的机制。真实用户移动鼠标会重新建立 hover，
  但「稳定化一个 prop 会让 CSS 伪类失效」这件事本身仍需解释。

**未查明即不落地**——重拍 150 张基线去迁就一个未解释的差异，会把一个可能真缺陷固化成
「新的正确」。记为 [debt G15](../../../debt.md)：在此之前不要给 `entries` 加 memo。

## 5. 落地了什么

| 项 | 状态 | 依据 |
|---|---|---|
| `treeWarnings` `useMemo` | **落地** | 单独上时 3/3 全过 |
| `docPaths` `useMemo` | **落地** | 单独上时 3/3 全过；每次渲染省一次 2 万元素的 `.map()` |
| `treeEntries` `useMemo` | **不落地** | 单独即可复现确定性渲染偏移，机制未查明 |
| `memo(FileTree)` + 10 个 `useCallback` | **搁置** | 必须配合 `entries` 稳定才有效，而 `entries` 稳定已被证有害 |

## 6. 门禁

```
gates.sh --tier release    28 步  failed=0 skipped=1（黄金样例对拍：pypdf 不可用，既有环境条件）
  含：视觉回归 150 张 PASS（基线未重拍）
gates.sh --self-test       门禁分层自检全部通过
gates.sh --tier commit     failed=0 skipped=0
```

2k 无头性能（behavior 层自带，本版未改被测路径；`loadavg=2.32/2.66/2.85`）：

| 指标 | v0.11.15 | v0.11.16 | 预算 |
|---|---|---|---|
| `index_2k_cold`（3000 篇含链接） | 0.475s | 0.492s | — |
| `save_30k` p95 | 15.2ms | 20.5ms | < 100ms ✓ |
| `save_id_2k` p95 | 16.3ms | 16.9ms | < 100ms ✓ |
| `save_hub_1000_inbound` p95 | 21.8ms | 22.7ms | < 100ms ✓ |
| `search_2k` p95 长 / 短 / 混合 | 0.66 / 0.60 / 0.87ms | 0.67 / 0.61 / 0.88ms | < 50ms ✓ |

全部达标；`save_*` 是 10 样本测量，±10% 属既有噪声，本版**不宣称改善**。

## 7. 已知残余

- **debt G15 开着**：`FileTree` 的 `entries` prop 不能稳定化，机制未查明。查清后要么修
  组件、要么确认是 harness 单次 `mouseMoved` 的脆弱性并重拍基线。
- `memo(FileTree)` 与 FileTree 的 10 个 `useCallback` 因此搁置。
- 视觉回归偶发卡死（v0.11.14 那次）未复现、未定位。
