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
| [spec.md](spec.md) | contract | 数据与交互契约、预算、兼容性（当前 v0.52） | 理由与历史（decisions）；模块边界（architecture） |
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
| [m6/](m6/README.md) | transient | M6 阶段规划（含 M6-7、M6-8 子阶段）与施工文档 | 契约条款（spec / architecture / commands）；债项判定（debt） |

## 当前阶段

**当前里程碑 M6**（已立项，[ADR-0058](decisions.md)）：M6-0 至 M6-6 已完成（v0.13.2 已合入 `main`）；M6-7 已完成（`branch-v0.13.3`，A–E 五个子阶段，已合入 `main`）；M6-8A 已完成（契约条款域与 `iris-plugin-host` 骨架）；M6-8B 已完成（manifest 准入、授权存储与宿主管理面）；M6-8C 已完成（QuickJS 运行时、每插件一线程一运行时与异步宿主桥）；M6-8D 已完成（公共命令对插件开放、写入 Actor 与插件命令命名空间）；M6-8A–D 已回顾审视并修正（激活接线与安全模式的启动标志已落地，设置页及其余入口随 08H）；M6-8E 已完成（文件网关 fs / ext / data / cache，`iris.call` 固定方法面）；M6-8F 已完成（network 网关 `net.fetch` 与 secure-storage 网关 `secrets.*`，契约补 manifest `networkAllow` 与网关错误码）；M6-8G 已完成（声明式渲染树与围栏渲染器、状态栏插槽、事件邮箱与 `iris.on`）；M6-8H 已完成（设置页插件管理与安全模式、fixture 插件端到端与视觉验收），M6-8 组完成并已合入 `main`（v0.13.3）；M6-9 已完成并已合入 `main`（`branch-v0.13.4`：记录口径与留档、GUI 测量装置、C41、C45、test-hook 自动开档修复、Esc 断言竞态修复、新增债项 G26），M6-10 已完成并已合入 `main`（v0.13.5：用户手册、迁移指南、发布流程、issue 模板、许可决定 ADR-0063、G13 如实记录、新增 C50 / B51 / G28）；M6-11（SDK 与插件 API 冻结）进行中（`branch-v0.14.0`：按 ADR-0064 前置交付，不立项 v1.0.0）。阶段、子阶段与依赖见 [m6/README.md](m6/README.md)，施工文档在 `docs/m6/`，按维护规则 8 到期删除。版本状态唯一记载是 [roadmap.md §1.3](roadmap.md)。M6 收口不构成 v1.0.0 准入（[ADR-0053](decisions.md)）。

历史阶段的文档与证据已按维护规则 8 删除。需要时从 git 检出：`git show <tag>:docs/<path>`。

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
