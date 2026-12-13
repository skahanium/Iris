# 技术架构

> 本文回答"如何拼装、为何这样选"。产品为什么见 [vision.md](vision.md)，契约见 [spec.md](spec.md)，节奏见 [roadmap.md](roadmap.md)。

## 1. 总览

一句话：**一个无头文本内核 + 一个可选外壳。内核管真相与结构，外壳管呈现与输入。**

目标平台与验收：见 [platforms.md](platforms.md)（macOS 为 v1 门槛，Windows 为 v1.1 门槛；Linux/UOS 不作承诺）。外壳固定 Tauri 2，Electron 仅后备。

```
┌─────────────────────── 外壳（Tauri WebView，TS/React） ───────────────────────┐
│  文件树 / 大纲 / 反链        编辑器 CM6（所见即所得）        数据库视图 / 属性面板   │
└───────────────────────────────▲──────────────────────────────────────────────┘
                  IPC：命令（请求/响应，类型化）+ 事件（索引变更推送）
┌───────────────────────────────▼──────────────────────────────────────────────┐
│                          文本内核（Rust，无头）                                │
│  fs 监听/原子写 → parser → identity → index(SQLite) → resolver/query/search   │
│                                                      └→ export（docx: Pandoc / PDF: Typst）│
└───────────────────────────────▲──────────────────────────────────────────────┘
┌───────────────────────────────▼──────────────────────────────────────────────┐
│ 真相层：vault/*.md + assets/ + iris.yaml      （索引是缓存，不是数据）          │
└──────────────────────────────────────────────────────────────────────────────┘
```

进程边界：

- **Rust 进程**（Tauri main）：文件监听、解析、索引、查询、导出、写入。所有写操作经过它。
- **WebView**：只持有界面状态与编辑器缓冲；通过 IPC 读写。
- **Pandoc**：外部进程，docx 导出与 PDF 的 Markdown→Typst 转换时调用；**Typst**：内核内嵌，只负责 PDF 编译。

## 2. 基础核心：文本内核

**内核是什么**：从"一个文件夹"推导出"可查询的结构"的全部逻辑——与界面无关，可无头运行。

**核心模块**：

| 模块 | 职责 | 不做什么 |
|---|---|---|
| `path` | 路径身份唯一底层：NFC 键/磁盘原形、符号链接拒绝、`mtime` | 不解析内容、不写文件 |
| `write` | 文档写入闸门、原子替换、重命名路径操作、mode/ACL/xattr 元数据 | 不扫描、不建索引 |
| `vault` | 扫描、文件清单、外部修改检测 | 不解析内容、不清理临时文件 |
| `watcher` | 文件监听、批次分类、事件发射、全量对账触发 | 不做语义决策、不写文件 |
| `index` | SQLite schema、增量更新、全量重建、视图行集装配 | 不做语义决策、不清理临时文件 |
| `session` | 打开/关闭 vault、写入协调、命令分发、临时文件清理 | 不做 UI |
| `parser` | Markdown → 块树（类型、位置、方言扩展）、块地址与 ID 落点 | 不读文件系统 |
| `syntax` | 语法注册表（构造 × 三形态 × 写盘 × 语料）与语法模型（构造 span / 掩码 / 诊断）；内核与编辑器共用的唯一识别口径来源 | 不做文件 IO、不写盘、不呈现 |
| `resolver` | 链接 → 目标、反链、悬空判定 | 不执行查询 |
| `rename` | 改链规划：名称/目录校验、destination path span 替换、move 出链重定基 | 不读写文件、不查索引 |
| `properties` | frontmatter 严格子集解析/单键安全写回、类型注册表、八类值校验 | 不写文件、不建索引 |
| `view` | 视图笔记解析、DSL 解析与三值求值、排序、投影 | 不关心布局、不读文件系统 |
| `view_state` | `.iris/view_state.json` 本地布局状态读写与清洗 | 不写 vault、不进真相层 |
| `search` | 全文索引与排序 | 不做语义/向量检索 |
| `export` | 导出管线（M3 S2）：嵌入展开/过滤器（编号同源写入、锚点、callout/题注/mermaid 映射）、Pandoc 编排（docx/Typst 源）、Typst 进程内 PDF | 不做 UI、不做 mermaid 渲染（外壳供 SVG）、不写 vault |
| `model` | 跨模块共享的轻量数据形态 | 不含业务逻辑 |
| `error` | `CoreError` 与错误码唯一来源（`code()`） | 不含业务逻辑 |
| `event` | 内核事件定义、事件汇、`SelfWriteLog` 自写登记 | 不含业务逻辑 |
| `commands` | 命令注册表、`when` 校验、命令分发 | 不含业务逻辑 |

> 表与 `crates/iris-core/src/lib.rs` 的 `pub mod` 清单一一对应（19 个模块，M3 S2 增 `export`，v0.12.0 增 `syntax`）。历史表中的 `identity` / `query` 两个模块名**在代码中不存在**：块身份逻辑落在 `parser`（地址/ID 落点）与 `index`（唯一性），DSL 落在 `view`。v0.4.1 修订本表以消除「按表找模块」的误导；`export` 为 M3 S2 新增（此前注记的「导出管线尚未实现」已兑现）。

