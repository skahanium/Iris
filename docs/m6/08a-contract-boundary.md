---
kind: transient
owner: skahanium
review_when: M6-8A 收口时（验收通过并写入结论归宿后删除）
---

# M6-8A · 契约与 crate 边界

本文回答：本子阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；契约条款本体（见 [spec.md](../spec.md)、本阶段新建的 `docs/plugins.md`、[architecture.md](../architecture.md)、[decisions.md](../decisions.md)）。

M6-8B / 08C / 08E / 08F / 08G 都写着「契约已在 M6-8A 落定，本阶段不改契约文档」；08D 只补 commands 插件命令分栏的增量，08H 只在 08A 未写全时兜底——**插件系统的全部契约由本子阶段一次落定**，因此条款清单必须穷尽（见 §1.1）。

## 1. 范围

### 1.1 契约（提交 1）

- **新增 `docs/plugins.md`（`kind: contract`）承载插件条款域**——`spec.md` 现 554 行、D4 上限 600，只剩 46 行，装不下一个条款域；且 spec 现有原文被 `syntax/registry.rs` 的 `spec_anchor` 断言引用，不宜为腾行数而删改。每条硬约束配反例（spec §0 / [writing.md](../writing.md) 口径）。条款域：
  - **身份与 manifest**：`plugins/<id>/manifest.json`；`id` 反向域名；`apiVersion` 恒为 1；`entry`；`permissions` 枚举 `fs-read / fs-write / network / ui:slot / editor:decorate / secure-storage`；`commands / renderers / slots / events` 声明；未知字段与未知权限值一律拒绝；**原子准入**（任一错误整插件拒绝）；ID 冲突拒绝加载。**命名空间**：命令 / 字段（`ext.<pluginId>`）/ 视图 / 主题 / 渲染器 / 插槽贡献的 ID 一律带 `<pluginId>.` 前缀；贡献不能自证宿主身份；插件可达性逐条登记且不得为零能力命令（沿用 M6-6 硬约束）。
  - **启用与授权**：`iris.yaml` 的 `plugins.enabled` 可审计；启用 ≠ 授权；授权存**宿主 app data**（不进 vault、不进 `.iris`），键 = vault 身份 + pluginId + 能力；`effective = manifest ∩ grant ∩ enabled`；撤权在下一次网关调用前生效；禁用 / 撤权取消未提交在途；无热重载。
  - **能力网关**：默认拒绝；敏感操作由宿主代理；插件不触文件系统 / 网络 / 密钥库 / Tauri；文件访问一律经宿主代理。`fs-read` 面 = vault 文档、列表、搜索、链接、插件自有数据；`fs-write` 面 = 公共写命令、`ext.<pluginId>` 命名空间、`plugins/<id>/data/`；导出等长任务需读 + 写。network：单一 HTTPS 网关、manifest 域名白名单、重定向逐跳复检、阻断 localhost / 私网 / link-local / DNS rebinding、不走环境代理、大小 / 时间 / 次数上限。secure-storage：OS keychain、按 vault + plugin 隔离、无文件回退；卸载 / 停用某个插件不得清理其他插件的密钥。
  - **数据位置（architecture S6 三处）**：用户数据 = vault 纯文本（`ext.<pluginId>` 或 `plugins/<id>/`）；缓存 = `.iris/plugins/<id>/`（可丢弃可重建）；密钥 = 宿主 secure-storage。**不新增数据位置、不改磁盘契约**；插件数据不进扫描 / 索引 / 搜索 / 链接 / 改链（`plugins/` 须在 vault 扫描跳过集合内）。
  - **命令**：插件命令 ID 必须 `<pluginId>.` 前缀、加载后并入注册表、只返回数据、插件间不可互调；插件只能调用公共命令（公共命令对插件开放但不承诺兼容，ADR-0058 口径）；读走 `fs-read`，写走 `fs-write` 且带 `expectedHash` 与 `Actor::Plugin`；UI 上下文命令仍宿主专属、无 UI 上下文也可用；**长任务对插件开放**（锁外分派 + 超时 + 取消）。
  - **UI**：围栏渲染器按 info string 分派、与内建项走**同一条准入路径**、ID 落 `<pluginId>.`（不带前缀的贡献不进注册表）、未知 info string 退化为代码块、插件不得新增语法；渲染器异步沙箱调用 + 有界声明式树 + 先校验后宿主渲染 + 错误态显式 + 迟到结果丢弃；插槽仅宿主命名（首个 = 状态栏项）、插件只贡献声明式描述、不注入 DOM / CSS、设计 token 注入容器；`editor:decorate` 只限围栏；事件按 manifest 订阅、最小失效载荷、有界邮箱合并 / 丢弃、不阻塞内核。
  - **运行时**：宿主 API 全异步带超时、插件入口不阻塞内核与 UI；每插件一线程一运行时；激活 / 停用；停用撤回贡献并取消在途、不泄漏运行时与线程；不做 Node 兼容 / 原生插件 / 热重载。
  - **安全模式**：启动标志、「下次以安全模式启动」、「立即卸载全部」；零插件可完整运行。
