---
kind: contract
owner: skahanium
review_when: 模块边界、管线或选型变更时
---

# 技术架构

本文回答：模块如何拼装、管线怎么走、为何这样选、哪些缺口留到现在。
本文不回答：产品为什么（见 [vision.md](vision.md)）；契约条款（见 [spec.md](spec.md)）；节奏（见 [roadmap.md](roadmap.md)）。

## 1. 总览

一句话：**一个无头文本内核 + 一个可选外壳。内核管真相与结构，外壳管呈现与输入。**

目标平台与验收：见 [platforms.md](platforms.md)（macOS 与 Windows 均为一级平台，发布门槛未立项——见 ADR-0053；Linux/UOS 不作承诺）。外壳固定 Tauri 2，Electron 仅后备。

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
| `coord` | 会话锁与索引句柄的协调（v0.13.0 / M6-2）：锁内只取 handle，重活放锁外 | 不含业务逻辑、不持锁跨函数 |
| `run` | 长任务运行控制（M6-7）：取消 / 超时 / 成功的单写状态机与取消令牌 | 不序列化令牌、不从命令参数构造令牌 |
| `plugin` | 插件 manifest 静态校验、原子准入与授权计算（M6-8B）；文件网关 `plugin::gateway`（fs / ext / data / cache，M6-8E）；渲染器 / 插槽声明进准入快照（M6-8G） | 不加载插件代码、不执行插件、不注册任何贡献；网关只做宿主代理的文件 IO，不成长任务 |

> 表与 `crates/iris-core/src/lib.rs` 的 `pub mod` 清单一一对应（22 个模块）。

**workspace crate**：除 `iris-core` 外还有 `xtask`（门禁与工具）与 `iris-app`（`src-tauri`，宿主）。插件宿主是独立 crate **`iris-plugin-host`**（M6-8A 建骨架，M6-8C 落地运行时，M6-8F 落地网络网关 `net` 模块，M6-8G 落地声明式树校验器 `render_tree` 与事件邮箱）：`iris-core` **不依赖它**、保持零网络与零 JS 运行时；`src-tauri` 对它的依赖在运行时落地时引入；网络客户端依赖只允许出现在它的能力网关内（[ADR-0059](decisions.md)，豁免清单见 [ADR-0062](decisions.md)）；secure-storage 网关（OS keychain + 键名索引）在宿主 `src-tauri` 侧。它**不在上表**——上表只对应 `iris-core` 的 `pub mod`。

**文件系统职责**：`path` 是身份与路径安全的单一入口；`write` 只接受文档路径并负责元数据，不负责扫描；`vault` / `index` 只读文件系统，不调用写入层，也不清理临时文件。`.iris/` 临时文件的清理只在 `Session::open_vault_impl` 触发一次，且清理对象必须可丢弃。

**为什么内核必须是核心**：

1. **可测试**：不启动界面即可验证解析、身份、索引、查询。
2. **可替换**：外壳（Tauri/React/CM6）可以整体换掉，内核不动。
3. **可复用**：未来的移动端、CLI、插件运行时都只依赖内核。
4. **决策可逆**：选型错了，换外层比换数据模型便宜得多。

**内核不变量**：见 [spec.md](spec.md) §1（I1–I14）。内核每次**行为层**（`cargo run -p xtask -- gates --tier behavior`）都跑完整语料回归——提交层只跑机械检查（铁律 10）。

## 3. 外壳

- **UI 结构**：shell（树、面板、⌘K、状态栏）/ editor（CM6 + 装饰层 + 组件）/ views（表格、看板）/ properties（属性编辑）。
- **共享组件层（`src/shell/components/`）**：只收编**已有多处使用**的抽象（§6 第 6 条），不做「第二套设计系统」。`<Button>` 提供 `variant`（primary / secondary / danger / ghost）/ `size` / `icon`，样式走 CSS Modules + 「砚」token。**边界**：CM6 装饰层内的按钮类（`.cm-fn-marker` / `.cm-fn-end-num` / `.cm-crossref`）不在组件层范围——热区规则按 [ADR-0023](decisions.md) 的「已知图标按钮清单」判。
- **状态**：界面状态用轻量 store；文档状态只在 CM6 内；不复制第二份文档真相。
- **外壳模块边界**：editor 内按职责三分——**识别**（把原文解析为方言/IR 模型，不依赖 CM6）、**装饰**（CM6 装饰与 widget）、**组件**（表格、公式、mermaid、图片等可替换视图）；同层按内聚拆文件，既有入口文件保留为门面 re-export，对外导出路径不变。跨层（editor / shell / ipc）的**值**依赖不直接 import：纯函数下沉 `src/shared/`，其余由 `App.tsx` 在根组件注入；类型依赖仍走 R6 类型登记。
- **CM6 装饰层**（工作量集中地）：
  - 标记显隐：按语法节点计算 decoration range，光标进入时展开。
  - 块徽记：行尾 ID 渲染为 widget，禁止光标进入。
  - 组件：表格、公式、mermaid、图片、callout 以 widget 替换区间；视口外不渲染。
  - 链接：显示层剥离路径；悬停卡由内核查询提供。
