# 平台矩阵

> 平台承诺的唯一事实来源。契约见 [spec.md](spec.md)，决策背景见 [decisions.md](decisions.md)。

## 1. 支持等级

| 平台 | 架构 | 最低版本 | 等级 | 发布门槛 | WebView | 安装包 | 签名 |
|---|---|---|---|---|---|---|---|
| macOS | arm64 | 13.0 | 一级 | 未立项（ADR-0053） | WKWebView（系统） | .dmg / .zip | 公证（Apple Developer） |
| Windows | x64 | 10 22H2 | 一级 | 未立项（ADR-0053） | WebView2（Edge Evergreen） | NSIS | 暂不签名，安装说明页 |
| Linux / UOS | — | — | 不作承诺 | — | — | — | — |

Linux/UOS 的放弃理由与后果见 [decisions.md](decisions.md) ADR-0001。

「发布门槛」列自 2026-12-17（[ADR-0053](decisions.md)）起不再绑定版本号：原 v1.0 / v1.1 是**未立项**的发布门槛，不由阶段序列推导（阶段收口、债务清零、门禁全绿都不是准入条件）；平台等级、最低版本、WebView、安装包与签名承诺**不变**。

> M0 完成仅指 macOS；Windows 真机验收未立项，不以 macOS 证据替代。
>
> 交付状态（2026-12-06）：M0 与 M1a 均为 **macOS-only 验收**；M1a 以 v0.2.1 技术收口、v0.2.3 主壳与文件树补丁、v0.2.4 视觉与交互精修、v0.2.5 地基收口、v0.2.6 自检补丁；v0.3.0 为 M1b 版本（S0–S6 完成，技术验收通过；DoD 真实文献 PARTIAL/curated）+ v0.3.1 自检补丁；v0.4.0 为 M2 版本（S0–S6 完成，技术验收通过，已合入 `main` 并打 annotated tag）+ v0.4.1/v0.4.2 收口/自检补丁；**v0.5.0 为 M3 版本（S0–S7 完成，macOS 技术验收通过：真实报告导出 docx + PDF 无手工修补、黄金样例三件套、表格组件全量路径）**。真实个人 dogfood 顺延 M4；Windows 未实测（真机验收未立项）。v0.6.2 起 Windows 可 dev 且顶栏自绘（`icon.ico` 与 `windows-schema` 入库）；`tauri build` 仍不可用——`beforeBuildCommand` 要执行钉住的 arm64 macOS Pandoc（`fetch-export-deps.sh --check` 在 Windows 上 exit 1）；**不含 Windows 验收**。平台承诺不因阶段验收自动扩大到 Windows。
>
> 文件元数据承诺：Unix 权限位在保存时保留；macOS 额外尽力保留 ACL/xattr，失败记录警告；Windows 只承诺权限位语义，不承诺 ACL/xattr 复制（见 spec §2.9）。

## 2. 每平台验收清单

### macOS（发布门槛未立项）

- 编辑器：WYSIWYM、块引用、反链、属性、视图。
- 输入法：系统中文输入法连续输入、组合撤销。
- 导出：docx（Pandoc）与 PDF（Typst）。
- 性能：基准机实测达到 spec §4。
- 签名与公证通过。

### Windows（发布门槛未立项）

- WebView2 存在性预检；缺失时引导安装（是否随包附带离线安装器，发布前决定）。
- 输入法：微软拼音连续输入、候选框定位、组合撤销。
- 路径：spec §2.9 全项通过（大小写、NFC/NFD、保留名、分隔符）。
- 安装包：NSIS；未签名导致的首启 SmartScreen 提示写入安装说明。
- 导出：docx 与 PDF 与 macOS 同一黄金样例，输出一致。
- 性能：Windows 基准机实测（具体机型未指定）。
- 窗口 chrome：自绘标题栏（无原生标题栏与原生菜单栏）、顶栏拖拽与双击最大化、8 向拖边缩放、最大化不遮挡任务栏、1px 窗口描边；v0.6.2 起实现，真机验收未立项（Snap Layout 已评估后放弃，见 ADR-0026）。
- 快捷键文案按平台呈现：Windows 显示 Ctrl（不出现 ⌘ / Cmd+），绑定本身平台无关（keymap 用 metaKey || ctrlKey 等价匹配）；v0.6.2 起实现。

## 3. 测试环境

- macOS：开发机（arm64）日常 dogfood。
- Windows：x64 真机或云 VM；必须能跑真实 WebView2 与中文输入法。
- CI：GitHub Actions —— 当前只有 `macos-latest`（arm64）单矩阵，**尚无 `windows-latest` job**；Windows 矩阵随 Windows 真机验收一并加入（未立项），不设 Linux runner。
- 应用级崩溃测试需要能启动 GUI 的 macOS runner/VM；磁盘满测试需要允许 `hdiutil` 挂载小卷的环境。普通 CI 的环境性 SKIP 不得计入通过数；发布门要求这些证据显式通过。

## 4. 字体与排版

- **正文与标题：衬线**（spec §3.5「字体栈」，v0.46；v0.11.4 修订）。**随包衬线子集与导出一致性已由 M4（v0.11.0）交付**（改期历史见 [debt.md](debt.md) B14；屏内消费口径见 [spec.md](spec.md) §3.5「字体栈」）：`NotoSerifSC-VF.ttf` 随包，屏内经 `src/shell/bundledFonts.ts` 运行时注册（资源目录绝对路径 → `convertFileSrc` → `FontFace`）。**两平台排版一致在本版本仍未成立**——macOS 打包产物里的实际加载未在真机验收，Windows 随包与视觉基线都还在 Windows 真机验收（未立项）；加载失败时回退系统衬线（macOS `Songti SC`、Windows 落系统衬线）。此处按实现写实，不做超前承诺。
  - v0.5.1 订正：此前写「思源宋体/黑体子集」，但 `scripts/export-pins.json` 的 `fonts` 只有 `NotoSansSC-VF.ttf`（黑体），**无宋体**——承诺与实现不符（铁律 7「平台承诺以 docs/platforms.md 为准」）。补宋体或维持本条，二选一后不回退。
  - v0.9.0 裁定：**维持「补宋体」这一支，但拆到后续版本**（v0.10.0 定为 M3f 后顺延至 M4）——导出链路把 typst warning 转成 Err（`crates/iris-core/src/export/pdf.rs`），family 名写错会让所有 PDF 导出硬失败；且运行时 `@font-face` 通路在仓库里不存在（无字体资源、CSP `font-src` 不含 `asset:`、`assetProtocol.scope` 为空）。把它与视觉改版绑在同一版本会让视觉发布被字体链路阻塞。交付物清单见 `m3e/results.md` §6（档案已按 docs/README 维护规则 8 删除，见 git tag `v0.9.0`）。
- 界面：系统字体栈。
- 安装包内含 Pandoc 与 Typst（crate 内嵌），不依赖 TeX。
- 字体加载失败时回退系统 CJK 字体，并在状态栏提示。**回退已实现**（v0.11.4：`bundledFonts.ts` 的 `FontFace.load()` 失败即 `console.warn` 并交给 CSS 回退链）；**状态栏提示仍零实现**——`src/` 与 `crates/` 无任何字体回退的状态栏文案代码。在此之前本条**不构成可验收承诺**（登记于 [debt.md](debt.md)）。

## 5. 性能基准

| 平台 | 基准机 | 备注 |
|---|---|---|
| macOS | Apple Silicon（M1 级，16GB） | 发布前实测记录（发布门槛未立项） |
| Windows | 未指定 | 以主流 x64 办公机为参照 |

预算见 [spec.md](spec.md) §4。
