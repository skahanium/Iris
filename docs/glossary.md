---
kind: contract
owner: skahanium
review_when: 术语增删改时
---

# 术语表

本文回答：文档里每个术语指什么。
本文不回答：实现细节（见 [spec.md](spec.md)）；文档清单（见 [README.md](README.md)）。

术语的唯一解释。其他文档引用此处，不再复述。

## 文档体系

| 术语 | 定义 |
|---|---|
| 契约类 / `contract` | 只更正不推翻的文档（spec / architecture / platforms / commands / vision / glossary 等）；写法见 [writing.md](writing.md) |
| 记录类 / `record` | 只增不改的事实（decisions / debt）；失效条目折叠为一行摘要 + 链接 |
| 阶段类 / `transient` | 只服务一个阶段的文档；到期删除，不归档 |
| frontmatter | 文档标题之前的三个字段：`kind` / `owner` / `review_when` |
| ADR / 决策记录 | 对架构或范围产生实质影响、且推翻过先前假设的决策；见 [decisions.md](decisions.md) |
| 重估触发 | 某条 ADR 需要重新评估的可观测条件；写在每条 ADR 内，判定结果记 [debt.md](debt.md) |
| 技术债 | 已登记、尚未处置的缺陷或结构性缺口；唯一台账 [debt.md](debt.md) |
| 命令目录 | [commands.md](commands.md)，命令与事件的登记处；先登记后实现 |
| 里程碑 / `M*` | 一段交付范围（M0、M1a … M5.5）；版本与里程碑映射见 [roadmap.md](roadmap.md) §1.3 |
| E1 | 真实应用进程 + 真实 vault + 磁盘 / 审计证据；应用级 DoD 必需（见 [README.md](README.md) 维护规则 4） |

## 数据模型

