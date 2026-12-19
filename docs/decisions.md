---
kind: record
owner: skahanium
review_when: 新增决策或决策被取代时
---

# 决策记录（ADR）

> 只记录对架构或范围产生实质影响、且推翻过先前假设的决策。常规冻结项见 [spec.md](spec.md)，选型理由见 [architecture.md](architecture.md) §5。

## 索引（ADR-0001 – ADR-0053）

> 每条旧 ADR 压成三字段存根（**状态 / 取代 / 决定** + 重估触发指针）；完整推理链（背景 / 选项 / 后果）在 git 历史里：`git show <tag>:docs/decisions.md`。
> **重估触发与判定结果只记在 [debt.md](debt.md)「ADR 重估触发」表**（维护规则 9），本文件只给指针、不复述条件。
> 流程 / 版本类规则（版本纪律、门禁分层、工具链钉版、v1.0.0 解绑）以 [AGENTS.md](../AGENTS.md) 为准。
> 零引用者整条删除（已删：ADR-0013——无 `ADR-0013` 字面引用，debt 重估表的已兑现行也已移除）；ADR-0031 虽零引用，但属流程类、按计划保留存根以指向 AGENTS.md 的现行版本纪律。

### ADR-0001 · 放弃 UOS 20 arm64 与 Linux 承诺

- 状态：接受 · 取代：无
- 决定：放弃 UOS 与 Linux 承诺，只做 macOS + Windows；macOS 为 v1 门槛，Windows 为 v1.1 门槛；Linux/UOS 列为社区方向，不作承诺。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0001）

### ADR-0002 · PDF 导出改用 Typst，删除 LaTeX/TeX

- 状态：接受 · 取代：无
- 决定：Typst 为唯一 PDF 后端；docx 仍走 Pandoc；删除 LaTeX/TeX 导出。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0002）

### ADR-0003 · 文件仍是唯一真相，事务型存储只用于写入协调

- 状态：接受 · 取代：无
- 决定：A 的渐进路线；B 明确拒绝；C 作为当前基线。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0003）

### ADR-0004 · R1 回退预案不启用

- 状态：接受 · 取代：无
- 决定：R1 回退预案保留为历史风险记录，不再作为实现路线；后续 ID 问题在现行块级模型内修复。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0004）

### ADR-0005 · 路径身份用 NFC，磁盘原形只用于 IO

- 状态：接受 · 取代：无
- 决定：NFC 只作身份键，磁盘原形用于 IO；重复 NFC 视为歧义；路径以 NFC 比较与索引；读写使用磁盘原形；同一 NFC 键对应多个真实文件时，相关链接标为悬空并记录扫描警告，禁止静默选一行。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0005）

### ADR-0006 · 原子写保留权限位，ACL/xattr 尽力而为

- 状态：接受 · 取代：无
- 决定：Unix mode 必须保留；macOS ACL/xattr 尽力复制；其他平台只承诺 mode；写入前记录目标 mode，临时文件设置相同 mode，失败则保存失败；macOS 用 `copyfile` 尽力复制 ACL/xattr，失败记录警告但不阻断保存；非 Unix 平台不承诺 ACL/xattr。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0006）

### ADR-0007 · 插件 caller/capability 延后到运行时落地

- 状态：接受 · 取代：无
- 决定：只做参数类型严格校验与文档写入范围收紧，运行时落地时再冻结鉴权契约；可选参数存在但类型错误一律 `INVALID_PARAMS`；`doc.save`、`doc.create`、`block.freeze`、`doc.reload` 统一文档路径闸门；`link.insert` 目标歧义返回悬空而不是假成功。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0007）

### ADR-0008 · 原子写不复制旧文件时间戳

- 状态：接受 · 取代：无
- 决定：只复制 ACL/xattr，不复制 stat/时间戳；mode 已单独保留；`copy_macos_metadata` 只传 `COPYFILE_ACL | COPYFILE_XATTR`；Unix mode 继续通过 `set_permissions` 保留；新文件 mtime 由本次写入自然产生。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0008）

### ADR-0009 · 类型注册表：`iris.yaml` 是身份来源，M1b 只读，`label` 入契约

