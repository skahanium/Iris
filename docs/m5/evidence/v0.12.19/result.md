# v0.12.19 验收结论（M5.5 · B7b A 类契约违反清零）

> 状态：实现完成；**cargo 侧门禁与视觉回归未在本机执行**（环境限制，见「门禁」）。
> 本批不合并 `main`、不打 tag、不 push（用户约束）；v0.12.20（B7c）仍未开始。
> 结论只引用证据文件与可复核事实（[docs/README 维护规则 1/9](../../../README.md)）。

## 交付

| 项 | 内容 | 测试 / 证据 |
|---|---|---|
| A19–A22 选中态 hover | 反链当前项、大纲当前项、设置导航当前项、视图分区选中项在选中面上提供 `box-shadow: var(--cursor-ring)` 可见反馈；不再被后置选中规则吃掉，也不再用与选中同值的底色 | `src/shell/BacklinksPanel.module.css`、`SettingsPanel.module.css`、`FileTree.module.css`；`check-design-consistency.sh` 规则 23「选中项 hover 必须有可见反馈」（4 处已核对）+ 自检负向夹具；设计门禁自检 / 真实仓库均通过 |
| A42 未引用脚注定义 | 无引用定义（`number === null`）不折叠；宽屏页边注不承载它，窄屏文末注也只列被引用定义，避免正文/文末重复 | `src/editor/longformViews.ts`；`longformViews.test.ts` 新增宽屏与窄屏用例 |
| A43 公式 / mermaid 让位 | 新增模型层 `structuralClaimRanges`（表格块 / HTML 块 / frontmatter），公式层按结构区间过滤；不依赖其它装饰 field 的更新顺序，表格以源码显示时也不在表块内嵌套公式 | `src/editor/structuralClaims.ts`、`longformDecor.ts`；`longformDecor.test.ts` 覆盖表格内公式与 HTML 块内 mermaid |
| A44 光标进入判据 | longformDecor / longformViews / tableViews / frontmatterFold / irisBlockDecor 统一为 `state.selection.ranges` 任一选区严格 overlap；spec §3.1 已澄清（§6 登记） | `src/editor/*.ts`；各层新增多光标用例（测试态启用 `EditorState.allowMultipleSelections`）；`docs/spec.md:333,563` |
| A45 链接让位 | `claimedByDialect` 增读模型结构占位（表格块 / HTML 块 / frontmatter），表块内链接不再产出嵌套 replace | `src/editor/linkDisplay.ts`；`linkDisplay.test.ts` 用例 |
| A46 行尾 ID 让位 | `blockIds.ts` 导出 `blockIdsReplacedRanges` 并纳入 `markerHide.claimedRanges` | `src/editor/blockIds.ts`、`markerHide.ts`；`markerHide.test.ts` 用例 |
| A47 围栏缩进 | `longform.ts` 围栏起始仅在 `indentColumns < 4` 时开栏；缩进 ≥4 按缩进代码块处理 | `src/editor/longform.ts`；`longform.test.ts` 用例 |
| A48 行内代码单一实现 | 删除 `longform.ts` 本地正则，复用 `dialect.inlineCodeRanges` 状态机（在已掩码围栏/代码块后的文本上扫描） | `src/editor/longform.ts`；`longform.test.ts` 跨空行反引号用例 |
| A39 / A40 / A41 | 不实现；按 hardening §4 写四元组（理由 / 代价与收益 / 可观测触发 / 复核点） | `docs/debt.md` A39–A41 |
| 文档与门禁同步 | debt A19–A22 / A42–A48 标已修、A39–A41 四元组；plan v0.12.19 改为结构占位口径；spec §3.1 任一选区并补 §6 记录 | `docs/debt.md`、`docs/m5/plan.md`、`docs/spec.md` |

## 门禁

- 干净树（`head=e9d1a2e`、`dirty=no`）下跑 `bash scripts/gates.sh --tier commit --out …`，原始输出见 [gates-commit-clean.txt](gates-commit-clean.txt)：18 步中 17 步 PASS；唯一 FAIL 是 `cargo clippy`（`~/.cargo/config.toml` 的 ustc 镜像 `blake3` 下载超时，exit 101）。本批不改 Rust 代码或依赖清单。
- 本批额外验证：
  - `pnpm test`：**982 passed / 4 skipped**（90 个文件：88 passed + 2 skipped）。
  - `pnpm typecheck`：通过；`pnpm lint`：45 warnings / 0 errors。
  - `bash scripts/check-design-consistency.sh --self-test`、真实仓库：均通过；新增规则 23 负向夹具「选中项 hover 零反馈」被拦下，真实仓库核对 4 处选中项。
  - `bash scripts/check-doc-sync.sh --self-test`、真实仓库：通过（规则 28 核对 17 个文档；28a 27 handler、28b 8 事件、28c 36 注册）。
  - `bash scripts/check-doc-links.sh`、`check-boundaries.sh --self-test`/真实仓库、`check-evidence-writes.sh --self-test`/真实仓库：均通过。
- **cargo clippy 未能运行**：行为层（cargo test / Tauri 构建 / 黄金对拍 / 崩溃烟测 / 基准）同理未跑；不是本批代码失败。
- **视觉回归未跑**：本机无可用浏览器/基线环境；B7b 计划中的「受影响状态视觉 before/after + 全量对拍」尚未兑现，未伪造截图或全绿结论。A19–A22 的选中态 hover 目前由设计门禁规则 23 与 CSS 代码审阅支撑；真实视觉验收留基线机。

## 已知残余

- A39 / A40 / A41 延后（四元组见 [debt.md](../../../debt.md)）。
- cargo 侧门禁与视觉回归待基线机或 CI 执行。
- B7c（v0.12.20）尚未开始：A/B/G 逐条判定、ADR 重估补行、M5.5 总验收与最终证据、按规则 8 删除 `docs/m5/`、门禁切「无里程碑」fail-closed 模式。
