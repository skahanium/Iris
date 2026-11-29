# 术语表

术语的唯一解释。其他文档引用此处，不再复述。

| 术语 | 定义 |
|---|---|
| vault | 一个普通文件夹；打开它即打开全部数据 |
| M1a / M1b | 里程碑拆分：M1a = 身份与链接（v0.2.0，补丁 v0.2.1）；M1b = 属性、搜索与改链（v0.3.0） |
| closeout / 收口 | 阶段末的缺陷修复、证据重跑、文档收敛与版本合入；不是新功能阶段 |
| handoff / 交接 | 上一阶段交给下一阶段的入口、契约门槛、残余项与证据位置 |
| E1 | 真实应用进程 + 真实 vault + 磁盘/审计证据；应用级 DoD 必需 |
| E2 | 内核或会话级测试/集成；不替代 E1 |
| E3 | bench、代理或模拟；只能证明局部性能/逻辑，不能冒充 E1 |
| S | 环境性 SKIP（如无可挂载小卷）；不计入通过数，发布门需显式通过 |
| curated acceptance corpus | 仓库内人工构造的验收语料（`dogfood/m1a`）；不是真实个人 dogfood |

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
| 文本内核 / kernel | 由文件推导结构的无头逻辑：fs、parser、identity、index、resolver、query、search、export、commands |
| 外壳 / shell | Tauri WebView 中的界面与编辑器，只消费内核 |
| 三形态 | 每个语法扩展必须具备：CommonMark 退化、Iris 渲染、导出映射（Typst / docx） |
| 退化 | 在非 Iris 渲染器中可读、无害的呈现 |
| 方言 / dialect | Iris 在 GFM 之上的扩展语法集合，版本记于 `iris.yaml` |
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