- 状态：接受 · 取代：无
- 决定：`iris.yaml` 文件为唯一身份；属性定义 `key: <type>` 简写或 `{type,label?,options?}`；M1b 只读；malformed 降级；与 spec §2.5「`types`/`dialect`/`plugins.enabled` 是 vault 数据 schema，随文件迁移」一致：`iris…。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0010 · FTS5 与文件真相：块行存储、标题走 documents、短查询回退

- 状态：接受 · 取代：无
- 决定：B（tokenizer 沿用 architecture §5 的 FTS5 trigram 选型）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0010）

### ADR-0011 · 插件 caller/capability 契约冻结（细化 ADR-0007）

- 状态：接受 · 取代：无
- 决定：只冻结契约轮廓（调用方身份、能力声明、委托写入归因），不实现；契约轮廓：① 调用方分宿主（`Actor::User` / `Actor::Editor`）与插件（`pluginId`）两类；② 能力由命令可见性分栏（公共/内部）+ 插件 manifest 声明，插件只能调用公共命令，宿主不受限；③ 委托写入（`link.insert`…。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0011）

### ADR-0012 · 反向链接关联查询：扩展保留字段，不做图查询 DSL

- 状态：接受 · 取代：无
- 决定：扩展保留计算字段：`backlinks`（引用来源路径列表）+ `backlinks_count`（数量）；保留字段集增补 `backlinks`（`note_refs` 形态的来源路径列表，数据源 = 既有 links 索引的反链）与 `backlinks_count`（number）；`contains/in/is_empty` 等既有算子直接适用，`sort: backlinks_count desc` 可表达「高被引」。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0012）

### ADR-0014 · 视图本地状态落 `.iris/view_state.json`

- 状态：接受 · 取代：无
- 决定：`.iris/view_state.json`（键 = 视图路径 → 列/排序状态；可丢弃、删 `.iris/` 回默认）；列宽/排序/折叠跟随 vault 与视图路径，属 spec §2.1 的「本地状态」；落 `.iris/view_state.json`，删除可重建（铁律 1：可再生数据）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0014）

### ADR-0015 · 视图行字段投影含 `group`，行创建引入 `row_type`

- 状态：接受 · 取代：无
- 决定：修订契约：投影键集含 `group`；新增视图键 `row_type`（缺省从 where 的 `type =` 唯一候选推导），推导不出则 `INVALID_PARAMS`；`view.addRow` 预填可确定的等值条件并返回 `visible`。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0015）

### ADR-0016 · 导出过滤器：内核预处理 + 自有过滤器，不引入 pandoc-crossref

- 状态：接受 · 取代：无
- 决定：内核预处理 + 自有过滤器（Rust 侧完成锚点/剥离/展开/callout/交叉引用映射，编号取解析层计数）；过滤器语义在内核一次定义（与编辑器渲染共享 S1 的解析层计数，铁律 6 的一致性顺带成立）；Pandoc 只承担格式转换，不承担语义；不引入 pandoc-crossref 二进制（依赖最小化，架构 §5「依赖最小化」）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0016）

### ADR-0017 · 表格组件（R3）保底触发口径

- 状态：接受 · 取代：无
- 决定：冻结客观失败判据（丢合并/IME 破坏/撤销污染）+ 一条主观收敛时限；**客观判据**（任一命中即保底，不再投入全量）：① 合并/拆分往返丢数据（20 次随机合并/拆分后合并结构不一致）；② IME 组合输入破坏表结构或丢字；③ 表格内撤销污染正文（撤销跨出表格写坏其他字节）；④ 升格/降格违反「合并不丢」（spec §2.7）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0017）

### ADR-0018 · 视图/看板导出呈现：退化形态，行集不静态渲染

- 状态：接受 · 取代：无
- 决定：退化形态：说明文字照常，`iris` 块导出为代码块；行集不渲染；与「未知围栏退化为代码块」同一哲学（spec §2.7 S7 条）：`iris` 块是代码块，退化形态即自身；行集是可重建的派生数据，冻结进导出物会造成「文档与真相漂移」（vault 里查询已变、导出物还是旧表）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0018）

### ADR-0019 · 注册表编辑 UI 后移 M4+（消费 ADR-0013 的 M3 重估点）

- 状态：接受 · 取代：无
- 决定：后移 M4+，维持手编 + `INVALID_REGISTRY` 校验提示工作流；判据是「真实阻塞痛点」（plan §2 既定），本次未命中；M3 主线是导出，不为想象需求设计。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0019）

### ADR-0020 · 导出引擎留在 iris-core，typst 依赖由 `export-pdf` 特性门控（完整拆 crate 后移）

- 状态：接受 · 取代：无
- 决定：typst 依赖由 cargo 特性门控（默认开），完整拆 crate 后移；理由：拆 crate 需要把 `session.export_doc` / `export_assets_get` 与 `commands.rs` 的导出臂一并搬出内核（session 依赖 export，export 依赖 parser/path/erro…。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0020）

### ADR-0021 · 视觉基线重建分两段：v0.5.0 修缺陷、v0.6.0 改契约（含 520px 紧凑档的 spec-first 例外）

- 状态：接受 · 取代：无
- 决定：先补 spec §3.5 紧凑档条款（v0.37）再实现，偏离 S3.5 判据的字面；理由：S3.5 的「不改 spec §3.5」是**本次修复方案自定的收口规则**，目的是把需要改契约的工作集中到 v0.6.0 以便一次性评审；而 `docs/spec.md:11` 与铁律 3 是**仓库既有规则**，且 B 只**新增**一条未…。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0022 · 插图显示走 Tauri asset 协议，scope 按附件目录动态放行

- 状态：接受 · 取代：无
- 决定：启用 asset 协议，静态 scope 为空，`asset_url` 在返回路径前只把该附件所在目录加入运行时 scope；路径已由 `resolve_read_target` 做过 vault 边界/符号链接校验；`asset_url` 只放行该附件的父目录（递归），其他路径仍不可读。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0022）

### ADR-0023 · v0.5.1 收口：把 S3.5 的硬纪律变成门禁

- 状态：已被 ADR-0054（门禁载体） 取代 · 取代：ADR-0054（门禁载体）
- 决定：加门禁并**立即硬失败**，同一分支内清完全部存量（129 处）。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0024 · mermaid `htmlLabels` 退回编辑器侧，导出侧改写保留

- 状态：接受 · 取代：无
- 决定：退回该开关，只保留导出侧 `sanitizeMermaidSvgForExport`；；导出侧 Typst 对 foreignObject 出告警的问题由 `sanitizeMermaidSvgForExport` 解决（改写为 `text`/`tspan`，含 0×0 的退化分支，并有 `exportAssets.test.ts` 三项单测护航），不需要在编辑器侧关标签——关标签既没达到提交信息声称的效果，又引入了未被察觉的编辑器几何
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0024）

### ADR-0025 · v0.6.0 视觉契约重写：契约层先行，M4 只做实现层收口

- 状态：接受 · 取代：无
- 决定：先做 v0.6.0（M3b）契约层重写，M4 保持 v0.9.0 只做实现层收口。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0025）

### ADR-0026 · Windows 顶栏自绘：应用 chrome 拥有顶边（v0.6.2）

- 状态：接受 · 取代：无
- 决定：Windows 自绘标题栏（`decorations: false`）：应用 chrome 拥有顶边，窗口控制按钮画进 TopBar；去掉原生菜单栏，打开文件夹入口并入 TopBar。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0026）

### ADR-0027 · 语法标记显隐与 Markdown 语法体系从 M4 拆出：新建 v0.7.0（M3c），契约先行

- 状态：接受 · 取代：无
- 决定：新建 v0.7.0（M3c），契约先行（先 ADR + spec 条款，再实现），M4 范围相应缩减。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0027）

### ADR-0028 · v0.7.1 收口：门禁历史档案豁免、spec v0.43 自相矛盾收口与 frontmatter 呈现

- 状态：已被 ADR-0054（门禁历史档案豁免）/ ADR-0056（spec §6 口径） 取代 · 取代：ADR-0054（门禁历史档案豁免）/ ADR-0056（spec §6 口径）
- 决定：从 `main` 开 `v0.7.1` 补丁分支，按「门禁 → spec → 实现 → 证据 → 验收」顺序收口全部发现项。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0028）

### ADR-0029 · v0.8.0 章节编号改为应用级偏好（默认关）

- 状态：接受 · 取代：无
- 决定：在设置面板加应用级开关，**解析层继续计数**、呈现与导出按偏好决定是否使用（导出经新增可选参数 `numbering?`）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0029）

### ADR-0030 · v0.9.0「砚」设计兑现：结构靠面不靠线、选中靠面不靠色、浮层拿回一级投影

- 状态：接受 · 取代：无
- 决定：换 token 取值与层级策略 + 把质量判据写进门禁 + 合并侧栏为单窗格——机制不动，判据从「一致」扩到「可感知」。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0031 · 版本级别判据成文 + 版本分支名改 `branch-` 前缀

- 状态：已被 ADR-0054（门禁入口）；版本判据现行文本在 AGENTS.md 取代 · 取代：ADR-0054（门禁入口）；版本判据现行文本在 AGENTS.md
- 决定：成文三档判据（补丁 / 小版本 / 大版本，判据是契约面而非规模）+ 列明三条反模式 + 分支名加 `branch-` 前缀从结构上消除同名冲突，并让 `check-version.sh` 对旧式裸名**硬失败**（不静默回退 Cargo 版本）。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0032 · 门禁三层化 + CI 触发收敛

- 状态：已被 ADR-0054（三层与 CI 触发） 取代 · 取代：ADR-0054（三层与 CI 触发）
- 决定：三层化：`gates.sh --tier commit|behavior|release`（缺省 release，发布层 28 步一步不动）；CI 总是跑 commit、按变更集决定是否跑 behavior；不跑 release；修三处红。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0032）

### ADR-0033 · 区域结构线：面差为 0 的相邻区域用 1px 线划分

- 状态：接受 · 取代：无
- 决定：**只在面差为 0 的相邻区域之间加 1px 线**：顶栏底边、状态栏顶边、侧栏右边、右栏左边、侧栏视图分区顶边，线一律走 `--hairline`（`--line` 叠在 `--shell` 上实测 1.5:1——可见但安静）；已有纸白面 / `--raised` 面分隔处**不再加线**。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0033）

### ADR-0034 · v0.10.x 补丁口径：纸面层可感知判据 + 债台账 + 流程偏离

- 状态：已被 ADR-0054（门禁载体）；补丁口径现行文本在 AGENTS.md 取代 · 取代：ADR-0054（门禁载体）；补丁口径现行文本在 AGENTS.md
- 决定：**拆成两个补丁**：v0.10.1 只改文档与门禁脚本（只跑 commit 层，秒级、零应用代码风险）；v0.10.2 改实现（commit + behavior），门禁成为它的安全网。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0035 · 0.10.x 不做设计语言修订：纸面层的「土」推 M4

- 状态：接受 · 取代：无
- 决定：**0.10.x 只做「契约已写、实现未达标」的修正**（纸面层 18 处 token 空操作、焦点环纪律、LEGACY_ALLOW 收口），**设计语言修订全部推 M4 并登记为 M4 首批条目**。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0036 · M4 设计语言修订：面差判据 / hover 极性 / 焦点环 / 壳色 / 数据表格结构线

- 状态：接受 · 取代：无
- 决定：**按依赖链分组**：面差判据 → hover 极性 → 壳色提亮（三者强依赖）；焦点环与数据表格结构线独立。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0036）

### ADR-0037 · M4 新能力面契约：删除笔记 / ⌘F / 视图空态 / editor.focusMode

- 状态：接受 · 取代：无
- 决定：合写一篇，分四段。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0037）

### ADR-0038 · 搜索与顶栏入口整合：三搜索面合一 / 顶栏右簇拆分 / 命令面板精简 / 文件行日期列撤销

- 状态：接受 · 取代：无
- 决定：入口整合：统一搜索浮层（文档名 + 全文内容同屏分区）收编 ⌘P / ⌘⇧F / 侧栏筛选，侧栏留唯一搜索入口（假输入框 + ⌘P 角标）；顶栏右簇拆分（搜索按钮砍、导出与命令面板移到编辑区右缘竖直悬浮按钮列）；命令面板逐条精简；文件行日期列撤销。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0038）

### ADR-0039 · 列表呈现与缩进：渲染显示符号 / 编号 + Tab / Shift+Tab + 行首全角空格输入辅助

- 状态：接受 · 取代：无
- 决定：B（用户裁定：`（一）` 只是列表项正文，不做 C）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0039）

### ADR-0040 · Wikilink 写入策略：保留原文，转换归 1.x

- 状态：接受 · 取代：无
- 决定：保留已闭合 wikilink 原文，只剥未闭合补全触发符；读取识别与转换留 1.x 迁移。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0040）

### ADR-0041 · Math 块边界与 HTML 表导出门禁

- 状态：接受 · 取代：无
- 决定：B；表题注按“单行段落”同口径收紧编辑器；HTML 表导出对子集外构造显式失败（不静默丢内容）。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0041）

### ADR-0042 · v0.11.22 回归收口：代码区间、行内公式、表单基线、属性 tokenizer

- 状态：接受 · 取代：无
- 决定：。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0042）

### ADR-0043 · M5 语法体系地基：注册表 + 语法模型 + 双侧一致 + 门禁看守

- 状态：接受 · 取代：无
- 决定：。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0043）

### ADR-0044 · v0.12.0 收口修订：导出 reader 分工、frontmatter 导出策略与 I12 迁移期例外

- 状态：接受 · 取代：无
- 决定：。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0044）

### ADR-0045 · 块分隔的呈现：保留空行、渲染折叠（拒绝 Enter 单换行）

- 状态：接受 · 取代：无
- 决定：保留 `\n\n`，渲染视图把顶层块间空行折叠为零高；光标/选区进入该行、源码模式与 `preserveRaw` 时展开：零数据风险，与 Word / Obsidian 一致（**选定**）。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0046 · 开发环境钉版本 + AppleDouble 口径收口

- 状态：接受（规则现行文本在 [AGENTS.md](../AGENTS.md) 或仓库文件） · 取代：无
- 决定：全面收口：`.nvmrc` + `.npmrc`（engine-strict）+ `packageManager` 钉 pnpm + CI 改读 `.nvmrc` + `.gitignore` 补 `._*` / `__MACOSX/` + `reconcile_prefix` 补调 `is_ignored_file_name` + …。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0046）

### ADR-0047 · M5.5 收口与硬化：v0.12.1–4 退役、0.12.x 补丁序列重编与文档/债策略

- 状态：接受（规则现行文本在 [AGENTS.md](../AGENTS.md) 或仓库文件） · 取代：无
- 决定：。
- 重估触发：已触发·已兑现（判定记录见 git 历史：v0.12.20 版 debt.md）

### ADR-0048 · 编辑器 IR 单解析入口与 R7 换代

- 状态：接受 · 取代：无
- 决定：。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0048）

### ADR-0049 · 长任务执行与索引锁边界

- 状态：接受 · 取代：无
- 决定：命令执行元数据（`long_running`）+ 既有 `parts` 范式扩展：导出改吃 `parts` 锁外执行；`rebuild` 按批释放 index 锁；`open_vault` 的索引对账移出 session 锁；写路径逐步改 parts；不拆 Session、不引连接池；选定。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0049）

### ADR-0050 · GPU 利用边界：合成层卫生优先，WebGL/WebGPU 按场景引入

- 状态：接受 · 取代：无
- 决定：分三层：P0 测量（keydown→paint 与帧基线）；P1 合成层卫生（`contain`/`content-visibility` 精准使用、替换 box-shadow/width 过渡、修页边注布局抖动、图片 async，保持零全局 `will-change`）；P2 仅在**图谱/大图/PDF 预览**业务立项时评估 Ca…。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0050）

### ADR-0051 · GFM 外部符合度 oracle 降级为延后项

- 状态：接受 · 取代：无
- 决定：明确降级为延后项：把现有覆盖写实（固定夹具 / 注册表完备性 / 双侧对拍），外部 oracle 记为延后并给出四元组与触发条件；选定。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0051）

### ADR-0052 · 块分隔光标不落入 + 空白文档关闭即销毁

- 状态：接受 · 取代：无
- 决定：**纯选择集事务守卫**（`EditorState.transactionFilter`，选定）：只拦**不改文档**的事务，把落在可折叠分隔行上的**折叠光标**推到行进方向的边界；非空选区不动；文档变更事务（删除、输入法组合、编辑后光标留在被清空的行上）一律放行 → 删除语义零改动，一处实现覆盖方向键 / 词级 / 指针 / 拖拽…。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0052）

### ADR-0053 · v1.0.0 与阶段序列解耦：发布门槛改为独立立项

- 状态：接受（规则现行文本在 [AGENTS.md](../AGENTS.md) 或仓库文件） · 取代：无
- 决定：**解绑但保留**：v1.0.0 / v1.1 改为**未立项的发布门槛**，与阶段序列无推导关系；必要条件清单保留并标明「必要非充分、非进度清单」；立项须另立 ADR 并独立验收；平台承诺本身不变；选定。
- 重估触发：见 [debt.md](debt.md)「ADR 重估触发」表（0053）

---

## ADR-0054 · 门禁与证据机制重构：删载体、留判据

- 日期：2026-12-19
- 状态：接受（v0.12.21 补丁）
- 背景：门禁体系在 2026 年 12 月已积累 55 个 shell 脚本（19323 行）、8 个 `scripts/lib/` 共享文件与 31 个 `scripts/archive/` 历史脚本；其中 `check-design-consistency.sh` 单文件 3275 行、`check-doc-sync.sh` 1343 行、`check-boundaries.sh` 1334 行，内嵌 Python 与 bash 自检夹具各占一半。壳层解析器（`grep`/`sed`/`awk`）的判据与实现同在脚本里，跨语言（bash → python → node）合作靠管道拼接，导致：
  1. **载体比判据重**：`scripts/lib/evidence-out.sh` 的里程碑目录推导、`check-evidence-writes.sh` 的历史路径白名单、`gates.sh` 的 28 步数断言与步骤名快照、`gates.sh --self-test` 用来锁步骤名的夹具——这些只服务于「证明旧流程没变」，而不是「证明代码对」。
  2. **自检与诊断重叠**：`gates` 的 18 步 commit 层里有 6 个 `--self-test` 步骤，CI 实测 5 次失败来自 self-test 断言的步骤名快照（改一行注释即红），而不是产品缺陷。
  3. **历史证据路径硬编码**：4 个脚本各自实现「拒绝写历史证据目录」的白名单；证据目录推导依赖 `CURRENT_MILESTONE_DIR`，无当前里程碑时回退逻辑容易写错。
  4. **负载守卫是经验值**：`evidence-out.sh` 的机器负载守卫（`loadavg` 阈值）来源是 2025-11 一次 Spotlight 扫描的偶发慢 10–20%，不是可复现判据。
- 选项：
  - A. 维持现状：55 个脚本 + 7 层门禁继续累积；否决，脚本规模已超过产品代码的一半。
  - B. **统一到 `crates/xtask`（选定）**：所有门禁与工具（版本、边界、文档、设计、导出依赖、性能/规模、gen-vault、门禁编排）迁入一个新 workspace crate，唯一入口 `cargo run -p xtask -- <cmd>`；零新外部依赖（复用锁里的 `regex` / `sha2` / `walkdir`）。旧脚本在双跑对拍一致后删除（不归档）。
  - C. 保留 shell 只做「薄包装」：减少但不消除载体；否决，仍要维护两套解析器。
- 决定：B。具体处置：
  - **`crates/xtask`**：`version-check`、`boundaries`、`doc-check`、`design-check`、`export-deps`、`gates`、`perf`、`scale`、`gen-vault`、`verify-merge` 十个子命令；门禁规则的正/负夹具以 Rust 单测存在（`cargo test -p xtask`），不再有 `--self-test` 步骤。
  - **门禁三层改名**：`--tier commit`（机械检查）· `--tier behavior`（编译与行为）· `--tier release`（commit ∪ behavior ∪ 视觉回归）。**删除**「发布门恰 28 步」的步数断言、步骤名快照、`gates.txt` 活断言、里程碑证据目录推导、历史路径白名单（4 份）、机器负载守卫、SKIP 计数报表。
  - **保留**：`--out <file>` 写原始输出（缺省写 `target/iris-evidence/`；拒绝覆盖 git 已跟踪文件，除非 `--force`）、release 层的脏树守卫、strict 的 `^warning:` 零容忍（cargo/xtask 步骤）、SKIP 在非 `IRIS_ALLOW_SKIP=1` 时以 exit 3 失败（fail-closed）。
  - **证据**：`behavior` 层缺省把自己的原始输出写入 `target/iris-evidence/behavior-<tree>.txt`（`<tree>` = `git rev-parse HEAD^{tree}`）；合入前 `cargo run -p xtask -- verify-merge` 校验当前树的 evidence 存在且 `failed=0 skipped=0 ok=gates`。**不再维护 `docs/<里程碑>/evidence/` 历史证据目录**（按维护规则 8 已删）。
  - **CI**：见 ADR-0057。
- 后果：
  - 正面：判据可单测、可复用、可组合（规则报告带路径:行号）；门禁自身的维护成本大幅下降；跨语言解析器（`node`+`typescript`）仍保留，但只作为 `xtask` 的一个扫描库，不再暴露为待维护脚本。
  - 负面：`crates/xtask` 增加了约 4000 行 Rust；首次 `cargo run -p xtask -- ...` 需要先编译此 crate（Cargo 缓存命中后秒级）。旧脚本删除后，历史命令 `bash gates.sh` 不再可用——这是用户明确要求（删载体），不计入兼容性负担。
  - 可逆性：旧脚本全部可从 `87e8695` 检出；Rust 规则逐条对应旧脚本的规则编号与文案，必要时可平行比对。
  - **实测（2026-12-19）**：本地 warm `gates --tier commit` 11 步 28.8s；GitHub CI `commit` job 3m45s（含 checkout / pnpm / 缓存恢复）。SLA 目标（本地 warm ≤90s、CI ≤3 min）只作参考，不是硬验收门。
- 重估触发：
  - `crates/xtask` 的行数超过它替代的脚本 + Python 行数 → 说明 Rust 载体也不比脚本轻，应重新评估哪些规则应由 `xtask` 承担、哪些由产品内的测试承担；
  - `xtask` 成为需要频繁修改的「业务逻辑」而非规则载体 → 把规则迁回产品 crate 的 `#[test]`。

