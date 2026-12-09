# S4 · 导航与命令

> **归档说明**：本文件是 M0 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 所属：M0 · 依赖：S3 · 规模：1–2 天 · 状态：**M0 macOS 完成**（2026-11-27；2k ⌘P 26ms、⌘K 7 命令、中文输入法组合态实测通过）
>
> 契约依据：[spec §3.2](../spec.md)、[commands](../commands.md)、[architecture S2/S5/S11](../architecture.md)

## 1. 目标

把一切操作收进命令注册表，并建立两个主入口：⌘P 快速打开、⌘K 命令面板。S4 结束后，界面里不存在"绕开命令的业务逻辑"。

## 2. 范围

### 做

- 命令元数据补全：`when` 条件、参数 schema、可取消性、快捷键
- `doc.openQuickly`、`doc.reload`、`doc.save`、`doc.create`、`app.openVault` 等 M0 命令全部可经面板执行
- ⌘P 模糊文件搜索（基于 S3 索引的文档列表）
- ⌘K 命令面板（过滤、键盘导航、执行）
- 状态栏：vault、文档数、索引、保存状态
- 命令审计：UI 行为不得绕过 `executeCommand`

### 不做

- M1 命令（块、链接、反链、全文检索）
- 命令参数编辑器（M0 只做无参 / 简单参数命令）
- 自定义快捷键、命令别名
- 最近文件持久化（M0 内存内）

## 3. 前置条件

- S3 的 `documents` 索引与 `doc.changed` 事件
- S0 的 `command_execute` 与边界脚本

## 4. 施工步骤

### 4.1 命令元数据补全

`CommandDescriptor` 增加：

```text
when?: "hasVault" | "hasDoc" | "isDirty" | ...   // 简单上下文谓词
params: [{ name, type, required }]               // 仅描述，M0 不生成表单
cancelable: bool
```

规则：

- 未满足 `when` 的命令在面板中隐藏，而不是置灰。
- 执行时后端再校验一次 `when`，返回 `UNAVAILABLE`。
- 内部命令对宿主可见、可执行；可见性只约束未来的插件通道。
- 只注册已实现的命令；commands.md 中的 M1/M2 命令不出现。

M0 注册清单（与 commands.md 对齐）：

`app.openVault`、`app.about`、`doc.create`、`doc.openQuickly`（内部宿主 UI 意图）、`doc.save`、`doc.reload`、`index.rebuild`。`app.openSettings` 的 ID 预留，设置界面实现前不注册；`doc.rename` 属 M1，不注册。

### 4.2 ⌘P 快速打开

数据源：`doc_list()` 返回 `DocMeta[]`（rel_path、title、mtime）。

缓存与刷新：启动后取一次；`doc.changed` 时局部更新或重取（2k 列表重取可接受）。

评分（`src/shell/fuzzy.ts`）：

1. 候选串 = 相对路径去 `.md`；基名单独加权。
2. 查询与候选都做 NFC + 小写。
3. 必须按顺序子序列匹配，否则淘汰。
4. 得分：命中 +2；连续命中 +3；命中基名再 +2；词边界（`/`、`-`、`_`、空格、驼峰）再 +3；匹配跨度内每跳过一个字符 -1；候选越短同分优先。
5. 空查询：按最近打开顺序（内存记录，M0 不持久化）。
6. 渲染前 50 条；高亮命中下标。

性能：2k 文档、每次击键全量评分 < 50ms；超出则加前缀预筛（M0 先测）。⌘P 是 M0 的检索代理；spec §4 的"搜索 <50ms"指 M1 全文检索，S4 只记录 ⌘P 数值。

### 4.3 ⌘K 命令面板

- 输入过滤：命令标题、ID、关键词；子序列匹配（复用小写 NFC 匹配器，不排序）。
- 键盘：↑↓ 选择、Enter 执行、Esc 关闭、Tab 无行为。
- 执行：`executeCommand(id, params)`；显示 toast（成功/失败）。
- 面板打开时暂停编辑器快捷键；组合输入期间及 `compositionend` 后 100ms 宽限内不吃键（`src/shell/ime.ts`）。
- 命令列表来自后端只读接口 `command_list()`，不前端硬编码。S0 已搭好面板骨架；本步只补元数据、`when` 过滤、数据源刷新与执行校验，不重写交互。

### 4.4 状态栏

- 左：vault 名称 + 文档数。
- 中：索引状态（就绪 / n/m / 错误数）。
- 右：当前文档保存状态（已保存 / 保存中 / 冲突 / 未保存）。
- 点击索引状态 → 展开错误列表（M0 只读）。

### 4.5 命令审计

- 边界脚本新增：`src/features/**` 与 `src/shell/**` 中出现 `invoke(` 即失败（仅 `src/ipc/` 允许）。
- 人工检查清单：每个 `onClick` / 快捷键处理器最终调用的是 `executeCommand` 或只读 IPC 包装。
- 结果记录在 S5 的检查表里。

## 5. 接口与数据

- `command_list(context)` → `CommandDescriptor[]`（只读接口，宿主视角；只含可用命令）
- `command.execute(id, params)` → `CommandResult`
- `doc_list()` → `DocMeta[]`
- 错误码：`UNAVAILABLE`、`INVALID_PARAMS`、`INVALID_COMMAND`

## 6. 测试清单

前端（Vitest）：

1. 模糊评分：前缀、子序列、基名优先、连续加分、无匹配。
2. 2k 路径评分耗时断言（宽松阈值，如 < 50ms）。
3. 面板键盘导航与过滤。
4. `when` 隐藏逻辑。

Rust：

1. `command_list` 只返回 `when` 可用的命令；内部命令对宿主可见。
2. 执行未满足 `when` 的命令返回 `UNAVAILABLE`。

手动：

- 2k 文档 vault：⌘P 输入三字符内出现目标；输入中文片段可命中。
- ⌘K 执行打开 vault、新建、保存、重载。
- 输入法组合态按 ⌘K / 方向键不误触。

## 7. 验收与演示

**DoD**：

1. 2k 文档下 ⌘P 首次结果 < 50ms（记录数值）；
2. ⌘K 列出全部已实现命令，执行路径统一；
3. 审计通过：`src/` 中除 `src/ipc/` 无 `invoke(`，无功能绕过命令；
4. 输入法组合态不触发快捷键。

**演示**：⌘P → 输入"分类"（2k fixture 的目录片段）→ Enter 打开 → ⌘K → 执行"新建文档" → 保存 → 状态栏显示已保存。

## 8. 风险与回退

- **评分性能**：2k 内应无问题；超出先加前缀过滤，再考虑内核侧检索。
- **焦点与输入法**：面板打开时统一 `isComposing` 守卫；S5 用中文输入法实测。
- **命令表膨胀**：只注册已实现命令；M1 命令在实现时再登记，避免"看起来有但点了报错"。

## 9. 交付物

- `src/shell/{CommandPalette,QuickOpen,StatusBar}.tsx`
- `src/shell/fuzzy.ts` 与测试
- 命令元数据扩展与 `UNAVAILABLE` 校验
- 审计脚本更新与检查记录
