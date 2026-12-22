---
kind: transient
owner: skahanium
review_when: M6-8B 收口时（验收通过并写入结论归宿后删除）
---

# M6-8B · manifest、启用与授权

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：条款本体（见 08A 落定的 `docs/plugins.md`）；运行时与沙箱（08C）；命令开放与写入 Actor（08D）；fs / network / secure-storage 网关（08E / 08F）。

本阶段把 08A 落定的插件契约变成**可执行的准入闸门**：manifest 静态校验与原子准入、启用状态、授权存储、`effective = manifest ∩ grant ∩ enabled`、撤权 / 禁用即时生效，以及宿主管理面与外壳准入快照同源。**没有插件运行时**——本阶段交付的是闸门与数据面，不是执行面。

## 1. 范围

### 1.1 内核：manifest 静态校验与原子准入（新模块 `plugin`）

- 新增 `crates/iris-core/src/plugin/`（`manifest.rs` / `grants.rs` / `mod.rs`），在 architecture §2 模块表登记。
- `PluginManifest` 解析 `plugins/<id>/manifest.json`：`id` / `apiVersion` / `entry` / `permissions` / `commands` / `renderers` / `slots` / `events`；**未知字段与未知权限值一律拒绝**（`serde(deny_unknown_fields)`）。
- 静态校验：id 为反向域名且满足命令 ID 前缀规则（见 §7）；`apiVersion` 恒为 1；`entry` 相对 `plugins/<id>/`、不得逃逸、必须存在；`permissions` ⊆ `Capability` 六值；命令 / 渲染器 / 插槽 / 事件 ID 必须落在 `<pluginId>.` 之下。
- **原子准入**：一个插件的任一错误 → 整插件拒绝（不留半加载状态）；跨插件 ID 冲突与宿主内建冲突（命令 / 渲染器 / 插槽 / 事件）→ 拒绝加载。
- 产物：`AdmissionOutcome { admitted: Vec<PluginManifest>, refused: Vec<(pluginId, reason)> }`——只做静态准入，不加载代码。

### 1.2 内核：启用状态与授权存储

- **启用**：`iris.yaml` 的 `plugins.enabled`。**现状是坏的，必须修**（实测，见 §5）：只认内联 flow 列表；缩进 block 序列被**静默忽略**（用户以为启用了，实际全禁用且零告警）；与 `enabled` 同缩进的 block 序列会让**整份注册表 malformed 并清空 `types`**（typed 写入全禁用）。本阶段：两种 block 形态都解析；plugins 块的语法错误只让插件侧 fail-closed + 告警，**不得清空 `types`**；重复项去重；非字符串项告警。
- **授权**：`plugin::grants::GrantStore`，目录由宿主给（**宿主 app data，不进 vault、不进 `.iris`**）；键 = vault 身份 + pluginId + 能力；JSON、原子写（tmp + fsync + rename）；**损坏 / 缺失 = 无授权**（fail-closed + 告警）；跨 vault 隔离。
  - **现状约束（已核）**：内核的 `write_bytes_atomic` 是私有实现且临时文件落在 `<root>/.iris/tmp/`，**不能复用于 app data**；grants 需要自己的原子写（app data 目录内 tmp + fsync + rename），且新模块**不得出现 `.iris` 字面量**（R9 白名单只有 iris-core 三个文件）。
- **effective**：`plugin::admit(vault_root, plugin_id) -> Result<PluginAccess, CoreError>` 每次网关调用现场计算 `manifest ∩ grant ∩ enabled`；`authorize_plugin` 保持「先授权、再 `when`、再副作用」的既有顺序，并**每次重读** grants 与 `iris.yaml`（与现状同口径，保证撤权 / 禁用在下一次调用前生效）。
- **长期安全属性**：`PluginAccess` 的字段保持私有，**`PluginAccess::new` 降为 `pub(crate)`**，唯一公开构造途径是 `plugin::admit`——能力集合不得由宿主或插件直接伪造（现有测试改为走 `admit` 或 crate 内构造）。
- **现状约束（已核）**：
  - `Capability` 只有 `Serialize + TS`、**没有 `Deserialize`** → manifest 的 `permissions` 必须手写 wire 名 → 枚举映射（6 个 wire 名有精确断言），不能靠 serde 反序列化。
  - `authorize_plugin(session, access, desc)` **没有 grants 通道** → 由 `plugin::admit` 现场构造 `PluginAccess`（保留 `iris.yaml` 每次重读），既有顺序不变：`enabled → 可见性 Public → exposure Allowed → 缺能力`。
  - `PluginDenyReason` 只有 4 个变体，**没有「未准入 / manifest 无效」** → 08B 需要可表达的拒绝；新增变体会连带 `model.rs` 绑定、`as_str`、`error.rs`、`ipc.rs` 的 details 映射与断言（词表回灌 08A，见 §7）。
  - **vault 身份**：`VaultSession::root()` 返回原始字符串（未 canonicalize）、`VaultInfo.root` 是 `display()` → grants 的 vault 身份必须自己 canonicalize（参考 `Session::is_same_root`）。