- **spec.md**（**不改版本号**，v0.52 续写）：§3.2 加「插件条款见 plugins.md」指针 + 反例；§2.5 补 `plugins/` 与 `ext.<pluginId>` 的反例；§2.7.2 核对「插件不得新增语法」的反例；行数必须 ≤600。
- **commands.md**：新增「插件命令」小节（命名、能力标注、Actor / `expectedHash`、插件间隔离、长任务开放、与公共 / 内部两栏的关系）；宿主管理面登记进 **「计划中（未注册）」表**，四条**内部命令**（ADR-0058「不做新增公共命令」）、里程碑 M6-8、08B 实现并注册：`app.pluginList`（无参）、`app.pluginSetEnabled`（pluginId, enabled）、`app.pluginGrant`（pluginId, capability）、`app.pluginRevoke`（pluginId, capability）。
  - **门禁约束**：规则 7 只解析第一张命令表（到第一个「说明：」），规则 28a 要求只读 IPC / 测试 IPC 两节与 `main.rs` 的 `generate_handler!` 双向相等，规则 28c / 10 一旦 registry 加命令即触发——所以本阶段**不动第一张表、不动那两节、不动事件表、不动 registry**。
- **architecture.md**：§2 模块表补 `coord` / `run` 两行（修「19 个模块」与 `lib.rs` 实际 21 个的既有漂移）——**`iris-plugin-host` 不进该表**（表注写明它与 `iris-core` 的 `pub mod` 一一对应），改为在 §2 加一段 workspace crate 说明（位置、依赖方向、零网络边界）；§7.1 S4 / S5 / S6 / S8 / S10 / S12 落地口径按 S11 的两分写法（契约已落 / 实现待 M6-8B–08H），并补一句「外壳渲染器准入快照与内核结论同源，外壳不自建快照」（debt C9 尾句）；「接缝的三条硬约束」里长任务段改写为「M6-8D 开放，受超时与取消约束（未兑现）」；§7.2「插件运行时」「内核 async 化」两行**改写不删除**（补充触发改为交付中，08H 收口移出）。
- **decisions.md**：新增一条 ADR（**下一个空闲编号，当前为 0059**；四行单元：决定 / 现行文本 / 重估触发 / 状态；决定不得含省略号）——rquickjs `=0.15.0`（loader、parallel）、每插件一线程一运行时、根 workspace crate `iris-plugin-host`、依赖方向（iris-core ↛ iris-plugin-host；src-tauri → iris-plugin-host 在 08C 落地）、网络客户端只在其能力网关内（**R5 具名豁免口径由本 ADR 记录、08F 落地**）、不做 Node 兼容 / 原生插件 / 热重载 / 市场 / 签名；「现行文本」指向 `plugins.md`、architecture §7.1 / §7.2 与 AGENTS 铁律 2，并引用 ADR-0007（插件 caller / capability 轮廓，「运行时落地时再冻结鉴权」）与 ADR-0058；「重估触发」写可观测条件（08B 冻结鉴权模型时复核；rquickjs 版本或特性名与实际不符）。索引行「编号 0001–0058」同步为「0001–0059」。
  - **C46 余项的归属要在本 ADR 里写明**：M6-8 交付的是**插件宿主侧**的全异步与超时；内核 `Session` 签名 async 化**不在 M6-8 范围**，debt C46 余项保留（否则 architecture §7.2「内核 async 化」行与 C46 无人承接）。
- **spec-history.md**：在 v0.52 行「变更」单元格尾部追加 M6-8 插件条款域摘要（沿用 M6-3 向 v0.51 续写的先例；不新开行、不改日期与版本）。
- **AGENTS.md**：铁律 2 补「网络客户端只允许出现在 `iris-plugin-host` 的能力网关内」；顺手订正两处既有漂移（`iris-xtask` → `xtask`；铁律 11 关于「doc-check 规则 28 断言 v1.0.0 准入」的表述与实现不符）。
- **docs/README.md**：目录表新增 `plugins.md`（contract）行。

### 1.2 crate 骨架（提交 2）

