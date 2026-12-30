# AGENTS.md

本仓库是 Iris。开工前先读 [docs/README.md](docs/README.md)，再读 [docs/spec.md](docs/spec.md)（数据与交互契约）、[docs/architecture.md](docs/architecture.md)（内核边界与选型）、[docs/platforms.md](docs/platforms.md)（平台承诺）、[docs/commands.md](docs/commands.md)（命令目录）与 [docs/decisions.md](docs/decisions.md)（决策历史）。与契约冲突的实现视为缺陷。

## 协作纪律：阶段汇报与任务清单

适用于需要工具或多步完成的任务；简单问答不强行汇报。

### 阶段汇报

- 开工先用一两句话说明计划、步骤和预期。
- 每完成一个可验证阶段，或调用 5 到 8 轮工具，向用户做 2–4 行阶段总结：已完成什么、关键发现、风险或计划变化、下一步。
- 卡住、耗时超预期、方向改变或需要用户决定时，立即汇报，不等用户追问。
- 不得把关键进展只留到最终回复。

### 任务清单

- 需要 3 步以上或多次工具调用时，开始用 `todo_write` 建清单；每项必须可验证。
- 同一时刻只保留一个 `in_progress`；每完成一项，立即调用 `todo_write` 标 `completed`，再开始下一项。
- 计划变化时立即重写清单，替换或删除失效项，不保留过时的 `in_progress`。
- 只要本轮建过清单，给最终答复前必须最后调用一次 `todo_write` 收尾：完成项标 `completed`，放弃项删除；只有确实在等用户输入时才允许留 `pending` 并写明等待什么。
- todo 是进度账本，不是开场装饰；不能只在开头列一次。

## 铁律

1. 文件是唯一真相，索引是可丢弃缓存；`.iris/` 中不得存放不可再生数据。
2. 核心零网络：不引入任何 HTTP 客户端、遥测、更新检查。网络能力只属于 M6-8 起的插件（显式声明权限）；网络客户端依赖只允许出现在 `iris-plugin-host` 的能力网关内，`iris-core` 保持零网络（[ADR-0059](docs/decisions.md)）。
3. 数据模型（块身份、链接语法、扩展方言、视图格式）已冻结；改动必须先更新 spec 并记录变更。
4. 每个语法扩展必须给出三形态：CommonMark 退化、编辑器渲染、导出映射（Typst / docx）。缺一不可。
5. 超出性能预算（spec §4）视为缺陷，不是"以后优化"。
6. Rust 解析器与编辑器必须共享一致性测试语料，防止语义漂移。
7. 平台承诺以 docs/platforms.md 为准；不得擅自增加或扩大平台目标。
8. 导出依赖锁定：Pandoc 与 Typst 版本固定；升级必须通过黄金样例（docx / typst 源）。PDF 的文本抽取不作为黄金判据（[ADR-0055](docs/decisions.md)）；PDF 编译成功、非空与字体嵌入由导出流水线测试覆盖。
9. 命令与事件先登记在 docs/commands.md，再实现；公共与内部命令分栏维护。
10. 门禁分层，按改动风险取舍：提交只跑「会被本次改动破坏的机械检查」（版本一致性、编译/类型检查）；行为与视觉门禁仅在触及对应契约时跑；证据入库仅在版本验收时做。超出本次改动风险的检查只降低开发效率，不提高质量。版本验收的发布门不因此降低。
    - 可执行入口：[ADR-0054](docs/decisions.md)。**唯一入口是 `cargo run -p xtask -- <cmd>`**（`crates/xtask`，零新外部依赖）；`scripts/` 下只保留视觉回归（`scripts/visual-regression*.mjs`，唯一非 Rust 工具，不进 CI）。
    - 三层：`xtask gates --tier commit`（机械检查，脏树可跑）· `--tier behavior`（编译与行为，含黄金样例对拍；原始输出落 `target/iris-evidence/behavior-<tree>.txt`）· `--tier release`（**缺省**：commit ∪ behavior ∪ 视觉回归；写证据、拒脏树）。**不再有步数断言与步骤名快照**——步骤可自由增删。
    - 各检查子命令：`xtask version-check` / `boundaries` / `doc-check` / `doc-report` / `design-check` / `export-deps` / `perf` / `scale` / `gen-vault` / `verify-merge`。`doc-check` 含 D1–D4 文档治理阻断判据（生命周期 / ADR 完整性 / 悬空引用 / 规模）；`doc-report` 只报趋势、不阻断。规则的正/负夹具是 `cargo test -p xtask` 的单测，不再是独立 `--self-test` 步骤。
    - **合入门槛**：合并前运行 `xtask gates --tier behavior` 并 `xtask verify-merge`（校验当前 tree 的 behavior 证据为全绿）。**不设 branch protection**。旧 `gates.sh`、`scripts/check-*.sh`、`scripts/lib/**`、`scripts/archive/**` 已按「删载体、留判据」整批删除（不归档；历史从 `87e8695` 检出）。
    - CI 见 `.github/workflows/ci.yml`：`commit`（push 含 main / branch-v*、pull_request；唯一带 concurrency cancel-in-progress 的 job）· `behavior`（仅 main push / schedule / workflow_dispatch；不取消）· `heavy`（schedule 每周 + workflow_dispatch；`xtask scale` 与全量 `#[ignore]`）。CI 是**异步兜底，不是合入前置条件**：合入前以本地证据为准。