**文件系统职责**：`path` 是身份与路径安全的单一入口；`write` 只接受文档路径并负责元数据，不负责扫描；`vault` / `index` 只读文件系统，不调用写入层，也不清理临时文件。`.iris/` 临时文件的清理只在 `Session::open_vault_impl` 触发一次，且清理对象必须可丢弃。

**为什么内核必须是核心**：

1. **可测试**：不启动界面即可验证解析、身份、索引、查询。
2. **可替换**：外壳（Tauri/React/CM6）可以整体换掉，内核不动。
3. **可复用**：未来的移动端、CLI、插件运行时都只依赖内核。
4. **决策可逆**：选型错了，换外层比换数据模型便宜得多。

**内核不变量**：见 [spec.md](spec.md) §1（I1–I14）。内核每次**行为层**（`gates.sh --tier behavior`）都跑完整语料回归——提交层只跑机械检查（铁律 10；本句与铁律 10 的口径冲突由 [ADR-0032](decisions.md) 裁定）。

## 3. 外壳

- **UI 结构**：shell（树、面板、⌘K、状态栏）/ editor（CM6 + 装饰层 + 组件）/ views（表格、看板）/ properties（属性编辑）。
- **共享组件层（v0.6.0 新增，`src/shell/components/`）**：只收编**已有多处使用**的抽象，不做「第二套设计系统」——组件只收编 token 与语义，不新增视觉语言。
  - 当前唯一候选是 `<Button>`：实测 **80 个 `<button>` 实例**、**30 个（文件, class）按钮样式组合 / 27 个去重 class 名**，其中 **16 个实例连 `className` 都没有**（靠 `.actions button` 之类父选择器）。组件须提供 `variant`（primary / secondary / danger / ghost）/ `size` / `icon`，样式走 CSS Modules + 「砚」token。
  - **准入判据**（§6 复杂度预算第 6 条「每个抽象至少两处使用才允许引入」）：`<Tooltip>` 全仓**零**使用点 → 不引入；`<Menu>` 只有 **2 个文件**用 `role="menu"`、键盘支持成熟度差异大 → 留 M4。
  - **边界**：CM6 装饰层内的按钮类（`.cm-fn-marker` / `.cm-fn-end-num` / `.cm-crossref`）**不在组件层范围**——它们由装饰层自己管，热区规则仍按 [ADR-0023](decisions.md) 的「已知图标按钮清单」判。
- **状态**：界面状态用轻量 store；文档状态只在 CM6 内；不复制第二份文档真相。
- **CM6 装饰层**（工作量集中地）：
  - 标记显隐：按语法节点计算 decoration range，光标进入时展开。
  - 块徽记：行尾 ID 渲染为 widget，禁止光标进入。
  - 组件：表格、公式、mermaid、图片、callout 以 widget 替换区间；视口外不渲染。
  - 链接：显示层剥离路径；悬停卡由内核查询提供。
- mermaid：本地打包，编辑器与导出共用同一渲染器；导出时由外壳渲染 SVG 交给内核。
- **设计 token**：「砚」的色、字、间距全部走 CSS 变量；组件只消费 token。

## 4. 关键数据流

打开 vault：

```mermaid
sequenceDiagram
  participant W as 外壳
  participant K as 内核
  participant F as vault
  W->>K: openVault(path)
  K->>F: 清理 .iris 可丢弃临时文件（一次）
  K->>F: 扫描 *.md 与 iris.yaml（不跟随符号链接）
  K->>K: 解析 → 块/链接/属性 → 建索引
  K-->>W: 进度事件
  K-->>W: ready + 文档树
  W->>K: queryTree / recent
  K-->>W: 数据
```

创建块引用（冻结 ID）：

```mermaid
sequenceDiagram
  participant E as 编辑器
  participant K as 内核
  participant F as 目标文件
  E->>K: 请求冻结目标块
  K->>F: 原子写入 ^id
  K->>K: 索引更新（块 + 链接）
  K-->>E: 返回 id 与快照
  E->>E: 插入标准链接
  E->>K: commitDoc（当前文档）
  K->>F: 原子写入当前文档
  K-->>E: 事件：反链更新
```

编辑保存、重命名改链、视图查询同构：**外壳发起意图 → 内核执行并落盘 → 事件回传刷新**。外壳永不直接写文件。

## 5. 技术选型与取舍