- mermaid：本地打包，编辑器与导出共用同一渲染器；导出时由外壳渲染 SVG 交给内核。
- 渲染 / GPU 边界（[ADR-0050](decisions.md)）：WebView 合成器已自动 GPU 化；本阶段只做测量与合成层卫生（`contain`/`content-visibility` 精准使用、去 layout/paint 过渡、页边注布局抖动），不做 WebGL/WebGPU 编辑器、不做 `backdrop-filter`/全局 `will-change`/着色器动效；WebGL2/WebGPU 仅在未来的图谱/大图/PDF 预览业务立项时按特性检测 + 回退评估。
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

四条管线各有唯一入口与显式阶段：**读**（打开 → 扫描 → 解析 → 建索引）、**写**（意图 → 写入闸门 → 原子落盘 → 索引更新）、**渲染**（外壳消费 IR，不解析原文）、**导出**（过滤器消费内核 IR）。解析的唯一编排入口是 `syntax::build::parse_document`，依赖方向单向：parser → properties → syntax::build。一次 open、save、export 对同一文档解析原文不超过 1 次（spec §4.1）。

锁边界：**两把锁**——Session 锁只保护会话状态，取到 handle / 快照即释放；索引锁只保护 `Indexer`。领域函数不持锁、签名不出现锁类型；锁内只取 handle，重活放锁外（[ADR-0049](decisions.md)）。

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

**PDF：Typst vs LaTeX。** 原方案是 Pandoc + LaTeX，覆盖面最广，但 TeX 分发数百 MB、离线安装与版本检测都难；确认完全不需要 `.tex` 源文件与期刊模板后，LaTeX 的唯一优势消失。Typst 0.15 提供页底脚注、图表交叉引用、表格合并、CJK 断行与 PDF/A，且能以 Rust crate 嵌入内核、在进程内完成 PDF 编译（Markdown→Typst 仍由随包 Pandoc 转换）——依赖从"外部 TeX 工具链"降为"一个锁版本的库 + 随包 Pandoc"。代价是 0.x 版本与 CJK 边缘缺口；用锁定版本 + 黄金样例 + 模板兜底控制。结论：Typst 是唯一 PDF 后端，docx 仍走 Pandoc，**不提供 LaTeX / TeX 导出**。

**全文检索：FTS5 trigram vs Tantivy + jieba。** 全文索引**按块一行**（块文本与原文同源），文档标题走 `documents.title` 单独匹配、不重复入 FTS；frontmatter 与 Markdown 语法标记不入索引，代码内容入索引；标题命中的 `address` 为 `null`。短查询（1–2 个 Unicode 标量）走 `LIKE` 回退并标 `short_query`：2k 笔记 vault <100ms 是硬门槛，20k 只记录不判缺陷（[spec.md](spec.md) §4.1）。索引是可丢弃的派生表——损坏或换形态就删库重建，重建不写任何文件。

## 6. 复杂度预算（单人可维护）

1. 内核模块数以 `crates/iris-core/src/lib.rs` 的 `pub mod` 清单为准，当前 22 个；新增模块须先在 §2 表登记并说明为何不能并入既有模块（新增模块必须先在 §2 表登记 + 给出不可合并的理由）。
2. 不引入 DI 框架、事件框架、状态框架带来的大抽象。
3. 派生数据只做"重建"，不做迁移。
4. 两种语言之间只有一个契约（IPC schema）。
5. 新功能先以内核能力 + 命令存在，UI 只是命令的排列。
6. 每个抽象至少两处使用才允许引入。
7. 依赖最小化：能不引就不引；引入即锁定版本。

### 6.1 并发原语豁免

第 6 条「每个抽象至少两处使用才允许引入」与第 2 条「不引入大抽象」**不适用于并发原语**
（线程池 / 读写锁 / 分批事务）。理由：

