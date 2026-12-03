# M1b S6 · 收口与验收

> **归档说明（v0.3.1）**：本文是 M1b 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M1b · 依赖：S0–S5 · 规模：M（3–5 天，不含真实文献积累） · 状态：**完成（2026-12-01）**
> 总纲：[../plan.md](../plan.md) · 验收：[../acceptance.md](../acceptance.md) · 结果：[../results.md](../results.md)

## 1. 目标

把 M1b 从“功能可用”收成“可验收”：100 条文献 DoD、E1/性能证据、acceptance/results/evidence、文档与版本同步，最后合入并打 tag。

## 2. 做与不做

### 做

- 100 条文献属性语料与真实工作流（S3 起用属性面板开始积累，S6 只验收；属性整理 + 搜索 + 连续改链）。
- E1 脚本与证据：属性面板、搜索、rename 20 次、活动缓冲自写、错误/冲突。
- 性能：2k/20k FTS、属性读取、索引体积；GUI strict + 独立 `perf-search.sh --strict`。
- `docs/m1b/acceptance.md`、`results.md`、`evidence/README.md`；v0.3.0 证据目录。
- roadmap/README/platforms/spec/decisions 同步；版本 0.3.0 三处校验。
- 验收通过后合入 `main`，annotated tag `v0.3.0`。

### 不做

- 不扩 M2 视图/设置、M3 导出、插件运行时。
- 不在收口阶段重写属性/搜索/改链架构；发现缺陷开 v0.3.x 补丁。
- 不把 curated 语料冒充真实文献 dogfood。

## 3. 前置条件

- S0–S5 各自退出条件通过；M1b 命令目录与实现一致。
- v0.3.0 分支版本 0.3.0；工作区无未提交改动。
- E1 脚本可在本机运行；release 冷启动若仍 PARTIAL，继续如实标注。

## 4. 施工步骤

### 4.1 DoD 语料

- 目标：≥100 条真实文献带属性（type/title/authors/year/rating/status/tags 等）。
- 归属：S3 属性面板可用后即开始用真实文献整理，S6 只验收；不把积累工作压到收口。
- 真实语料由用户提供或使用真实积累；若只能使用人工构造语料，DoD 标 **PARTIAL / curated**，不写成真实 dogfood。
- 验证：属性面板批量整理、按属性/标题搜索、连续 rename 20 次后反链仍完整。
- 记录：`docs/m1b/evidence/v0.3.0/m1b-dod-*`。

### 4.2 E1 脚本与证据

- `scripts/accept-m1b-properties.sh`：打开文档 → 改 text/select/multi_select → 磁盘 frontmatter 保留注释/顺序；非法值不落盘；活动缓冲/hash 同步，自动保存不回滚属性。
- `scripts/accept-m1b-search.sh`：⌘⇧F 输入 → 结果数/路径/snippet → 打开并定位块；短查询提示；2k/20k 预算由 `perf-search.sh` 另证。
- `scripts/accept-m1b-rename.sh`：20 次 rename/move → 全库链接 `ok`；打开标签路径同步；被改链活动文档缓冲同步；部分失败注入。
- 证据写 `docs/m1b/evidence/v0.3.0/`；不覆盖 `docs/m1a/evidence/`。
- 所有 marker 断言数据结果，不以“事件发生”代替“数据正确”。

### 4.3 性能与规模

- 2k：属性读取、FTS 首次结果、保存/索引；2k 冷启动/内存沿用 M1a 口径。
- 20k/500MB：FTS 查询、属性读取、索引体积 <文本 ×3；夜间显式运行。
- `perf-gui.sh --strict` 与 `perf-search.sh --strict` 都输出 M1b 证据目录，禁止覆盖 v0.2.5 证据。
- GUI strict 断言冷启动/内存/输入；search strict 断言 ≥3 字符 2k/20k <50ms、短查询 2k <100ms。任一不通过则阻断收口。

### 4.4 文档与版本

- `docs/m1b/acceptance.md`：唯一 pass/fail/证据矩阵；每行可追溯到测试名或证据文件。
- `docs/m1b/results.md`：性能、残余、M1c/M2 输入；不重复 acceptance 的 pass/fail。
- `docs/m1b/evidence/README.md`：版本、脚本、文件分组、证据边界。
- 同步 roadmap/README/platforms/spec/decisions；把步骤文档归档到 `docs/m1b/archive/`。
- `check-version.sh 0.3.0`、`check-boundaries.sh`、fmt/clippy/test、typecheck/lint/test/build。

### 4.5 合并与 tag

- 验收全过后：`v0.3.0` 合入 `main`（no-ff），在合并提交打 annotated tag `v0.3.0`。
- 旧 tag 不动；M1c/M2 从新分支开始，不混入 M1b 收口。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| DoD | 100 条文献属性（或明确 PARTIAL）；20 次 rename 零断链；命令目录一致 |
| E1 | 属性/搜索/rename/活动缓冲/错误矩阵均有数据断言与证据 |
| 性能 | GUI strict + `perf-search.sh --strict`；2k/20k FTS、短查询、属性、体积全过或明确降级 |
| 文档 | acceptance/results/evidence/README/roadmap/spec 同步 |
| 版本 | 0.3.0 三处同步；tag 在 main 合并提交 |
| 门禁 | Rust/前端/版本/边界全绿 |

## 6. 风险与退出

- **风险**：真实文献不足，DoD 只能 PARTIAL；20k FTS 超预算；E1 UI 自动化抖动。
- **缓解**：提前准备语料；S4 就压测；E1 脚本数据断言 + 重试，不伪造通过。
- **退出**：M1b 验收矩阵无未解释的 FAIL；残余项写入 results 并明确去向；tag `v0.3.0` 完成。
