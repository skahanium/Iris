# v0.12.15 验收结论（M5.5 B6b 视图接入与块身份）

> 状态：**已完成**（perf-gui 输入 P95 一项记为阻塞，见「性能」）。
> 结论只引用证据文件，不手抄性能数字（[docs/README 维护规则 1/9](../../../README.md)）。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| A53 | 只读 IPC `view_note_model`（commands.md 先登记；内核 `ViewNoteModel` 复用 `syntax::iris::scan` + `parse_view_note`；与 `view_query` **共用**准入与 `errors` 口径）；外壳删 `parseViewNote` / `parseQuerySort` 手写扫描，`ViewPane` 改用模型（删 `text` prop） | [view-note-model.md](view-note-model.md)；`view.rs` note_model 6 条、`view_query.rs` 准入同源 1 条、`ViewPane.test.tsx` +3 |
| C31 | 语料 `expected_blocks`（13 条列表用例）双侧对拍；编辑器 `blockScan` 按内核 `visit_item` 分段 | [block-id-diff.md](block-id-diff.md)；`corpus.rs` + `blockIds.test.ts`，52 例全绿 |
| C32 | 视图笔记导出金样（typst 源 + docx 文本层，不进 PDF 三件套） | `export_pipeline::golden_view_note`；`tests/golden/m3-export/fixture-view.*` |
| frontmatter | §2.5 补 `row_type` 保留键 + 互引段；§2.6 新增「视图笔记模型」条；§2.8 回指 §2.5；§6 登记（v0.50 行） | `check-doc-sync` / `check-doc-links` 通过 |
| 视觉 | 12 / 13 / 22 / 19 四态 14 张重拍（视图区摘要由空变为真实 `iris` 查询） | [visual-before-after.md](visual-before-after.md)；最终全量 `OK=154` |
| 债务 | A53 / C31 / C32 闭合；新增 C41（docx 文本层 `<w:br/>` 不断行）、C42（视觉 runner CDP 无超时） | [debt.md](../../../debt.md) |

## 语义变化（有意）

- 视图「返回表格」后的说明文字来自**读盘**的 `view_note_model`，不再是编辑器缓冲：
  `returnToView` 先 `ensureSaved` 再切回，与铁律 1「文件是唯一真相」一致。
  `App.test.tsx` 的 fake `SaveCoordinator.requestSave` 此前**不落盘**（只改状态），
  现走 App 传入的真实 `doc.save`；原「ViewPane 拿到最新缓冲文本」用例改名并改断言为
  「说明来自读盘的模型」。
- 多个 `iris` 块：外壳此前「取第一块」，现按内核报结构化错误（摘要区显示「iris 查询块有误」）。
- 列表项块身份：编辑器此前任务项 0 块、loose 项 2 块，现与内核一致（任务项 / loose 项各 1 块，
  只在嵌套子列表处切段）。

## 门禁

- commit 层 18 步：`failed=0 skipped=0`。
- behavior 层 9 步：`failed=0 skipped=1`（skip = PDF 文本层对拍，见下）。
- release 层 28 步：`failed=0 skipped=1`，原始输出见 [gates.txt](gates.txt)（exit 3 = 有 SKIP，
  非失败）：含视觉回归 `OK=154`、30k 字 IR P95 913µs ≤ 8ms、2k 搜索 P95 ≤ 1ms。
- **skip 的那一步**：`accept-m3-export.sh` 的 PDF 文本层对拍需要 pypdf，本机没有该模块 → exit 77
  SKIP（不计通过）。typst 源 / docx 文本层 / docx 结构对拍已通过；本批导出路径零改动
  （C32 只新增 `fixture-view` 两件套，`iris` 块按普通 `code_fenced` 交 Pandoc）。补跑方式：
  `MIMO_PYTHON=<含 pypdf 的解释器> bash scripts/accept-m3-export.sh`。

## 视觉

见 [visual-before-after.md](visual-before-after.md)：4 个状态 14 张重拍（均有意改动，先看
`.actual.png` 再重拍），其余 140 张保持原基线；`blockScan` 重写后**再跑一次**全量对拍仍 `OK=154`。

## 性能

- 无头（gates.txt，release 构建）：`parse_doc` 30k 字 P95 3.21ms、IR 构建 P95 913µs；
  `search_2k` p95 ≤ 969µs；`view_query_full_dsl_2k` p95 725µs、`view_query_no_limit_2k` p95 2.34ms、
  `tag_filter_2k` p95 14.81ms——均在预算内。本批未触及索引与查询求值路径。
- `perf-gui.sh --strict`：**阻塞，未采到输入 P95**（与 v0.12.14 同一阻塞，已复核）。
  应用构建成功、`cold_start_input_ms=1715`、`memory_rss_kb=173136` 已测到，但输入采样靠
  osascript 发按键，macOS 拒绝「osascript 不允许发送按键」（辅助功能权限未授予运行脚本的宿主应用），
  `perf 样本不足：0`。用户裁决（v0.12.14 沿用）：先交付、证据记阻塞。补跑方式：在
  「系统设置 → 隐私与安全性 → 辅助功能」授权后
  `bash scripts/perf-gui.sh --strict --out docs/m5/evidence/v0.12.15`。
- 20k 规模（`perf-views.sh --full`）**未跑**：本批改动为外壳呈现 / 编辑器块扫描 / 单文件只读 IPC，
  不触及 20k 首开与锁边界路径；与 v0.12.14 口径一致。

## 自查一轮（复核修补）

1. `commands.md` 返回形态订正：`sort` 是 `[字段, 是否降序]` 元组（与 bindings 逐字一致）、
   未闭合块整体 `null`（原写「未闭合时等于开栏行」与实现矛盾）、`name` 可为空串。
2. `session` 准入逻辑抽 `read_view_note` / `ensure_suspected_error` 供两个只读投影共用，
   补 `Session::view_note_model` 与同源对拍测试——此前 `view_note_model` 少了疑似视图的那句
   `errors` 文案，「两者 `errors` 一致」的契约不成立。
3. `blockScan` 第一版把 `Task` 当分段单元，6 条语料全绿但 **loose 任务项会丢段**（`Task` 之外的
   段落连同行尾 ID 一起丢）；改为「分段单元恒为 `ListItem` + 预扫登记项内全部非子列表块节点」，
   新增 7 条边角用例（内核真值由 `parse_doc` 实测）后双侧 52 例全绿。
4. 视觉漏网：`19-hover-selected-view` 同样渲染视图区，首次重拍后仍 DIFF；确认同根因后补拍。
5. 发布门一次静默挂起 6 小时（视觉步骤 128/154，CDP 调用无超时）——记为债务 C42，单独重跑 `OK=154`。

## 残余

- C41 / C42 见 [debt.md](../../../debt.md)（均为工具/抽取层，不影响产物正确性）。
- `expected_blocks` 只对拍块表（种类 + 行区间），不比对绝对字节偏移。
