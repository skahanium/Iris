# M3e 验收档案（v0.9.0）

> **归档说明**：本文件是 M3e 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 日期：2026-12-09（S9 收口）· 结论：**实现与证据已完成**——本表是 M3e 唯一 pass/fail/证据矩阵，残余与 v0.10.0 输入只在 [results.md](results.md)。
> 机器：Apple Silicon（M 系）· macOS · E1 = debug 真实应用，E2 = 内核/会话，E3 = bench/模拟。
> 基线：`v0.9.0` 版本分支 · 契约：[spec](../spec.md)（v0.46）· [commands](../commands.md) · [platforms](../platforms.md) · [ADR-0030](../decisions.md)
> 证据：`docs/m3/evidence/v0.9.0/`（门禁原始输出 `gates.txt`、视觉基线重拍与零容差复验、E1 脚本；不覆盖 v0.5.0–v0.8.1 历史证据）。

## 1. 契约与门禁（先于实现）

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S0-1 | 版本五处升 0.9.0 | `scripts/check-version.sh --from-branch`（cargo/package.json/tauri.conf.json/AGENTS.md/Cargo.lock 全部同步） | `scripts/check-version.sh` |
| S0-2 | doc-sync 当前里程碑迁 `docs/m3e`，M3d 降为历史档案 | `scripts/check-doc-sync.sh --self-test`（自检全通过） | `scripts/check-doc-sync.sh --self-test` |
| S1-1 | spec v0.46：§3.5 色 / 界面尺度 / elevation / 选中语言 / 字号阶梯 / 字体栈 / 当前块左槽线；§6 登记 | `docs/spec.md` §3.5 + §6 | `docs/spec.md` |
| S1-2 | ADR-0030（含对 roadmap S4 定级与 M4「不再第一次认真设计」的归属冲突裁定） | `docs/decisions.md` | `docs/decisions.md` |
| S1-3 | platforms 字体承诺写实（随包子集归 v0.10.0；**已改期 M4**，见 [debt.md](../debt.md) B14）+ spec 族名订正 | `docs/platforms.md` §4 | `docs/platforms.md`、`docs/spec.md` |
| S1-4 | roadmap：M3e 章节 + §1.3 加 v0.9.0 行 + M4 顺延 v0.10.0 | `docs/roadmap.md` | `docs/roadmap.md` |
| **S9-1** | **spec 补 v0.46 自身遗漏（契约未跟实现）**：§3.2「文件树」双栏 → 单窗格递归树 + 不渲染库根行 + 落点语义；新增「视图分区」条；§2.6「数据库」→「视图」；§3.5 字号七档 → 六档；正文九类改用实际存在的 token；删去从未定义的 `--well`；`--danger`/`--accent` ΔRGB 54/67 → 实测 82/95 | `docs/spec.md` §2.6 / §3.2 / §3.5 + §6 两条 v0.46 补充修订 | `docs/spec.md` |
| **S9-2** | **spec 登记实现缺陷修复**：31 处边框此前一条都不渲染（`--border` 简写被换成纯颜色 `--line`），新增简写 token `--hairline` + 门禁规则 19 | `docs/spec.md` §3.5「结构」+ §6 | `docs/spec.md`、`src/design/tokens.css` |

## 2. 设计资产

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S2-1 | 方向稿入库 `docs/design/`，`原型/` 删除 | `docs/design/direction-v0.9.html` | `docs/design/` |
| S2-2 | 10 屏 mockup + `shared.css` 按新 token 重画（补 strong/em 与 `--text-marker`） | `docs/design/mockups/` | `docs/design/mockups/` |
| S2-3 | design/README 新增「v0.9.0 设计兑现」章节 | `docs/design/README.md` | `docs/design/README.md` |
| **S9-3** | 方向稿的**假红绿灯加注**「真实应用由 macOS 绘制、位置由 `trafficLightPosition` 决定，此处仅为示意」——v0.9.0 的一次验证盲区正来自把本稿当像素真相 | `docs/design/direction-v0.9.html` | `docs/design/direction-v0.9.html` |
| **S9-4** | design/README：v0.2.3 / v0.2.4 两节加「已被 v0.9.0 取代」标注（不重写历史数字，但不再让 38px / 双栏被当现状）；缺陷表补 #11–#14；门禁节补规则 19；视觉回归节补 35 状态 / 60 张与四处升级 | `docs/design/README.md` | `docs/design/README.md` |

## 3. 实现

