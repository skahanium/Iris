# v0.12.0 验收结论（M5 · 语法体系地基）

> 结论只引用证据文件，不手抄数字（[docs/README 维护规则 1/9](../../../README.md)）。
> 发布门原始输出：[gates.txt](gates.txt)（文件头记 date / branch / head / tree / dirty，文件末「汇总」段记 failed / skipped 计数）。

## 结论

- **发布门**：28 步无 FAIL、无 SKIP（计数见 `gates.txt` 末「汇总」段；文件头 `dirty=no`）。
- **视觉回归**：本版未改编辑器呈现，全部状态 × 视口零像素变化（见 `gates.txt`「视觉回归（states.mjs × VIEWPORTS 全集）」段）。
- **黄金三件套**：typst 源与 docx 文本层由 Rust 断言对拍；PDF 文本层为「现场 PDF vs 入库基线 PDF、同一 pypdf 现场抽取」零 diff（见 `gates.txt`「黄金样例对拍」段）。
- **崩溃注入**：全部轮次通过（见 `gates.txt`「内核崩溃烟测」段）。
- **无头性能门**：2k 规模各项 + 30k 字 parse / IR 成本全绿（见 `gates.txt`「基准可编译」段，含 `--- parse / IR 成本（30k 字；IR P95 ≤ 8ms 断言）` 子段）。

## 本版交付

- **契约**：spec v0.50（I10–I14、§2.7.2 注册表与 IR、构造表 `id` 列、§2.8 导出 reader 与单一解析、§5 呈现方言边界）+ [ADR-0043](../../../decisions.md) / [ADR-0044](../../../decisions.md)。
- **内核**：语法注册表（42 项）+ 语法模型（构造 span / 掩码 / 诊断，跨侧 UTF-16 坐标）+ 导出 reader 显式 pin、围栏 info 归一化、裸自动链接分工、会话级一次解析复用。
- **门禁**：注册表完备性与策略对拍、逐构造语料与导出断言、双侧影子对拍、R7 语法识别入口白名单、单一解析断言、IR 成本断言——全部挂进既有 commit / behavior 步骤，未新增 28 步。

## 收口修复（本轮检视发现并修复）

- 导出四类回归：callout / 表题注内裸链接整篇硬失败、callout 正文围栏归一化静默删内容、容器内 raw figure 静默丢图 + 死链、含 `>` 的 URL 产出畸形链接。
- IR 三处语义缺陷：`owner` 排序后失效、`diagnostics` 恒空、引用定义扫描四类错（段落续行假阳 / 无目标假阳 / 多行截断 / 引用块内漏判）。
- 注册表策略枚举零消费且与实现矛盾；R7 漏 `ensureSyntaxTree(`、basename 匹配、「只减不增」无机械约束；无 parse 次数断言。
- 收尾：PDF 文本层基线（pypdf 7.2.0）、IR 成本隔离与 ADR-0043 触发线断言、A67 处置（fail-closed 证据指向 TS 侧）。

## 明确不做（留给后续版本）

- 编辑器装饰层迁移到 IR（v0.12.1：白名单清零 + 基线零差异验收）。
- 引用式链接 / 自动链接 / 实体 / 表格对齐 / 表后 `---` / `iris` 块编辑器呈现（v0.12.2）。
- `view.note_model` IPC、`iris` 围栏渲染器注册、frontmatter 契约互引（v0.12.3）。
- GFM 块级子集外部 oracle、债务清零（v0.12.4）。
- wikilink 读取/转换（1.x）、插件运行时、行内 GFM 全量 oracle、`commonmark_x` 迁移：不排期。

## 残余与已知限制

- `iris` 识别的列表项内围栏无法在纯文本扫描里与顶层区分，最终以语法树为准（v0.12.1 编辑器接入 IR 后裁定）。
- frontmatter 导出：Iris 无法忠实表示（解析出错或含 `unsupported` 条目）时剥离该区间，docx 的标题 / 作者元数据随之退化（Typst 标题块不受影响）。
- GFM 表格的整块写回由宿主表格组件执行、经内核写闸门落盘；fail-closed 证据在 TS 侧（`src/editor/__tests__/tableGrid.test.ts`），内核门禁按 `ts:` 前缀核查。
- M4 的「连续一周 dogfood」为 PARTIAL，义务转入 M5 持续执行（见 [dogfood.md](../../dogfood.md)）。

## 证据口径

- 发布门只在**基线机本地**执行：视觉基线绑定字体 + 光栅化器，跨机器不可比；CI 不跑 release 层。
- `expected/fixture.pdf.txt` 是人工复核记录、不是门禁判据；其抽取结果依赖 pypdf 版本（本机 `pypdf==7.2.0`，与 `.github/workflows/ci.yml` / `nightly.yml` 同口径）。
- 性能证据的机器负载见 `gates.txt` 各段 `loadavg=` 行；判定回归需同一时刻的 A/B 对照（见 [debt.md](../../../debt.md) G14）。
