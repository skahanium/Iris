# M3c 入口：编辑器语法体系（v0.7.0 · 收口补丁 v0.7.1）

> **归档说明**：本文件是 M3c 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**M3c 主体 `v0.7.0` 已合入 `main` 并打 annotated tag、同名分支已删除；收口补丁 `v0.7.1`（本分支）完成门禁先行、契约收口、实现修复与验收闭环**。验收矩阵见 [acceptance.md](acceptance.md)，性能/残余/M4 输入见 [results.md](results.md)。
> 前置：M3（v0.5.0，macOS 技术验收通过）及其后 v0.5.1 / v0.5.2 / v0.6.0 / v0.6.1 / v0.6.2 收口补丁；M3c 主体决策见 [ADR-0027](../decisions.md)，本收口补丁见 [ADR-0028](../decisions.md)。
> 契约：[spec.md](../spec.md)（v0.44）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M3c](../roadmap.md)

## 1. 范围

- **标记显隐**：ATX / Setext 标题标记、强调符、行内代码反引号、围栏行与 info string、引用与列表标记、分割线、删除线 `~~`、任务列表 `[ ]` / `[x]`、自动链接尖括号；实体按 §2.7 解码为字符呈现。
- **正文排版**：spec §3.5「正文」九类（标题 / 段落 / 引用 / 列表 / 代码块 / 分割线 / 表格 / 强调 / 行内代码）的行装饰与染色，全部走「砚」token，不新增色相。
- **frontmatter**：折叠为一行徽记（光标进入 / 源码模式展开），不参与标记显隐与正文排版；判定口径与内核 `split_frontmatter` 一致（含 BOM 时不认 frontmatter）。
- **HTML 注释与原生 HTML**：注释折叠为徽记（块级与行内），原生 HTML 块标注标签并保留源码；页边注与悬停预览按**内联子集**渲染。
- **表格单元格内联子集**：加粗 / 斜体 / 行内代码 / 删除线 / 链接 / 公式 / 注释；子集外构造（图片 / 行内 HTML / 引用式链接）一律**原文 + 显式提示**，不静默改写。
- **语法统一**：编辑器与四个解析模块共用同一棵 GFM 语法树（`src/editor/markdownParser.ts`）；内核关闭 `superscript`（Iris 方言不含上标 / 下标 / emoji 短码）。

## 2. 非目标

围栏内部语法高亮（需语言包，M4）；上标 / 下标 / emoji 短码（方言不含）；任务列表勾选写回（只读呈现，改动需切源码模式）；插件运行时、引用管理、include 组装、无头导出；Windows 实测（platforms 承诺 v1.1）；连续一周真实个人 dogfood（M4）。

## 3. 契约门槛

1. **spec**：§3.1「标记显隐」覆盖标记 / 判据 / 让位 / 原子性 / 性能 / frontmatter 子条；§3.5 标记染色的数值判据；§2.7.1 三形态表（frontmatter 行、转义与实体、围栏不留空行、单元格内联子集、方言不含上标下标 emoji）；§6 登记 v0.44 并订正 v0.43 行尾。
2. **commands**：本阶段**不新增命令**；`editor.toggleSource` 沿用 M1a 已登记的公共命令（[commands.md](../commands.md)）。
3. **ADR**：[ADR-0027](../decisions.md)（M3c 主体）、[ADR-0028](../decisions.md)（本收口补丁：门禁历史档案豁免、spec 自相矛盾收口、frontmatter 呈现归属、让位口径、实体裁定、`--text-marker` 判据、共享 parser）。
4. **语料**：`tests/corpus/` 覆盖删除线、任务列表、块级与行内注释（铁律 6：Rust 解析器与编辑器共享一致性语料）。
5. **门禁**：文档同步门禁的「当前里程碑」变量化为 `docs/m3c`（历史里程碑档案豁免）；设计一致性门禁新增规则 13（`--text-marker` 字面色值 + 与 `--text-secondary` 的 WCAG 对比度 ≥ 1.5:1）。

## 4. v0.7.1 收口步骤

| 步骤 | 内容 |
|---|---|
| S0 | 门禁先行：`check-doc-sync.sh` 当前里程碑变量化 + 历史档案豁免（自检 21 条）；设计门禁规则 13；`ci.yml` 步骤名去硬编码；还原被 v0.7.0 改写的 `docs/m3/*` 历史档案版本号 |
| S1 | 共享 GFM parser（`markdownParser.ts`）+ 四个模块统一 + 内核关闭 `superscript` + 跨侧 parity 测试 |
| S2 | frontmatter 折叠组件（`frontmatterFold.ts`）+ dialect BOM 口径对齐内核 + `textBlocks()` 跳过 frontmatter |
| S3 | 让位收窄为「各层当前实际替换的区间」（`replacedRanges.ts` + 四个 accessor）+ 页边注 / 悬停预览改走内联渲染 |
| S4 | 长文档后台解析重建触发；分割线可点入；行内代码前导空格不再被吞；相邻注释命中修正；围栏行与 Setext 下划线整行折叠（零高占位） |
| S5 | 单元格内联收口：公式以语法树判定、子集外原文 + 提示、实体完备（数值实体拒绝 0 与孤立代理项、命名实体安全解码）、单元格注释徽记 |
| S6 | 内核 `NodeValue::TaskItem` 分支（任务列表项此前不产生任何 Block）+ 语料 |
| S7 | 文档与注释收尾（正文九类、架构缺口表时点、roadmap §1.3） |
| S10 | 语料补删除线 / 块级注释；导出回归断言（`~~` / 任务列表 / 自动链接 / 单元格内联）；长文档后台解析重建单测 |
| S11 | 视觉基线真正覆盖新语法（mock 文档顶部化 + `33-source-mode` 状态 + 全量重拍 57 张 + 零容差复验）；E1 fixture 与 `syntax_rendered` 机器断言；`perf-longform-input.sh` lib 顺序修复 |