| 步骤 | 项目 | 结果 | 证据 |
|---|---|---|---|
| S3 | token 层重写 + 删死 token + 兜底表同步 | `src/design/tokens.css`（死 token 0；mermaid 兜底表 7 项对拍） | `src/design/tokens.css` |
| S4 | 组件层：FileTree 单窗格 / TopBar / StatusBar / 右栏 / 设置 / 浮层 / `editor.css` | 已交付 | `src/shell/`、`src/editor/editor.css` |
| S5 | 门禁质量规则 14–18 + `parse_hex` 扩展 + 自检夹具 + `LEGACY_ALLOW` 清理 | `scripts/check-design-consistency.sh` | `scripts/check-design-consistency.sh` |
| S6 | 验收脚本更新 + 视觉基线重拍 + `--threshold 0` 零容差复验 | 59 张重拍 + 零容差复验 OK=59（S9 起 60 张，见 S9-8） | `scripts/visual-regression/` |
| S7 | 清理无人引用的旧资产 | 删 `visual-baseline-win32/`（55 张已失效）、`renders/narrow/`；刷新 6 张评审图；CSS module 死类 0 | — |
| **S9-5** | **用户已批 5 项**：红绿灯 `y` 21 → 24.5；大纲删字号分级只留缩进（基类 13px）；视图区 0 视图时整段隐藏；新建视图落当前选中文件夹（无选中则禁用）+ ⌘K 同源 + 兜底分支改人话 | 已交付并实跑（见 §4） | `src-tauri/tauri.conf.json`、`src/shell/BacklinksPanel.module.css`、`src/shell/FileTree.tsx`、`src/App.tsx` |
| **S9-6** | **删库根行**（结构改动）：`rows` 不再 push 根；光标初始化落第一行（只落光标不落 `currentFolder`——落点属用户选择）；去掉 onClick / moveCursor 的 `depth > 0` 守卫；空态按可见文件行判定；`aria-level` 整体上移一级 | 已交付；20 项 FileTree 测试通过 | `src/shell/FileTree.tsx`、`src/shell/__tests__/FileTree.test.tsx` |
| **S9-7** | **修 31 处隐形边框**（26 CSS + 5 TS）：新增 `--hairline: 1px solid var(--line)`；新增**门禁规则 19**（`border` / `border-*` 的值若为单个 `var(--X)`，`--X` 展开后必须同时含线宽与线型；CSS + TS 双侧；3 条自检） | 已交付；规则 19 在真实仓库 0 命中、3 条自检全过 | `src/design/tokens.css`、`scripts/check-design-consistency.sh` |
| **S9-8** | **视觉回归验证方式升级**：`__vr.click` 改真实指针（CDP `Input.dispatchMouseEvent` + 遮挡断言 fail-closed）；新增 `gone` 负向就绪判据；**每个状态开拍前清空 localStorage**（修 `34-heading-numbering-on` dark 基线拍的其实是「编号关闭」）；新增 `35-sidebar-no-views` + mock-ipc `no-views` 模式；`VR_BASELINE_DIR` / `VR_VIEWPORTS` 两个评审逃生舱 | 60 张重拍 + `--threshold 0` 复验 **OK=60** | `scripts/visual-regression.mjs`、`scripts/visual-regression/{states,mock-ipc}.mjs` |
| **S9-9** | **系统 chrome 几何测量固化**：`scripts/measure-chrome.mjs`（像素分析 + 断言）+ `scripts/accept-chrome-geometry.sh`（真实应用 + screencapture） | 已交付并实跑（见 §4） | `scripts/measure-chrome.mjs`、`scripts/accept-chrome-geometry.sh` |
| **S9-10** | **E1 脚本与实现对齐**：`accept-shell-tabs.sh` 几何 38/168×30/24 → 44/自适应 120–230/顶栏全高/≥24 + 报告文本订正；`accept-shell-tree.sh` 删 4 个已不存在的 geometry 键（此前第 2 步就 KeyError）、行高 28 → 32、新增库头/筛选框断言；`accept-m2-settings.sh` 滑杆改**真实拖拽**（点落在拇指上不改值——字号项侥幸通过、栏宽项恒定失败） | 五个 E1 脚本全部实跑通过（见 §4） | `scripts/accept-*.sh` |
| **S9-11** | **侧栏 / 右栏宽度单源**：App.tsx 的 `loadNumberPref` 缺省 260/240 → **272/264**（兑现方向稿 `--side-w: 272px`）；新增**门禁规则 20** 断言两者一致 | 已交付；真实仓库 2 项对拍通过 | `src/App.tsx`、`scripts/check-design-consistency.sh` |
| **S9-12** | **B 类既有缺陷 9 项**：文件排序菜单从未渲染（B2）、`all:` 前缀形同虚设（B3）、纯文件文件夹键盘死键（B7）、解析错误计数与列表不同源（B8）、无文档时面板开关是死控件（B9）、大纲 caret 硬切（B10）、「添加字段」菜单无关闭路径（B11）、TopBar `listRef` 死 ref（B12）、右栏分隔条拖拽方向反了（B13） | 逐条核实后修；新增 3 条 FileTree 测试 | `src/shell/`、`src/App.tsx` |
| **S9-13** | **C 类清理 4 项**：双栏时代注释（C6）、`folderTitle` / `flattenFolders` + `FlatRow` 死导出及其测试（C7）、`window.innerWidth - 480` 裸字面量（C9）、states.mjs 过期注释（C5）；C8（design/README 死 token 名）逐条核过为历史段落描述，**无需改动** | 已交付 | `src/shell/tree.ts`、`src/App.tsx`、`scripts/visual-regression/states.mjs` |
| **S9-14** | **设计资产对齐实现 + 门禁规则 21**：mockups 断点 1100/900/760 → 880/520、45 处 <12px 字号提到 12px、3 个死 token；方向稿 15 个自造 token 改名或加 `--page-` 前缀、5 处值漂移对齐实现；新增规则 21（token 必须存在 / 禁 <12px / 断点只能是 880·520），配 4 条自检 | 已交付；真实仓库 1025 处对拍、0 违规 | `docs/design/`、`scripts/check-design-consistency.sh` |
| **S9-15** | **导出对话框格式 chip 选不选看不出**：`--raised` 与 `--paper` 同值，而对话框是纸面，`.formatChipOn` 照抄 `--raised` 等于没画。纸面选中改用 `--shell`（与「外壳上提亮到 `--raised`」互为镜像，仍是面表达）；spec §3.5「选中语言」补纸面浮层条款 | 已交付；基线 `27-export-form` 可见选中态 | `src/shell/ExportDialog.module.css`、`docs/spec.md` |