- 它们**替换的是一把全局锁，不是增加一层抽象**（锁内只取 handle、重活放锁外），是减法。
- spec §4.1 的 20k 规模预算**要求**并发；`rayon` 是唯一新增依赖，版本锁定，且**不是插件能力**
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
| S5 | 公共 API 与内部 API 分层：**SDK 是唯一宿主面**（全局 `iris` 对象 + entry 导出；插件只允许目录内相对 import）；自 v0.14.0 起插件 API 面按 semver（[plugins.md](plugins.md) §11 冻结清单）；`apiVersion` 进 manifest | 防止插件依赖内部细节，锁死重构自由 | 已冻结（M6-11 / v0.14.0）：冻结清单、`apiVersion` 语义、semver 起点 |
| S6 | 数据位置只有两处：用户数据 = vault 纯文本（`ext.<pluginId>` 命名空间或 `plugins/<id>/` 文件）；缓存 = `.iris/plugins/<id>/`；密钥只走宿主 secure-storage | 保持 I1/I2；不出现"不可重建的 `.iris` 数据"或 vault 外的暗数据 | 命名规范（无代码） |
| S7 | 插件不定义新语法，只注册围栏渲染器（按 info string，未知围栏退化为代码块） | 新语法属于核心方言三形态；保住 vault 可移植性（Obsidian 语法插件的前车之鉴） | 一个渲染器注册表（自 v0.49 起实现，`iris` / `mermaid` 为首批注册项，见 spec §2.7.2） |
| S8 | UI 只提供命名插槽，不注入 DOM：侧栏分区、状态栏、面板、编辑器覆盖层；插件只贡献声明式描述，设计 token 注入容器 | 现在不插槽化，以后每个硬编码布局都要拆 | slot 名称 + 容器抽象 |
| S9 | 编辑器对外发布视图模型（块 ID/类型/范围、选区、活动文档），而非 CM6 内部对象 | 解耦编辑器；装饰与跳转不依赖实现 | 块视图模型（索引本来就要） |
| S10 | 插件身份与命名空间：`pluginId` 反向域名；命令 / 字段 / 视图 / 主题 ID 一律带前缀；manifest 声明 `apiVersion`；冲突拒绝加载 | 冲突处理、迁移、启用记录全靠它；后补必撞名 | 命名规范 + 校验 |
| S11 | 宿主 API 全异步、带超时、可取消；长任务不得阻塞内核与 UI | 同步 API 将来无法在沙箱里限流，且会卡死界面 | 长任务的超时 / 取消 / runId 已落地（v0.13.3 M6-7）；插件宿主侧的异步与超时已落地（M6-8C）；内核签名仍同步，async 化不在 M6-8 范围（[debt.md](debt.md) C46） |
| S12 | 零插件可完整运行；插件启用在 `iris.yaml` 可审计；提供"安全模式"（禁用全部插件启动） | 插件永远是可选的；故障时用户能自救 | 启停状态落在 vault 配置 |

**M6-6 兑现状态**：S1、S2、S10、S12 的接缝已形成最小闭环。宿主持有插件身份、能力授权与启用状态；插件命令和渲染器贡献默认拒绝，所需能力必须是宿主已授权能力的子集，启用不等于授权。写入者由宿主准入身份产生，不能由请求参数指定；宿主仍可执行全部命令，内建渲染器不依赖插件。

接缝的三条硬约束：插件可达性逐条登记且不得为零能力命令；插件渲染器 ID 必须落在 `<pluginId>.` 之下，贡献不能自证宿主身份；**长任务命令对插件开放**（锁外分派 + 预算超时 + 取消令牌，M6-8D 已兑现——`export.docx` / `export.pdf` 对插件开放（`export.typst` 是内部命令），插件侧长任务走与宿主同一套锁外分派，在途运行按插件登记、撤权 / 禁用 / 停用时取消；插件长任务与宿主共用 `RunRegistry`，`runId` 可经 `command_cancel` 取消）。当前对插件开放的真实路径：`search.fullText`（`fs-read`）；`doc.save` / `doc.create` / `view.create` / `doc.delete`（`fs-write`）；`view.addRow` 与 `export.docx` / `export.pdf`（`fs-read` + `fs-write`）。生产环境加载的渲染器仍只有两个内建项。插件运行时已在 M6-8C 落地（每插件一线程一运行时、宿主 API 异步带超时、停用撤回贡献并取消在途）；**文件网关（fs / ext / data / cache）已在 M6-8E 落地**（`plugin::gateway`，`iris.call` 的固定方法面，见下文与 [plugins.md](plugins.md) §3）；**network / secure-storage 网关已在 M6-8F 落地**；**声明式 UI 与事件已在 M6-8G 落地**（`plugin_render` / `plugin_slot_activate` / 状态栏插槽 / 事件邮箱与 `iris.on`，见下文）；**设置页与安全模式其余入口已在 M6-8H 落地**（插件页签 + 「下次以安全模式启动」/「立即卸载全部」，见下文）。生产环境加载的渲染器已不只有两个内建项：已准入插件的围栏渲染器经 `plugin_admission` 快照与内建项**同一条准入路径**进入注册表。

