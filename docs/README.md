---
kind: contract
owner: skahanium
review_when: 文档增删、分类或维护规则变更时
---

# Iris 文档

本文回答：有哪些文档、每篇回答什么、不回答什么、何时更新，以及文档的维护规则。
本文不回答：怎么写文档（见 [writing.md](writing.md)）；版本与分支纪律（见 [AGENTS.md](../AGENTS.md)）。

文档分三类：**契约类**（只能更正）、**记录类**（只增不改）、**阶段类**（到期删除）。分类与写法见 [writing.md](writing.md)。

## 文档地图

| 文档 | 类别 | 回答的问题 | 不回答什么（去哪里看） |
|---|---|---|---|
| [vision.md](vision.md) | contract | 为什么做、给谁、什么算成功 | 数据与交互细节（spec）；选型（architecture） |
| [platforms.md](platforms.md) | contract | 支持哪些平台、如何验收 | 路径与文件规则（spec §2.9）；选型理由（architecture §5） |
| [spec.md](spec.md) | contract | 数据与交互契约、预算、兼容性（当前 v0.70） | 理由与历史（decisions）；模块边界（architecture） |
| [plugins.md](plugins.md) | contract | 插件契约：身份与 manifest、启用与授权、能力网关、数据位置、命令、UI、运行时、安全模式 | 选型与 crate 边界（architecture / ADR-0059）；交互交叉条款（spec §2.5、§3.2） |
| [architecture.md](architecture.md) | contract | 模块边界、管线、选型与开放缺口 | 契约条款（spec）；为什么这样选（decisions） |
| [roadmap.md](roadmap.md) | contract | 版本状态（§1.3）与发布门槛 | 逐版变更理由（decisions）；债务（debt） |
| [commands.md](commands.md) | contract | 命令与事件目录、可见性 | 交互行为（spec §3.2） |
| [decisions.md](decisions.md) | record | 被推翻的假设、决定、重估触发 | 技术债（debt）；现行文本（spec / architecture） |
| [debt.md](debt.md) | record | 技术债与门禁盲区的唯一台账 | 决策理由（decisions） |
| [spec-history.md](spec-history.md) | record | spec 每版改了什么（日期 / 版本 / 摘要） | 契约条款（spec）；理由链（decisions） |
| [glossary.md](glossary.md) | contract | 术语的唯一解释 | 实现细节（spec） |
| [design/README.md](design/README.md) | contract | 「砚」设计资产与视觉回归的当前口径 | 视觉契约条款（spec §3.5） |
| [manual.md](manual.md) | contract | 怎么安装、打开 vault、写作、用视图、导出、常见问题 | 契约条款（spec）；平台承诺与验收（platforms）；迁移（migration）；决策与债项（decisions / debt） |
| [migration.md](migration.md) | contract | 怎么把 Obsidian vault 迁到 Iris、注意事项与自查 | 契约条款（spec §5）；怎么用 Iris（manual）；平台承诺（platforms） |
| [release-process.md](release-process.md) | contract | 版本从分支到 main 与 tag 的步骤、门禁三层、打包与随包许可义务 | 契约条款（spec）；版本级别判据与分支命名（AGENTS）；发布门槛立项（decisions ADR-0053） |
| [writing.md](writing.md) | contract | 文档分类、frontmatter 与写作规范 | 文档清单（本文件） |

## 当前阶段

**当前阶段：v0.16.8（设置内搜索与收口，补丁）进行中（branch-v0.16.8，未合入）**——结论已迁入 [spec.md](spec.md) v0.70、[manual.md](manual.md) 与 [roadmap.md §1.3](roadmap.md)；设置面板分步规划见 [settings/README.md](settings/README.md)（阶段收口时按维护规则 8 删除）。v0.16.7（类型注册表只读查看，补丁）已合入并打 tag（tag 保留）：结论已迁入 [spec.md](spec.md) v0.69。v0.16.6（插件空态指引与「关于与诊断」，补丁）已合入并打 tag（tag 保留）：结论已迁入 [spec.md](spec.md) v0.68。v0.16.5（「命令与快捷键」只读页签，补丁）已合入并打 tag（tag 保留）：结论已迁入 [spec.md](spec.md) v0.67。v0.16.4（设置面板步 1–3 审视修复，补丁）已合入并打 tag（tag 保留）：契约面不变，spec 仍 v0.66。v0.16.3（「索引与维护」页签，补丁）已合入并打 tag（tag 保留）：结论已迁入 [spec.md](spec.md) v0.66、[manual.md](manual.md) 与 [roadmap.md §1.3](roadmap.md)。v0.16.2（「文件与库」页签，补丁）已交付并合入：结论已迁入 [spec.md](spec.md) v0.65 与 [manual.md](manual.md)。v0.16.1（设置面板骨架拆分与外观页签重排，补丁）已交付并合入：结论已迁入 [spec.md](spec.md) v0.64、[commands.md](commands.md) 与 [manual.md](manual.md)。v0.16.0（首屏「扉页」与启动自动开库，小版本）已交付并合入：结论已迁入 [spec.md](spec.md) v0.63、[decisions.md](decisions.md) ADR-0070、[design/README.md](design/README.md) 与 [manual.md](manual.md)；阶段文档按维护规则 8 已删除（历史从 git 提交检出）。v0.15.2（视图能力强化与 HTML 注释呈现改造，补丁）已交付并合入：结论已迁入 [spec.md](spec.md) v0.58–v0.62、[ADR-0069](decisions.md) 与 [commands.md](commands.md)；阶段文档按维护规则 8 已删除（历史从 git 提交检出）。v0.15.0（Markdown 语法与排版体系系统整治，小版本）已交付并合入（阶段 0–4 全部完成）：结论已迁入 [spec.md](spec.md) v0.57、[ADR-0066](decisions.md)–[ADR-0068](decisions.md) 与 [debt.md](debt.md)；阶段规划与审计文档按维护规则 8 已删除（历史从 git 提交检出）。M6（含 M6-7、M6-8 子阶段）已于 v0.14.0 收口（[ADR-0065](decisions.md)）；按维护规则 8，`docs/m6/` 已删除，档案内容按 `git show <commit>:<path>` 从 git 提交历史检出。插件 API 自 v0.14.0 起冻结（[plugins.md](plugins.md) §11、[ADR-0064](decisions.md)）。版本状态唯一记载是 [roadmap.md §1.3](roadmap.md)。v1.0.0 / v1.1 发布门槛未立项（用户裁定长期不立项，[ADR-0053](decisions.md)）。