## ADR-0055 · PDF 导出黄金口径：删除 pypdf 对拍，保留 Typst 源与 docx 黄金

- 日期：2026-12-19
- 状态：接受（v0.12.21 补丁；**修订 AGENTS 铁律 8 的「PDF」一项**）
- 背景：
  - AGENTS 铁律 8 写「导出依赖锁定：Pandoc 与 Typst 版本固定；升级必须通过黄金样例（docx / typst 源 / PDF）」。
  - 实际实现里 PDF 的「黄金」由 `accept-m3-export.sh` 调用 `pypdf` 抽取 `tests/golden/m3-export/expected/fixture.pdf.txt` 的文本做对拍。这引入了一个 Python 依赖（`pypdf`），并且该期望文件只是文本抽取结果，不校验版式、字体嵌入或页面几何——它不是真正的 PDF 黄金。
  - 用户 2026-12-19 明确：**删除 `pypdf` 与 `tests/golden/m3-export/expected/fixture.pdf.txt`**。
- 选项：
  - A. 保留 pypdf 对拍（原计划建议）：与用户决定冲突，且引入 Python 依赖。
  - B. **删 PDF 文本对拍，保留 Typst 源与 docx 两件黄金**（选定）：Typst 源与 docx 由 `export_pipeline.rs` 的黄金断言覆盖；PDF 的编译成功与嵌入字体仍由 `export_pipeline.rs` 的 typst 断言（编译产出非空 PDF、字体嵌入）覆盖。
  - C. 把 pypdf 换成 Rust 的 PDF 文本抽取：没有现成依赖，且文本抽取不是版式黄金；否决。