**M6-8A 契约落地状态（v0.13.3）**：S4（权限清单默认拒绝与能力网关）、S5（`apiVersion` 进 manifest、公共 / 内部分层）、S6（数据位置三处）、S8（宿主命名插槽与声明式贡献）、S10（插件身份与命名空间、冲突拒绝加载）、S12（`iris.yaml` 可审计启用 + 安全模式 + 零插件可完整运行）的**契约条款已在 [plugins.md](plugins.md) 落定**；实现状态见下：M6-8B（准入与授权）、M6-8C（运行时）、M6-8D（命令开放）、M6-8E（fs 文件网关）与 M6-8F（network / secure-storage 网关）已完成；激活接线与安全模式的启动标志已落地，M6-8G 的 UI 与事件、M6-8H 的设置页与其余两个安全模式入口也已在 v0.13.3 落地（见下）。另补一条接缝口径：**外壳渲染器准入快照与内核结论同源，外壳不自建快照**（debt C9 尾句；快照由内核生成并含准入结论，生产环境的注入随 M6-8G 接入）。未落地前不得声称对应能力已交付。

**M6-8B / M6-8C / M6-8D 落地状态（v0.13.3）**：M6-8B 落地 manifest 静态校验与原子准入、`plugins.enabled` 两种 block 序列解析修复、授权存宿主 app data、`effective = manifest ∩ grant ∩ enabled` 的现场准入、四条内部管理命令与 `plugin_admission` 只读 IPC（外壳准入快照与内核同源，debt C9 尾句）。M6-8C 落地 `iris-plugin-host` 运行时：`rquickjs =0.15.0`（`loader` + `parallel`）、每插件一线程一运行时、受限模块解析（只允许插件目录内相对导入）、`iris.call` 异步宿主桥（独立线程执行、超时 / 取消由运行时裁决）、激活 / 停用生命周期（停用撤回贡献、取消在途、join 线程并回收运行时）。M6-8D 落地公共命令对插件的逐条开放（读 `fs-read`；写命令走 `fs-write`，写入者 `Actor::Plugin`；`doc.save` 带 `expectedHash` 条件写、`view.addRow` 读后写故 `fs-read` + `fs-write`；导出长任务 `fs-read` + `fs-write`，锁外分派 + 预算超时 + 取消令牌）、插件命令 `<pluginId>.` 后缀的命名空间（加载后动态并入命令清单、停用即撤回；插件之间不可互调）与 `iris.call` 的内核执行端（`KernelHostApi`）。M6-8A–D 复核补齐：网关现场准入与 `app.pluginList` 走同一条准入路径（被冲突拒绝、符号链接目录、非法 ID 的插件一律 `not_admitted`）；文档命令不得作用于 `plugins/`（扫描 / 监听 / 写入闸门口径一致，目录名不分大小写）；`plugins.enabled` 的解析与写回对行尾注释、文件末尾无换行、空映射保持注册表完整；`app.pluginSetEnabled` 受只读闸门约束，启停与授权只对真实存在 / 已准入且声明了该能力的插件生效；运行时的 invoke 期限能打断同步死循环、在途宿主调用有上限、插件侧拿到结构化拒绝原因。**激活接线已接入**：开库成功（锁释放后）按 `plugins.enabled` 与准入结论激活；`app.pluginSetEnabled` 停用即撤、启用即激活；切库先停用旧库实例；激活失败只记日志、不阻塞开库；`--safe-mode` / `IRIS_SAFE_MODE=1` 下不激活。设置页与其余两个安全模式入口见 M6-8H 落地状态。