| 术语 | 定义 |
|---|---|
| vault | 一个普通文件夹；打开它即打开全部数据 |
| 文档 / document | 一个 `.md` 文件；标题 = 文件名 |
| 块 / block | 可寻址单元：段落、标题、列表项、引用段落、代码块、公式块、表格、HTML 块、脚注定义 |
| 瞬时地址 / 块地址 | 索引内部使用的 `#h/¶o`（标题序号 + 段内序号），不写入文件 |
| 冻结 ID | 被引用时写入块尾的 `^xxxxx`；全库唯一、effective 才可寻址 |
| 块引用 | 指向冻结 ID 的链接，保存目标文本快照 |
| trailer | 非文本块结束后独立一行的 `^id`；不进入块正文 / 全文索引 |
| effective ID | 当前索引中通过全库唯一性校验、可作为链接目标的冻结 ID |
| 嵌入 / transclusion | 独占一段的链接，渲染为目标块内容 |
| 反链 / backlink | 指向当前文档或块的全部链接记录，含悬空记录 |
| 快照 / snapshot | 创建链接时截取的目标块文字；目标失效时仍保留用于找回 |
| 软换行 / 段内换行 | 段落内由单个换行符产生的换行；仍属同一块、不产生段距，编辑器与导出产物都保留真实换行（spec §2.7.1） |
| 硬换行 | 行尾两空格或反斜杠产生的段内强制换行；源码标记保持可见（spec §2.7.1） |
| 块分隔 | 顶层块之间的空行（`\n\n`）；渲染视图把首个空行折叠为零高，其余空行逐行可见（spec §3.5） |
| 块距 | 顶层块底距的统一留白（0.75em）；空行折叠为零高后，块间空白由前一块的块底距提供（spec §3.5） |
| 段落规范化 | 命令 `editor.normalizeParagraphs`：显式把顶层普通段落内的软换行转为块分隔空行，一次事务可撤销（spec §3.1） |
| 自动链接 / autolink | 裸 URL、`www.`、邮箱与 `<url>` 的链接呈现；永不判为嵌入（spec §2.4） |
| 属性 / property | frontmatter 中的类型化字段 |
| 文件清单 | vault 内 md 与只读附件的展示列表；附件不进入块索引 / 全文检索 |
| 属性面板 | 右侧栏的**笔记字段**编辑器（作者 / 评分 / 状态等，写回 frontmatter），与软件设置无关 |
| 设置面板 | **软件偏好**的浮层（主题深浅 / 字号 / 栏宽 / 章节编号 / 关于）；齿轮入口、半透明墨色遮罩，跨 vault 的应用级偏好；vault schema 不在其中 |
| 类型注册表 | `iris.yaml` 中定义的类型与字段约束 |
| 视图 / view | 一篇 `type: view` 的笔记，含查询与布局 |
| 查询 / query | `iris` 代码块中的 `where / sort / limit / columns / group` |
| 布局 / layout | `table` 或 `board` |
| 行集 / row set | 视图查询返回的笔记行；= 带 frontmatter 的非 `view` 笔记，frontmatter 无法解析的笔记不进行集 |
| 行类型 / row_type | 视图 frontmatter 的可选键，声明 `view.addRow` 新建行的类型；缺省从 `where` 的 `type =` 唯一候选推导 |
| 分组 / group | 看板的分组字段，写在 `iris` 块的 `group` 子句；必须是 `select` / `multi_select`，且**必须进入行字段投影** |
| 视图本地状态 | 列宽 / 排序 / 折叠，落 `.iris/view_state.json`，可丢弃、不进真相层 |
| 单步撤销 | 属性写回后的「已写入 · 撤销」提示；不进 CM6 撤销栈（spec §3.1 / §3.3） |
| 文本内核 / kernel | 由文件推导结构的无头逻辑；模块清单**只**以 `crates/iris-core/src/lib.rs` 的 `pub mod` 与 [architecture.md](architecture.md) §2 表为准 |
| 外壳 / shell | Tauri WebView 中的界面与编辑器，只消费内核 |
| 三形态 | 每个语法扩展必须具备：CommonMark 退化、Iris 渲染、导出映射（Typst / docx） |
| 退化 | 在非 Iris 渲染器中可读、无害的呈现 |
| 语法注册表 / construct registry | 构造 × 三形态 × 写盘策略 × 语料的唯一事实源；表与 spec 构造表 id 集合双向相等（spec §2.7.2） |
| 语法模型 / IR | 内核与编辑器从同一语料产出的识别结果（块 + 构造 span + 掩码 + 诊断）；跨侧坐标统一 UTF-16（spec §2.7.2） |
| 管线 | 从磁盘文本到索引 / 导出产物的一次单向处理链（解析 → 语法模型 → 过滤 → 产物） |
| 方言 / dialect | Iris 在 GFM 磁盘语法之上叠加**呈现层**语义的扩展语法集合，版本记于 `iris.yaml`；承诺磁盘兼容、退化可读、写入不改变 GFM 可表达语义，**不承诺 GFM 渲染等价**（spec §5） |
| 页边槽 / margin rail | 正文两侧窄槽，承载悬停操作、脚注、块锚点 |
| 砚 | 设计语言名：石墨工具外壳 + 纸白正文 + 朱砂强调 |
| 索引重建 | 从 vault 全量重建索引；不修改任何文件 |
| 悬空引用 | 目标块已删除 / 合并的引用，显示快照与标记 |
| WYSIWYM | 所见即所写：标记隐身、内容按最终形态呈现 |
| 命令 / command | 稳定 ID 的功能单元；未来插件 API 面 |
| 插件接缝 / seam | 为插件预留的边界：命令、事件、权限、插槽、命名空间 |
| 围栏渲染器 | 按代码围栏 info string 注册的渲染器；未知围栏退化为代码块 |
| 写入闸门 | 内核中唯一的文件写入路径，携带 actor 与 expectedHash |
| 写入协调 | 单实例锁 / 单写者 / 平台原子交换等强化手段；不改变「文件是唯一真相」 |
| 审计日志 | app 日志目录中的 write 事件 JSONL；记录 actor / path / hash，不写 vault |
| 基准机 | 每个平台用于性能预算实测的参照设备；见 [platforms.md](platforms.md) |
| 平台矩阵 | 支持等级、底线、打包、签名与验收的唯一来源；见 [platforms.md](platforms.md) |
| 语义唯一性 | 同一事实只定义一处；实现与文档均从该处派生（如语法注册表之于识别分支） |
| 单解析入口 | 一次导出只解析同一源文档一次，过滤器消费内核 IR（spec §2.8） |
| Typst | PDF 导出后端，以 Rust crate 内嵌；版本以 spec §2.8 为准 |
| 插件运行时 | 宿主加载插件 manifest、按权限清单代理能力并运行插件代码的运行时；M6-8 交付 |
| 能力网关 | 宿主代理插件的敏感操作（读写文件、网络、secure-storage），按权限清单放行或拒绝 |
| 权限清单 | 插件在 manifest 中声明的能力集合（`fs-read`、`fs-write`、`network`、`ui:slot`、`editor:decorate`、`secure-storage`）；默认拒绝 |
| manifest | 插件的声明文件：身份、版本、`apiVersion`、权限清单与入口 |
| apiVersion | 插件声明的宿主 API 版本；宿主按它拒绝不兼容的插件 |
| SDK | 插件的唯一宿主面：宿主注入的全局 `iris` 对象（`pluginId` / `call` / `on`）+ entry 导出（`activate` / `deactivate` / `invoke`）+ 插件目录内相对 import；M6-11 / v0.14.0 冻结（[plugins.md](plugins.md) §11 冻结清单） |
| 安全模式 | 禁用全部插件启动的运行模式；零插件可完整运行（architecture §7.1 S12） |
| 解析次数 | 一次 open、save、export 对同一文档解析原文的次数；上限 1（M6-1 约束） |
| coord | 持有 `Session` 锁与 index handle 的内核模块；领域函数签名不出现锁类型（M6-2） |
| 视觉可解释性 | 把视觉回归的像素差异定位到具体层（DOM 签名、几何签名、逐帧对拍）的能力；M6-4 |
| 导出 | 把磁盘文本转成 docx（Pandoc）或 PDF（Typst）的长任务；入口是编辑区右缘导出按钮与文件行 ⋯ 菜单（spec §2.8） |
| 命令面板 | ⌘K 打开的命令列表；有更直接常驻入口的命令不在此列出（[commands.md](commands.md)） |