11. 阶段收口不构成 v1.0.0 准入：v1.0.0 与 v1.1 是**未立项**的发布门槛，不由 0.x 序列推导——阶段收口、债务清零、门禁全绿、版本数量累积都不是准入条件；立项须另立 ADR 并独立验收；文档不得把阶段进度绑定到 v1.0.0（[ADR-0053](docs/decisions.md)；当前无机械断言，靠评审把关）。

## 版本与分支纪律

- 当前版本：**0.15.2**。版本号唯一来源为根 `Cargo.toml` 的 `[workspace.package].version`；`package.json`、`src-tauri/tauri.conf.json`、`Cargo.lock`（`iris-core` 的 version）与本文件这一行必须同步，`xtask version-check` 负责校验五处，以及 workspace 各成员在 `Cargo.lock` 中的条目（包名以各自 `Cargo.toml` 为准，当前为 `iris-app` / `iris-core` / `iris-plugin-host` / `xtask`）。
- **每一次新建分支都必须是版本分支**，命名 **`branch-vMAJOR.MINOR.PATCH`**（v0.9.1 起；此前是裸 `vMAJOR.MINOR.PATCH`）；禁止 `feature/*`、`fix/*`、`m1/*` 等主题分支。版本与里程碑的映射见 [docs/roadmap.md](docs/roadmap.md) §1.3。
- **例外（v0.12.10 起）：纯文档/规则/门禁/CI 改动可直接在 `main` 提交**——只动 `docs/**`、`*.md`、`.github/**`、`crates/xtask/**` 等不参与应用构建与测试的规则面时，不新建版本分支、不 bump 版本、不打 tag、不写 evidence；`cargo run -p xtask -- gates --tier commit` 照跑。只要触及 `src/**`、`crates/**`、`src-tauri/**`、`tests/**`、依赖清单/锁文件等被编译或被测试的行为面，就必须走版本分支。
- **为什么带 `branch-` 前缀**：裸 `vX.Y.Z` 与同名 tag 冲突，**所有**裸引用都会报 `refname is ambiguous`——v0.4.0 即如此，v0.4.1 起靠「打完 tag 删分支」绕开；但删分支只是回避，v0.9.0 发布时删 `v0.6.2` 仍实测报 `dst refspec v0.6.2 matches more than one`，打 tag 时也报 `refname 'v0.9.0' is ambiguous`。前缀从结构上消除歧义，`xtask version-check` 对旧式裸名**硬失败**（不再静默回退到 Cargo 版本——那会让规则形同虚设）。
- 大版本、小版本、补丁版本一律新建对应版本分支；分支名即该分支要交付的目标版本。
- 版本号只在对应版本分支上提升；验收通过后合入 `main`。补丁 tag 仍打（`vMAJOR.MINOR.PATCH`，tag 名**不带**前缀），但**合入后补打、不阻塞合入**（v0.12.10 起）：合入时 roadmap 写「已合入，未打 tag」，补打后在合入提交上打 annotated tag 并把状态改成「已合入，tag 保留」。
- 打 tag 后删除该版本分支（内容已在 `main` 与 tag 中，删除不丢历史）。前缀已消除歧义，这一步现在只为减少分支堆积，不再是正确性前提。
- 提交信息前缀用 `vX.Y.Z/<步骤>`（如 `v0.4.1/g2-kernel`），**不要**用 `m2/s6` 这类形似被禁主题分支的前缀——评审者无法从仓库区分「前缀」与「分支名」。
- 同一版本分支内可以有多组提交；不得把不同目标版本的工作混在同一分支。
- 热修复同样从 `main` 新建补丁版本分支，不允许直接在 `main` 上开发（纯文档/规则/门禁/CI 例外见上）。

### 版本级别怎么定（v0.9.1 起，评审时按此核对）

**判据是「改动的性质」，不是「改动的规模」。** 跨 30 个文件、跑满发布门、重拍全部视觉基线（张数口径见 [docs/design/README.md](docs/design/README.md)「视觉回归」节），只要契约面不变就仍是补丁。