**M6-8E 落地状态（v0.13.3）**：文件网关落在 `iris-core::plugin::gateway`（[ADR-0061](decisions.md)），是 `iris.call` 的固定方法面而不是公共命令——`fs.read / fs.list / fs.links / fs.backlinks`、`ext.get / ext.set / ext.remove`、`data.* / cache.*`（list / read / write / delete），不进 `commands::registry` 与 `command_list`，宿主在注册表查找之前按方法名分派，未知方法仍 `INVALID_COMMAND`。每次调用现场准入，缺能力在路径校验与 IO 之前拒绝（`command` = 方法名、`capabilities` 只列缺的能力）；读方法锁内只取 `read_parts()`、准入与 IO 在锁外，写方法锁内完成并先过只读闸门。`fs.*` / `ext.*` 只接受扫描口径可见的文档，`ext.set` 只改 `ext.<pluginId>` 一个键（不经类型注册表，其余字节含 BOM / 行尾保持不变，写入者 `Actor::Plugin`，写后立即索引；候选文本落盘前按 `ext.get` 的同一套解析做无损读回校验，无法原样读回的值 `INVALID_PROPERTY` 且不写盘，目标键重复与 unsupported 同为 `INVALID_FRONTMATTER`）；data / cache 原样字节、原子写 + 条件校验（`expectedHash` / must-not-exist / `WRITE_CONFLICT.currentHash`）、逐段确认父目录且符号链接一律拒绝，不经 `after_write`、不触索引与事件。`file_list` 与 `fs.list` 都不含顶层 `plugins/`。

**M6-8F 落地状态（v0.13.3）**：网络网关落在 `iris-plugin-host` 的 `net` 模块（[ADR-0062](decisions.md)）：`net.fetch` 是 `iris.call` 的固定方法面而不是公共命令，宿主在注册表查找之前按方法名分派；每次调用现场准入并要求 `network`，能力与 manifest `networkAllow` 白名单由宿主以 `NetContext` 传入（插件与请求参数都伪造不了）；仅 https 与 443、仅 HTTP/1.1、不读环境代理、无压缩 / cookie jar；DNS 一次解析、**全量**校验返回地址并把已校验地址钉住给连接（阻断 rebinding），重定向跟随并逐跳复检（≤5 跳）；各项上限（URL / 请求体 / 响应体 / 头 / 连接与总超时 / 并发 / 速率）与错误码按 plugins.md §3；撤权 / 禁用 / 停用取消在途网络调用。secure-storage 网关在宿主 `src-tauri`：值只存 OS keychain（service `iris.vault.<vault 身份>` + account `<pluginId>/<key>`，按 vault + plugin 隔离），无文件回退，宿主 app data 只存键名索引（不含值）；`secrets.get|set|delete|list` 同样现场准入并要求 `secure-storage`，不要求 vault 可写；停用不清密钥，卸载清理函数 `purge_plugin` / `purge_vault` 的入口是 M6-8H 的「立即卸载全部」（见下）。R5 manifest 扫描的具名豁免只覆盖 `crates/iris-plugin-host/Cargo.toml`，`iris-core` / `src-tauri` / 根 manifest 与源码符号扫描仍全检。

**M6-8G 落地状态（v0.13.3）**：声明式 UI 与事件落在三处，契约见 [plugins.md](plugins.md) §6。**围栏渲染器**：`iris-plugin-host::render_tree` 是宿主侧校验器（17 个 tag 白名单、属性白名单、深度 ≤8 / 节点 ≤512 / 单文本 ≤8 KiB / 整树 JSON ≤256 KiB 等上限，`RENDER_TREE_INVALID` / `RENDER_TOO_LARGE`），外壳 `src/editor/pluginTree.ts` 以同一份形状再做一次 TS 校验后才自建节点（不用 `innerHTML`）；`plugin_render` 现场准入（启用 + 已准入 + 渲染器归属 + `requires` 全部已授权）后经 `invoke("render", {rendererId, info, source, doc})` 调插件（3 s、每插件并发 ≤2，超出 `RENDER_BUSY`），`cancel_inflight_invokes` 让撤权 / 禁用 / 停用打断在途渲染而不拆运行时；`plugin_admission` 快照带上 `renderers[]` 与 `slots[]`，前端 `loadFenceRendererRegistryFromAdmission` 让插件渲染器与两个内建项走同一条准入路径（ID 必须在 `<pluginId>.` 之下、冲突拒绝），`fenceRenderers.ts` 仍是唯一注册表；`longform` 新增 `plugin-fence` 区间，`longformDecor` 的异步 widget 有 pending → 渲染 / 错误态、迟到结果丢弃、点击显源码，`editorModel` 缓存按注册表引用分桶并在 facet 变化时重建。**插槽**：`plugin_slot_activate`（5 s，`SLOT_ACTIVATE_TIMEOUT` / `SLOT_ACTIVATE_ERROR` / `SLOT_UNAVAILABLE`，点击不写 vault）；外壳 `statusBarSlotsFromAdmission` 只收启用 ∩ 准入 ∩ 授 `ui:slot` 的项（按 `pluginId` → `contributionId` 升序），StatusBar 以宿主图标 token（gear / info / warning / check / clock / link，未知 token 无图标）渲染 label，失败弹 error toast。**事件**：`iris-plugin-host` 的每插件**有界合并邮箱**（按事件名一条「最新载荷 + 合并计数」，上限 = 订阅数）；`PluginHost::emit_event` 只做非阻塞入队 + 一个 `EventPump` 唤醒（不执行插件代码），内核事件桥（`attach_event_bridge`）在广播给外壳的同一条路上把事件投给订阅插件；`iris.on(eventName, handler)` 只接受 manifest 已声明的订阅，`handler({name, payload, coalesced})` 同步执行、单次 1 s 期限，抛错 / 超时只计数；停用清空邮箱，再激活不重放。