| 层 | 选择 | 主要备选 | 决定性理由 | 接受的代价 | 重估触发 |
|---|---|---|---|---|---|
| 应用外壳 | Tauri 2 | Electron、原生 | 体积 ~10MB、Rust 内核同进程、权限模型 | WebView 跨平台差异、Tauri 生态较新 | 某目标平台被系统 WebView 阻塞 |
| 前端 | React 19 + Vite | Solid、Svelte | 生态、AI 生成与审查可靠性、长期可维护 | 包体、重渲染（CM6 为命令式，影响有限） | 面板出现不可控重渲染 |
| 编辑器 | CodeMirror 6 | ProseMirror、Lexical、自研 | 文本保真、装饰系统、大文档性能、源码模式天然 | WYSIWYM 与表格组件需自研 | 无（架构级依赖） |
| 内核语言 | Rust | TypeScript(Node) | 后台监听/解析不阻塞 UI、单二进制、SQLite/FTS 原生 | 双语言、一致性风险 | 内核复杂度失控时先砍功能，不换语言 |
| Markdown 解析 | comrak | pulldown-cmark、markdown-it | GFM 完整、扩展成熟、位置信息齐全 | 性能略逊 pulldown（可接受） | 大库解析成为瓶颈 |
| 存储 | SQLite (rusqlite) | sled、redb、JSON | 查询能力、FTS5、成熟稳定、单文件 | schema 演化（索引可丢弃，直接重建） | 不适用 |
| 全文检索 | FTS5 trigram | Tantivy + jieba | 零依赖、中文可查、实现简单 | 排序朴素、索引偏大 | 满意度不足或 50ms 预算被破 |
| 元数据 | YAML frontmatter | TOML、JSON | Obsidian 生态互操作、人类可读 | 规范歧义与类型陷阱（严格子集 + 类型注册表） | 不适用 |
| 数学 | KaTeX | MathJax | 同步渲染、足够覆盖 | 少数宏不支持 | 真实文档出现不支持语法 |
| 图表 | Mermaid | 自研、嵌入图片 | 生态与熟悉度 | 包体与渲染成本（懒加载 + 导出预渲染） | 渲染影响编辑性能 |
| 导出 · docx | Pandoc（锁定版本） | 自研 OOXML | Office 交付的事实标准；转换开销可接受 | 外部二进制、模板漂移 | 模板漂移影响保真 |
| 导出 · PDF | Typst（进程内 crate） | LaTeX/TeX Live、自研排版 | 无 TeX 依赖；PDF 编译进程内；CJK 原生；单遍交叉引用 | 0.x 版本需锁定、Markdown→Typst 仍依赖 Pandoc、标点挤压边缘缺口 | Typst 1.0 或破坏性升级 |
| 样式 | 设计 token + CSS Modules | Tailwind | 定制设计不被类名绑架 | 开发速度略慢 | 开发速度成为瓶颈 |
| 状态 | 轻量 store | Redux、XState | 规模匹配、足够 | 需要自律约定 | 状态耦合失控 |

### 5.1 关键选型深潜

**外壳：Tauri vs Electron。** Electron 成熟、WebView 一致，但常驻内存与包体是本地优先产品不该背的成本；Tauri 用系统 WebView，体积极小，且 Rust 内核天然同进程，省掉 Node 子进程的 IPC 与生命周期管理。代价是 macOS WKWebView 与 Windows WebView2 的渲染差异，以及 Tauri 生态年轻。缓解：样式只用稳定 CSS 能力、CI 在目标平台跑 UI 冒烟测试；若某平台被 WebView 阻塞，外壳可退化迁回 Electron——因为内核无头，迁移成本可控。这正是内核/外壳分离的价值。

**编辑器：CM6 vs ProseMirror。** ProseMirror 的真相是文档树（schema 驱动），适合块级富文本与协作；但 Iris 的真相是 Markdown 文本，需要源码模式、精确的字符位置，以及"文件里写的就是你看到的"。用 ProseMirror 就意味着一套 Markdown 保真层持续与 schema 对抗。CM6 以文本为真相、以装饰为呈现，正好匹配；代价是所见即所得、表格、徽记全部自研，这是本项目最大的工作量，也是最大的差异化空间。Lexical 的生态与成熟度尚不足以承担这种核心依赖。

**索引器：Rust vs TypeScript。** TS 索引器（Node 子进程或 Web Worker）可以让全项目单语言，但文件监听、解析、SQLite、全文索引在后台的稳定性与性能不如 Rust，且生命周期更复杂。Rust 的代价是双语言与解析器一致性风险。缓解：语义只在内核定义一次，外壳只消费 IPC 结果；Rust 解析器与编辑器共享一致性语料（`tests/corpus/`：同一份 Markdown，两种实现，同一份期望 JSON）；IPC 契约只有一个文件。

**PDF：Typst vs LaTeX。** 原方案是 Pandoc + LaTeX，覆盖面最广，但 TeX 分发数百 MB、离线安装与版本检测都难；确认完全不需要 `.tex` 源文件与期刊模板后，LaTeX 的唯一优势消失。Typst 0.15 提供页底脚注、图表交叉引用、表格合并、CJK 断行与 PDF/A，且能以 Rust crate 嵌入内核、在进程内完成 PDF 编译（Markdown→Typst 仍由随包 Pandoc 转换）——依赖从"外部 TeX 工具链"降为"一个锁版本的库 + 随包 Pandoc"。代价是 0.x 版本与 CJK 边缘缺口；用锁定版本 + 黄金样例 + 模板兜底控制。

