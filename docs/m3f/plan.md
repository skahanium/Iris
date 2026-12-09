# M3f 施工计划：v0.10.1（纯文档补丁）+ v0.10.2（代码补丁）

> 契约：[spec.md](../spec.md)（v0.47）· [commands.md](../commands.md) · [platforms.md](../platforms.md)· [roadmap §M3f / §1.3](../roadmap.md) · [debt.md](../debt.md)（债台账）· [ADR-0034](../decisions.md)（补丁口径）· [ADR-0035](../decisions.md)（0.10.x 不做设计语言修订）
> 前置：v0.10.0（M3f 区域结构线）实现完成；v0.9.1 / v0.10.0 / v0.10.1 / v0.10.2 已于 2026-12-10 线性合入 `main` 并打 annotated tag（[debt.md](../debt.md) §0.1）。
> 完整方案与调查证据见 [PLAN-v0.10.1-v0.10.2.md](../../PLAN-v0.10.1-v0.10.2.md)（规划提案；落地后本文件为准）。

## 1. 范围

### v0.10.1 · 补丁 · 纯文档（零应用代码）

| 步 | 内容 | 交付物 |
|---|---|---|
| D0 | 债台账成文 | [debt.md](../debt.md)：34 条 ADR 重估触发逐条判定 + A/B/C 三类 + 门禁盲区 + 已接受清单 |
| D1 | 契约与路线图对齐（23 项必须修） | 基线 60 / 测试 658 / 模块 18 / 字体承诺改期 M4（15 处）/ `commands.md` 与 IPC 目录 / spec §6 三处缺口 / 归档 banner（38 个已收口文档）/ 死引用与失真注释 |
| D2 | 规划成文 | 本文件 + roadmap §1.3 两行 + ADR-0034/0035 + spec §6 v0.47 补登记 |
| D3 | 门禁补强 | 规则 22（纸面层白名单）、规则 16 补三盲区、`CHECKED_PROPS` 扩项（登记式）、自检夹具补齐、doc-sync 规则 7–9、设计规则 23、接线 `changed-tier --self-test`、`check-evidence-writes` 扫描面扩到 `src/`/`crates/`/`src-tauri/`/`.github/` |
| D4 | 流程债 | `docs/README.md` 维护规则 9（债只记 debt.md）+ 规则 10（状态行与 tag 一致） |
| D5 | 合规债 | `LICENSE` + `THIRD_PARTY_LICENSES.md` |
| D6 | 代码注释失真 | 3 处代码注释 + 2 处 160ms 已挪到 v0.10.2 S4（[debt.md](../debt.md) §0.3） |

### v0.10.2 · 补丁（代码）

| 步 | 内容 | 关键文件 |
|---|---|---|
| S1 | 命令面板与命令元数据 | `App.tsx`、`CommandPalette.tsx` + `.module.css`、`shortcutLabel.ts`、`commands.rs`（title/description）、`copy.ts` |
| S2 | 能力面入口 | `TopBar.tsx` + `.module.css`、`App.tsx`、`FileTree.tsx` + `.module.css`、`StatusBar.tsx` |
| S3 | 纸面层契约违反修复 | 各 `.module.css`、`editor.css`、`DocEditor.tsx`、`exportAssets.ts`、`longformViews.ts`、`icons.tsx` |
| S4 | 动效破口 + 注释失真 + 基线 | `App.module.css`、`editor.css`、`DocEditor.tsx`、`breakpoints.ts`、`export/mod.rs`、`longformViews.ts` |

## 2. 契约门槛

1. **spec**：§6 已补 v0.47 行（① 区域线相邻性登记 ② `--sidebar-w`/`--panel-w` 正文补齐 ③ `--hairline` 改名表述订正 ④ 字体承诺改期 M4）；版本号不 bump（v0.9.1 先例）。
2. **ADR**：[ADR-0034](../decisions.md)（纸面层判据 + 流程偏离）、[ADR-0035](../decisions.md)（0.10.x 不做设计语言修订）。
3. **门禁**：规则 22/23、doc-sync 规则 7–9、规则 16 补盲区、自检夹具补齐；`gates.sh` 的 28 步集合与段名**不变**（新检查并入既有脚本）。
4. **设计资产**：`mockups/shared.css` 的正文标题行高改为 `--lh-tight`（与 spec §3.5「正文 · 标题」1.4 一致）；`mock-ipc.mjs` 的命令桩与 registry 对拍（规则 23）。
5. **roadmap**：§1.3 已加 v0.10.1（纯文档）与 v0.10.2（代码）行；v0.11.0 行已列 M4 首批条目。

## 3. 非目标

