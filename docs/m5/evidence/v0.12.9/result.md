# v0.12.9 验收结论（M5.5 B2 · 装饰层迁移与输入性能）

> 状态：**已完成**。B2 本体（10 个装饰层迁移、R7 旧白名单清零、G17 闭合、3 万字输入计数断言、视觉/输入回归）与先决条件 B48/B49 均已交付；本版已合入 `main` 并打 tag `v0.12.9`（tag 事实以 git 为准）。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 本批完成

### B2 本体：EditorModel 与装饰层迁移

- **唯一解析入口**：`src/editor/ir.ts` 导出 `parseEditorSource`（parse 阶段）与 `syntaxModelFromSource`（IR 阶段）；`gfmParser.parse` / `syntaxTree(` / `ensureSyntaxTree(` 在 `src`（非测试）里只出现在 `ir.ts`。
- **编辑模型** `src/editor/editorModel.ts`：`EditorModel extends DialectStructure`，一次 parse 产出 `syntax`（SyntaxModel）、方言字段、同一次 parse 的装饰投影（`tree` / `baseDoc` / `links`）、`longform`、`blockScan`。`editorModelField` 取代旧 `dialectField`（旧名保留为别名，`DialectStructure` 读取面不变）；2-entry LRU 让 transactionFilter 与 StateField 更新复用同一模型 → 每击键 1 次全量 parse。
- **块扫描抽离**：`src/editor/blockScan.ts`（原 `blockIds.ts` 的 `findTerminalId` / `scanBlocksFromTree` 等），`blockIds.ts` 不再自带 parse；`scanBlocks(text)` 委托 `buildEditorModel(text).blockScan`。
- **10 个旧白名单装饰文件改消费 EditorModel**（`scripts/check-boundaries.sh` 的 `R7_ALLOW_FROZEN` 清零）：
  - `blockIds.ts`：块扫描 + `syntaxContext` 改读 `syntax.constructs`；
  - `htmlBlocks.ts`：HTML 注释/块读 `syntax.constructs`（`html_comment` / `html_block` / `html_table`）；
  - `linkDisplay.ts`：读 `EditorModel.links`（同次 parse 的 Link/Image 树投影，覆盖未解析的 wikilink）与 `raw` / `bom`；
  - `linkHover.ts`：读 `EditorModel.links` + `raw`（顺带闭合 G16：悬停不再全文 `doc.toString()` / parse）；
  - `linkCompletion.ts`：`posInsideCode` 读模型树；`sanitizeTransientWikilinks` 走 `parseEditorSource` 的树（不自行 parse）；
  - `listIndent.ts`：读模型树；
  - `longform.ts`：`findLongformRanges` 不再自 parse，树由调用方传入；
  - `markerHide.ts`：读模型树（全文已解析，不再 ensureSyntaxTree / 等后台补齐后重扫）；
  - `markerSpace.ts`：读模型树判代码块；
  - `typography.ts`：读模型树做行装饰。
- **脚注体子解析去重**：`ir.ts` 的 `prepareRefMap` 与 `pushFootnoteBodies` 共用同一份规范化脚注体树（每个定义体 ≤1 次子解析）；全量 parse 仍唯一。
- **视图/装饰辅助层**：`longformDecor.ts` / `longformViews.ts` / `tableViews.ts` 复用 `EditorModel.longform` / `raw` / `bom`，不再各自全文 `doc.toString()`。
- `scripts/check-boundaries.sh`：`R7_ALLOW_FROZEN=""`；自检改为「旧 typography 里再 parse 必须失败」「editorModel 不得成为第二解析入口」，构建器放行 / 扩项拦截自检保留。

### 3 万字输入计数契约（G17）

- `src/editor/__tests__/b2InputCount.test.ts`：3 万字文档（标题 / 段落 / 公式 / 表格 / mermaid / callout / 脚注 / block id，20 个脚注定义）上挂全量编辑器扩展：
  - 创建期：全文 `gfmParser.parse` 恰好 1 次；
  - 每次击键：**全文 parse 恰好 1 次**，parse 总数 ≤ 1 + 脚注体数（每个定义体 ≤1 次子解析），全文 `Text.prototype.toString` ≤3 次（旧口径 9 处），且模型随文档变化换新；
  - 仅选区变化：0 次 parse、0 次全文物化；
  - 进程内 3 万字输入延迟中位数设宽松上限（防退化；GUI 输入 P95 / 帧代理见 perf 证据）。
- 旧「最多 5 次全量 parse」的来源（blockIds / linkDisplay / 3 处 findLongformRanges）已消失：R7 静态检查见 `bash scripts/check-boundaries.sh`，计数断言见上述测试。