## 6. 复杂度预算（单人可维护）

1. 内核模块数以 `crates/iris-core/src/lib.rs` 的 `pub mod` 清单为准，当前 19 个；新增模块须先在 §2 表登记并说明为何不能并入既有模块（历史条款「≤ 10」在写下时即已被违反，v0.4.1 改为可执行判据：新增模块必须登记 + 给出不可合并的理由）。
2. 不引入 DI 框架、事件框架、状态框架带来的大抽象。
3. 派生数据只做"重建"，不做迁移。
4. 两种语言之间只有一个契约（IPC schema）。
5. 新功能先以内核能力 + 命令存在，UI 只是命令的排列。
6. 每个抽象至少两处使用才允许引入。
7. 依赖最小化：能不引就不引；引入即锁定版本。

### 6.1 并发原语豁免（v0.11.10）

第 6 条「每个抽象至少两处使用才允许引入」与第 2 条「不引入大抽象」**不适用于并发原语**
（线程池 / 读写锁 / 分批事务）。理由：

- 它们**替换的是一把全局锁，不是增加一层抽象**。v0.11.9 之前 25 处 `session.lock()`、
  28 个 command 全串行；并发原语把这个「一把锁」拆成「锁内只取 handle、重活放锁外」，
  是减法。
- spec §4.1 的 20k 规模预算（2 万篇 / 500MB）**要求**并发：单线程建索引实测 99.35s
  （v0.11.7 基线），v0.11.8 的索引调优降到 72.39s。按第 6 条字面判据，线程池会因
  「只有一处使用」被拒——那会让克制原则挡住性能工作，与 §6「单人可维护」的初衷相反。
  **注意**：并行 parse 把 v0.11.10 带到 51.3s，而本条原写的「压到 20–30s」经实测**不成立**——
  剩余成本是 FTS5 trigram 逐块插入（20k 语料约 2.18 亿条 posting），与 parse 无关：
  带 FTS 49.8s / 去 FTS 17.0s / 末尾 `VALUES('rebuild')` 批量构建 28.7s，即**下限 ≈45.7s**。
  并发的正当性来自「去掉单线程这一段」，不是来自一个达不到的目标。
- 第 7 条「依赖最小化」仍然生效：`rayon` 是唯一新增依赖，版本锁定，且**不是插件能力**
  （S12「零插件可完整运行」不受影响）。

**判据**：引入并发原语须在 §6 记一行说明它替换了什么锁；不得用它包装已经够用的同步代码。

## 7. 插件接缝与预留缺口

**设计原则**：缺口不是待办，而是"现在不做、但今天的选择不能堵死"的位置。插件体系的成本不在运行时，在边界：运行时可后补，边界被绕过则要重写。因此：**立边界，不建运行时。**

### 7.1 现在必须立的十二条规矩

| # | 规矩 | 为什么现在 | 现在的最小成本 |
|---|---|---|---|
| S1 | 单一写入闸门：只有内核写文件；写入携带 `actor`（editor / user / plugin:<id>）与 `expectedHash` 前置条件 | 插件写入可审计、可冲突检测；否则插件要么绕开闸门，要么闸门重做 | 写 API 两个字段 |
| S2 | 命令是唯一功能入口：功能与写操作走命令，只读查询不受限；稳定 ID、参数 schema、可用条件、异步可取消 | 插件未来只是"再注册一些命令"；否则每个按钮都是硬编码 handler | 命令注册表（M0 本来就要） |
| S3 | 事件 = 失效信号，查询 = 真相：事件不保证顺序、不重放、不携带完整数据 | 插件 API 不会长成脆弱的"事件即数据流"；索引重建与事件丢失不破坏正确性 | 事件载荷最小化 + 一条文档规则 |
| S4 | 权限清单默认拒绝：`fs-read / fs-write / network(域名白名单) / ui:slot / editor:decorate / secure-storage`；敏感操作由宿主代理 | 后加权限无需改调用点；否则 API 已泄漏 ambient authority | 命令表标注敏感级别；SDK 只暴露代理函数 |
| S5 | 公共 API 与内部 API 分层：SDK 是唯一可导入面；公共 API 从第一天 semver，`apiVersion` 进 manifest | 防止插件依赖内部细节，锁死重构自由 | 一个常量 + 命令表两栏 |
| S6 | 数据位置只有两处：用户数据 = vault 纯文本（`ext.<pluginId>` 命名空间或 `plugins/<id>/` 文件）；缓存 = `.iris/plugins/<id>/`；密钥只走宿主 secure-storage | 保持 I1/I2；不出现"不可重建的 `.iris` 数据"或 vault 外的暗数据 | 命名规范（无代码） |
| S7 | 插件不定义新语法，只注册围栏渲染器（按 info string，未知围栏退化为代码块） | 新语法属于核心方言三形态；保住 vault 可移植性（Obsidian 语法插件的前车之鉴） | 一个渲染器注册表（自 v0.49 起实现，`iris` / `mermaid` 为首批注册项，见 spec §2.7.2） |
| S8 | UI 只提供命名插槽，不注入 DOM：侧栏分区、状态栏、面板、编辑器覆盖层；插件只贡献声明式描述，设计 token 注入容器 | 现在不插槽化，以后每个硬编码布局都要拆 | slot 名称 + 容器抽象 |
| S9 | 编辑器对外发布视图模型（块 ID/类型/范围、选区、活动文档），而非 CM6 内部对象 | 解耦编辑器；装饰与跳转不依赖实现 | 块视图模型（索引本来就要） |
| S10 | 插件身份与命名空间：`pluginId` 反向域名；命令 / 字段 / 视图 / 主题 ID 一律带前缀；manifest 声明 `apiVersion`；冲突拒绝加载 | 冲突处理、迁移、启用记录全靠它；后补必撞名 | 命名规范 + 校验 |
| S11 | 宿主 API 全异步、带超时、可取消；长任务不得阻塞内核与 UI | 同步 API 将来无法在沙箱里限流，且会卡死界面 | API 风格从第一天定死 |
| S12 | 零插件可完整运行；插件启用在 `iris.yaml` 可审计；提供"安全模式"（禁用全部插件启动） | 插件永远是可选的；故障时用户能自救 | 启停状态落在 vault 配置 |

