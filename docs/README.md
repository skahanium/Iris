# Iris 文档

> 文档只保留**活契约与当前阶段**：整体方针规划类文档 + 当前阶段（M5 / M5.5）的施工/验收记录。
> 已收口阶段的施工、总结与历史证据**直接删除，不归档**（维护规则 8）；历史完整保存在 git tag 与提交信息中，需要时从 tag 检出。任何事实只在一处定义，其余引用。

## 活文档（当前有效）

| 文档 | 回答的问题 | 读者 |
|---|---|---|
| [vision.md](vision.md) | 为什么做、给谁、什么算成功 | 作者、贡献者 |
| [platforms.md](platforms.md) | 支持哪些平台、如何验收 | 作者、贡献者 |
| [spec.md](spec.md) | 数据/交互契约、预算、兼容性（v0.50） | 实现者、AI |
| [architecture.md](architecture.md) | 内核边界、选型与缺口 | 实现者、评审者 |
| [roadmap.md](roadmap.md) | 里程碑、版本、发布标准 | 作者、贡献者 |
| [commands.md](commands.md) | 命令/事件目录、可见性 | 实现者、插件作者 |
| [decisions.md](decisions.md) | 被推翻的假设与重估时点 | 作者、贡献者 |
| [debt.md](debt.md) | 技术债的唯一台账（A/B/C 三类、门禁盲区、ADR 重估触发逐条判定） | 作者、评审者 |
| [glossary.md](glossary.md) | 术语的唯一解释 | 所有人 |
| [design/README.md](design/README.md) | 「砚」设计基线与视觉契约边界（mockup / 视觉基线是门禁输入） | 实现者、评审者 |

## 当前阶段

| 阶段 | 入口 | 说明 |
|---|---|---|
| M5 语法体系地基 | [m5/README.md](m5/README.md) · [plan](m5/plan.md) · [hardening](m5/hardening.md) · [dogfood](m5/dogfood.md) | **当前阶段**：v0.12.0/v0.12.5/v0.12.6/v0.12.7/v0.12.8/v0.12.9/v0.12.10/v0.12.11/v0.12.12/v0.12.13/v0.12.14/v0.12.15/v0.12.16/v0.12.17 已交付；v0.12.18 已完成（分支 `branch-v0.12.18`，未合入、未打 tag）；v0.12.19 已完成（分支 `branch-v0.12.19`，未合入、未打 tag；cargo/视觉待基线机）；v0.12.20 B7c 进行中（分支 `branch-v0.12.20`）；v0.12.1–4 未发布退役（ADR-0047） |
| M5.5 收口与硬化 | [m5/hardening.md](m5/hardening.md) · [plan](m5/plan.md) | **当前子阶段**（v0.12.7–v0.12.20，0.12.x 补丁序列；不是新里程碑）。版本状态唯一记载是 [roadmap.md §1.3](roadmap.md)；证据落 [m5/evidence/](m5/evidence/) |

历史阶段（M0–M4）的入口、计划、验收、结果文档与历史证据已按维护规则 8 删除；版本史实见 roadmap §1.3 与 git tag，档案内容见 git 提交历史。

## 推荐阅读顺序

1. **vision**：为什么值得做。
2. **platforms**：承诺边界。
3. **spec**：不可妥协的契约。
4. **architecture**：内核与选型。
5. **roadmap**：节奏与版本。
6. **当前阶段入口**：M5 / M5.5 看 [m5/README.md](m5/README.md)、[m5/hardening.md](m5/hardening.md) 与 [m5/plan.md](m5/plan.md)。
7. **decisions / debt / glossary**：决策、债与术语。

## 维护规则

