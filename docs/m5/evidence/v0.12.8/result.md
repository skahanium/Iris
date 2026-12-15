# v0.12.8 验收结论（M5.5 B1 · 编辑器 IR 构建器与双侧语料）

> 结论只引用证据文件，不手抄数字（[docs/README 维护规则 1/9](../../../README.md)）。
> 本版只改编辑器语法 IR 构建器、门禁、测试与文档，不改装饰层消费路径，也不改应用行为；
> `branch-v0.12.8` 已合入 main 并打 annotated tag `v0.12.8`（2026-12-15）。

## 结论

- **IR 单入口**：新增 `src/editor/ir.ts`，产出与 Rust `SyntaxModel` 同构的 UTF-16 IR
  （constructs / masks / diagnostics，含 owner 重映射与稳定排序）。生产代码中只有它允许
  `gfmParser.parse`、`syntaxTree`、`ensureSyntaxTree`；顶层文档只做一次完整 parse，
  脚注定义体为子文档解析（B49 记录其 comrak 边缘差异）。
- **双侧语料**：`tests/corpus/syntax-constructs.ir.json` 为 Rust 侧生成的 49 个构造 case
  完整 IR 快照；TS 侧逐 case 全量对拍 constructs/masks/diagnostics，另对 md 语料全部
  `expected.json` 对拍 constructs/masks（[irCorpus.test.ts](../../../../src/editor/__tests__/irCorpus.test.ts)）。
- **R7 换代**：`check-boundaries.sh` 从“旧白名单”改为“唯一构建器 + 冻结旧白名单”；
  构建器放行、旧白名单扩项失败、装饰层新增 parse 失败、同名错误目录失败均有自检。
  R6 登记表新增 `editor/ir.ts → ../ipc/bindings/ConstructId` 的类型依赖。
- **门禁/回归**：本机 commit 层 18/18 通过；CI run 49511258835 的 commit 层 18/18、
  behavior 层 9/9 全绿；全量 JS 测试 77 文件 873 通过 / 1 skipped；
  Rust 语法语料、影子、语义共 17 测试通过；`pnpm build` 通过；`pnpm lint` 0 error
  （45 条既有 warning）；边界检查与自检通过。
- **闭合/新增**：A66（I12 只有 Rust 一侧）已闭合；R7 换代完成；B49（TS IR 脚注定义体
  边缘与 comrak 不完全同构）新增并标 B2 复核；装饰层迁移与 G17 留给 B2。

## 本版交付

- **代码**：`src/editor/ir.ts`（IR 构建器）；`src/editor/blockIds.ts`、
  `src/editor/dialect.ts`、`src/editor/longform.ts` 增加预解析入口/复用路径；
  `scripts/check-boundaries.sh` R7 换代与 R6 类型依赖登记。
- **语料/测试**：`tests/corpus/syntax-constructs.ir.json`；`crates/iris-core/tests/syntax_corpus.rs`
  的 fixture 对拍；`src/editor/__tests__/irCorpus.test.ts`、`irSemantics.test.ts`。
- **文档**：`roadmap.md` §1.3 v0.12.8 行、M5.5 状态、`m5/README.md`、`m5/plan.md` B2 行、
  `m5/hardening.md`、`architecture.md` R7 口径、`debt.md` A66/B49。`spec.md` I11/I12/R7
  口径在 B0 已落，不再新增语义。
- **证据**：[gates-commit.txt](gates-commit.txt)、[js-tests.txt](js-tests.txt)、
  [rust-tests.txt](rust-tests.txt)、[build.txt](build.txt)、[lint.txt](lint.txt)、
  [boundaries.txt](boundaries.txt)、[gates-commit-macos-ci.txt](gates-commit-macos-ci.txt)、
  [gates-behavior-macos-ci.txt](gates-behavior-macos-ci.txt)。

## 验证记录

- **提交层**：`bash scripts/gates.sh --tier commit` 18/18，head 见
  [gates-commit.txt](gates-commit.txt)（dirty=no）。
- **行为/构建**：`pnpm test`、`cargo test -p iris-core --test syntax_corpus --test
  syntax_shadow --test syntax_semantics`、`pnpm build` 均通过；`pnpm lint` 0 error。
- **边界/R7**：[boundaries.txt](boundaries.txt) 含实际检查与 `--self-test`；旧 10 文件
  冻结白名单仍保留，B2 清零。
- **CI**：run 49511258835（push `branch-v0.12.8`，head 4e8661f）：commit 18/18、
  behavior 9/9 全通过；原始输出 [gates-commit-macos-ci.txt](gates-commit-macos-ci.txt)、
  [gates-behavior-macos-ci.txt](gates-behavior-macos-ci.txt)。CI 复用既有 commit +
  behavior 路由，不新增门禁步骤。

## 说明与残余

- **B2 继续**：10 个装饰文件/StateField 仍消费旧入口；R7 旧白名单未清，G17 未闭合。
  本版不改装饰层，因此不重拍视觉基线；行为层由全量 JS 测试 + CI behavior 覆盖。
- **B49**：脚注体采用子文档解析，空首行 + 缩进内容/脚注体内方言构造仍可能在
  `code_indented`/`paragraph` 或方言投影上与 comrak 不同；B2 前按脚注缩进规范化并补
  双侧语料，若保留差异须登记 allowlist 与重估触发。
- **R6**：新增的是 `ConstructId` 生成类型的 type-only import；B7 的 R6 收口时一并
  处理层级下沉，不在本版扩大。
- **非 B1 范围**：B48（GUI/帧代理数值）、B40（真实 keydown→paint）、`perf-gui` 基线
  不在本版重测；`v0.12.6` 无独立 evidence 仍按历史缺口接受。