### 1.3 宿主：四条内部管理命令 + 准入快照 IPC

- 实现并注册 08A 已定的四条**内部命令**（里程碑 M6-8）：`app.pluginList`（无参）、`app.pluginSetEnabled`（pluginId, enabled）、`app.pluginGrant`（pluginId, capability）、`app.pluginRevoke`（pluginId, capability）。
- `app.pluginList` 的返回形状由本阶段冻结并 **ts-rs 导出**（id / 是否启用 / manifest 是否有效 / 已授权能力 / 拒绝原因），08H 设置页直接复用，不另立第二份模型。
- `app.pluginSetEnabled` 写 `iris.yaml` 的 `plugins.enabled`：**必须走单一写入闸门**（`Actor::User` + `expectedHash` 前置条件），只替换该键的值 span，其余按原字节保留（注释 / 顺序 / 未知键 / 行尾）。这需要 08A 在 spec §2.5 补例外条款（见 §7）。
  - **现状约束（已核）**：写闸门现有入口 `write::write_doc` 经 `validate_doc_rel` **只接受 `.md`**，`iris.yaml` 写不进去。本阶段需新增**窄口径闸门入口**：只允许 vault 根的 `iris.yaml`（其余非 `.md` 与嵌套路径一律 `INVALID_PATH`），沿用同一套条件写 + `.iris/tmp/` 临时文件 + fsync + rename + `Actor` 审计；不得另起一条绕过闸门的写路径。
- 新增只读 IPC `plugin_admission`：返回内核生成的准入快照（启用列表 + 各插件已授权能力），供外壳围栏加载器使用。

### 1.4 外壳：准入快照与内核同源（debt C9 尾句）

- `src/editor/fenceRenderers.ts` 的 `FencePluginAdmission` 改为 **ts-rs 绑定的 Rust 同源类型**（不再手写 TS 类型）。
- **范围决策**：本阶段只交付**快照源与同源类型**（IPC + 绑定 + 单测），**生产注入留给 08G**——`loadFenceRendererRegistry` 目前没有生产调用方，接进去要改 `longform` / `editorModel` / `ir` 一串文件，超出 08B 的 3 次提交预算，而 08G 本就负责渲染器接入。
- R6 登记：`fenceRenderers.ts` 改 import 绑定类型时，需在 `R6_ALLOW_TYPE` 加一条 `editor->ipc|editor/fenceRenderers.ts|../ipc/bindings/<Type>`（现有 `Capability` / `PluginDenyReason` 两条已登记）；值 import 会撞空的 `R6_ALLOW_VALUE`。新 `#[derive(TS)]` 类型的 `serde` 属性须过 ts-rs 10 字段级白名单。
- 现有 10 条外壳断言必须继续成立（零贡献时仍只准入两个内建项；未启用 / 未授权的贡献不进注册表；不带前缀的 ID 不进注册表）。

### 1.5 最小排除：`plugins/` 不进扫描 / 索引 / 监听

08B 会在 vault 里创建 `plugins/<id>/manifest.json`，而 scan / watcher 目前只跳过 dot 目录与 `node_modules`——不排除就会出现「插件文件进索引、发无意义事件」的破窗。本阶段落**最小排除**（scan + watcher 跳过顶层 `plugins/`）；搜索 / 链接 / 改链的端到端验证与 fs 网关、缓存位置仍归 08E；`file_list` 是否展示 `plugins/` 由 08E 定。

## 2. 依赖

- 前置：M6-8A（契约与 crate 骨架）。
- 后置：M6-8C。

## 3. 契约文档改动清单

