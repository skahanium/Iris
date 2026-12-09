# S1 · 打开与树

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 所属：M0 · 依赖：S0 · 规模：1–2 天 · 状态：**M0 macOS 完成**（2026-11-27；2k vault、中文/emoji、树与只读打开实测）
>
> 契约依据：[spec §2.2 / §2.9](../spec.md)、[commands](../commands.md)

## 1. 目标

打开一个普通文件夹作为 vault：扫描 `.md`、渲染文件树、点击查看内容。此步只读，不写任何文件；写入闸门在 S2 才出现。

## 2. 范围

### 做

- vault 打开与扫描（过滤、排序、冲突检测）
- 文件树（展开 / 折叠 / 选中）
- 只读打开文档（CodeMirror 6，只读）
- 空态与错误态
- 状态栏显示 vault 名称与文档数

### 不做

- 编辑、保存、新建、删除
- 索引与 SQLite（S3）
- 搜索、块、反链、属性
- 隐藏文件展示、附件预览

## 3. 前置条件

- S0 的 IPC、命令注册表、边界脚本可用
- `tauri-plugin-dialog` 已接入，capabilities 含目录选择权限

## 4. 施工步骤

### 4.1 内核：路径与扫描

新增：

- `path.rs`：`normalize_nfc`、`validate_rel_path`（拒绝绝对路径、`..` 逃逸、非法字符、保留名）、`is_md`。
- `vault.rs`：`open_vault(root)`、`scan_vault(root)`、`read_doc(root, rel_path)`。
- 依赖：`walkdir`、`unicode-normalization`、`blake3`（读取时算 hash，S2 复用）。

扫描规则：

- 只收 `.md`（小写扩展名；`.markdown` 留到后续）。
- 跳过 `.iris/`、`.git/`、所有以 `.` 开头的目录、`node_modules/`。
- 不跟随符号链接；符号链接指向 vault 外时跳过并记录警告。
- 路径 IO 使用原始字符串（可能为 NFD）；显示与冲突检测使用 NFC。
- 排序：按 NFC 后的相对路径做 Unicode 码点排序（本地化排序后置）。

`VaultInfo`：

```text
root: String
name: String
docs: DocMeta[]        // rel_path（原始）, title（NFC）, size, mtime_ms
warnings: ScanWarning[] // duplicate_nfc | case_conflict | invalid_name | non_utf8_path | unreadable | symlink_outside
```

`DocContent`：

```text
rel_path, text, hash, mtime_ms, original_line_ending
```

读取时：去除 UTF-8 BOM；`CRLF → LF`；记录原始行尾。非 UTF-8 文件返回 `UNSUPPORTED_ENCODING`，不影响其他文档。

### 4.2 内核：命令与 IPC

- 命令 `app.openVault { path }` → `VaultInfo`（内部，与 commands.md 一致；宿主 UI 可执行）。
- 只读接口直连：`vault_open(path)`、`doc_read(rel_path)`；不强制走命令层。
- 错误码：`VAULT_NOT_FOUND`、`NOT_A_DIRECTORY`、`PERMISSION_DENIED`、`INVALID_PATH`、`DOC_NOT_FOUND`、`UNSUPPORTED_ENCODING`。

### 4.3 外壳：打开流程

1. ⌘O 或侧栏按钮 → `open({ directory: true })`。
2. 选择结果调用 `app.openVault`。
3. 成功后：树渲染、状态栏更新、最近一次 vault 路径仅存内存（持久化留到后续）。
4. 失败：toast + 保留当前 vault。

### 4.4 外壳：文件树

- 扁平 `docs[]` 在 UI 侧按 `/` 分组为树；文件夹默认展开一级。
- 每项显示标题（去扩展名）与相对路径 tooltip。
- 选中态、键盘上下移动、Enter 打开。
- 空 vault：显示「这个文件夹里没有 Markdown 文档」。
- 扫描警告：树顶部一条可展开提示，列出 NFC/大小写冲突。
- 树规模 2k 文档时不卡顿；超过 500 项时再引入虚拟列表（M0 不强制）。

### 4.5 外壳：只读文档视图

- CodeMirror 6：`EditorState.readOnly.of(true)`，`markdown()` 语言，基础 prose 主题（用「砚」token）。
- 不做标记显隐、不做块徽记（S2 / M1）。
- 文档头部显示相对路径与「只读」标识。
- 切换文档时重建 EditorState；不保留滚动位置（M0）。

## 5. 接口与数据

- `app.openVault { path }` → `VaultInfo`
- `vault_open(path)` → `VaultInfo`（可省略，`app.openVault` 即可）
- `doc_read(rel_path)` → `DocContent`
- 事件：本步无。

## 6. 测试清单

Rust（临时目录 fixtures）：

1. 嵌套目录扫描、非 `.md` 忽略、`.iris`/`.git` 跳过。
2. 空目录、非目录路径、无权限目录。
3. NFC/NFD 同名冲突检测；大小写冲突检测；非法名（Windows 保留名 / 非法字符）报告。
4. `..` 逃逸与绝对路径拒绝。
5. 非 UTF-8 文件返回错误但不影响其他文件。
6. BOM 与 CRLF 归一化。
7. 2k 文件扫描 < 500ms（本机基准记录）。

前端：

- 树分组与展开/折叠（Vitest）。
- 错误态与空态渲染。

手动：

- 打开一个真实 vault（≥100 文件），点击 5 篇不同目录的文档。
- 打开一个非 vault 文件路径，提示正确。

## 7. 验收与演示

**DoD**：

1. 100 篇真实 vault 打开成功，树正确分组；
2. 点击任意文档，内容正确，中文与代码块显示正常；
3. 非目录 / 空目录 / 无权限均有明确提示；
4. 扫描 2k 文件 < 500ms，记录数值；
5. 全程无写入（`find vault -newer marker` 为空）。

**演示**：启动 → ⌘O 选文件夹 → 树出现 → 打开一篇 → 切换一篇 → 关闭重开（不保存最近 vault，M0 可接受）。

## 8. 风险与回退

- **NFD 路径**：IO 用原始路径、显示用 NFC；若出现打开失败，回退为只显示原始路径并标注。
- **符号链接循环**：一律不跟随，直接规避。
- **大树卡顿**：M0 接受 2k 内；超出则加虚拟列表（不改变契约）。
- **对话框权限**：capabilities 缺失会导致选择器静默失败；S1 结束时用 `pnpm tauri dev` 实测一次。

## 9. 交付物

- `crates/iris-core/src/{path,vault}.rs`
- `src-tauri` 的 open/read IPC
- `src/shell/FileTree.tsx`、`src/editor/ReadOnlyDoc.tsx`
- fixtures 与测试
- 2k 扫描耗时记录（写入 S5 报告前的临时记录）
