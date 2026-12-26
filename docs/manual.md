---
kind: contract
owner: skahanium
review_when: 用户可见能力、安装方式或导出流程变更时
---

# 用户手册

本文回答：怎么安装、怎么打开 vault、怎么写作、怎么用视图、怎么导出、常见问题。
本文不回答：契约条款（见 [spec.md](spec.md)）；平台承诺与验收（见 [platforms.md](platforms.md)）；决策与债项（见 [decisions.md](decisions.md)、[debt.md](debt.md)）。

本手册只写当前已兑现的能力。未兑现或已延后的项，在「常见问题」里写明现状与去处。

## 1. 安装

Iris 目前没有对外发布渠道。发布门槛未立项（[ADR-0053](decisions.md)），安装方式只有本地构建产物与开发模式两种。

### 1.1 运行前提

- macOS 13.0 及以上，arm64（见 [platforms.md](platforms.md) §1）。
- 应用外壳是 Tauri 2，WebView 用系统自带的 WKWebView。

### 1.2 从本地构建安装

```bash
pnpm install
pnpm tauri build
```

`pnpm tauri build` 会先准备导出用的 Pandoc 与字体，再构建前端与应用。首次构建会下载 Pandoc 与 Noto Sans SC、Noto Serif SC 两款字体，并校验完整性；版本以 `export-pins.json` 为准。

产物是 `.dmg`，位置以命令输出为准。打开后把应用拖进「应用程序」。

### 1.3 开发模式

```bash
pnpm tauri dev
```

开发模式需要 Xcode Command Line Tools、Rust、Node 与 pnpm。三者的版本由 `rust-toolchain.toml`、`.nvmrc` 与 `package.json` 的 `packageManager` 固定。

### 1.4 签名与公证

构建产物未签名、未公证。签名与公证属于发布门槛，未立项。

本地构建的应用不带隔离标记，可以直接打开。把 `.dmg` 拷到别的机器或经下载分发后，Gatekeeper 可能拦下。此时在「系统设置 → 隐私与安全性」里放行，或右键应用选「打开」。

### 1.5 随包组件

Pandoc 与两款 Noto 字体随 `.dmg` 一起分发。导出与屏内渲染都用随包字体。分发义务见 [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md)。

## 2. 打开 vault

vault 就是一个普通文件夹。打开文件夹就是打开 vault（见 [spec.md](spec.md) §2.2）。

### 2.1 入口

- 菜单 `文件 > 打开文件夹…`。
- 快捷键 `⌘O`。
- 没有打开 vault 时，空态列出「最近打开」的 vault，点一下回到上次的库。

打开时会建立索引，库越大等得越久。打开期间侧栏显示「正在打开文件夹并建立索引…」。

### 2.2 vault 里有什么

- `*.md`：文档正文，纯文本，git 可读。
- `assets/`：附件。
- `iris.yaml`：类型注册表，纯文本，git 版本化。
- `.iris/`：索引与本地状态（窗口、光标、视图列宽等）。

`.iris/` 只存可再生数据。删掉它，索引会重建，文档一个字节都不变（[spec.md](spec.md) 不变量 I1）。

### 2.3 类型注册表只读

`iris.yaml` 不提供编辑界面，Iris 也不写回它。核心键是 `dialect`、`types` 与 `plugins.enabled`；未知键原样保留。

`iris.yaml` 写坏了，vault 照常打开，按类型写入属性停用并告警。唯一例外是 `plugins.enabled`：它由宿主的管理命令写回。

### 2.4 直接打开 Obsidian vault

Obsidian vault 可以直接打开。`[[wikilink]]` 按原文保存，Iris 不识别也不改写它。口径见 [spec.md](spec.md) §5。
