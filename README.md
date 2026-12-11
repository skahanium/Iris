# Iris

本地优先的纯文本知识工作台。

> Markdown 是数据格式，不是排版系统；文件是唯一真相，数据库是视图。

- 状态：**M1a、M1b、M2、M3（macOS）技术验收通过**（v0.2.0–v0.2.6 / v0.3.0–v0.3.1 / v0.4.0–v0.4.2 / v0.5.0，v0.5.1 为 M3 收口补丁、v0.5.2 为收口补丁二）；M3b（v0.6.0–v0.6.2）已合入 `main` 并打 tag；M3c（v0.7.0–v0.7.4 已合入并打 tag）；M3d（v0.8.0–v0.8.1 已合入并打 tag）；M3e（v0.9.0 设计兑现，已合入并打 tag）；补丁 v0.9.1 已合入并打 tag；M3f（v0.10.0–v0.10.2）已合入并打 tag；**M4（v0.11.0–v0.11.3 已合入、未打 tag；v0.11.4–v0.11.6 已合入并打 tag；v0.11.7–v0.11.12 已合入、未打 tag；v0.11.13 / v0.11.14 / v0.11.15 / v0.11.16 已合入并打 tag）**；spec v0.48
- 文档入口：[docs/README.md](docs/README.md)
- M0 施工方案：[docs/m0/README.md](docs/m0/README.md)
- M1a 收口入口：[docs/m1a/README.md](docs/m1a/README.md)（施工记录已归档）
- M2 入口：[docs/m2/README.md](docs/m2/README.md)（分步计划 [plan](docs/m2/plan.md)、验收 [acceptance](docs/m2/acceptance.md)）
- 当前阶段入口：**M3（长文与导出，v0.5.0）已收口**——[docs/m3/README.md](docs/m3/README.md)、分步计划 [docs/m3/plan.md](docs/m3/plan.md)、验收 [acceptance](docs/m3/acceptance.md)、结果 [results](docs/m3/results.md)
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

前置：macOS 13+、Xcode Command Line Tools、Rust 1.94（`rust-toolchain.toml` 自动固定）、Node 26、pnpm ≥11。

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