- 决定：B。
  - 删除 `tests/golden/m3-export/expected/fixture.pdf.txt` 与 `pypdf` 相关安装/调用（CI 的 `pip install pypdf`、`accept-m3-export.sh` 里的 `pypdf` 分支）。
  - **铁律 8 修订为**：「导出依赖锁定：Pandoc 与 Typst 版本固定；升级必须通过黄金样例（docx / typst 源）。PDF 的文本抽取不作为黄金判据（见 ADR-0055）；PDF 编译成功、非空与字体嵌入由导出流水线测试覆盖。」
  - `docs/spec.md` §6 的 PDF 断言与相关条目同步（如仍有 pypdf 引用）。
- 后果：
  - 正面：CI 少装一个 Python 包；黄金样例回到「源码与结构」这一可维护的层面；不伪造「PDF 版式已校验」的假覆盖。
  - 负面：PDF 的**文本内容**（例如换行、分页后的文字顺序）没有黄金对拍；版式（字距、断行、字体）仍无自动化判据。登记为已知残余（见 [debt.md](debt.md)）。
  - 可逆性：从 `87e8695` 检出 `fixture.pdf.txt` 与旧脚本分支即可恢复 pypdf 对拍。
- 重估触发：
  - 需要验证 PDF 版式（字体嵌入、分页、断行）的回归 → 引入真正的版式黄金（比 `pypdf` 文本抽取更重）；
  - PDF 文本内容出现用户可见错乱 → 先补最小文本对拍。