- **不做设计语言修订**：面差判据 / hover 极性 / 焦点环去朱砂 / 壳色提亮 / 第三层面 / 设置面板扩项 / 视图 0 视图空态 / 删除笔记 / ⌘F 文档内查找 —— 全推 M4（ADR-0035）。
- **不补做 v0.9.1 的合入与 tag**：需发布门（28 步含视觉回归，基线机本地）；伪造 tag 会污染证据链。推 M4（[debt.md](../debt.md) §0.1）。
- **不改 `command_list` 的 IPC 契约、不改内核 `when` 谓词、不改 `CommandVisibility` 语义**：S1 只改外壳渲染与危险命令确认。
- **不拆 `App.tsx`**、不加层级方向门禁、不兑现插件运行时（ADR-0007/0011 刻意冻结）、不删 ts-rs 生成的零引用 binding。
- **不重写历史档案**：`m1a/results.md` / `m3e/results.md` / spec §6 旧行里的过期数字保留原样，改期事实记 [debt.md](../debt.md)。

## 4. 验收

### v0.10.1

- `bash scripts/gates.sh --tier commit`（18 步）全绿。
- 新增门禁自检全绿：`check-design-consistency.sh --self-test`、`check-doc-sync.sh --self-test`、`check-evidence-writes.sh --self-test`、`gates.sh --self-test`（含新接线的 `changed-tier.sh --self-test`）。
- `bash scripts/gates.sh --tier release`（28 步，约 9 分钟，干净树）：本机若无可运行 Chrome，视觉回归 SKIP → 退出码 3，**不据此宣称 v0.10.1 发布门通过**；发布门在基线机执行后另计入证据。
- 文档一致性可核：`grep -c "59 张"` 在 `docs/roadmap.md`/`scripts/` 为 0；`commands.md` 的 id 集合与 `commands.rs::registry()` 一致（规则 7 断言）。

### v0.10.2

- `bash scripts/gates.sh --tier commit` + `--tier behavior`（9 步）全绿：含 `cargo test`、`pnpm test`、`pnpm build`、Tauri 构建、黄金样例对拍、崩溃烟测。
- 手工验收（浅色 + 深色各一遍，基线机不可用时为主要证据）：

| # | 项 | 期望 |
|---|---|---|
| 1 | 浅色下选中正文 | 选区可见 |
| 2 | ⌘K / ⌘P / ⌘⇧F 按 ↓ | 选中行有底色 |
| 3 | 扫过浮层 / 表格 / 看板 / 单元格 chip | 有 hover 反馈 |
| 4 | 侧栏选中行 + 悬停 | 有反馈 |
| 5 | 点侧栏筛选框 | 有焦点环 |
| 6 | 右栏 tab 激活态 | 无 2px 墨色结构线 |
| 7 | 顶栏导出 / 检索按钮 | 无文档时禁用 + tooltip |
| 8 | ⌘K → 新建视图（未选中文件夹） | 弹落点选择 |
| 9 | 文件行 | 显示修改时间（`--text-secondary`） |
| 10 | ⌘K | 分组 + 6 条死入口不再出现 + `index.rebuild` 弹确认 |
| 11 | 34 条命令描述 | 无 `宿主 UI` / `spec §` / `frontmatter` / `hash 必填` / `黄金样例` / `GFM` / `.iris/` / `vault` |
| 12 | 面板快捷键 | `⌘O` 而非 `Cmd+O` |
| 13 | 导出 mermaid 标签墨色 | 与屏内一致 |
| 14 | callout | `提示 提示`（无 `note`） |
| 15 | 60 张基线 | 基线机 `--update` 后 `--threshold 0` 复验 |

## 5. 完成状态（2026-12-09）

- **v0.10.1（纯文档）已完成**：`gates.sh --tier commit` 18 步全绿；`check-version` /
  `check-evidence-writes` / `check-boundaries` / `check-doc-links` / `check-doc-sync` /
  `check-design-consistency` / `gates --self-test` 全绿。两个提交：d0–d2（文档）、d3–d5（门禁）。
- **v0.10.2（代码）已完成**：`--tier commit` 18 步 + `--tier behavior` 9 步全绿、零 SKIP
  （`MIMO_PYTHON` 指向带 pypdf 的 venv 后黄金样例 PDF 文本层对拍通过）；前端 60 个测试文件
  659 通过 / 1 skipped。
- 基线：60 张已重拍 + `--threshold 0` 复验 OK=60；`gates --tier release` 28 步 failed=0 skipped=0，
  证据在 `docs/m3f/evidence/v0.10.2/`（gates.txt / visual-baseline.txt / manual-acceptance.txt）。

## 6. 已知残余

- 60 张视觉基线需在**基线机**重拍 + `--threshold 0` 复验（本机 `m3f/README.md:19` 记录不可执行）。
- 浅色「牛皮纸感」与「选中不突出」在 0.10.x 内不消失（ADR-0035）。
- 规则 22 的存量豁免清单（18 处）在 v0.10.2 清零；`CHECKED_PROPS` 扩项带出的 20+ 处字面量豁免需在后续补丁逐条收敛（[debt.md](../debt.md) B35）。
- `m3e/results.md` / `m1a/results.md` 与 spec §6 旧行的过期数字按维护规则 8 不重写。
