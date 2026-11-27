# Iris 文档

六份核心文档 + 命令目录 + 施工方案 + 一份术语表，每份只回答一个问题，互不重复：

| 文档 | 回答的问题 | 主要读者 |
|---|---|---|
| [vision.md](vision.md) | 为什么做、给谁、什么算成功 | 作者、贡献者、潜在用户 |
| [platforms.md](platforms.md) | 支持哪些平台、各平台如何验收 | 作者、贡献者 |
| [spec.md](spec.md) | 数据长什么样、交互如何定义、什么不可妥协 | 实现者、AI 协作 |
| [architecture.md](architecture.md) | 系统如何拼装、每块为何这样选、内核边界在哪 | 实现者、评审者 |
| [roadmap.md](roadmap.md) | 先做什么、怎样算做完、以后补什么 | 作者、贡献者 |
| [commands.md](commands.md) | 命令与事件的目录、参数与可见性 | 实现者、插件作者 |
| [m0/](m0/README.md) | M0 的六份施工方案（S0–S5）与[验收档案](m0/acceptance.md) | 实现者、AI 协作 |
| [m1a/](m1a/README.md) | M1a 的七份分步方案（S0–S6）与设计/验收口径 | 实现者、AI 协作 |
| [decisions.md](decisions.md) | 哪些假设被推翻过、为什么、何时重估 | 作者、贡献者 |
| [glossary.md](glossary.md) | 术语的唯一解释 | 所有人 |

## 推荐阅读顺序

1. **vision** —— 理解赌注：为什么这三层能解耦，为什么是现在。
2. **platforms** —— 理解边界：macOS / Windows 的承诺与验收。
3. **spec** —— 理解契约：数据模型、身份规则、方言、交互与预算。
4. **architecture** —— 理解实现：内核与外壳、选型取舍、缺口预留。
5. **roadmap** —— 理解节奏：里程碑、验收、发布标准。
6. **decisions** —— 理解历史：哪些决定改过，为什么。
7. **m0/** —— 施工：六份纵向薄片与各自的验收。

## 维护规则

1. **单一事实来源**：任何事实只在一处定义，其余文档引用它。看到重复即视为缺陷。
2. **改动顺序**：vision（为什么变了）→ platforms（边界变了）→ spec（契约变了）→ architecture（实现变了）→ roadmap（节奏变了）→ decisions（推翻过什么）→ glossary / AGENTS.md。
3. **冻结项的修改**必须在 spec 的变更记录登记；重大技术取舍在 architecture 选型章或 decisions.md 记录；命令变化更新 commands.md。
4. **可验证**：文档中的"必须"都要有对应的验收方式（测试、基准或演示）。
5. 文档用中文；代码标识符用英文。
6. **施工方案不覆盖契约**：`m0/` 与 spec 冲突时以 spec 为准，并先修 spec 再修方案。
7. **版本隔离**：每次开发必须从 `main` 新建版本分支 `vMAJOR.MINOR.PATCH`，大/小/补丁版本一律如此；版本号在根 `Cargo.toml`、`package.json`、`src-tauri/tauri.conf.json` 三处同步，规则见 [AGENTS.md](../AGENTS.md)。