## ADR-0056 · spec §6 变更记录压缩为每版本一行

- 日期：2026-12-19
- 状态：接受（v0.12.21 补丁；修订维护规则 3 的「§6 登记」粒度）
- 背景：`docs/spec.md` §6 现为 77 行、约 60 条逐次补丁的变更记录，每条含 200–600 字的背景与实测数字。这些是**历史**，第一手事实在 git 提交与 Adr 中；§6 的职责只是「让读者看到契约被谁改过、改到哪一版」。
- 选项：
  - A. 保持现状：继续随每次契约变更追加长段。
  - B. **压缩为每版本一行**（选定）：`| 日期 | 版本 | 摘要 |`，一行说明该版本对 spec 的修订要点；详细理由链回 ADR 或 git 提交。
  - C. 删除 §6：失去「契约变更清单」这一索引；否决。
- 决定：B。
  - §6 保留标题「变更记录」与表头；每版本（v0.xx）一行，列 `日期 | 版本 | 摘要`；摘要不超过两句。
  - 同步修订 `docs/README.md` 维护规则 3：「修改必须在 spec §6 登记」改为「修改必须在 spec §6 以**每版本一行**登记（日期 / 版本 / 摘要），详细理由写进 ADR 或提交信息」。
  - **版本级别判据不变**（AGENTS「版本级别怎么定」）：小版本仍要求「spec 有实质修订（§6 登记为新版本）」；压缩行不改变这一判据。
  - 铁律 3（数据模型改动须先更新 spec 并记录变更）不变，仍指 §6 的登记。