**S11 尚未落地（v0.11.13 订正）**：本表 S11 的「现在的最小成本」一栏写「API 风格从第一天定死」，
但**内核 API 至今是全同步的**——`Session` 47 个 `pub fn`、0 个 `async fn`。v0.11.9 的锁分层
（`read_parts` / `long_op_parts` / 18 个锁外自由函数 / `index.rebuild` 与 `index.verify` 走
`LONG_OPS` 旁路）是**朝 S11 走的前置，不是 S11 本身**：它让只读路径与长任务不再阻塞 UI，但
没有异步 API、没有超时、没有取消点。`commands.rs` 的 `cancelable` 字段因此继续**不承诺**
不存在的取消点。真正的异步 API + 超时 + 取消需单独评估，不在本轮序列内。

**现在明确不做**：插件运行时与沙箱、官方市场、签名与自动更新、插件 UI 框架、热重载。触发条件见 §7.2。

**防线靠工具，不靠自觉**：CI 中加依赖规则——UI 层禁止导入文件系统/网络模块；功能代码不得直接调用 IPC，只能经命令注册表；编辑区不得缓存第二份文档真相。违反即构建失败。这些断言由 `scripts/check-boundaries.sh` 机械执行：R1 IPC 入口、R2/R3 禁用 API、R4 平台 API 入口白名单、R5 内核零网络、R6 跨层 import 登记（只加断言不拆，debt C4）、**R7 语法识别入口白名单**（v0.49 / spec §2.7.2 I11：生产代码里 `gfmParser.parse(` / `syntaxTree(` / `ensureSyntaxTree(` 只允许登记文件；白名单按**相对路径**匹配且只能取自冻结集合——只减不增，扩项必须停线并登记 debt，v0.12.1 迁移完成后为空；测试文件豁免）。

### 7.2 缺口表