原计划写「契约已在 M6-8A 落定，本阶段不改契约文档」——**这条不成立**：新增命令与只读 IPC 按铁律 9 必须先登记，且门禁双向对拍。

| 文档 | 小节 | 改什么 |
|---|---|---|
| commands.md | 命令目录主表 | 四条内部命令从「计划中（未注册）」表升入主表（规则 7 双向对拍：可见性 / 里程碑 / 参数逐字一致） |
| commands.md | 只读 IPC 表 | 新增 `plugin_admission`（规则 28a：与 `main.rs` 的 `generate_handler!` 双向相等） |
| architecture.md | §2 模块表 | 加 `plugin` 模块行；模块计数与 `lib.rs` 的 `pub mod` 保持一致 |
| — | — | 条款本体在 08A 的 `docs/plugins.md`，本阶段不改；**字段级要求回灌 08A，见 §7** |

## 4. 实施步骤（分提交计划）

1. **manifest 与准入**：内核 `plugin` 模块（解析 + 静态校验 + 原子准入 + 冲突拒绝）+ `iris.yaml` 的 `plugins.enabled` 解析修复 + `plugins/` 扫描 / 监听最小排除 + architecture §2 登记。
2. **启用、授权与 effective**：`plugin::grants`（app data、原子写、fail-closed）+ `plugin::admit` 现场计算 effective + `authorize_plugin` 接入 + `PluginAccess::new` 收紧为 `pub(crate)` + 撤权 / 禁用「下一次调用即拒」测试。
3. **宿主管理面与外壳同源 + 收口**：四条内部命令注册与实现（registry + `execute` 臂 + commands.md 主表 + `mock-ipc.mjs` 的 `COMMANDS` 与 `handlers` 同步 + 命令面板归类与精确断言）+ `plugin_admission` IPC 与 ts-rs 类型 + 外壳改用绑定类型（生产注入留 08G）+ 收口（删除本文、README §3 / §8 计数、docs/README 当前阶段）。

上限 3 次提交。

## 5. 验收清单

- **manifest**：未知字段、未知权限值、`apiVersion ≠ 1`、id 非反向域名或不满足命令 ID 前缀规则、`entry` 逃逸 / 缺失、声明 ID 不带前缀 → **整插件拒绝**；跨插件与宿主内建 ID 冲突 → 拒绝加载。
- **`iris.yaml`**（现状实测，必须转为通过）：flow `[com.a.x]` ✔；缩进 block（`enabled:` 换行后缩进 `- com.a.x`）当前**静默得到空列表且零告警**；与 `enabled` 同缩进的 block 当前**使整份注册表 malformed 并清空 `types`**。本阶段后两种 block 都要解析出 enabled，且 plugins 块语法错误**不得清空 `types`**。
- **授权**：grant 不进 vault、不进 `.iris`；缺失 / 损坏 = 无授权；跨 vault 隔离；撤权 / 禁用后**下一次**网关调用即拒；`effective` 三者缺一即拒；能力集合不可由宿主 / 插件伪造（`PluginAccess` 只能由 `admit` 产生）。
- **宿主与外壳**：四条命令可用且越权 / 未知 pluginId / 未知能力被拒；`plugin_admission` 与内核结论一致；外壳 10 条断言仍成立。
- **门禁**：`gates --tier commit` failed=0；`gates --tier behavior` 通过（含 `cargo clippy --workspace`、`cargo test --workspace`、bindings 漂移）；doc-check 规则 7 / 10 / 28a / 28c 双向对拍通过；`xtask boundaries` 通过（R9 不新增 `.iris` 写入面；R6 新增跨层类型 import 需登记）；`pnpm test` 的命令面板归类断言与精确计数通过。
- **门禁顺序**：**behavior 门必须在提交之后跑**——bindings 漂移检查在 `cargo test` 之后，脏树跑会因生成物变更报漂移；commit 层只 clippy `iris-core`，`src-tauri` 的编译错误只有 behavior 层抓得到。
- 不新增常驻断言。

## 6. 不做

- 不做运行时、沙箱、热重载、市场、签名（08C / 不做清单）。
- 不新增公共命令；不开放 UI 上下文命令给插件；不开放长任务给插件（08D）。
- 不实现 fs / network / secure-storage 网关（08E / 08F）。
- **不做「禁用 / 撤权取消未提交在途」的端到端验证**——没有插件运行时就没有在途调用；本阶段只保证「下一次网关调用前生效」并留出失效信号接口，端到端验证落在 08C / 08D。
- 不新增门禁、CI job、xtask 子命令。

