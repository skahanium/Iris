# Iris

本地优先的纯文本知识工作台。

> Markdown 是数据格式，不是排版系统；文件是唯一真相，数据库是视图。

- 状态：M0–M4 已收口；M5 的 v0.12.0/v0.12.5/v0.12.6 与 M5.5 的 v0.12.7/v0.12.8/v0.12.9/v0.12.10/v0.12.11/v0.12.12/v0.12.13/v0.12.14/v0.12.15/v0.12.16/v0.12.17 已交付，v0.12.18 已完成（分支 `branch-v0.12.18`，未合入、未打 tag），v0.12.19 已完成（分支 `branch-v0.12.19`，未合入、未打 tag；cargo/视觉待基线机），v0.12.20 B7c 进行中（分支 `branch-v0.12.20`），v0.12.1–4 未发布退役；M5.5（收口与硬化，0.12.x 补丁序列）进行中；v1.0.0 未立项（不由 0.x 序列推导，见 [docs/decisions.md](docs/decisions.md) ADR-0053）；spec v0.50。版本与里程碑状态的唯一记载见 [docs/roadmap.md §1.3](docs/roadmap.md)
- 文档入口：[docs/README.md](docs/README.md)
- 当前阶段入口：M5 / M5.5——[docs/m5/README.md](docs/m5/README.md) · [hardening](docs/m5/hardening.md) · [plan](docs/m5/plan.md) · [dogfood](docs/m5/dogfood.md)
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

一条命令跑完全部检查（与 CI 同序）：

```bash
cargo fmt --check \
  && cargo clippy --all-targets -- -D warnings \
  && cargo test --workspace \
  && pnpm install --frozen-lockfile \
  && pnpm typecheck && pnpm lint && pnpm test \
  && bash scripts/check-boundaries.sh --self-test \
  && bash scripts/check-boundaries.sh
```
