# 第三方许可与分发义务

> 唯一维护处：随安装包分发或编译期内嵌的第三方组件的许可清单。版本以 `scripts/export-pins.json` 与 `Cargo.lock` 为唯一真相，本表不复述具体版本号以外的细节。
>
> 依据：OFL-1.1 要求许可证文本随字体分发；GPL-2.0-or-later 要求分发二进制时提供对应许可文本与源码获取方式；MIT / Apache-2.0 要求保留版权声明与许可声明。项目自身的许可见 [LICENSE](LICENSE)。

## 1. 随安装包分发的组件（`deps/`，由 `scripts/fetch-export-deps.sh` 获取）

| 组件 | 许可 | 分发形态 | 义务 | 许可文本来源 |
|---|---|---|---|---|
| **Pandoc** 3.14（arm64 macOS） | GPL-2.0-or-later | `deps/pandoc/pandoc-3.14-arm64/bin/pandoc`，`tauri.conf.json` 的 `bundle.resources` 随包 | 随包提供 GPL-2.0 全文与源码获取方式（Pandoc 官方发布页 / Hackage） | 官方 zip 内附 `COPYING`（`fetch-export-deps.sh` 解压后保留） |
| **Noto Sans SC**（可变字体，`NotoSansSC-VF.ttf`） | SIL Open Font License 1.1 | `deps/fonts/`，导出与屏内渲染共用 | **必须随包分发 OFL-1.1 全文与版权声明**；不得单独售卖字体；衍生字体不得使用保留字体名 | 上游仓库 `notofonts/noto-cjk` 的 `LICENSE`（OFL.txt）；下载后须与字体同目录保留 |
| **Noto Serif SC**（可变字体，`NotoSerifSC-VF.ttf`） | SIL Open Font License 1.1 | `deps/fonts/`，导出与屏内渲染共用（屏内经 `src/shell/bundledFonts.ts` 运行时注册；v0.11.0 加入 pins） | 同上 | 上游仓库 `notofonts/noto-cjk` 的 `LICENSE`（OFL.txt）；下载后须与字体同目录保留 |

### 打包义务（当前状态）

- `fetch-export-deps.sh` 校验 zip / 可执行文件的 sha256 与 `pandoc --version` 首行，但**尚未把许可文本纳入校验或复制**。
- 发布前必须确认：安装包内同时存在 `OFL-1.1` 全文（随 Noto Sans SC）与 `GPL-2.0` 全文（随 Pandoc）。缺一即不满足分发条件。
- 该义务记录在 [docs/debt.md](docs/debt.md) 的「合规债」与发布标准（`docs/roadmap.md` §2 第 6 条，发布门槛未立项）中；补齐方式（扩展 `fetch-export-deps.sh` 或打包脚本显式复制）在任何对外发布前完成。

## 2. 编译期内嵌的组件（Cargo / npm）

| 组件 | 许可 | 形态 | 义务 |
|---|---|---|---|
| **typst** / **typst-pdf** 0.15.1 | Apache-2.0（typst 生态为 Apache-2.0 / MIT 双许可，以 crate 元数据为准） | 进程内编译 PDF（`export-pdf` 特性，默认开启） | 保留版权与许可声明；Apache-2.0 需附 NOTICE（若上游提供） |
| **Tauri** 2 生态 | MIT / Apache-2.0 | 应用外壳与运行时 | 保留版权与许可声明 |
| **CodeMirror 6** 生态 | MIT | 编辑器 | 保留版权与许可声明 |
| **React** | MIT | 前端 | 保留版权与许可声明 |
| 其余 Rust / npm 依赖 | 以各自 crate / package 元数据为准 | 静态链接或打包 | 保留版权与许可声明 |

> 静态链接的 Rust 依赖的具体清单以 `Cargo.lock` 为准；需要生成完整机器可读清单时使用 `cargo tree` / `cargo metadata`（本仓库不额外维护一份手写清单，避免与锁文件漂移）。

## 3. 仓库内不含许可文本的历史原因

v0.10.0 及之前，仓库**没有任何许可证文件**（`docs/m3e/results.md:77` 已把「OFL 许可证文本」列为待办）。v0.10.1 补上本文件与 [LICENSE](LICENSE)，但**未代表版权持有人选择项目自身的开源许可**——那属对外发布决定（发布门槛未立项，见 [docs/decisions.md](docs/decisions.md) ADR-0053 与 roadmap §2）。