**M6-8H 落地状态（v0.13.3）**：设置页与安全模式的另两个入口。**设置页**：`src/shell/SettingsPanel.tsx` 新增「插件」页签，作为宿主管理面的入口（`app.pluginList` / `app.pluginSetEnabled` / `app.pluginGrant` / `app.pluginRevoke` 四条内部命令），呈现启停开关、声明 / 已授权 / 生效三列（`effective = manifest ∩ grant ∩ enabled`）与未准入原因；面板仍是薄壳，数据与动作由 `App.tsx` 注入，外壳不自建准入结论。**「下次以安全模式启动」**：`src-tauri/src/safe_mode.rs` 的宿主 app data 标记文件（tmp + rename 原子写；启动时在 `init_app_data_dir` 之后**一次性消费**，读不到标记按已挂起处理并告警）；`AppState.safe_mode` 由 bool 改为 `Arc<AtomicBool>`，会话内可进入。**「立即卸载全部」**：停用全部实例（取消在途）→ 本次会话进入安全模式（不再激活）→ 清空**该 vault** 的插件密钥（`Secrets::purge_vault`，经 `KernelHostApi::purge_vault_secrets`）；不改写 `iris.yaml`、不动授权，清理失败以 `purgeError` 显式回报且前两步不回滚。两条入口是宿主 IPC `plugin_safe_mode` / `plugin_safe_mode_apply`（不是第五条命令，见 [commands.md](commands.md) 只读 IPC 表）。安全模式下 `plugin_admission` 返回**空快照**（不贡献：插件围栏退化为代码块、状态栏不出现插件项），管理面仍可用。撤权 / 禁用 / 停用 / 卸载打断在途渲染时，外壳按 `CANCELLED` 丢弃占位、不呈现错误态。验收：真实 fixture 插件端到端（命令 / 网关 / 渲染器 / 插槽 / 事件 / 生命周期）、零插件回归与视觉回归（新增状态 `36-settings-plugins`）全绿。

**S11 落地状态（v0.13.3 M6-7）**：长任务侧已兑现——`export.*` / `index.rebuild` / `index.verify` / `app.openVault` 四条路径都带取消令牌与预算超时（导出与开库 300s、索引 600s），提交点用 `begin_commit` 线性化，提交点前被抢占终态一律零副作用（影子库、导出目标、候选 vault 都不落地）；五个事件带 `runId`，外壳有取消入口（导出浮层、索引任务条、开库进度条）。**未兑现**：内核 API 仍是同步的（`Session` 无 `async fn`）——M6-8 交付的是插件宿主侧的全异步与超时（M6-8C 的 `iris-plugin-host`：每插件一线程一运行时、`iris.call` 异步宿主桥）；内核 `Session` 签名 async 化不在 M6-8 范围（ADR-0059，debt C46 余项保留）。

**现在明确不做**：官方市场、签名与自动更新、插件 UI 框架、热重载。插件运行时与沙箱已由 M6-8 交付（[ADR-0058](decisions.md) 立项、[ADR-0059](decisions.md) 选型），缺口表已按 M6-8H 收口移出；上述五项仍不做。

**防线靠工具，不靠自觉**：CI 中加依赖规则——UI 层禁止导入文件系统/网络模块；功能代码不得直接调用 IPC，只能经命令注册表；编辑区不得缓存第二份文档真相。违反即构建失败。这些断言由 `xtask boundaries` 机械执行：R1 IPC 入口、R2/R3 禁用 API、R4 平台 API 入口白名单、R5 内核零网络、R6 跨层 import 登记（只加断言不拆，debt C4）、**R7 语法识别单入口**（v0.49 / spec §2.7.2 I11；ADR-0048，v0.12.8 换代：生产代码只允许唯一 TS IR 构建器 `editor/ir.ts` 解析原文；旧装饰层 10 文件仅作为冻结白名单暂存，只减不增，v0.12.9 清零；测试文件豁免）。v0.15.0 起 R7 增加**消费面断言**：除 `editor/ir.ts` 与 `editor/editorModel.ts` 外生产代码不得访问 `.tree`，装饰层统一消费 IR 结构投影（`editor/structure.ts` 的 `StructureTree`：块边界、容器前缀、列表层级、围栏开闭行、链接 span 等；[ADR-0068](decisions.md)）。

