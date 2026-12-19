---
kind: contract
owner: skahanium
review_when: 术语增删改时
---

# 术语表

术语的唯一解释。其他文档引用此处，不再复述。

| 术语 | 定义 |
|---|---|
| vault | 一个普通文件夹；打开它即打开全部数据 |
| M1a / M1b / M2 | 里程碑拆分：M1a = 身份与链接（v0.2.0，补丁 v0.2.1–v0.2.6）；M1b = 属性、搜索与改链（v0.3.0，补丁 v0.3.1）；M2 = 视图与设置（v0.4.0，收口补丁 v0.4.1） |
| closeout / 收口 | 阶段末的缺陷修复、证据重跑、文档收敛与版本合入；不是新功能阶段 |
| handoff / 交接 | 上一阶段交给下一阶段的入口、契约门槛、残余项与证据位置 |
| E1 | 真实应用进程 + 真实 vault + 磁盘/审计证据；应用级 DoD 必需 |
| E2 | 内核或会话级测试/集成；不替代 E1 |
| E3 | bench、代理或模拟；只能证明局部性能/逻辑，不能冒充 E1 |
| S | 环境性 SKIP（如无可挂载小卷）；不计入通过数，发布门需显式通过 |
| curated acceptance corpus | 仓库内人工构造的验收语料（`dogfood/m0`、`dogfood/m1a`、`dogfood/m1b`）；不是真实个人 dogfood，DoD 引用它时必须标 PARTIAL/curated |

| 文档 / document | 一个 `.md` 文件；标题 = 文件名 |
| 块 / block | 可寻址单元：段落、标题、列表项、引用段落、代码块、公式块、表格、HTML 块、脚注定义 |
| 瞬时地址 / 块地址 | 索引内部使用的 `#h/¶o`（标题序号 + 段内序号），不写入文件 |
| 冻结 ID | 被引用时写入块尾的 `^xxxxx`；全库唯一、effective 才可寻址 |
| 块引用 | 指向冻结 ID 的链接，保存目标文本快照 |
| trailer | 非文本块结束后独立一行的 `^id`；不进入块正文/全文索引 |
| effective ID | 当前索引中通过全库唯一性校验、可作为链接目标的冻结 ID |
| 嵌入 / transclusion | 独占一段的链接，渲染为目标块内容 |
| 反链 / backlink | 指向当前文档或块的全部链接记录，含悬空记录 |
| 快照 / snapshot | 创建链接时截取的目标块文字；目标失效时仍保留用于找回 |
| 属性 / property | frontmatter 中的类型化字段 |
| 文件清单 | vault 内 md 与只读附件的展示列表；附件不进入块索引/全文检索 |
| 属性面板 | 右侧栏的**笔记字段**编辑器（作者/评分/状态等，写回 frontmatter）；M1b 实现，与软件设置无关 |
| 设置面板 | **软件偏好**的浮层（主题深浅/字号/栏宽/关于；字体/强调色/缩进 M4）；齿轮入口、半透明墨色遮罩，跨 vault 的应用级偏好；vault schema 不在其中 |
| 类型注册表 | `iris.yaml` 中定义的类型与字段约束 |
| 视图 / view | 一篇 `type: view` 的笔记，含查询与布局 |
| 查询 / query | `iris` 代码块中的 `where / sort / limit / columns / group` |
| 布局 / layout | `table` 或 `board` |
| 行集 / row set | 视图查询返回的笔记行；= 带 frontmatter 的非 `view` 笔记，frontmatter 无法解析的笔记不进行集 |
| 行类型 / row_type | 视图 frontmatter 的可选键，声明 `view.addRow` 新建行的类型；缺省从 `where` 的 `type =` 唯一候选推导（ADR-0015） |
| 分组 / group | 看板的分组字段，写在 `iris` 块的 `group` 子句；必须是 `select` / `multi_select`，且**必须进入行字段投影** |
| 视图本地状态 | 列宽/排序/折叠，落 `.iris/view_state.json`，可丢弃、不进真相层（ADR-0014） |
| 单步撤销 | 属性写回后的「已写入 · 撤销」提示；不进 CM6 撤销栈（spec §3.1/§3.3） |
| 文本内核 / kernel | 由文件推导结构的无头逻辑；模块清单**只**以 `crates/iris-core/src/lib.rs` 的 `pub mod` 与 [architecture.md](architecture.md) §2 表为准，本表不复述（避免漂移，见 [debt.md](debt.md) B3） |
| 外壳 / shell | Tauri WebView 中的界面与编辑器，只消费内核 |
| 三形态 | 每个语法扩展必须具备：CommonMark 退化、Iris 渲染、导出映射（Typst / docx） |
| 退化 | 在非 Iris 渲染器中可读、无害的呈现 |
| 语法注册表 / construct registry | 构造 × 三形态 × 写盘策略 × 语料的唯一事实源；表与 spec 构造表 id 集合双向相等（spec §2.7.2） |
| 语法模型 / IR | 内核与编辑器从同一语料产出的识别结果（块 + 构造 span + 掩码 + 诊断）；跨侧坐标统一 UTF-16（spec §2.7.2） |
| 方言 / dialect | Iris 在 GFM 磁盘语法之上叠加**呈现层**语义的扩展语法集合，版本记于 `iris.yaml`；承诺磁盘兼容、退化可读、写入不改变 GFM 可表达语义，**不承诺 GFM 渲染等价**（spec §5） |
| 页边槽 / margin rail | 正文两侧窄槽，承载悬停操作、脚注、块锚点 |
| 砚 | 设计语言名：石墨工具外壳 + 纸白正文 + 朱砂强调 |
| 索引重建 | 从 vault 全量重建索引；不修改任何文件 |
| 悬空引用 | 目标块已删除/合并的引用，显示快照与标记 |
| WYSIWYM | 所见即所写：标记隐身、内容按最终形态呈现 |
| 命令 / command | 稳定 ID 的功能单元；未来插件 API 面 |
| 插件接缝 / seam | 为插件预留的边界：命令、事件、权限、插槽、命名空间 |
| 围栏渲染器 | 按代码围栏 info string 注册的渲染器；未知围栏退化为代码块 |
| 写入闸门 | 内核中唯一的文件写入路径，携带 actor 与 expectedHash |
| 写入协调 | 单实例锁/单写者/平台原子交换等强化手段；不改变“文件是唯一真相”，见 ADR-0003 |
| 审计日志 | app 日志目录中的 write 事件 JSONL；记录 actor/path/hash，不写 vault |
| 基准机 | 每个平台用于性能预算实测的参照设备；见 platforms.md |
| 平台矩阵 | 支持等级、底线、打包、签名与验收的唯一来源；见 platforms.md |
| ADR / 决策记录 | 对架构或范围产生实质影响、且推翻过先前假设的决策；见 decisions.md |
| 命令目录 | docs/commands.md，命令与事件的登记处；先登记后实现 |
| Typst | PDF 导出后端，以 Rust crate 内嵌；版本以 spec §2.8 为准 |