| 缺口 | 今天的预留 | 补充触发 | 方向 | 规模 |
|---|---|---|---|---|
| 插件运行时 | 命令注册表 + 事件总线 + 权限清单（`fs-read / fs-write / network`） | 出现第三个真实插件需求 | JS 沙箱 + 能力网关，插件只写文件 | L |
| 同步 | 文件层保持普通、ID 内嵌在文本 | 多设备需求出现 | 先 Syncthing/Git 指南，再评估 CRDT | L–XL |
| 移动端 | 内核无头、格式简单 | 需要随手捕获 | 轻壳：阅读 + 捕获，编辑降级 | L |
| 剪藏 / PDF 批注 | 插件写文件通道 | 用户 1 提出 | 插件 + 标注文件格式 | M |
| 多文件项目 | 单文件模型 | 论文超 5 万字 | include 方言扩展（新增三形态） | M |
| 公式属性 / rollup | DSL 子句可扩展 | 视图需求增长 | 表达式树 | M |
| 图谱 | 链接表已存在 | 社区要求（低优先） | 只读视图 | S |
| 导入器 | Obsidian 直接可读 | 迁移用户增多 | Obsidian / Evernote 批量转换（wikilink、附件） | S–M |
| 主题与字体包 | token 体系 | 社区出现 | 主题包格式 | S |
| AI | 零网络内核 + 插件权限 | v2 方向评审 | 本地模型或用户自带 key 的插件 | M |
| 版本历史 | 文件可用 git | 用户需要 | Git 插件或快照 | M |
| 多窗口 / 多 vault | vault 抽象干净 | 需求出现 | 窗口管理 | S |
| i18n / 无障碍 | 文案集中、语义化组件 | 开源用户增多 | 抽取字符串、键盘全覆盖 | S–M |
| 写入协调（单写者 / 原子交换） | 单进程 `Session` 互斥 + `expectedHash` + 提交前复检 | 插件写入、多窗口/多 vault、共享 vault 或真实竞态报告 | 单实例锁 → 跨进程 advisory lock / 平台原子交换；**不把文档真相迁入数据库** | M–L |
| 持久化审计 | `Actor::label` + `tracing` 的 write 事件（stderr） | 需要事后追查或插件 actor 归因 | 滚动 JSONL 到 app 日志目录（非 vault），保留期可配；后续升级为结构化 AuditEvent | S–M |
| 编辑器 ↔ 内核块边界对拍（铁律 6 缺口） | 共享 R1 事务语料 `tests/corpus/block-id-transactions.json` 已含 trailer 类用例（v0.4.1 起 35 例，M3 S1 补至 39 例两侧全绿） | **已完成**（v0.11.4） | `scanBlocks()` 用 Lezer `prevSibling` + 与 `parser.rs:544-593` 同构的四条判据（前一块是 trailer 块且尚无 block_id / 行首无缩进 / 块间只有空白 / 整段 `^id`）跳过 trailer 段落，覆盖 Code·Math·Table·Html·Footnote 五类；语料新增 `trailer_paragraph_removed` 字段，两侧各断言一次。**v0.11.2 的实现用扁平 `prevSiblingName` 跟踪「DFS 先序上一个进入的节点」，5 类里只有 HTML 会触发，却已记为已完成** | — |
| `dialect` 只读模式（spec §2.7 已知偏差） | **M3 S1 关闭，自检修复二轮补 fail-closed**：`dialect` 键存在但无法解析为整数时按未知方言只读 + 告警（`tests/dialect_readonly.rs` 7 例） | — | — | 已关闭 |
| frontmatter `note_ref` 随 rename 改链（spec §2.4 契约缺口） | **M3 S1 已关闭**：`rename.rs` 改写 `note_ref`/`note_refs`（canonical 化失败时退化为逐项定点替换）+ 反链三处取数；自检修复补「候选无法改写时显式记 failed」 | 悬空 note_ref 的展示出口 | `links_for_source` 并入 note_ref 出链并按目标存在性置 `Dangling` | S |
| BOM 保留策略（spec §3.1 未定） | 读取时剥离 BOM，写回不恢复 | 出现带 BOM 的 vault（Windows 记事本 / Excel 导出） | `DocContent` 增 `had_bom`，写回时前置；spec §3.1 明确「保留」或「首次保存提示剥离」 | S |
| 落盘保证（macOS `fsync` ≠ `F_FULLFSYNC`） | `sync_all` + 父目录 `sync_all`；`kill -9` 无半截文件已验证 | 断电级数据安全诉求 | `cfg(target_os="macos")` 下用 `fcntl(fd, F_FULLFSYNC)`；watcher 的 `with_follow_symlinks(false)` 在 macOS 后端不生效，需在 `process_batch` 的 `symlink_metadata` 分支补测试 | S–M |
| 跨进程写锁 | 单进程 `Session` 互斥 + `expectedHash` + 提交前复检 | 多窗口 / 多 vault / 共享 vault 出现真实竞态 | 单实例锁 → 跨进程 advisory lock（不迁数据库真相） | M–L |
| 大库渲染（FileTree / 表格无虚拟化） | 20k 文件下每次光标移动 O(n) 重建树 | M4 性能发布门 | 虚拟化 + `entries` 身份稳定化（`useMemo`）；**FileTree 已完成**（v0.11.2：per-row 引导线 + 窗口化 + scrollIntoView），**表格已完成**（v0.11.3：`<tbody>` spacer `<tr>` 窗口化），**BoardPane 已完成**（v0.11.3：`content-visibility: auto` 浏览器原生虚拟化） | — |
| 前端每击键多次全文档解析 | `blockIds.ts` 每次 docChanged 都 `parser.parse(全文)` | 3 万字文档的 16ms 帧预算 | **未完成（v0.11.7 订正：此前记为「已完成」与代码不符）**。实际落地：`blockIds.ts:283` 与 `linkDisplay.ts:180` **各**调一次 `gfmParser.parse(全文)`（Lezer 零增量复用），每击键共 2 次全量解析；`blockIds.ts:331` 的 2-entry `scanCache` 只在同一击键内去重**同文本**的重复解析（3 次 → ~1 次），不使任何一处变成增量；`linkDisplay.ts:180` 从未被该缓存覆盖。另有 9 处 `doc.toString()` 全文档物化（`blockIds.ts:864/865/937`、`linkDisplay.ts:179`、`dialectField.ts:16`、`longformDecor.ts:186`、`longformViews.ts:641`、`tableViews.ts:465`、`DocEditor.tsx:559`）与 8 个装饰 `StateField` 全量重建 `DecorationSet`。`blockIds.ts:979-981` 的注释自陈 v0.11.4 删掉了 `syntaxTree(tr.startState) !== syntaxTree(tr.state)` 条件，正因为「本层走的是 `gfmParser.parse(全文)`」。v0.11.1 的 `syntaxNames` 改增量树、v0.11.2 的 `buildDecorations` 增量树、v0.11.4 的 C22 trailer 判定都真实落地了，但**不覆盖本行描述的缺口**。修法：`scanBlocks` / `linkDisplay.build` 换成 `ensureSyntaxTree(state, doc.length, 50) ?? syntaxTree(state)`（`markdownParser.ts:1-17` 已保证 `gfmParser` 与编辑器状态树同语法，增量树是原位替换）；`markerHide.ts:407` 已有树身份重收集模式可复用 | M |
| ⌘P 在 20k 候选下的 fuzzy 耗时 | 每次调用 `new Intl.Segmenter`（实测 20k 约 200ms/击键） | 大库 dogfood | 模块级 Segmenter + 防抖 + 候选截断 | S–M |
| 导出管线（铁律 8 零基础设施） | **M3 S2 已落地**：pin 文件 + 黄金样例三件套 + `accept-m3-export.sh`；自检修复补 bundle 随包、vault 边界、图片预物化与告警即失败；**S7 收口**：黄金对拍已入 CI/nightly（`ci.yml` / `nightly.yml`；v0.9.1 起 CI 侧按变更集路由，仅当触及行为层契约时执行，见 [ADR-0032](decisions.md)），S7 补「表题注 + HTML 合并表」与真实报告 DoD 回归 | 依赖升级 / 模板漂移 | 升级必须重跑三件套（README 流程） | 已关闭 |
| 表格单元格内公式 | 编辑器表格组件按纯文本显示 `$…$` 源码（S5 明确「不做公式单元格」）；导出映射正确 | 真实写作需要表内公式渲染 | 单元格 Markdown 子集（需三形态）——已入 spec §2.7.1（v0.43），v0.7.1 收口实现（子集外构造原文 + 提示、公式按语法树判定） | M |
| mermaid 深色主题导出 | 导出 SVG 使用当前应用主题；浅色 PDF 下的深色主题对比度未验证 | M4 深色收口 | 导出固定浅色主题或按目标纸张重映射 token | S |
| 视图行集静态导出 | `iris` 块导出为代码块 + 说明文字（spec §2.8 / ADR-0018） | 用户要「把视图当表格交出去」 | 导出时按 `view_query` 渲染静态表 | M |
| 图片宽度 / 对齐控制 | Markdown 无标准写法，导出按原尺寸 | 真实排版需求出现（dogfood P-01 邻近） | 扩展属性块（需三形态） | S–M |
| 无头 / CLI 导出 | v1 仅应用内导出（R9：mermaid 依赖 WebView） | 需要脚本化批量导出 | 自带 mermaid 渲染器或预渲染通道 | M |
| 两侧镜像未覆盖边界（M3 自检二轮后残余） | 语料 **94 例**双侧对拍；HTML 块（类型 1–7）/ 多反引号行内代码 / 引用块内列表续行 / 图片 src 括号 / 引用块内 Setext / BOM 契约均已收口。**仍未对齐**：跨行代码片段（TS 按行掩码，会多识别）、图片 title 内的 `)`、脚注定义标记后的 HTML 块、引用深度变深时类型 7 的段落判定 | 上述边界在真实文档里出现编号漂移 | 段落感知的文档级掩码 + destination 扫描器重写（风险高于收益，先观察） | S–M |
| 长文装饰层区间重扫（R4 趋势） | 区间识别缓存进 StateField，仅 doc 变更重算；但 doc 变更仍是全文档重扫 | 公式内编辑口径 widget 开销 16.7%（超 R4 的 10% 回归线；硬门槛 50ms 仍 PASS，实测 p95 21ms）——**v0.11.7 订正：该 PASS 是在旧夹具（1 个文件 / 24k 字符 / 零公式零表格）上得到的，与预算口径「3 万字、含公式表格」不符**；新夹具见 `scripts/gen-vault.mjs` | 3 万字以上文档的公式内编辑成为瓶颈 | 按 `tr.changes` 做区间增量重算（只重扫受影响行区间）；M3c 标记显隐层不得破此约束 | M |
| note_ref 状态变更通知 | **自检修复二轮已关闭**：`index_file` / `remove_file` 显式补集 note_ref 来源与目标文档并入 `links.changed`（`note_ref_links.rs` 8 例） | — | — | 已关闭 |
| PDF 标题页与文档元数据 | **自检修复二轮已关闭**：PDF 标题块 + `#set document(title/author/date)`；docx 侧 `authors`→`author` 对齐 Pandoc 的 Title/Author 段 | 需要更完整的封面（机构/摘要页） | 模板扩封面样式 | S |
| release 长文输入延迟待补测 | M3 的长文延迟证据是 **debug** 口径（`longform-input-latency-s7.txt` 自述「与 spec §4.1 的 release 口径存在偏差，数字仅作对照」），却仍记 `hard_gate_50ms=PASS` | **v0.11.7 已打通 release 口径**：`src-tauri/Cargo.toml` 加 `perf-probe` 特性，`ipc.rs::test_hook_enabled` 改为 `(cfg!(debug_assertions) \|\| cfg!(feature = "perf-probe")) && env`——默认 release 仍零钩子，`scripts/perf-gui.sh` 以 `IRIS_PERF_PROFILE=release` 走该特性；`scripts/perf-release-blackbox.sh` 已从 `scripts/archive/` 移回（零钩子 release 的外部 AX/CGEvent 交叉验证） | 补 release 实测后重判 | S |
| PDF 中 mermaid 标签字号偏小 | 导出侧把 foreignObject 改写为 `text/tspan`（`sanitizeMermaidSvgForExport`，硬编码 `font = 13`），字号随整图缩放 | 真实报告里图内文字偏小 | 字号改走 token / 按图宽换算 | S |
| 页边注长内容越出槽宽 | 页边注固定 116px 宽（屏 9），长脚注 / 长 URL 不换行会溢出；`isNarrow()` 只看窗口 ≤880px，**不检查编辑器右侧是否还有 116px 空间** | 窄窗口 + 侧栏打开时页边注被裁 | 加「槽宽不足 → 退化为文末注」判据（`s4-longform-render.md:82` 曾声称已做，实际未实现） | S |
| pypdf CJK / Noto VF BaseFont | 黄金样例的 PDF 文本层抽取依赖 pypdf 版本（ci.yml 固定 7.2.0）；CJK 与可变字体的 BaseFont 抽取口径未冻结 | 升级 pypdf 后 `.txt` 基线漂移 | 冻结抽取口径或改用 PDF-vs-PDF 对拍（已改）+ 记录版本 | S |
| 协作 | **明确不做** | 永不（除非另立产品） | 需重审数据模型 | XL |