### 7.2 缺口表

只登记**现在不做、但今天的选择不能堵死**的缺口。已完成或已关闭的条目移出本表（细节在 git 历史）；已成债的引用 [debt.md](debt.md) 编号。

| 缺口 | 今天的预留 | 补充触发 | 方向 | 规模 |
|---|---|---|---|---|
| 视觉可解释性工具 | 视觉回归 runner 与基线对拍 | 外壳解耦（M6-5）开工前 | DOM 签名、几何签名与逐帧对拍，把像素差异定位到层 | S |
| 内核 async 化 | 取消令牌 + 预算超时 + `runId` 已落地（v0.13.3 M6-7），长任务已移出 session 锁；插件宿主侧的异步与超时已落地（v0.13.3 M6-8C） | 出现必须挂起内核调用的需求（沙箱内等待内核、多个在途长任务共享内核）；原触发「M6-8 插件运行时」已按 [ADR-0059](decisions.md) 收窄——内核 `Session` 签名 async 化**不在 M6-8 范围** | 长任务签名 async 化仍留待后续；超时与取消点已具备，不重做（[debt.md](debt.md) C46 的 async 化余项保留） | S |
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
| 写入协调（单写者 / 原子交换） | 单进程 `Session` 互斥 + `expectedHash` + 提交前复检 | 插件写入、多窗口 / 多 vault、共享 vault 或真实竞态报告 | 单实例锁 → 跨进程 advisory lock / 平台原子交换；**不把文档真相迁入数据库** | M–L |
| 持久化审计 | `Actor::label` + `tracing` 的 write 事件（stderr） | 需要事后追查或插件 actor 归因 | 滚动 JSONL 到 app 日志目录（非 vault），保留期可配；后续升级为结构化 AuditEvent | S–M |
| BOM 保留策略（spec §3.1 未定） | 读取时剥离 BOM，写回不恢复 | 出现带 BOM 的 vault（Windows 记事本 / Excel 导出） | `DocContent` 增 `had_bom`，写回时前置；spec §3.1 明确「保留」或「首次保存提示剥离」 | S |
| 落盘保证（macOS `fsync` ≠ `F_FULLFSYNC`） | `sync_all` + 父目录 `sync_all`；`kill -9` 无半截文件已验证 | 断电级数据安全诉求 | `cfg(target_os="macos")` 下用 `fcntl(fd, F_FULLFSYNC)`；watcher 的 `with_follow_symlinks(false)` 在 macOS 后端不生效，需在 `process_batch` 的 `symlink_metadata` 分支补测试 | S–M |
| 跨进程写锁 | 单进程 `Session` 互斥 + `expectedHash` + 提交前复检 | 多窗口 / 多 vault / 共享 vault 出现真实竞态 | 单实例锁 → 跨进程 advisory lock（不迁数据库真相） | M–L |
| ⌘P 在 20k 候选下的 fuzzy 耗时 | 每次调用 `new Intl.Segmenter`（实测 20k 约 200ms / 击键） | 大库 dogfood | 模块级 Segmenter + 防抖 + 候选截断 | S–M |
| mermaid 深色主题导出 | 导出 SVG 使用当前应用主题；浅色 PDF 下的深色主题对比度未验证 | 深色主题用户导出 | 导出固定浅色主题或按目标纸张重映射 token | S |
| 视图行集静态导出 | `iris` 块导出为代码块 + 说明文字（spec §2.8） | 用户要「把视图当表格交出去」 | 导出时按 `view_query` 渲染静态表 | M |
| 图片宽度 / 对齐控制 | Markdown 无标准写法，导出按原尺寸 | 真实排版需求出现 | 扩展属性块（需三形态） | S–M |
| 无头 / CLI 导出 | 当前仅应用内导出（mermaid 依赖 WebView） | 需要脚本化批量导出 | 自带 mermaid 渲染器或预渲染通道 | M |
| 长文装饰层区间重扫 | 区间识别缓存进 StateField，仅 doc 变更重算；doc 变更仍是全文档重扫 | 3 万字以上文档的公式内编辑成为瓶颈 | 按 `tr.changes` 做区间增量重算（只重扫受影响行区间） | M |
| PDF 中 mermaid 标签字号偏小 | 导出侧把 foreignObject 改写为 `text/tspan`（硬编码 `font = 13`），字号随整图缩放 | 真实报告里图内文字偏小 | 字号改走 token / 按图宽换算 | S |
| 页边注长内容越出槽宽 | 页边注固定 116px 宽；`isNarrow()` 只看窗口 ≤880px，**不检查编辑器右侧是否还有 116px 空间** | 窄窗口 + 侧栏打开时页边注被裁 | 加「槽宽不足 → 退化为文末注」判据 | S |
| 协作 | **明确不做** | 永不（除非另立产品） | 需重审数据模型 | XL |