- `crates/iris-plugin-host/`：`name = "iris-plugin-host"`、`version.workspace = true`、`edition.workspace = true`；空 `src/lib.rs`（可只放 `pub const API_VERSION: u32 = 1;`）。
- **不引入任何依赖**：rquickjs 在 08C 落地、网络客户端在 08F 落地；本阶段引入网络客户端会直接撞 R5（**当前 R5 没有豁免机制**，豁免要改 `boundaries.rs`，属 08F）。
- 根 `Cargo.toml` 的 `members` 加 `crates/iris-plugin-host`；`cargo` 更新 `Cargo.lock`（`version-check` 要求每个成员在 lock 里有 0.13.3 条目）。
- 骨架**不得含 `.iris` 字面量**（R9 扫 `crates/**` 的 `.rs`，白名单只有 iris-core 三个文件）；iris-core 与 src-tauri 本阶段都不新增依赖。

### 1.3 08B 回灌的字段级要求（`plugins.md` 必须钉死）

08B 规划时发现下列条目若只写「manifest / 权限清单」这类概括，08B / 08C / 08D 会各自发明，必须在 08A 写死：

- manifest 字段的 **wire 名与类型**（`id` / `apiVersion` / `entry` / `permissions` / `commands` / `renderers` / `slots` / `events`）、未知字段拒绝。
- `permissions` 取值与内核 `Capability` 的 wire 名**逐字一致**（`fs-read` / `fs-write` / `network` / `ui:slot` / `editor:decorate` / `secure-storage`）。
- **pluginId 必须满足命令 ID 前缀规则**（`commands.rs::is_valid_command_id`：首段全小写 + 数字，后续段小写字母开头且仅字母数字；无连字符 / 下划线 / 大写首字母）——registry 断言每条命令 ID 合法，不满足则 08D 无法注册 `<pluginId>.<cmd>`。
- `entry` 约束（相对 `plugins/<id>/`、不逃逸、必须存在、扩展名约定）；声明项的字段、ID 前缀与冲突规则；`events` 只能订阅内核已有事件名。
- **授权存储**：宿主 app data；键 = vault 身份 + pluginId + 能力；**vault 身份的定义**（canonical root 的稳定标识，移动 vault 即失效需重新授权）；原子写；损坏 = 无授权（fail-closed）。
- **spec §2.5 例外**：现文「注册表只读：不提供编辑 UI、不写 `iris.yaml`」必须补例外——**仅 `plugins.enabled` 由宿主管理命令写回**（经单一写入闸门、带 actor 与 `expectedHash`、只替换该键的值 span，其余按原字节保留），其余键仍只读。
- `plugins/` 顶层目录不进扫描 / 索引 / 监听（08B 落最小排除，08E 完成数据面与端到端验证）；`file_list` 是否展示 `plugins/` 由 08E 定。

### 1.4 门禁口径（不改规则）

- R5 的 manifest 扫描已覆盖 `crates/*/Cargo.toml`（新 crate 自动纳入）；R5 源码级扫描只覆盖 iris-core 与 src-tauri，**新 crate 的「源码零网络」在 08F 之前无机械保障**，靠 ADR 口径 + 验收人工核对。
- 「iris-core 不依赖 iris-plugin-host」「iris-core 无 JS 运行时」同样无机械门禁（README §7：内核单向依赖用 architecture §4 条款加一次 grep 人工核对）。
- 不新增 doc-check 规则、boundaries 规则、CI job、xtask 子命令。

## 2. 依赖

- 前置：M6-6、M6-7E（均已完成）。
- 后置：M6-8B。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| plugins.md | 新建（contract） | 插件条款域：manifest / 启用与授权 / 能力网关 / 数据位置 / 命令 / UI / 运行时 / 安全模式；每条配反例 |
| spec.md | §2.5、§2.7.2、§3.2 | 指针 + 反例补全；不改版本号；≤600 行 |
| commands.md | 插件命令小节、计划中表 | 插件命令规则；宿主管理面登记为未注册内部命令；不动第一张表 / 只读 IPC / 事件表 / registry |
| architecture.md | §2、§7.1、§7.2 | 模块表补 `coord` / `run` + workspace crate 说明；S4/S5/S6/S8/S10/S12 落地口径；长任务硬约束改写；两条缺口行改写不删 |
| decisions.md | 新增 ADR（编号 0059）、索引行 | 运行时选型与 crate 边界；索引范围 0001–0059 |
| spec-history.md | v0.52 行 | 续写 M6-8 插件条款域摘要 |
| AGENTS.md | 铁律 2（+ 两处漂移订正） | 网络客户端只允许在 `iris-plugin-host` 的能力网关内 |
| docs/README.md | 目录表 | 新增 `plugins.md` 行 |

## 4. 实施步骤（分提交计划）

1. **契约**：`plugins.md` 新建 + spec 指针与反例 + commands 插件命令小节与计划中表 + architecture §2 / §7.1 / §7.2 + 新 ADR（0059）与索引 + spec-history v0.52 续写 + AGENTS 铁律 2 与漂移订正 + docs/README 目录表。
   - **写 ADR 前先核实选型**：`rquickjs =0.15.0` 是否存在、`loader` / `parallel` 是否为该版本的真实特性名（crates.io 或 `cargo add --dry-run`）；与实际不符就按实际可用版本与特性名落 ADR，并在「决定」里写明核实方式——ADR 是契约，钉错版本会让 08C 无从落地。