> “事务型存储”在本项目中只允许指**写入协调或恢复日志**（且必须可丢弃）；把文档正文迁入数据库会违反公理 2 与 spec I1–I3，已由 [decisions.md](decisions.md) ADR-0003 排除。

## 8. 质量、构建与分发

- **测试**：
  - 内核：语料 golden tests（输入 → 期望块/链接/属性 JSON）、索引重建一致性、kill -9 写入恢复、property-based 的文件事件乱序。
  - 外壳：Playwright 冒烟（打开/编辑/保存/引用/视图）+ 关键界面截图基线。
  - 导出：固定文档 → docx/pdf 快照对比（人工抽检 + 文本层 diff）。
- **性能**：`benches/` 固定脚本；每次发布记录全部预算数值；回归 >10% 阻断。
- **构建**：GitHub Actions；**当前只有 `macos-latest`（arm64）单矩阵**（`ci.yml` / `nightly.yml`），windows-latest x64 矩阵随 v1.1 真机验收加入；Linux 不承诺。
- **门禁输出**：门禁原始输出必须落盘为证据文件（`docs/<阶段>/evidence/<版本>/gates.txt`），验收档案只引用该文件，不手抄数字（v0.4.0 的 fmt/clippy 记录与实测不符即由此产生）。
- **签名**：macOS 签名与公证；Windows 暂不签名，安装说明标注 SmartScreen 提示。
- **更新**：无自动更新（离线原则）；手动下载覆盖。
- **依赖**：Pandoc 随包分发；Pandoc 与 Typst crate 均锁定版本；字体随包（思源子集，OFL）；供应链最小化。