> 「事务型存储」在本项目中只允许指**写入协调或恢复日志**（且必须可丢弃）；把文档正文迁入数据库会违反公理 2 与 spec I1–I3，已由 [decisions.md](decisions.md) ADR-0003 排除。

## 8. 质量、构建与分发

- **测试**：
  - 内核：语料 golden tests（输入 → 期望块/链接/属性 JSON）、索引重建一致性、kill -9 写入恢复、property-based 的文件事件乱序。
  - 外壳：Playwright 冒烟（打开/编辑/保存/引用/视图）+ 关键界面截图基线。
  - 导出：固定文档 → docx/pdf 快照对比（人工抽检 + 文本层 diff）。
- **性能**：`xtask perf`（2k）/ `xtask scale`（20k）跑 `crates/iris-core/benches/` 与 `#[ignore]` 预算测试，断言的是预算阈值本身；`--out` 留档、`--compare` 机械对拍（verdict 段零 diff，数值漂移只记录 `drift_over_10pct`、不判失败）。硬门槛回归 >10% 目前靠人工对比证据，无自动阻断（[debt.md](debt.md) G27）；GUI 三项与帧预算由 `xtask perf --gui` 手动驱动（opt-in，不进发布门、不进 CI，见 [spec.md](spec.md) §4.1）。
- **构建**：GitHub Actions；**当前只有 `macos-latest`（arm64）单矩阵**（`ci.yml` 三 job：commit / behavior / heavy），windows-latest x64 矩阵随 Windows 真机验收加入（未立项）；Linux 不承诺。
- **门禁输出**：`xtask gates --tier behavior` 把原始输出写到 `target/iris-evidence/behavior-<tree>.txt`（gitignore，不入库）；合入前用 `xtask verify-merge` 校验当前 tree 的证据为全绿。
- **签名**：macOS 签名与公证；Windows 暂不签名，安装说明标注 SmartScreen 提示。
- **更新**：无自动更新（离线原则）；手动下载覆盖。
- **依赖**：Pandoc 随包分发；Pandoc 与 Typst crate 均锁定版本；字体随包（OFL；清单与分发口径见 [spec.md](spec.md) §2.8，屏内消费见 §3.5「字体栈」）；供应链最小化。

## 9. 风险登记

| 编号 | 风险 | 影响 | 缓解 |
|---|---|---|---|
| R1 | 块拆分/合并的编辑器仲裁不成立 | 数据模型返工 | **已验证关闭（2026-11-28，S0）**：块级 Lezer 仲裁 + 共享语料通过；回退预案保留但不再启用 |
| R2 | Rust 解析器与 CM6 语义漂移 | 索引与显示不一致 | 共享语料 + 单一语义定义 |
| R3 | 表格组件 HTML 往返手感差 | 长文场景受损 | M3 单独排期；保底方案：只读渲染 + 源码编辑 |
| R4 | 大量 widget 拖垮大文档性能 | 违反预算 | 视口渲染 + widget 惰性实例化 |
| R5 | Pandoc 模板漂移与 Typst 0.x 升级 | 导出保真回退 | 锁定版本 + 黄金样例（docx / typst 源 / PDF）；升级需回归 |
| R6 | 学术功能黑洞（引用管理、PDF、多文件） | 范围失控 | 全部列入 §7 缺口表，当前不做 |
| R7 | 单人维护倦怠 | 项目停摆 | 复杂度预算 + AI 协作 + 里程碑即发布 |
| R8 | 跨平台 WebView 差异 | 体验不一致 | 平台优先序 + 截图基线 |
| R9 | 导出依赖 WebView 渲染 mermaid | 无头导出受限 | 当前仅应用内导出；未来 headless 需自带渲染器 |