### B2 先决条件（B48/B49，保持已交付）

- **B48（GUI 基线）**：macOS 基线机 release 口径 `bash scripts/perf-gui.sh --strict` → `ok=strict`。原始输出 [perf-gui.txt](../v0.12.7/perf-gui.txt)（`head`、`tree`、`dirty=no`、`profile=release`、`loadavg`、`prewarmed`、三项数值与帧代理均在文件内）。因本机 `osascript` 经 System Events 发送按键被 TCC 拒绝（1002），输入 P95 的击键改由 CUA `typeText` 注入（样本数见 `perf-gui.txt` 的 `samples`）；其余步骤（release `--no-bundle --features perf-probe` 构建、`gen-vault.mjs` 夹具、测试钩子、`--strict` 断言）与原脚本一致。`frame_proxy_p95_ms` 只是 keydown→double-rAF 代理，不是 keydown→paint（B40 保持开启）。
- **B49（脚注定义体 IR 对齐）**：
  - `src/editor/ir.ts`：脚注定义体子解析前按 comrak FootnoteDefinition 容器规则规范化（续行剥外层引用前缀 + 4 列缩进 / 列表内容缩进），构造与掩码坐标经起止双映射回填原文；定义体内公式不再被顶层重复产出（去重 math 构造/掩码）；子解析不再产出内核不产出的 block_id；定义体内 `[ref]:` 进入文档级 refMap（先定义者生效、按原文位置与顶层定义排序，与 comrak 一致）。
  - `src/editor/dialect.ts`：footnote 定义块 `from` 对齐内核 sourcepos（`[` 处，含引用/列表嵌套）；定义块内列表深度、HTML 续行、段落打开状态跟踪，修正 `[^n]:` 空首行 + 缩进/懒续行、列表续行、引用前缀与 HTML 块的 span 与元数据；把 `quoteDepth`/`indent` 暴露给 IR 子解析。
  - `tests/corpus/syntax-constructs.json`：footnote 组新增 16 条（缩进段落/多行/列表/任务/引用/围栏代码/标题/表格/HTML/公式/定义体内交叉引用与图题/定义体内引用定义/块 ID/有序列表续行/块引用内脚注/列表内脚注），共 17 条；`syntax-constructs.ir.json` 由 `IRIS_UPDATE_SYNTAX_IR=1` 重新生成，新增 `expect_filtered` 由 `IRIS_UPDATE_FILTERED=1` 生成。
  - **残余差异 allowlist**：[ir-allowlist.md](../../ir-allowlist.md)（3 条，均为顶层 Lezer 树在定义块边界未重切造成的 tail/顶层列表差异，含最小样例与重估触发）。

## 验证记录

- TS：`pnpm vitest run src/editor` 37 文件 518 passed / 1 skipped；`pnpm test` 78 文件 874 passed / 1 skipped；`pnpm exec tsc --noEmit -p tsconfig.json` 通过。
- Rust：`cargo test -p iris-core --test syntax_corpus --test syntax_filtered --test syntax_semantics --test syntax_shadow` 全通过。
- 边界/R7：`bash scripts/check-boundaries.sh` 通过；`bash scripts/check-boundaries.sh --self-test` 全通过（含旧白名单清零的两条自检）。
- 视觉：`node scripts/visual-regression.mjs` → [visual-regression.txt](visual-regression.txt)（`OK=154`，154 张零差异，exit 0）。
- 输入/GUI：`bash scripts/perf-gui.sh --strict` → [perf-gui.txt](perf-gui.txt)（`ok=strict`；`head` / `dirty=no` / `loadavg` / 样本数见文件头；CUA 注入说明同 B48）。该文件为 B2 代码提交 `98e697c` 的清洁树复测；此前一次在构建余热下的试跑出现越线，未采用为证据。帧代理仍是 keydown→double-rAF 趋势，不冒充 keydown→paint（B40 保持开启）。
- 提交门禁：`bash scripts/gates.sh --tier commit` 18/18，见 [gates-commit.txt](gates-commit.txt)（head 以文件头为准；`dirty=no`）。

## 闭合与残余

- **闭合**：G17（每击键多次全文档解析/物化）、G16（悬停卡每次全文物化，随 linkHover 迁移顺带闭合）；A66 保持闭合（B1）；B48/B49 已完成；R7 旧白名单清零。
- **未变**：B40（真实 keydown→paint 未采样，`frame_proxy` 仍只是代理）；[ir-allowlist.md](../../ir-allowlist.md) 的 3 类脚注体残余差异（B2 未触发重估条件，原样保留）；视觉基线仍为当前 154 张。
