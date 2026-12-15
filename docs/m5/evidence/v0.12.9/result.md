# v0.12.9 验收结论（M5.5 B2 · 装饰层迁移与输入性能）

> 状态：**进行中**。本文件目前只记 B2 的先决条件 B48/B49；B2 本体的 10 个装饰层迁移、R7 旧白名单清零与 G17 尚未完成，分支不合入、不打 tag。
> 结论只引用证据文件，不手抄数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 本批完成（B2 先决条件）

- **B48（GUI 基线）**：macOS 基线机 release 口径 `bash scripts/perf-gui.sh --strict` → `ok=strict`。原始输出 [perf-gui.txt](../v0.12.7/perf-gui.txt)（`head`、`tree`、`dirty=no`、`profile=release`、`loadavg`、`prewarmed`、三项数值与帧代理均在文件内）。因本机 `osascript` 经 System Events 发送按键被 TCC 拒绝（1002），输入 P95 的击键改由 CUA `typeText` 注入（样本数见 `perf-gui.txt` 的 `samples`）；其余步骤（release `--no-bundle --features perf-probe` 构建、`gen-vault.mjs` 夹具、测试钩子、`--strict` 断言）与原脚本一致。`frame_proxy_p95_ms` 只是 keydown→double-rAF 代理，不是 keydown→paint（B40 保持开启）。
- **B49（脚注定义体 IR 对齐）**：
  - `src/editor/ir.ts`：脚注定义体子解析前按 comrak FootnoteDefinition 容器规则规范化（续行剥外层引用前缀 + 4 列缩进 / 列表内容缩进），构造与掩码坐标经起止双映射回填原文；定义体内公式不再被顶层重复产出（去重 math 构造/掩码）；子解析不再产出内核不产出的 block_id；定义体内 `[ref]:` 进入文档级 refMap（先定义者生效、按原文位置与顶层定义排序，与 comrak 一致）。
  - `src/editor/dialect.ts`：footnote 定义块 `from` 对齐内核 sourcepos（`[` 处，含引用/列表嵌套）；定义块内列表深度、HTML 续行、段落打开状态跟踪，修正 `[^n]:` 空首行 + 缩进/懒续行、列表续行、引用前缀与 HTML 块的 span 与元数据；把 `quoteDepth`/`indent` 暴露给 IR 子解析。
  - `tests/corpus/syntax-constructs.json`：footnote 组新增 16 条（缩进段落/多行/列表/任务/引用/围栏代码/标题/表格/HTML/公式/定义体内交叉引用与图题/定义体内引用定义/块 ID/有序列表续行/块引用内脚注/列表内脚注），共 17 条；`syntax-constructs.ir.json` 由 `IRIS_UPDATE_SYNTAX_IR=1` 重新生成，新增 `expect_filtered` 由 `IRIS_UPDATE_FILTERED=1` 生成。
  - **残余差异 allowlist**：[ir-allowlist.md](../../ir-allowlist.md)（3 条，均为顶层 Lezer 树在定义块边界未重切造成的 tail/顶层列表差异，含最小样例与重估触发）。

## 验证记录

- TS：`pnpm vitest run src/editor` 36 文件 517 passed / 1 skipped；`irCorpus.test.ts` 对 65 条 case 双侧严格对拍通过（footnote 17 条）。
- Rust：`cargo test -p iris-core --test syntax_corpus --test syntax_filtered --test syntax_semantics --test syntax_shadow` 全通过。
- 探针回归（只读、未入库）：脚注体型 46 例与 Rust 逐字段对拍，除 allowlist 3 类外全部一致。
- 提交门禁：见 [gates-commit.txt](gates-commit.txt)（18/18；head 以文件头为准）。

## 尚未完成（B2 本体）

- 10 个装饰文件/StateField 尚未迁移到 IR（R7 旧白名单仍冻结，G17 未闭合）；未跑视觉基线；B2 尚未验收，本分支不合入、不打 tag。
