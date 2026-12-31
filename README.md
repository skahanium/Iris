# Iris

本地优先的纯文本知识工作台。

> Markdown 是数据格式，不是排版系统；文件是唯一真相，数据库是视图。

- 状态：版本与阶段状态见 [docs/roadmap.md §1.3](docs/roadmap.md)；spec v0.70。
- 文档入口：[docs/README.md](docs/README.md)
- 当前阶段：v0.16.8（设置内搜索与收口，补丁）进行中（branch-v0.16.8，未合入）；结论已迁入 [docs/spec.md](docs/spec.md) v0.70、[docs/manual.md](docs/manual.md) 与 [docs/roadmap.md §1.3](docs/roadmap.md)，设置面板分步规划见 [docs/settings/README.md](docs/settings/README.md)（阶段收口时按维护规则 8 删除）。v0.16.7（类型注册表只读查看，补丁）已合入并打 tag（tag 保留）：结论已迁入 [docs/spec.md](docs/spec.md) v0.69。v0.16.6（插件空态指引与「关于与诊断」，补丁）已合入并打 tag（tag 保留）：结论已迁入 [docs/spec.md](docs/spec.md) v0.68。v0.16.5（「命令与快捷键」只读页签，补丁）已合入并打 tag（tag 保留）：结论已迁入 [docs/spec.md](docs/spec.md) v0.67。v0.16.4（设置面板步 1–3 审视修复，补丁）已合入并打 tag（tag 保留）：契约面不变，spec 仍 v0.66。v0.16.3（「索引与维护」页签，补丁）已合入并打 tag（tag 保留）：结论已迁入 [docs/spec.md](docs/spec.md) v0.66、[docs/manual.md](docs/manual.md) 与 [docs/roadmap.md §1.3](docs/roadmap.md)。v0.16.2 已交付并合入（结论见 [docs/spec.md](docs/spec.md) v0.65 与 [docs/manual.md](docs/manual.md)）。v0.16.1 已交付并合入（结论见 [docs/spec.md](docs/spec.md) v0.64、[docs/commands.md](docs/commands.md) 与 [docs/manual.md](docs/manual.md)）。v0.16.0 已交付并合入（结论见 [docs/spec.md](docs/spec.md) v0.63、[docs/decisions.md](docs/decisions.md) ADR-0070 与 [docs/manual.md](docs/manual.md)）；v0.15.2 已交付并合入（结论见 [docs/spec.md](docs/spec.md) v0.58–v0.62 与 [ADR-0069](docs/decisions.md)）。v0.15.0 已交付并合入（结论见 [docs/spec.md](docs/spec.md) v0.57、[docs/decisions.md](docs/decisions.md) ADR-0066–0068）；M6 已收口（v0.14.0，[ADR-0065](docs/decisions.md)），插件 API 自 v0.14.0 起冻结（[plugins.md](docs/plugins.md) §11）；版本与分支状态见 [docs/roadmap.md §1.3](docs/roadmap.md)。
- 协作须知：[AGENTS.md](AGENTS.md)

## 是什么

- 一个文件夹就是一座 vault，里面是普通的 `.md` 文件——git 可读、Pandoc 可读、AI 可读、其他编辑器可读。
- 块级引用与嵌入、属性与类型、内建的数据库视图（表 / 看板）、全文检索。
- 长文写作与资料整理共用一套模型：学术文稿、报告、文献库、读书笔记。
- 平台：macOS 与 Windows（版本与验收见 [docs/platforms.md](docs/platforms.md)）。
- 核心零网络，不做同步与协作；未来能力（剪藏、PDF 批注、Git 集成）以插件形式加入。

## 技术

Tauri 2 · Rust 索引器（SQLite / 全文检索）· TypeScript + React + CodeMirror 6 · 导出：Pandoc（docx）/ Typst（PDF，进程内）

## 设计语言「砚」

石墨色的工具外壳 + 纸白的正文页面。发丝线、等宽元信息、朱砂强调；正文 17px / 1.8 行高 / 68ch 栏宽；深浅两套主题是同一套语言的正反两面。

## 开发

前置：macOS 13+、Xcode Command Line Tools、Rust 1.94（`rust-toolchain.toml` 自动固定）、Node 26（`.nvmrc` 自动固定）、pnpm（`packageManager` 自动固定）。

```bash
pnpm install        # 安装前端依赖
cargo test --workspace   # 内核测试 + 生成 TS 绑定（src/ipc/bindings/）
pnpm tauri dev      # 启动应用
```

门禁入口是 `xtask`（`crates/xtask`，取代旧 `scripts/` 门禁；[ADR-0054](docs/decisions.md)）：

```bash
cargo run -p xtask -- gates --tier commit     # 机械检查（脏树可跑）
cargo run -p xtask -- gates --tier behavior   # 编译 / 测试 / 黄金样例对拍
cargo run -p xtask -- gates --tier release    # commit ∪ behavior ∪ 视觉回归（缺省；拒脏树）
```

常用子命令：`version-check` · `boundaries` · `doc-check` · `design-check` · `export-deps` · `perf` · `scale` · `gen-vault` · `verify-merge`。
`scripts/` 下只保留视觉回归（`scripts/visual-regression*.mjs`，唯一非 Rust 工具，不进 CI）。
