# v0.12.5 验收结论（补丁 · 编辑器块分隔呈现）

> 结论只引用证据文件，不手抄数字（[docs/README 维护规则 1/9](../../../README.md)）。
> 发布门原始输出：[gates.txt](gates.txt)（文件头记 date / branch / head / tree / dirty，文件末「汇总」段记 failed / skipped 计数）。

## 结论

- **发布门**：28 步无 FAIL、无 SKIP（计数见 `gates.txt` 末「汇总」段；文件头 `dirty=no`；`head` 取 `gates.txt` 文件头记录的当次提交（走查修订后重跑并刷新证据））。
- **视觉回归**：90 张编辑器状态基线按「块分隔空行折叠」重拍（差异全部落在正文列），发布门内全套复跑零像素变化（见 `gates.txt`「视觉回归」段）。
- **前端测试**：新增 `blockGap.test.ts` 13 条；全量 vitest 通过（见 `gates.txt` 对应段）。
- **内核 / 导出**：cargo test 全绿；黄金样例对拍通过（见 `gates.txt`「黄金样例对拍」段）。

## 本版交付

- **渲染**：`src/editor/typography.ts::isBlockGapLine` + `src/editor/editor.css` 的 `.cm-line.cm-ink-block-gap`（`height: 0`）。
  五条判据：CommonMark blank line（仅空格 / 制表符；U+3000 是正文）；**一串连续空行只折叠第一个**；非 `sourceMode` 与 `preserveRaw`；选区不触碰；空行两侧节点不跨过该行（顶层判据，loose list 的 BulletList 跨空行被排除）。
  `update` 补 `sourceMode` / `preserveRaw` facet 变化重建。
- **走查修订（空行可无限叠加）**：`insertBlockBreak` 去掉 v0.11.20 的「不叠加」空操作守卫（行首 `before >= 2` / 行尾 `gap.newlines >= 2` 原先 `return true` 但不 dispatch）——行首 / 行尾每次 Enter 都至少写一个换行（`Math.max(1, 2 - n)`）；`isBlockGapLine` 加「上一行也是空行 → 不折」判据，**一串连续空行只折叠第一个**，其余逐行可见。
- **契约**：spec §3.5「块分隔」+ §3.1 交叉引用 + §6 行（补丁不升 spec 版本号）；[ADR-0045](../../../decisions.md)（B：保留空行 + 渲染折叠；否决 A / C；版本号取 v0.12.5 的说明）；roadmap §1.3 行；`docs/design/README.md` 正文排版一句；debt C35–C37。
- **版本**：0.12.5 五处同步（Cargo workspace / package.json / tauri.conf.json / Cargo.lock / AGENTS.md）；`branch-v0.12.5`。

## 验收要点

- 复现截图场景（句中 Enter）：断点处不再出现整行空白；03-editor.wide 基线量得段间上移少掉正好一个行高（2x 图 60px），剩余为 0.75em 段距。
- 数据层零改动：块 ID、内核、导出、块语义未动；Enter 行为按上面走查修订（空行可无限叠加），`blockIds.test` 行首 / 已有空行 / 两空行 3 条用例与 `blockGap.test` 连续空行用例已按新口径改写。
- 走查场景（段首 Enter）：`…新时代\n\n中国…` 光标在段首按 Enter → `…新时代\n\n\n中国…`，第 2 个空行可见（第 1 个是规范分隔、折叠）；再按 → 2 个空行可见。
- 边界：代码块 / loose list / 引用 / 表格 / frontmatter 内部空行不折叠；源码模式与 `preserveRaw` 全部展开；光标或选区触碰展开。
- 真机手工复查：实现期间 dev 窗口已关闭，未做 Tauri/WKWebView 真机点按；呈现证据为 headless Chromium 视觉回归（与既有基线同一光栅化器）。重开 `pnpm tauri dev` 后做一次目视即可。

## 明确不做

- A（Enter 单换行）、行 = 块方言、段内硬换行键位、折叠行点击命中、loose list 项间折叠、连续空行归一（见 [debt.md](../../../debt.md) C35–C37 与 ADR-0045）。

## 残余与已知限制

- 折叠空行不能点击、也不会被上下方向键停留（debt C35）；段间空白靠块首 Backspace 合并或源码模式。
- 段距 0.75em 保留（与 Obsidian 同量级）；若仍觉多，改 token 一处，另开补丁。

## 证据口径

- 发布门只在**基线机本地**执行：视觉基线绑定字体 + 光栅化器，跨机器不可比；CI 不跑 release 层。
- 本次门禁的 `python3` 指向随运行时的 Python（pypdf 6.21.4）；v0.12.0 结果里记的 7.2.0 是当时环境。PDF 文本层对拍口径是「现场 PDF vs 基线 PDF、同一 pypdf 现场抽取」，与工具版本无关。