| 级别 | 判据 | 典型内容 |
|---|---|---|
| **补丁** `v0.9.0 → v0.9.1`（**默认档**） | 契约面不变：数据模型、链接语法、扩展方言、视图格式、命令与事件的公共语义、用户可见能力面都不新增 | 修缺陷（含「实现与契约冲突」这类按铁律即缺陷的）· 补门禁规则 / 修门禁死代码 · 契约与实现/脚本/文档的对齐订正 · 清理死资产与死导出 · 视觉基线重拍 · 证据链补全与验收档案订正 · 性能优化与交互打磨 · 文档/注释/工具脚本改进 |
| **小版本** `v0.9.x → v0.10.0` | 交付 [roadmap](docs/roadmap.md) 里的一个里程碑（`M*`）：**spec 有实质修订**（在 docs/spec-history.md 登记为新版本）**且**对应用户可见的新能力面或新的设计语言 | v0.3.0（M1b 属性/搜索/改链）· v0.6.0（M3b 视觉契约重写）· v0.7.0（M3c 语法体系）· v0.8.0（M3d 偏好与呈现开关）· v0.9.0（M3e 设计兑现） |
| **大版本**（版本号由判据决定，**不预设 v1.0.0**；v1.0.0 是未立项的发布门槛，见 [ADR-0053](docs/decisions.md)） | 破坏性变更 | 数据模型 · 块身份 · 链接语法 · 插件 API · 导出格式 |

插件 API 面：**首次冻结（首次承诺兼容）按小版本**（v0.14.0；属新增承诺面，非破坏性变更）；**冻结后的破坏性插件 API 变更按大版本**。冻结清单见 [docs/plugins.md](docs/plugins.md) §11。

**三条反模式（v0.9.0 发布就是第一条）**：

1. **把里程碑之后的收口捆进同一个版本一起发**。里程碑交付后紧跟的收口是补丁版本，不要塞回里程碑。v0.9.0 的 S9 收口（22 个提交：31 处隐形边框、门禁规则 19–21、真实指针改造、B/C 类既有缺陷、设计资产对齐）全是补丁级工作，本应发 v0.9.1。
2. **因为「改动很大 / 修了很重的缺陷」就升级版本级别**。缺陷再重也是补丁——「31 处边框一条都不渲染」是缺陷，不是新能力。
3. **因为「走完整流程有开销」就攒成一个大版本**。版本分支 → 门禁 → 合入 → tag → 删分支的开销是流程成本，不是版本级别判据。

**流程含义**：补丁版本仍走版本分支与 commit 门禁，版本级别不降低质量门（铁律 10 的门禁分层照旧）；但**合入不阻塞于 tag 与 CI**：合入后按需补打 annotated tag，`main` push 只触发 `behavior`/`heavy` 的异步兜底，不阻塞合入。补丁可以攒——同一版本分支内可以有多组提交——但一次补丁应当是「可独立描述、可独立验收」的改动集合，不必每个提交一个版本。

**roadmap §1.3 必须有当前版本分支的一行**：新开版本分支时先在那里声明它是什么级别、属于哪个里程碑；评审者据此核对版本级别是否与改动性质相符。

## 技术约定

- 外壳 Tauri 2；前端 TypeScript + React；编辑器 CodeMirror 6；索引器 Rust（comrak / rusqlite / notify）。
- 导出：Pandoc（docx）+ Typst（PDF，内嵌 crate），版本锁定。
- 不引入 UI 组件库的默认皮肤；样式一律走「砚」的设计 token。
- 标识符英文，注释与文档中文。
- **给 `#[derive(TS)]` 的类型加 `#[serde(...)]` 属性前，先对 ts-rs 10 的字段级白名单**（`rename` / `skip` / `flatten` / `default` / `with`）。不在白名单里的属性 ts-rs **解析不了**，而 workspace 已开 `no-serde-warnings`，它会被**静默忽略**——不报错也不提示。类型级白名单是 `rename` / `rename-all` / `rename-all-fields` / `tag` / `content` / `untagged` / `skip` / `flatten` / `default`；`skip_serializing` 与 `skip_deserializing` 一律被忽略。
  - 已知例外：`PropDef.label` / `PropDef.options` / `RowOut.error` 三处用 `skip_serializing_if = "Option::is_none"` 让字段**缺省缺席**，这是 commands 冻结契约（`crates/iris-core/src/properties.rs` 的 `ipc_json_field_names_match_freeze` 断言 `label` / `options` 不出现在 IPC JSON 里）。**不要为了让 warning 消失而删它**——删了 IPC 会多发 `null`，而绑定写的是 `label?: string`，类型就成了谎言。