## 7. 回灌 08A（`plugins.md` 必须钉死，否则 08B / 08C / 08D 各自发明）

- manifest 位置与文件名 `plugins/<id>/manifest.json`；字段 wire 名与类型（`id` / `apiVersion` / `entry` / `permissions` / `commands` / `renderers` / `slots` / `events`）；未知字段拒绝。
- `permissions` 取值必须与内核 `Capability` 的 wire 名**逐字一致**（`fs-read` / `fs-write` / `network` / `ui:slot` / `editor:decorate` / `secure-storage`）。
- **pluginId 必须满足命令 ID 前缀规则**（`commands.rs::is_valid_command_id`：首段全小写 + 数字，后续段小写字母开头且仅字母数字；无连字符 / 下划线 / 大写首字母）——否则 08D 无法把 `<pluginId>.<cmd>` 注册进 registry（registry 有「每条命令 ID 必须合法」的断言）。
- `entry` 的约束（相对 `plugins/<id>/`、不逃逸、必须存在、扩展名约定）。
- 声明项（commands / renderers / slots / events）的字段、ID 前缀与冲突规则；`events` 只能订阅内核已有事件名。
- **授权存储**：宿主 app data；键 = vault 身份 + pluginId + 能力；**vault 身份的定义**（canonical root 的稳定标识，移动 vault 即失效需重新授权）；文件格式与原子写；损坏 = 无授权。
- **spec §2.5 例外**：现文写「注册表只读：不提供编辑 UI、不写 `iris.yaml`」——必须补例外：**仅 `plugins.enabled` 由宿主管理命令写回**（经单一写入闸门、带 actor 与 `expectedHash`、只替换该键的值 span），其余键仍只读。否则 `app.pluginSetEnabled` 与冻结条款冲突。
- `plugins/` 顶层目录不进扫描 / 索引 / 监听（08B 落最小排除，08E 完成数据面与端到端验证）；`file_list` 是否展示 `plugins/` 由 08E 定。
- **`PluginDenyReason` 词表**：是否新增「未准入 / manifest 无效」变体必须在 08A 定死——它是 IPC 错误 details 的一部分，新增会连带绑定、`as_str`、`error.rs`、`ipc.rs` 映射与断言。
- **命令面板归类**：四条管理命令「不进 ⌘K 面板、入口是设置页」应在 08A 写明，避免 08B / 08H 各自决定。

## 8. 风险与待确认

- **提交上限 3 与负载**：内核两模块 + 解析修复 + 四条命令 + 一个只读 IPC + ts-rs 类型 + 外壳改造。按 §4 分组可行；若溢出，优先把「外壳同源」或「管理命令」拆到 08C / 08H，**不压缩内核校验与授权语义**。
- **`iris.yaml` 写回的最小改动语义**需要黄金用例（保注释 / 保顺序 / CRLF）；现有 `tests/corpus/m1b-properties.json` 不含 plugins 场景（29 例、0 例涉及 plugins），可新增独立语料而不动既有黄金。
- **grants 是 src-tauri 首次写 app data**（现仅 `app_log_dir`）：需要目录创建与原子写工具；Rust 侧 `std::fs` 不需要改 `capabilities/default.json`（R5 只扫 capabilities 的 fs / http 声明）。
- **`iris.yaml` 写回要从零写**：全仓没有任何注册表写回实现（无 `serialize_registry`，`raw_keys` 只在内存）——保注释 / 保顺序 / 保未知键 / 保行尾的 span 替换是全新代码，配黄金用例。
- **写闸门新增入口是本阶段最大的契约风险面**：`iris.yaml` 首次成为可写文件。必须同时满足——只允许根目录 `iris.yaml`、条件写（`expectedHash`）、Actor 审计、失败不留半截（临时文件清理），并配「非 `iris.yaml` 的非 `.md` 路径仍被拒」的负例测试。
- 「在途取消」在本阶段无法验证（见 §6）——若评审要求 08B 就给出可执行形式，需要把失效信号接口的形状写进 08A 条款。

## 9. 结论归宿（收口时填写）

- 契约：commands.md 命令表（四条内部命令）与只读 IPC 表（`plugin_admission`）、architecture §2 模块表（`plugin`）。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
