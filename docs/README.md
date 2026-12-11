# Iris 文档

> 文档按**生命周期**组织：活契约 → 阶段入口/验收 → 历史归档。任何事实只在一处定义，其余引用。

## 活文档（当前有效）

| 文档 | 回答的问题 | 读者 |
|---|---|---|
| [vision.md](vision.md) | 为什么做、给谁、什么算成功 | 作者、贡献者 |
| [platforms.md](platforms.md) | 支持哪些平台、如何验收 | 作者、贡献者 |
| [spec.md](spec.md) | 数据/交互契约、预算、兼容性（v0.48） | 实现者、AI |
| [architecture.md](architecture.md) | 内核边界、选型与缺口 | 实现者、评审者 |
| [roadmap.md](roadmap.md) | 里程碑、版本、发布标准 | 作者、贡献者 |
| [commands.md](commands.md) | 命令/事件目录、可见性 | 实现者、插件作者 |
| [decisions.md](decisions.md) | 被推翻的假设与重估时点 | 作者、贡献者 |
| [debt.md](debt.md) | 技术债的唯一台账（A/B/C 三类、门禁盲区、37 个 ADR 的 46 条重估触发逐条判定） | 作者、评审者 |
| [glossary.md](glossary.md) | 术语的唯一解释 | 所有人 |

## 阶段入口与验收

