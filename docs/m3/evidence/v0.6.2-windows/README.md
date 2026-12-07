# v0.6.2 门禁原始输出（Windows 现状快照，非验收证据）

`gates.txt` 是 v0.6.2 在 **Windows**（win32，200% DPI）上跑 `scripts/gates.sh` 的原始输出。

**它不是 v0.6.2 的验收证据**：按 docs/platforms.md，Windows 验收在 v1.1；v0.6.2 的验收门来自
macOS（CI `macos-latest`）。因此本目录与 v0.6.2 的验收证据目录**分开放**——证据守卫
（`scripts/lib/evidence-out.sh`）只要目录里有已跟踪文件就拒绝写入，混放会把将来的 macOS
验收跑堵死。

## 本次结果

- `head=5a68742` / `tree=f953ae7` / `dirty=no`（证据绑定已入库的树，即 s12）
- **24 项 PASS、2 项 SKIP、2 项 FAIL**，exit 1

两项 FAIL 同源，是平台固有限制、不是本次改动的问题：

1. **导出依赖**（`scripts/fetch-export-deps.sh`）：要执行钉住的 `pandoc-3.14-arm64-macOS`，
   在 Windows x64 上无法执行（os error 193）。gates 按设计把导出相关门禁标 SKIP 而非静默通过。
2. **Tauri 构建（debug --no-bundle）**：`beforeBuildCommand` 就是上述脚本。

两项 SKIP 亦同源：`cargo test` 与黄金样例对拍（`run_export` / `run_golden` 在导出依赖未就位时
显式 SKIP）。

## 相比 v0.6.1 的 Windows 状态，本次新跑通的（快照覆盖到 s12）

`check-design-consistency`（路径归一）、`check-version`（cygpath）、`cargo clippy --all-targets`、
iris-core 测试目标编译（unix 专属夹具按 cfg 门控 + 语料 `-text` 字节精确）、崩溃烟测
（跟随 cargo 的 target 目录）、视觉回归（平台维度 + Windows 基线 55 张，含 s12 快捷键文案平台化后的重拍）。

## 复现

    CHROME_PATH="D:/HERMES/tools/chromium-1208/chrome-win64/chrome.exe" \
    VR_CHROME_ARGS="--no-sandbox" \
    bash scripts/gates.sh

（`--no-sandbox` 是因为该 Chromium 的沙箱访问不到自身可执行文件；换用常规安装的 Chrome 时不需要。）
