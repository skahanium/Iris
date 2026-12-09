# S0 · 环境骨架

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 所属：M0 · 依赖：无 · 规模：0.5–1 天 · 状态：**M0 macOS 完成**（2026-11-27；⌘K 7 条命令、CI/边界/构建均实测）
>
> 契约依据：[spec](../spec.md)、[architecture](../architecture.md)、[commands](../commands.md)

## 1. 目标

建立可重复的工程骨架：一条命令启动空壳，一条命令跑完所有检查；命令注册表与 IPC 契约先于任何功能存在。S0 结束时，应用能开窗、⌘K 能列出命令，但还不能读写任何文件。

## 2. 范围

### 做

- git 仓库与忽略规则
- Cargo workspace、Tauri 2、React + TypeScript + Vite、pnpm
- 命令注册表骨架与 `command_execute` 分发
- IPC 类型的唯一来源与前端生成
- 「砚」设计 token 的最小集合
- CI：fmt / clippy / test / typecheck / lint / 边界脚本
- 空壳界面：侧栏 / 内容区 / 状态栏 / ⌘K 面板

### 不做

- 任何 vault 文件系统访问（S1）
- 编辑、保存、索引、搜索、导出
- 设置界面、主题切换、国际化

## 3. 前置条件

- macOS 13+，Xcode Command Line Tools
- Rust 1.94（`rust-toolchain.toml` 固定）
- Node 26 + pnpm 12
- Vite 端口可用

## 4. 施工步骤

### 4.1 仓库与忽略

```
git init
```

`.gitignore`：`node_modules/`、`target/`、`dist/`、`.DS_Store`、`.iris/`、`*.log`。

### 4.2 工作区

- 根 `Cargo.toml`：`[workspace] members = ["crates/iris-core", "src-tauri"]`，`resolver = "2"`。
- `rust-toolchain.toml`：`channel = "1.94.0"`，组件 `rustfmt`、`clippy`。
- `package.json` scripts：`dev`、`build`、`tauri`、`lint`、`typecheck`、`test`。
- 锁定 `@tauri-apps/cli`、`tauri` crate 与全部前端依赖；提交锁文件。

### 4.3 内核骨架

`crates/iris-core/src/`：

- `lib.rs`：导出 `commands`、`error`、`model`。
- `error.rs`：`CoreError`——`NotFound`、`InvalidPath`、`WriteConflict`、`Io`、`Internal`。
- `model.rs`：`Actor`（`Editor / User / Plugin(String)`）、`CommandVisibility`（`Public / Internal`）。
- `commands.rs`：`CommandDescriptor`、`registry()`、`execute(id, params)`。
- S0 方案原规划 3 条（含 `app.openSettings` stub）；实际 M0 收口时注册 7 条，`app.openSettings` 未注册，留到 M2 薄壳。以 [commands.md](../commands.md) 为准。
- 单测：ID 唯一、格式合法、可见性合法。

命令 ID 规则：`^[a-z][a-z0-9]*(\.[a-z][a-zA-Z0-9]*)+$`。

### 4.4 IPC 契约

`src-tauri/src/ipc.rs`：

- 类型：`CommandDescriptor`（在 iris-core 定义并 `derive(TS)`；ipc 层只 re-export，不另写同名字段）、`CommandRequest { id, params }`、`CommandResult`、`IpcError { code, message, details? }`。
- 全部 `#[derive(Serialize, Deserialize, TS)]`，通过 `ts-rs` 导出到 `src/ipc/bindings/`；导出目录以 ts-rs 配置为准，`pnpm typecheck` 前必须存在生成文件。
- 唯一 Tauri 写命令：`command_execute(request) -> Result<CommandResult, IpcError>`。
- 只读接口：`command_list(context) -> CommandDescriptor[]`（直连，不是命令）。
- 可见性：宿主 UI 可列出并执行全部命令；`visibility` 只约束未来的插件通道，S0 仅记录元数据，不做执行拦截。
- 前端 `src/ipc/commands.ts` 是唯一 `invoke` 入口。

错误码：`NOT_IMPLEMENTED`、`INVALID_COMMAND`、`INTERNAL`；`NOT_PUBLIC` 留给未来的插件通道。错误码由 `CoreError` 在 ipc 层统一映射，不在各处手写字符串。

### 4.5 前端空壳

- `src/main.tsx`、`src/App.tsx`。
- 布局：左 260px 侧栏（空树占位）、中内容区（空态）、右可收面板（占位）、底部状态栏。
- `src/design/tokens.css`：墨 / 纸 / 发丝 / 朱砂、字体栈、间距、120–200ms 动效时长；`data-theme="light" | "dark"`。
- `src/shell/CommandPalette.tsx`：⌘K 打开，读取命令列表，上下选择、Enter 执行、Esc 关闭；结果以 toast 呈现。
- 状态栏：版本、命令数、`未打开 vault`。
- `src/shell/keymap.ts`：集中注册快捷键；`event.isComposing` 为真时一律忽略。

### 4.6 CI 与边界

`.github/workflows/ci.yml`（macOS runner）：

1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `pnpm install --frozen-lockfile`
5. `pnpm typecheck && pnpm lint && pnpm test`
6. `bash scripts/check-boundaries.sh`

`scripts/check-boundaries.sh`：

- `src/` 内除 `src/ipc/` 外不得出现 `invoke(`；
- `src/` 内不得导入 `@tauri-apps/plugin-fs`、`@tauri-apps/plugin-http`、`node:*`；
- `src/` 内不得出现 `fetch(`、`XMLHttpRequest`、`WebSocket`；
- 自带 `--self-test`：在临时目录注入违规样例，脚本必须失败。

### 4.7 复现检查

删除 `node_modules` 与 `target` 后，按 README 从零安装并能开窗。

## 5. 接口与数据

```json
{
  "id": "app.openVault",
  "title": "打开文件夹…",
  "description": "选择一个文件夹作为 vault",
  "visibility": "internal",
  "milestone": "M0",
  "shortcut": "Cmd+O"
}
```

`command_execute` 成功返回 `{ "ok": true, "value": null }`；失败返回 `IpcError`。`command_list()` 返回全部描述符（宿主视角）。

## 6. 测试清单

- Rust：注册表唯一性、ID 格式、可见性、未知命令。
- TS：palette 过滤与键盘选择（Vitest + Testing Library）。
- 边界脚本自检。
- 手动：⌘K 列表、Enter 执行 `app.about`、Esc 关闭。

## 7. 验收与演示

**DoD**：

1. `pnpm tauri dev` 开窗；
2. CI 全绿；
3. ⌘K 显示 3 条已注册命令，`app.about` 可执行；
4. 边界脚本能拦截故意违规；
5. 依赖审计无网络库。

**演示**：启动 → ⌘K → 选择「关于」→ toast → Esc。

## 8. 风险与回退

- **Tauri / 模板版本漂移**：只把模板当起步，结构以本方案为准；锁定版本。
- **ts-rs 导出路径错误**：以 `cargo test` 生成后检查文件；路径问题不阻塞 S0，可临时手写类型。
- **macOS WebView 白屏**：先用模板默认页验证环境，再替换布局。

## 9. 交付物

- 仓库骨架与锁文件
- `crates/iris-core`（命令注册表骨架）
- `src-tauri`（IPC 与分发）
- `src/`（空壳 + palette + tokens）
- CI 与边界脚本