## 4. 门禁与人工复核

| 项目 | 结果 | 证据 |
|---|---|---|
| `scripts/gates.sh` 28 步全绿、零 SKIP | 见 results.md | `docs/m3/evidence/v0.9.0/gates.txt` |
| **红绿灯与 44px 栏中心对齐**（|偏差| ≤ 1 CSS px） | **偏差 0.25 CSS px**（顶栏 88 图像像素 / 44 CSS px；灯中心距窗口顶实测 22.25 CSS px，tao 常量 `y − 2.5` 预测 22）——首轮报的 0.00 是测量判据的偏差（判据只认灯的上半、中心被拉高），已修并加三灯 y 一致性自检 | `docs/m3/evidence/v0.9.0/chrome-geometry.{json,png}` |
| **`accept-shell-tree.sh`**（单窗格递归树结构与能力） | PASS | `docs/m3/evidence/v0.9.0/m1a-shell-tree.{jsonl,txt}` + `m1a-tree-*.png` |
| **`accept-shell-tabs.sh`**（主壳 / 文档标签几何与交互） | PASS | `docs/m3/evidence/v0.9.0/m1a-shell-tabs.{jsonl,txt}` + `m1a-tabs-*.png` |
| **`accept-m2-settings-headless.sh`**（设置跨重启持久化、不写 vault） | PASS（`ok=E1-degraded`；窗口级由下一行覆盖） | `docs/m3/evidence/v0.9.0/m2-settings-headless-*` |
| **`accept-m2-settings.sh`**（设置面板窗口级：滑杆拖拽 / 主题色块 / 章节编号开关 / 窄屏） | PASS | `docs/m3/evidence/v0.9.0/m2-settings-*` |
| **`accept-visual-baseline.sh`**（视觉基线发布门） | PASS | `docs/m3/evidence/v0.9.0/visual-baseline/` |
| **视觉基线零容差复验** | `--threshold 0` **OK=60**（35 状态：23 wide-only / 2 narrow-only / 10 双视口；45 light + 15 dark） | `scripts/visual-regression.mjs --threshold 0` |
| **1440 / 1024 两档人工复核**（对照方向稿） | PASS（主壳 1440×900 / 1024×768、设置面板 1024×768 均无溢出与错位；用 `VR_BASELINE_DIR` + `VR_VIEWPORTS` 拍到临时目录，不污染基线资产） | 复核图未入库（评审产物） |
