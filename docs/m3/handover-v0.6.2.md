# v0.6.2 交接（Windows 构建补丁 + 顶栏自绘）

> **归档说明**：本文件是 M3 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 交接对象：`v0.6.2` 分支（s0–s12；本文与 Windows 门禁快照刷新一并作为 s13 提交）。
> 本文只记录**状态与下一步**，不重复契约本身——契约见 `docs/spec.md`，决策见 `docs/decisions.md` 的 ADR-0026。

## 1. 这一版交付了什么

| 步骤 | 内容 |
|---|---|
| s0 | Windows 可编译：`icon.ico` + `windows-schema.json` 入库、`.gitattributes` 补 `*.ico binary`、版本 0.6.1 → 0.6.2（五处同步） |
| s1 | AGENTS.md 铁律 10：门禁分层（提交只跑会被本次改动破坏的机械检查；发布门不因此降低） |
| s2 | 文档先行：spec v0.42（§3.2 顶栏双形态 / §3.5 窗口控制尺度）+ 契约指针行 + platforms / roadmap + ADR-0026 + commands + design README |
| s3 | Windows 顶栏自绘：`tauri.windows.conf.json`（`decorations:false` + `shadow:false`）、capabilities 增两条窗口权限、`platform.ts` 平台判据、TopBar 窗口控制簇 + 打开文件夹入口、`appMenu` 在 Windows 不装原生菜单、1px 发丝描边 |
| s4 | 自查收口：平台解析超时 1500ms → 250ms（spec §4 冷启动 1s 硬门槛）、spec §3.5 尺度措辞按实现写准 |
| s5 | 让 Windows 上跑得通的门禁与测试目标：设计门禁 `rel` 归一（`as_posix`）+ 自检 sed 可移植、`check-version.sh` 的 `cygpath`、iris-core 的 unix 专属夹具按 cfg 门控、`.gitattributes` 给语料/夹具标 `-text` |
| s6 | 视觉回归加平台维度：基线按平台分目录、mock platform 跟随 runner、该平台无基线时显式 SKIP（exit 77）、gates 的 `run_vr` |
| s7 | `VR_CHROME_ARGS` 逃生舱（本机 Chromium 的沙箱访问不到自身可执行文件） |
| s8 | 订正「Windows 可 dev/build」——`tauri build` 实际不可用（钉住的 arm64 macOS Pandoc） |
| s9 | Windows 视觉基线（55 张 / 8.0 MB）：`--update` → 普通对拍 → `--threshold 0` 三步全绿 |
| s10 | 崩溃烟测跟随 cargo 的 target 目录（`CARGO_TARGET_DIR`）+ Windows 补 `.exe` |
| s11 | Windows 门禁现状快照（`docs/m3/evidence/v0.6.2-windows/`，**非验收证据**） |
| s12 | 快捷键文案按平台呈现（Windows 显示 Ctrl，不出现 ⌘ / Cmd+） |

## 2. 验证状态（Windows 实测）

- **真机（200% DPI）**：单条自绘顶栏、窗口控制四按钮（最小化/最大化/还原/关闭）、拖拽移动、
  双击最大化、8 向拖边缩放、最大化不遮挡任务栏、1px 描边（最大化时消失）、无原生标题栏与菜单栏。
- **门禁**：`gates.sh` 24 PASS / 2 SKIP / 2 FAIL，原始输出见
  `docs/m3/evidence/v0.6.2-windows/gates.txt`。
  - 两项 FAIL 同源、属平台固有限制：钉住的 `pandoc-3.14-arm64-macOS` 在 Windows 不可执行
    （导出依赖；`tauri build` 的 `beforeBuildCommand` 就是它）。
  - 两项 SKIP 同源：`run_export` / `run_golden` 在导出依赖未就位时显式 SKIP。
- **视觉回归**：Windows 基线三步全绿；macOS 分支的基线目录与 mock 平台值未变（平台判据走
  `app.about`，macOS 输出逐字节不变，由 `shortcutLabel` / `platform` 单测锁住）。

## 3. 下一步（按顺序）

1. **macOS / CI 出验收证据**（必须）：`bash scripts/gates.sh` → `docs/m3/evidence/v0.6.2/gates.txt`。
   该目录当前空着，守卫不会拒；Windows 快照在 `v0.6.2-windows/`，**未混放**（混放会因守卫
   「目录内已有已跟踪文件即拒」而堵死验收跑）。
2. 证据入库：`v0.6.2/s14-gates: 门禁证据入库`（v0.6.1 先例）。
3. 按需 macOS 真机 E1（本次动了顶栏与根容器 CSS）：`accept-shell-tabs.sh`、
   `accept-visual-baseline.sh`、`accept-m2-settings.sh`。
4. **合入与打 tag（发布动作）**：
   - `git switch main && git merge --no-ff v0.6.2 -m 'merge v0.6.2：…'`
   - `git tag -a v0.6.2 -m 'v0.6.2 · Windows 构建补丁与顶栏自绘（ADR-0026）'`
   - `git branch -d v0.6.2`（否则裸 `v0.6.2` 引用会 ambiguous）
5. **v1.1 待办**：Windows 版 Pandoc（解锁 `tauri build` 与导出）、`windows-latest` CI job、
   Snap Layout（等 WebView2 提供可命中测试的窗口）、Win11 圆角、38 个脚本的 `$ROOT/target` 写死假设
   （gates 内只有 `crash-write.sh`，已修）。

## 4. 复现命令（Windows）

    # 开发
    cd D:\iris && npx tauri dev

    # 门禁（本机 Chromium 的沙箱访问不到自身可执行文件，故需 --no-sandbox）
    CHROME_PATH="D:/HERMES/tools/chromium-1208/chrome-win64/chrome.exe" \
    VR_CHROME_ARGS="--no-sandbox" \
    bash scripts/gates.sh

    # 视觉基线重拍（改动视觉后；macOS 与 Windows 各跑一次）
    CHROME_PATH="..." VR_CHROME_ARGS="--no-sandbox" \
    node scripts/visual-regression.mjs --update

## 5. 已知限制（不要在 v0.6.2 里硬修）

- **`tauri build` 与导出（docx/PDF）在 Windows 不可用**：导出依赖钉住 arm64 macOS Pandoc
  （`bash scripts/fetch-export-deps.sh --check` 在 Windows exit 1）。
- **Snap Layout 已评估后放弃**：命中测试落在 WebView2 另一线程的 `Chrome_RenderWidgetHostHWND`
  上，`SetWindowSubclass` 在该窗口返回 false（ADR-0026「实现修订」）。
- **Win11 圆角缺失**：`shadow:false` 换 8 向拖边缩放的代价，只有 1px 发丝描边补偿。
- **CI 只有 `macos-latest`**：Windows 基线与门禁只能本地跑。
- **视觉基线维护翻倍**：每次视觉改动需在两个平台各跑一次 `--update`。