| 阶段 | 入口 | 验收/结果 | 归档 |
|---|---|---|---|
| M0 | [m0/README.md](m0/README.md) | [m0/acceptance.md](m0/acceptance.md)、[m0/results.md](m0/results.md) | M0 施工文档保留原位，**历史记录，非当前契约** |
| M1a | [m1a/README.md](m1a/README.md) | [m1a/acceptance.md](m1a/acceptance.md)、[m1a/results.md](m1a/results.md)、[证据 manifest](m1a/evidence/README.md) | [m1a/archive/](m1a/archive/)（S0–S6 施工记录） |
| M1b | [m1b/README.md](m1b/README.md) · [分步计划](m1b/plan.md) · [验收](m1b/acceptance.md) | S0–S6 完成，技术验收通过；DoD 真实文献 PARTIAL/curated | 步骤文档已归档到 [m1b/archive/](m1b/archive/) |
| M2 | [m2/README.md](m2/README.md) · [分步计划](m2/plan.md) · [验收](m2/acceptance.md) · [结果](m2/results.md) | S0–S6 完成，技术验收通过（v0.4.0）；v0.4.1 收口补丁 + v0.4.2 自检补丁已合入（tag 不动）；DoD 为 curated 语料，真实个人 dogfood 顺延 M4。证据 manifest：[m2/evidence/README.md](m2/evidence/README.md) | 步骤文档已归档到 [m2/archive/](m2/archive/) |
| M3 | [m3/README.md](m3/README.md) · [分步计划](m3/plan.md) · [验收](m3/acceptance.md) · [结果](m3/results.md) | **S0–S7 完成（2026-12-06，契约 spec（v0.42）），M3（macOS）技术验收通过**：S0 dogfood/契约/语料/设计；S1 方言内核/只读/note_ref；S2 导出管线（黄金样例三件套）；S3 公式与绘图渲染 + SVG 预渲染通道；S3.5 视觉修复与视觉回归基建；S4 长文组件（callout/题注/交叉引用/脚注）；S5 表格组件（全量路径，R3 关闭）；S6 导出 UI（浮层三态/黄金回归/全链路彩排）；S7 DoD 真实报告导出 docx + PDF 无需手工修补、验收/证据/文档收口。真实个人 dogfood 顺延 M4 | S0–S6 步骤文档已归档到 [m3/archive/](m3/archive/)；S7 收口记录 [m3/s7-closeout.md](m3/s7-closeout.md) |
| M3c | [m3c/README.md](m3c/README.md) · [验收](m3c/acceptance.md) · [结果](m3c/results.md) | **v0.7.0 已合入 `main` 并打 tag；收口补丁 v0.7.1（本分支）完成**：门禁先行（当前里程碑变量化 / 历史档案豁免 / 设计规则 13）、契约 spec（v0.44）与 ADR-0028、frontmatter 折叠、让位收窄为实际替换区间、围栏与 Setext 折叠、单元格内联子集收口、内核任务列表块、视觉基线真正覆盖新语法（57 张零容差复验）、E1 三脚本与 perf 证据入库；订正补丁 v0.7.2 订正 results.md 两处事实错误并补最终树 perf 复测与长文输入延迟证据；v0.7.3 订正残余表第 3 条（frontmatter 索引标错实为已实现）与两条措辞，并给 `perf-longform-input.sh` 补证据绑定；v0.7.4 订正 E1 `theme_attr` 归档值与 §2/§5 的版本、推送陈述 | 施工记录在版本分支提交信息中（无独立 archive/） |
| M3d | [m3d/README.md](m3d/README.md) · [验收](m3d/acceptance.md) · [结果](m3d/results.md) | **v0.8.0–v0.8.1 已合入 `main` 并打 tag**：设置面板新增「章节编号」开关（**默认关**），编辑器 / 交叉引用 / 导出三处同源关闭，只作用于章编号线；契约 spec（v0.45）+ [ADR-0029](decisions.md) | 施工记录在版本分支提交信息中（无独立 archive/） |
| M3e | [m3e/README.md](m3e/README.md) · [验收](m3e/acceptance.md) · [结果](m3e/results.md) | **v0.9.0 已合入 `main` 并打 tag；补丁 v0.9.1 已于 2026-12-10 合入 `main` 并打 tag**（[debt.md](debt.md) §0.1）：v0.9.0 =「砚」设计兑现——外壳零结构线、面差可分辨、hover 可见、朱砂只用于引用与当前块、字号真层级、浮层一级投影、侧栏合并单窗格，质量判据入门禁；契约 spec（v0.46）+ [ADR-0030](decisions.md) | 施工记录在版本分支提交信息中（无独立 archive/） |
| M3f | [m3f/README.md](m3f/README.md) · [plan](m3f/plan.md) | **v0.10.0 / v0.10.1 / v0.10.2 已于 2026-12-10 线性合入 `main` 并打 annotated tag**：面差为 0 的相邻区域（顶栏底边 / 状态栏顶边 / 侧栏右边 / 右栏左边 / 视图分区顶边）用 1px `--hairline` 划分 + 树内父子引导竖线落地 + 规则 16 改位置白名单并堵三个漏洞；契约 spec（v0.48）+ [ADR-0033](decisions.md) | 施工记录在版本分支提交信息中（无独立 archive/） |
| M4 | [m4/README.md](m4/README.md) · [plan](m4/plan.md) | **v0.11.0–v0.11.3 已合入 `main`、未打 tag**（无独立 release 证据，见 [debt.md](debt.md) §0.5）；**v0.11.4 / v0.11.5 / v0.11.6 已合入 `main` 并打 annotated tag**；**v0.11.7–v0.11.12 已合入 `main`、未打 tag**（无独立 release 证据，见 [debt.md](debt.md) §0.5）；**v0.11.13（契约订正 + 序列收口）已合入 `main` 并打 annotated tag**；**v0.11.14（发布门自检修复）、v0.11.15（perf 脚本机器负载守卫）与 v0.11.16（前端数组 memo 化）已合入 `main` 并打 annotated tag**：设计语言修订（面差判据 / hover 极性 / 焦点环去朱砂 / 壳色 / 数据表格结构线）+ 新能力面（设置面板扩项 / 字体随包 / 删除笔记 / ⌘F / 视图空态 / focusMode）+ 收口（动效 / 深色 / a11y / 截图回归 / CJK / 16ms 帧预算 / dogfood）+ 门禁规则 24–26；契约 spec（v0.48）+ [ADR-0036](decisions.md) + [ADR-0037](decisions.md) | 施工记录在版本分支提交信息中 |
| v0.10.1 | [m3f/plan.md](m3f/plan.md) · [debt.md](debt.md) | **纯文档补丁**（零应用代码）：债台账 + 契约与路线图对齐 + 门禁补强 + 流程与合规债。**已合入 `main` 并打 tag** | 施工记录在版本分支提交信息中 |
| v0.10.2 | [m3f/plan.md](m3f/plan.md) | **代码补丁**：命令面板兑现 / 能力面入口 / 纸面层契约违反修复 / 动效破口。**已合入 `main` 并打 tag**；证据 [manual-acceptance](m3f/evidence/v0.10.2/manual-acceptance.txt) / [visual-baseline](m3f/evidence/v0.10.2/visual-baseline.txt) / [gates](m3f/evidence/v0.10.2/gates.txt) | 施工记录在版本分支提交信息中 |