## 9. 风险登记

| 编号 | 风险 | 影响 | 缓解 |
|---|---|---|---|
| R1 | 块拆分/合并的编辑器仲裁不成立 | 数据模型返工 | **已验证关闭（2026-11-28，S0）**：块级 Lezer 仲裁 + 共享语料通过；回退预案保留但不再启用 |
| R2 | Rust 解析器与 CM6 语义漂移 | 索引与显示不一致 | 共享语料 + 单一语义定义 |
| R3 | 表格组件 HTML 往返手感差 | 长文场景受损 | M3 单独排期；保底方案：只读渲染 + 源码编辑 |
| R4 | 大量 widget 拖垮大文档性能 | 违反预算 | 视口渲染 + widget 惰性实例化 |
| R5 | Pandoc 模板漂移与 Typst 0.x 升级 | 导出保真回退 | 锁定版本 + 黄金样例（docx / typst 源 / PDF）；升级需回归 |
| R6 | 学术功能黑洞（引用管理、PDF、多文件） | 范围失控 | 全部列入 §7 缺口表，v1 不做 |
| R7 | 单人维护倦怠 | 项目停摆 | 复杂度预算 + AI 协作 + 里程碑即发布 |
| R8 | 跨平台 WebView 差异 | 体验不一致 | 平台优先序 + 截图基线 |
| R9 | 导出依赖 WebView 渲染 mermaid | 无头导出受限 | v1 仅应用内导出；未来 headless 需自带渲染器 |
