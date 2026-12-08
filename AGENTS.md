# AGENTS.md

本仓库是 Iris。开工前先读 [docs/README.md](docs/README.md)，再读 [docs/spec.md](docs/spec.md)（数据与交互契约）、[docs/architecture.md](docs/architecture.md)（内核边界与选型）、[docs/platforms.md](docs/platforms.md)（平台承诺）、[docs/commands.md](docs/commands.md)（命令目录）与 [docs/decisions.md](docs/decisions.md)（决策历史）。与契约冲突的实现视为缺陷。

## 铁律

1. 文件是唯一真相，索引是可丢弃缓存；`.iris/` 中不得存放不可再生数据。
2. 核心零网络：不引入任何 HTTP 客户端、遥测、更新检查。网络能力只属于未来的插件（显式声明权限）。
3. 数据模型（块身份、链接语法、扩展方言、视图格式）已冻结；改动必须先更新 spec 并记录变更。
4. 每个语法扩展必须给出三形态：CommonMark 退化、编辑器渲染、导出映射（Typst / docx）。缺一不可。
5. 超出性能预算（spec §4）视为缺陷，不是"以后优化"。
6. Rust 解析器与编辑器必须共享一致性测试语料，防止语义漂移。
7. 平台承诺以 docs/platforms.md 为准；不得擅自增加或扩大平台目标。
8. 导出依赖锁定：Pandoc 与 Typst 版本固定；升级必须通过黄金样例（docx / typst 源 / PDF）。
9. 命令与事件先登记在 docs/commands.md，再实现；公共与内部命令分栏维护。
10. 门禁分层，按改动风险取舍：提交只跑「会被本次改动破坏的机械检查」（版本一致性、编译/类型检查）；行为与视觉门禁仅在触及对应契约时跑；证据入库仅在版本验收时做。超出本次改动风险的检查只降低开发效率，不提高质量。版本验收的发布门（`scripts/gates.sh` 与里程碑证据）不因此降低。

## 版本与分支纪律

- 当前版本：**0.7.4**。版本号唯一来源为根 `Cargo.toml` 的 `[workspace.package].version`；`package.json`、`src-tauri/tauri.conf.json`、`Cargo.lock`（`iris-core` 的 version）与本文件这一行必须同步，`scripts/check-version.sh` 负责校验五处。
- **每一次新建分支都必须是版本分支**，命名 `vMAJOR.MINOR.PATCH`；禁止 `feature/*`、`fix/*`、`m1/*` 等主题分支。版本与里程碑的映射见 [docs/roadmap.md](docs/roadmap.md) §1.3（如 v0.2.6 = M1a 自检补丁，v0.3.0 = M1b 属性/搜索/改链）。
- 大版本、小版本、补丁版本一律新建对应版本分支；分支名即该分支要交付的目标版本。
- 版本号只在对应版本分支上提升；验收通过后合入 `main`，并在合入提交上打 annotated tag `vMAJOR.MINOR.PATCH`。
- **合入并打 tag 后删除同名版本分支**：分支与 tag 同名会让所有裸 `vX.Y.Z` 引用产生 `refname is ambiguous` 警告（v0.4.0 即如此，v0.4.1 起删除）。分支内容已在 `main` 与 tag 中，删除不丢历史。
- 提交信息前缀用 `vX.Y.Z/<步骤>`（如 `v0.4.1/g2-kernel`），**不要**用 `m2/s6` 这类形似被禁主题分支的前缀——评审者无法从仓库区分「前缀」与「分支名」。
- 同一版本分支内可以有多组提交；不得把不同目标版本的工作混在同一分支。
- 热修复同样从 `main` 新建补丁版本分支，不允许直接在 `main` 上开发。

## 技术约定

- 外壳 Tauri 2；前端 TypeScript + React；编辑器 CodeMirror 6；索引器 Rust（comrak / rusqlite / notify）。
- 导出：Pandoc（docx）+ Typst（PDF，内嵌 crate），版本锁定。
- 不引入 UI 组件库的默认皮肤；样式一律走「砚」的设计 token。
- 标识符英文，注释与文档中文。