## 推荐阅读顺序

1. **vision**：为什么值得做。
2. **platforms**：承诺边界。
3. **spec**：不可妥协的契约。
4. **architecture**：内核与选型。
5. **roadmap**：节奏与版本。
6. **当前阶段入口**：M3 已收口（v0.5.0，macOS 技术验收通过），看 [m3/README.md](m3/README.md)、[m3/acceptance.md](m3/acceptance.md) 与 [m3/results.md](m3/results.md)；M3c（编辑器语法体系，v0.7.0 + 收口补丁 v0.7.1）看 [m3c/README.md](m3c/README.md)、[m3c/acceptance.md](m3c/acceptance.md) 与 [m3c/results.md](m3c/results.md)；M3d（偏好与呈现开关，v0.8.0–v0.8.1）看 [m3d/README.md](m3d/README.md)、[m3d/acceptance.md](m3d/acceptance.md) 与 [m3d/results.md](m3d/results.md)；**当前 M4（收口，v0.11.0–v0.11.4）看 [m4/README.md](m4/README.md) 与 [m4/plan.md](m4/plan.md)**；M2 记录在 [m2/](m2/README.md)。
7. **decisions / glossary**：历史与术语。

## 维护规则

1. **单一事实来源**：事实只定义一处；看到重复即缺陷。M1a 的 pass/fail 只在 acceptance，性能/残余只在 results。
2. **改动顺序**：vision → platforms → spec → architecture → roadmap → decisions → glossary / AGENTS；实施文档最后同步。
3. **冻结项**：修改必须在 spec §6 登记；命令变化先更新 [commands.md](commands.md)；重大取舍进 architecture 或 decisions。
4. **可验证**：文档中的“必须”都要有测试、bench 或 E1 证据对应。
5. **文档中文，标识符英文**；不引入 UI 组件库默认皮肤。
6. **阶段文档不覆盖契约**：与 spec 冲突时以 spec 为准，先修 spec 再修阶段文档。
7. **版本隔离**：每次开发从 `main` 新建 `branch-vMAJOR.MINOR.PATCH` 分支（v0.9.1 起带 `branch-` 前缀；裸 `vX.Y.Z` 与同名 tag 冲突 → `refname is ambiguous`）；版本号五处同步（`Cargo.toml` / `package.json` / `src-tauri/tauri.conf.json` / `AGENTS.md` / `Cargo.lock` 的全部 workspace 成员），规则见 [AGENTS.md](../AGENTS.md)，由 `scripts/check-version.sh` 门禁校验。
8. **历史不重写**：验收后的施工文档移到 `archive/` 并加 banner；证据按版本目录保留，不用新脚本覆盖旧证据。脚本侧由 `scripts/lib/evidence-out.sh` 守卫（缺省写临时目录；显式指向历史里程碑 `docs/m1a|m1b|m2/evidence` 或已入库证据目录时拒绝执行），并由 `scripts/check-evidence-writes.sh` 门禁禁止任何脚本写死历史证据路径（已入 `gates.sh` 与 CI；v0.10.1 起扫描 `scripts/` + `src/` + `crates/` + `src-tauri/` + `.github/`）。
9. **债只记一处**：技术债（含「已知残余」「待办」「重估触发」的判定结果）**只记在 [debt.md](debt.md)**；其余文档提到残余时一律引用该文件、不复述细节与数字。这一条把设计文档已自认但未推广的自律（`docs/design/README.md:107`「复述就会再次漂移…改为只指向该节、不复述数字」）落成全局规则——视觉基线张数曾被复述 49 处 / 19 个文件，「28 步」30+ 处 / 15 个文件。
10. **状态行与 tag 一致**：版本分支合入前，`docs/README.md` 与本里程碑 README 的「状态」行必须与 `git tag` 的事实一致（已合入 / 已打 tag / 未合入 / 未打 tag 四种表述二选一并写日期）。v0.9.1 曾出现「三处文档写『待验收合入』、tag 里没有 v0.9.1、证据却已入库」的错位，没有任何门禁发现。
