# M3f 入口：区域结构线（v0.10.0）

> **归档说明**：本文件是 M3f 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**v0.10.0（本分支 `branch-v0.10.0`）进行中**——把 v0.9.0「外壳零 1px 结构线」的判据补完整：层级首先由面差表达，**面差为 0 的相邻区域之间用 1px 线划分**；树内父子引导竖线按 mockup 落地；门禁规则 16 由「零结构线」改为位置白名单并堵三个漏洞。
> 前置：M3e（v0.9.0）已合入 `main` 并打 annotated tag；补丁 v0.9.1（`35e86d1`）已于 2026-12-10 合入 `main` 并打 annotated tag（四个版本按 v0.9.1 → v0.10.0 → v0.10.1 → v0.10.2 线性合入；见 [debt.md](../debt.md) §0.1）。
> 契约：[spec.md](../spec.md)（v0.47）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M3f](../roadmap.md) · [ADR-0033](../decisions.md) · [设计基线](../design/README.md)

## 1. 范围

- **区域线**（面差为 0 的相邻区域）：顶栏底边、状态栏顶边、侧栏右边、右栏左边、侧栏视图分区顶边，各 1px `--hairline`（`--line` 叠在 `--shell` 上实测 1.5:1）。**不加线**：库头 ↔ 筛选框（筛选框是纸白面，面差已足够）、其余外壳 ↔ 正文边界（保留 1.27:1 面差）。**线必须与相邻面直接相邻**——实测发现侧栏 / 右栏的线曾被 resizer 的 2px 死区隔开（`margin-right: -3px` 净占 2px 布局，透出 body 的 `--shell`），已收口为 `var(--resizer-overlap)`（`-5px`，布局占位 0）。
- **树内父子引导竖线**：渲染按父分组包 `.kids`（`role="group"`），引导线画在 `.kids::before`（2px `--line`，`bottom: var(--sp-2)`）——一条线覆盖该父的**全部后代**（含嵌套子树），任意深度连续。行的缩进仍由 `--depth` 驱动，键盘导航仍按扁平索引 + `aria-activedescendant`。
- **门禁**：`check-design-consistency.sh` 规则 16 改为「外壳 1px 结构线只允许出现在区域线白名单选择器上，且必须用 `--hairline`」，并堵三个漏洞（`var(--hairline)` 不被原正则匹配 / `background: var(--line)` 画块不被检查 / 字面色值不受约束）；自检补对应 `expect_fail` / `expect_pass`。
- **设计资产**：方向稿 `direction-v0.9.html`、10 屏 mockup + `shared.css`、`docs/design/README.md` 的 v0.9.0 实测对照表与契约合规修正表按新判据更新。

## 2. 非目标

- **不恢复 v0.8.1 的 78 处外壳发丝线**（ADR-0030 明确否决；本里程碑只补 5 处区域边界）。
- **不加第三种面**（`--shell-2`）：违反「面只有两层」，且要重调 `--muted` / `--text-secondary` 在新面上的对比度（规则 5/6）。
- 高密度视图（视图表格 / 看板）的专属结构线——ADR-0030 的重估触发仍适用，不在本里程碑。
- **视觉基线重拍不在本机执行**：60 张基线绑定 macOS 基线机（`visual-regression.mjs` 的 `--remote-debugging-port=0` + `detached` 组合在本机 Edge 158 起不来）；Windows 视觉基线仍在 v1.1。

## 3. 契约门槛

1. **spec**：§3.5「结构」与「反模式」修订 + §6 登记 v0.47。
2. **ADR**：[ADR-0033](../decisions.md)——含与 ADR-0030 的关系（不是恢复外壳发丝线）、加线位置的判据（面差为 0 才加）与可逆性。
3. **门禁**：规则 16 改写 + 自检用例；`CURRENT_MILESTONE_DIR` 由 `docs/m3e` 改为 `docs/m3f`（`check-doc-sync.sh`）——**已完成**（v0.10.0 s1）。
4. **设计资产**：方向稿、mockup、`docs/design/README.md` 同步（规则 21）。
5. **roadmap**：§1.1 判据第五项、§1.2 设计轨道、§1.3 版本表（M3f 进 v0.10.0，M4 顺延 v0.11.0）。

## 4. 验收

- `bash scripts/gates.sh --tier commit`（18 步，含设计一致性规则 16 自检）全绿。
- 浅 / 深 × 宽 / 窄四档下顶栏、侧栏、状态栏、正文四块边界各只有一条线；树父子引导竖线在任意深度连续。
- 60 张视觉基线在**基线机**重拍 + `--threshold 0` 复验（本机不可执行，见 §2）。