1. **单一事实来源**：事实只定义一处；看到重复即缺陷。验收结论只在验收档案、性能/残余只在结果档案，版本状态只在 roadmap §1.3。
2. **改动顺序**：vision → platforms → spec → architecture → roadmap → decisions → glossary / AGENTS；实施文档最后同步。
3. **冻结项**：修改必须在 spec §6 登记；命令变化先更新 [commands.md](commands.md)；重大取舍进 architecture 或 decisions。
4. **可验证**：文档中的“必须”都要有测试、bench 或 E1 证据对应。
5. **文档中文，标识符英文**；不引入 UI 组件库默认皮肤。
6. **阶段文档不覆盖契约**：与 spec 冲突时以 spec 为准，先修 spec 再修阶段文档。
7. **版本隔离**：每次开发从 `main` 新建 `branch-vMAJOR.MINOR.PATCH` 分支（v0.9.1 起带 `branch-` 前缀；裸 `vX.Y.Z` 与同名 tag 冲突 → `refname is ambiguous`）；版本号五处同步（`Cargo.toml` / `package.json` / `src-tauri/tauri.conf.json` / `AGENTS.md` / `Cargo.lock` 的全部 workspace 成员），规则见 [AGENTS.md](../AGENTS.md)，由 `scripts/check-version.sh` 门禁校验。**例外（v0.12.10 起）**：不改应用运行时行为的纯文档/规则/门禁/CI 改动可直接在 `main` 提交（不新建版本分支、不 bump、不写 evidence、不打 tag）；commit 门禁照跑。
8. **历史即删，不归档**：阶段收口后（或不再是当前阶段时），该阶段的施工、验收、总结文档与历史证据**直接删除**——不移 `archive/`、不加归档 banner；历史完整保存在 git tag 与提交信息中，需要时从 tag 检出，不以文档形态囤积。存活文档中残留的旧 `docs/m*/…` 路径是历史指针，不再改写（`check-doc-links` 只校验真实链接，反引号路径不检查——见 [debt.md](debt.md) B43 的定案）。**当前阶段**的证据仍按版本目录入库（`docs/<当前里程碑>/evidence/vX.Y.Z`），已入库证据不用新脚本覆盖，脚本侧由 `scripts/lib/evidence-out.sh` 守卫（缺省写临时目录；显式指向已入库证据目录时拒绝执行），并由 `scripts/check-evidence-writes.sh` 门禁禁止任何脚本写死证据路径（已入 `gates.sh` 与 CI）。
9. **债只记一处**：技术债（含「已知残余」「待办」「重估触发」的判定结果）**只记在 [debt.md](debt.md)**；其余文档提到残余时一律引用该文件、不复述细节与数字。这一条把设计文档已自认但未推广的自律（`docs/design/README.md`「复述就会再次漂移…改为只指向该节、不复述数字」）落成全局规则——视觉基线张数曾被复述 49 处 / 19 个文件，「28 步」30+ 处 / 15 个文件。
10. **状态行与 tag 一致**：版本分支合入前，`docs/README.md` 与本里程碑 README 的「状态」行必须与 `git tag` 的事实一致（已合入 / 已打 tag / 未合入 / 未打 tag 四种表述二选一并写日期）。**补丁 tag 合入后补打、不阻塞合入**（v0.12.10 起）：合入时写「已合入，未打 tag」，补打后在合入提交上打 annotated tag 并改「已合入，tag 保留」。v0.9.1 曾出现「三处文档写『待验收合入』、tag 里没有 v0.9.1、证据却已入库」的错位，没有任何门禁发现；v0.11.17 又出现反向同型（tag 已打、roadmap 仍写「进行中」）。规则 27 对 roadmap §1.3 的分支名列双向对拍 tag 事实，含「进行中但 tag 已存在」。
11. **阶段收口不构成 v1.0.0 准入**：v1.0.0 与 v1.1 是**未立项**的发布门槛，不由 0.x 序列推导（[ADR-0053](decisions.md)）；阶段文档、状态行与 roadmap 不得把阶段进度绑定到 v1.0.0（禁止措辞清单与机械断言见 `scripts/check-doc-sync.sh` 规则 28 与 [ADR-0053](decisions.md)），立项须另立 ADR 并独立验收。
