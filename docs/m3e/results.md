# M3e 结果档案（v0.9.0）

> **归档说明**：本文件是 M3e 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-12-09（S9 收口）· 残余与 v0.10.0 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：`docs/m3/evidence/v0.9.0/`；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/`、`docs/m3/evidence/v0.5.0…v0.8.1` 证据。

## 1. 视觉指标（改版前后实测）

| # | 项 | 改版前（v0.8.1 实测） | 目标 | 实测 | 等级 |
|---|---|---|---|---|---|
| 1 | 相邻面对比度（paper ↔ shell） | 1.12 : 1 | ≥ 1.2 : 1 | **1.27 : 1**（浅）/ **1.26 : 1**（深） | E3 |
| 2 | 外壳层 1px 结构线 | 78 处 | 0 | **0**（白名单：数据表格 / 代码块 / chips / 落区虚线 / Windows 窗口边缘） | E3 |
| 3 | hover 态可见度 | 1.06 : 1 | ≥ 1.15 : 1 | **1.18 : 1**（浅）/ **1.24 : 1**（深） | E3 |
| 4 | 最小字号 token | 10px / 11px | ≥ 12px | **12px**（`--fs-12`；10px 与 11px 两档已删） | E3 |
| 5 | 状态 token 派生自 `--accent` | 5 个 | 0 | **0**（`--hover` / `--press` / `--selection` / `--cursor-ring` 全部中性派生） | E3 |
| 6 | 圆角档数 | 5（3/4/6/8/999） | 2（6/10）+ pill | **2（`--r-1` 6px / `--r-2` 10px）+ `--r-pill`** | E3 |

## 2. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k vault 冷启动 | < 1000ms（spec §4.1） | 待填 | E3 |
| 2 | 常驻内存 RSS | < 600MB | 待填 | E3 |
| 3 | 击键 P95（100 样本） | < 50ms（硬门槛） | 待填 | E3 |
| 4 | 长文输入延迟 | 正文 / 公式内 P95 < 50ms | 待填 | E3 |

## 3. 残余与边界

- **正文衬线仍走系统回退**（macOS `Songti SC`；Windows 落系统衬线）——`platforms.md` §4 已写实；随包子集与导出一致性归 v0.10.0。
- **当前块标记是行粒度**（CM6 `highlightActiveLine`），不是块粒度；多行块只标光标所在行。
- **`visual-baseline-win32/` 已删**（55 张全部对着旧设计）；该平台现在显式 SKIP（exit 77），v1.1 真机验收时重拍。
- **mockup 是结构稿**：1-shell 侧栏与 6-settings 控件已重画，其余 8 屏靠 `shared.css` 继承新 token；像素真相是 60 张视觉基线与 E1 截图。
- **「基线焦点环是假象」一条已作废**：S9 把 `__vr.click` 改成 runner 经 CDP 派发的**真实指针**
  （mouseMoved → mousePressed → mouseReleased + 遮挡断言 fail-closed），合成点击不再参与；
  60 张基线已在真实指针下重拍。改造同时让 `22-cell-editing` 第一次拍到 CellEditor 的朱砂焦点环。
- **视觉基线只覆盖 1200×800 与 800×560 两档**。1440 / 1024 用 `VR_BASELINE_DIR` + `VR_VIEWPORTS`
  拍到临时目录做了人工复核（PASS），但**没有长期基线**——这两档目前靠人工关卡，不进 `gates.sh`。
- **门禁仍看不见系统 chrome**：红绿灯由 macOS AppKit 绘制、位置在窗口创建时由
  `trafficLightPosition` 决定，`gates.sh` 里没有任何一步能发现它错位。
  `scripts/accept-chrome-geometry.sh` 是唯一的机械手段，但**需要 GUI 与 Screen Recording 权限**，
  同样不在 `gates.sh` 里（按 perf-gui.sh 的先例作按需工具）。

## 4. 本轮修掉的既有缺陷

**旧双栏设计里不可见、单窗格递归树把它们暴露的三个**：

1. **默认展开一级的播种把 `seededRef.current = true` 写在 `setExpanded` 的 updater 里**——React StrictMode 双调用 updater 做纯性检查，第二次看到 ref 已为 true 就走「剪除」分支并拿原始空 `prev` 返回空集。副作用已移出 updater。
2. **重开库时 `fileEntries` 短暂为空 → `folderPaths` 为空集 → 剪除分支把展开态整个清空**。现在 `folderPaths` 为空时不剪除。
3. **`icons.tsx` 的 `Icon` 只接 `size` / `className`，caret 的 `data-open` 被静默丢弃**——「单图标 + CSS rotate」那条注释描述的行为从未生效，caret 恒为收起态。已透传。

**S9 收口修掉的（S3–S8 引入或遗留）**：

4. **31 处边框此前一条都不渲染**（26 CSS + 5 TS）。S3 重写 token 时把 v0.8.1 的 `--border: 1px solid var(--hairline)`（完整简写）换成纯颜色 `--line`，调用点文本原样保留；CSS 简写省略 `border-style` 时取初值 `none`，实测 computed 为 `width: 0px / style: none`——正文表格行、代码块描边、hr、视图面板分隔全部隐形。规则 4 与规则 8 只查「名字对不对」，门禁 28 步全绿。修法：新增 `--hairline` 简写 token + **门禁规则 19**。
5. **`--well` 在 `tokens.css` 头注释与 spec §3.5 里被描述，却从未定义、零消费**（规则 8 扫不到注释与文档）。两处描述删除。
6. **spec §3.5 正文九类引用 `--fs-md` / `--radius-sm` / `--radius-xs` / `--sp-0-5` / `--hairline` 等已不存在的 token 名**；`--danger` 与 `--accent` 的 ΔRGB 写 54/67（实测 82/95）。全部订正。
7. **门禁规则 9 在真实仓库上恒不触发**——它拦 `border*: 1px solid var(--hairline)`，而 `--hairline` 当时已被删（只有自检注入它才生效）。`--hairline` 恢复为简写 token 后该规则重新生效。
8. **spec / design README / commands / E1 脚本未跟实现**：spec §3.2 整段仍写「双栏浏览器 / 上格下格 / 可拖拽细线 / 关闭文件面板」；§3.5 字号「七档含 22」而 `--fs-22` 已删；§2.6 写「数据库」而实现是「视图」；design/README 两处仍写「顶栏 38px」；`accept-shell-tabs.sh` 硬断言 5 个已失效几何值；`accept-shell-tree.sh` 断言 4 个**已不存在**的 geometry 键（第 2 步就 `KeyError`）。全部对齐。
9. **A2-2 的 4 条 hover 规则在重写 `FileTree.module.css` 时丢失**——选中/光标行在鼠标悬停时零反馈。已补回（`--raised` 已是纸白，改用 `var(--cursor-ring)`，不派生自 `--accent`）。
10. **`accept-m2-settings.sh` 的滑杆恒定失败**：「− / + 按钮改成滑杆」后脚本仍用点击，目标值与当前值只差 2 档时点落在拇指上，mouseDown + mouseUp 在同一位置不改取值（字号项目标恰在轨道最右端、侥幸通过，栏宽项恒定失败）。改为真实拖拽。
11. **`34-heading-numbering-on` 的 dark 基线拍的其实是「编号关闭」**：`Target.createTarget` 复用同一 browser context，应用级偏好跨状态共享，light 跑打开开关后 dark 跑再点一次会关掉它。runner 现在每个状态开拍前清空 localStorage。
12. **删根行带来的视觉歧义**：光标初始化落第一行后，树未聚焦也会画出光标环，用户会把「键盘从这里开始」读成「这一行被选中了」（而 `currentFolder` 为空、「新建视图」禁用）。光标环改为 `.treeScroll:focus-within` 下才显示。

## 5. S9 收口后新增的残余

- **纸面浮层的「选中」表达是新增条款，不是既有语言的自然推论**：`--raised` 与 `--paper` 同值，
  所以「选中 = 一块 `--raised` 面」在纸面上是空操作。v0.9.0 只修了导出对话框一处
  （改用 `--shell`），**其余纸面浮层若再出现选中控件，需要逐个确认**——目前没有第二处，
  但也没有门禁能拦住下一个。候选方案：给「纸面上的选中」定一个专用 token，而不是让每个
  组件各自决定用 `--shell` 还是别的。
- **设计资产与实现的漂移现在由规则 21 机械拦，但只覆盖 token / 字号 / 断点**。方向稿的
  间距、阴影层次、插画等仍可自由漂移；规则 21 不是「设计资产必须与实现逐像素一致」。
- **1440 / 1024 两档仍无长期基线**（见 §3）。
- **系统 chrome 几何仍不在 `gates.sh`**（需要 GUI 与 Screen Recording 权限）。

## 6. v0.10.0 输入

- **字体随包**：`scripts/export-pins.json` 加 `NotoSerifSC-VF.ttf`（必须 glyf TTF；CFF CID OTF 会被 typst-pdf 转成空轮廓 Type3）；`scripts/fetch-export-deps.sh` 泛化遍历 `fonts`（当前硬编码单键）；`crates/iris-core/resources/typst-template.typ` 加衬线族名（family 名写错 = 导出硬失败）；前端 woff2 子集 + `@font-face` + CSP `font-src`（当前不含 `asset:`）+ `assetProtocol.scope`；**OFL 许可证文本**（仓库当前无任何许可证文件）；黄金样例重生成（`accept-m3-export.sh --update` + 人工复核）；`docs/platforms.md` 承诺的「字体加载失败回退系统 CJK 并在状态栏提示」当前零实现。