- 后果：§6 从 77 行降到约 12 行；契约变更的**来龙去脉**需要从 ADR/提交信息找，§6 只提供索引。可逆性：从 git 历史恢复旧文本。
- 重估触发：§6 再次超过 30 行（说明逐版本一行仍不够）→ 改为只列版本号与「见 git log」。

## ADR-0057 · GUI / E1 与 GUI 性能门禁的处置

- 日期：2026-12-19
- 状态：接受（v0.12.21 补丁）
- 背景：`perf-gui.sh`、`perf-release-blackbox.sh` 是 GUI 性能的显式验收脚本（E1 证据），需要显示会话与发布构建；它们从未进入 CI 或 behavior 层。`src/__tests__/App.test.tsx` 与若干 tsx 测试在 jsdom 里覆盖了「选区变化不重渲染」等交互不变量；视觉回归由保留的 `scripts/visual-regression.mjs` 承担（唯一非 Rust 工具，不进 CI）。
- 选项：
  - A. 把 GUI 性能迁进 `xtask` 并纳入 CI：CI runner 无显示会话，成本高且不稳（历史 nightly 已多次因 runner 环境失败）；否决。
  - B. **删除两个 GUI 性能脚本的载体，保留对应判据于测试与文档**（选定）：`perf-gui.sh` 的「选区变化不触发 App 重渲染」判据已在 `App.test.tsx`；`perf-release-blackbox.sh` 无调用方、无判据唯一来源，直接删除；GUI 性能的 E1 验收口径保留在 spec §4.1（作为「发布前显式验收」的口径，不设自动门）。
  - C. 保留脚本不删：与「删载体」目标冲突。
- 决定：B。
  - 删除 `perf-gui.sh`、`perf-release-blackbox.sh`、`perf-headless.sh`（后者判据并入 `xtask perf`）及 `scripts/lib` 的 `changed-tier.sh` 等全部共享库。
  - **不设** GUI 性能自动门；`xtask perf`只覆盖无头可测的 2k 性能与墙钟（见 xtask）。发布前的 GUI/E1 验收仍是人工显式动作，写入验收记录（不随版本入库）。
  - **视觉回归**保留 `scripts/visual-regression*.mjs` + 154 张基线作为唯一非 Rust 工具，**不进 CI**（基线绑定单台开发机，跨机器不可比），由 release 层调用。
  - CI 不再执行 GUI 性能；`heavy` job 只跑 `xtask scale`（20k/500MB 规模）与全量 `#[ignore]`。
- 后果：GUI 性能回归没有自动门（依赖发布前显式验收与 App.test 的交互不变量）；`perf-release-blackbox.sh` 的判据若曾有价值，其历史文本可从 `87e8695` 检出。
- 重估触发：出现可稳定在 CI runner 上复现的 GUI 性能判据 → 以 `xtask` 子命令 + 受控 runnable 重新引入。