历史阶段的文档与证据已按维护规则 8 删除。需要时从 git 检出：`git show <删除提交的父提交>:docs/<path>`（收口 tag 打在删除之后的合入提交上，`git show <tag>:docs/<path>` 检不出已删的阶段文档）。

## 推荐阅读顺序

1. **vision**：为什么值得做。
2. **platforms**：承诺边界。
3. **spec**：不可妥协的契约。
4. **architecture**：内核与选型。
5. **roadmap**：节奏与版本。
6. **decisions / debt / glossary**：决策、债与术语。

## 维护规则

1. **单一事实来源**：事实只定义一处；看到重复即缺陷。版本状态只在 roadmap §1.3，债务只在 debt.md，术语只在 glossary.md。
2. **改动顺序**：vision → platforms → spec → architecture → roadmap → decisions → glossary / AGENTS；实施文档最后同步。
3. **冻结项**：修改必须在 [spec-history.md](spec-history.md) 登记——每版本一行（日期 / 版本 / 摘要，[ADR-0056](decisions.md)），详细理由写进 ADR 或提交信息；命令变化先更新 [commands.md](commands.md)；重大取舍进 architecture 或 decisions。
4. **可验证**：文档中的「必须」都要有测试、bench 或 E1 证据对应。
5. **文档中文，标识符英文**；不引入 UI 组件库默认皮肤。
6. **阶段文档不覆盖契约**：与 spec 冲突时以 spec 为准，先修 spec 再修阶段文档。
7. **版本隔离**：每次开发从 `main` 新建 `branch-vMAJOR.MINOR.PATCH` 分支；版本号五处同步，规则见 [AGENTS.md](../AGENTS.md)，由 `xtask version-check` 门禁校验。**例外**：不改应用运行时行为的纯文档/规则/门禁/CI 改动可直接在 `main` 提交（不新建版本分支、不 bump、不写 evidence、不打 tag）；commit 门禁照跑。
8. **阶段文档到期即删，不归档**：阶段收口后（或不再是当前阶段时），该阶段的施工、验收、总结文档与历史证据直接删除——不移 `archive/`、不加归档标记。历史完整保存在 git tag 与提交信息中，需要时从 tag 检出。**删除提交必须声明结论归宿**（结论已写入哪篇契约文档或哪条 ADR）；无归宿声明不得删。
9. **各记一处**：技术债（含「已知残余」「待办」的处置与判定结果）只记在 [debt.md](debt.md)；每条 ADR 的决定、现行文本与**重估触发**只记在 [decisions.md](decisions.md)。其余文档提到残余时一律引用 debt.md，不复述细节与数字。
10. **状态行与 tag 一致**：版本分支合入前，状态行必须与 `git tag` 的事实一致。**补丁 tag 合入后补打、不阻塞合入**（v0.12.10 起）：合入时写「已合入，未打 tag」，补打后改「已合入，tag 保留」。规则 27 对 roadmap §1.3 的分支名列双向对拍 tag 事实。
11. **阶段收口不构成 v1.0.0 准入**：v1.0.0 与 v1.1 是未立项的发布门槛，不由 0.x 序列推导（[ADR-0053](decisions.md)）；阶段文档、状态行与 roadmap 不得把阶段进度绑定到 v1.0.0。
12. **每篇文档有生命周期**：`docs/**` 下每篇文档头部必须有 `kind` / `owner` / `review_when` 三个字段（[writing.md](writing.md)）。根 `README.md` 与 `AGENTS.md` 是流程入口，不写 frontmatter、不进 D1。`transient` 的 `review_when` 满足后必须删除。违反由 `xtask doc-check` D1 阻断。