2. **crate 骨架 + 收口**：`crates/iris-plugin-host`（无依赖、无 `.iris` 字面量）+ 根 `members` + `Cargo.lock`；同一提交内收口——删除本文件并在提交信息声明归宿、README §3 把 M6-8A 标已完成与实耗提交数、§8 计数回填实测值、docs/README 当前阶段改「下一子阶段 M6-8B」。

上限 2 次提交。

## 5. 验收清单

- `xtask doc-check` 通过（D1 新文档 frontmatter、D2 新 ADR 完整、D3 引用不悬空、D4 `spec.md` 与 `plugins.md` 均 ≤600）；`gates --tier commit` failed=0；`xtask version-check` 通过（含 lock 条目）；`xtask boundaries` 通过（R5 扫到新 manifest、R9 无违规）。
- `cargo clippy --workspace --locked --all-targets -D warnings` 与 `cargo test --workspace --locked` 通过——**commit 层只 clippy `iris-core`**，新 crate 必须显式覆盖（建议收口前再跑一次 `gates --tier behavior`）。
- 人工核对：`cargo tree -p iris-core` 无 rquickjs / 网络客户端；`iris-plugin-host` 不被 iris-core 与 src-tauri 依赖；骨架无 `.iris` 字面量。
- 规则 7 / 10 / 28a / 28b / 28c 不被触发（未改 registry、未加只读 IPC 行、未加事件）。
- spec 版本仍 v0.52（spec 头、docs/README、README 三处指针不变；spec-history 只续写 v0.52 行）。
- 收口：本文件已删除且提交信息声明归宿；README §3 的 M6-8A 行与 §8 计数为实测值。
- 本子阶段不新增常驻断言（M6-8 全程 0 条）。

## 6. 不做

- 不实现运行时；不引入 rquickjs；不引入网络客户端依赖。
- 不新增公共命令；不往 registry 加命令；不加只读 IPC；不加事件。
- 不改 `commands.rs` 的 `plugin_exposure` 与 `every_public_command_is_classified_for_plugins` 断言（08D 拥有）。
- 不关闭 §7.2 的缺口行（08H 收口移出）；不动 spec 版本号。
- 不做官方市场、签名与自动更新、插件 UI 框架、热重载。
- 不新增门禁、CI job、xtask 子命令。

## 7. 已定决策（2026-12-22 确认，按长期主义复核）

- **宿主管理面 = 四条内部命令**：`app.pluginList` / `app.pluginSetEnabled` / `app.pluginGrant` / `app.pluginRevoke`，内部、里程碑 M6-8，登记在计划中表，08B 实现并注册（不走 IPC 形态）。
  - 长期理由：命令层是唯一功能入口（S2），走命令即自动获得 `when` 谓词、参数校验、审计与 `command_list` 可发现性；ADR-0058「不做新增公共命令」把管理面挡在公共面之外，内部命令正好承接。**返回形状由 08B 冻结并 ts-rs 导出，08H 设置页复用同一模型**，避免第二份清单。
- **条款域落点 = 新建 `docs/plugins.md`**（`kind: contract`）；`spec.md` 只加指针与反例，不压缩现有内容。
  - 长期理由：spec 的 600 行上限是硬门禁，且现有原文被 `spec_anchor` 断言引用；插件条款域还会随 08C–08H 增长，独立成篇既不挤压 spec，也给后续条款留出空间。
- **08A 写全，08D / 08H 的契约清单改为「无（08A 已落）」**：已同步改写 `08d-commands-actor.md` 与 `08h-settings-e2e.md` 的契约清单与归宿——08D 不再补 commands 的 Actor / `expectedHash` 口径，08H 不再补安全模式条款（条款在 `plugins.md`）。
  - 长期理由：同一契约只写一处，避免 08D / 08H 与 08A 的措辞漂移；后续若实现阶段发现需补细则，一律回 `plugins.md` 追加，不新开第二处。
- **能力鉴权的长期安全属性**（08B 落地）：`PluginAccess` 只能由内核 `plugin::admit` 现场计算 `manifest ∩ grant ∩ enabled` 产生，公开构造函数收紧为 crate 内可见——能力集合不得由宿主或插件伪造。

## 8. 结论归宿（收口时填写）

- 契约：`docs/plugins.md`（插件条款域）、spec §2.5 / §2.7.2 / §3.2 指针与反例、commands 插件命令小节与计划中表、architecture §2 / §7.1 / §7.2、新 ADR（0059）、spec-history v0.52、AGENTS 铁律 2。
- 债项：无。
- 删除本文件时在提交信息声明上述归宿。
