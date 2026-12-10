# M4 施工计划：v0.11.0「收口」

> 契约：[spec.md](../spec.md)（v0.48）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M4 / §1.3](../roadmap.md) · [debt.md](../debt.md) · [ADR-0036](../decisions.md) · [ADR-0037](../decisions.md)
> 前置：v0.10.0 / v0.10.1 / v0.10.2 已线性合入 `main` 并打 annotated tag（28 步发布门全绿、60 张基线 OK=60、手工验收 16/16）。

## 1. 范围

7 组提交（M0–M7），文档先行 + 代码后行。详细步骤见 [README.md](README.md) §1。

| 组 | 内容 | 组提交数 |
|---|---|---|
| M0 | 文档先行（m3f 冲突修正 / docs/m4/ / ADR-0036+0037 / spec v0.48 / CURRENT_MILESTONE_DIR / commands 登记） | 1 |
| M1 | 设计语言修订（面差判据 → hover 极性 → 焦点环 → 壳色 → 数据表格结构线） | 1 |
| M2 | 设置面板扩项（fontProse / accentColor / paragraphIndent） | 1 |
| M3 | 字体随包（NotoSerifSC + fetch 泛化 + typst 模板 + @font-face/CSP + 回退提示 + 黄金样例） | 1 |
| M4 | 新能力面（删除笔记 / ⌘F / 视图空态 / focusMode） | 2 |
| M5 | 门禁补强（规则 24–26 + B38/B39 + G4/G6 + 自检夹具） | 1 |
| M6 | 测试与债务收口（C5–C8 / B27 / C24） | 1 |
| M7 | 收口项（动效/深色/a11y/截图回归/CJK/性能债/16ms 帧预算/dogfood 日志） | 1 |

## 2. 契约门槛

1. **spec**：bump v0.48 + §6 登记（设计语言修订 + 设置面板扩项 + 新能力面 + 字体随包）。§6 行的写法：「修订既有条款」写「由 X 改为 Y」+ 理由 + 断言归属（规则 N）。
2. **ADR**：ADR-0036（设计语言修订，六段式：日期/状态/背景/选项/决定/后果/重估触发）+ ADR-0037（新能力面契约）。
3. **门禁**：规则 24–26 + 规则 14/15/18/22 判据修订 + 尺寸阶梯 token；`CURRENT_MILESTONE_DIR` → `docs/m4`。新规则各带 ≥1 `expect_fail` + ≥1 `expect_pass`（`roadmap.md:76` DoD）。
4. **commands.md**：`doc.delete` / `editor.focusMode` 登记 + `app.openSettings` 扩项（五项→八项）。
5. **roadmap**：§1.3 v0.11.0 行（已有首批条目）+ §1.2 设计轨道。

## 3. 非目标

- 不做 Windows 真机验收（v1.1）。
- 不引入插件运行时（ADR-0007/0011 刻意冻结）。
- 不拆 `App.tsx` / 不加层级方向门禁 / 不兑现插件运行时 / 不删零引用 binding（推 M5）。
- 不做 v1.0 破坏性变更。
- 不做 <400px 第三档（spec §3.5 明确裁定不做）。
- 不改 `command_list` IPC 契约、不改内核 `when` 谓词、不改 `CommandVisibility` 语义。

## 4. 验收

### 机械门禁

- `bash scripts/gates.sh --tier commit`（18 步）全绿
- `bash scripts/gates.sh --tier behavior`（9 步）全绿
- `bash scripts/gates.sh --tier release`（28 步）全绿 + 证据入库（**未完成**：`docs/m4/evidence/` 不存在；v0.11.0–v0.11.3 均未跑过 release 门）
- `bash scripts/check-design-consistency.sh --self-test`（新规则正负向夹具）
- `bash scripts/check-doc-sync.sh --self-test`（规则 25 等新规则）

### 视觉与验收

- `node scripts/visual-regression.mjs --update` + `--threshold 0` 复验（张数见该脚本输出；磁盘上 150 张，本行不再复述数字）
- **M4 断言清单脚本：未交付**（`scripts/manual-acceptance-v0.11.0.mjs` 不存在）

### 性能与发布

- 16ms 帧预算（目标线；需新增 keydown→paint 采样脚本——**当前不存在**）
- 黄金样例三件套重生成后对拍（`accept-m3-export.sh`；**未完成**，见 §6 残余表）
- 一周真实 dogfood + 日志（**进行中**：`docs/m4/results.md` 不存在；`docs/m4/dogfood.md` 只有第 1 天）

## 5. 完成状态

| 组 | 状态 | 交付物 |
|---|---|---|
| M0 文档先行 | ✅ 完成 | m3f 冲突修正 / docs/m4/ / ADR-0036+0037 / spec v0.48 / commands 登记 |
| M1 设计语言修订 | ✅ 完成 | 面差判据 / hover 极性 / 焦点环 / 壳色 / 数据表格结构线 |
| M2 设置面板扩项 | ✅ 完成 | fontProse / accentColor / paragraphIndent |
| M3 字体随包 | ✅ 完成 | NotoSerifSC + fetch 泛化 + typst 模板 + @font-face/CSP |
| M4a 删除笔记 | ✅ 完成 | doc.delete + UI 入口 + 确认框 |
| M4b ⌘F + 空态 + focusMode | ✅ 完成 | @codemirror/search / 视图 0 空态 / editor.focusMode |
| M5 门禁补强 | ✅ 完成 | 规则 24（CALLOUT_TYPES）/ 规则 25（事件对拍）/ 规则 26（值级对拍） |
| M6 测试与债务 | ✅ 部分完成 | C5（命令面板测试）/ C7（几何断言）/ C8（防抖竞态）/ B27（证据 README） |
| M7 收口项 | 🔄 进行中 | 动效审计 ✅ / 深色主题 ✅ / a11y ✅ / 截图回归（1440/1024 缺口）/ 性能债 / dogfood |

## 6. 已知残余

| 项 | 说明 | 影响 | 后续 |
|---|---|---|---|
| 截图回归 1440/1024 | ✅ 已完成（v0.11.0/m7-closeout：90 张基线补拍） | — | — |
| C6 零测试模块 | ✅ 部分完成（motion + recentVaults 共 13 个测试） | — | — |
| C24 脚本归档 | ✅ 已完成（32 个脚本归档 + README） | — | — |
| 性能债 | 🔄 进行中（blockIds LRU + syntaxTree 已完成；FileTree 虚拟化 v0.11.2 进行中） | 大库性能 | v0.11.2/v0.11.3 |
| 16ms 帧预算 | ❌ 未实现：v0.11.0 加的 `assert p95 < 16` 拿输入延迟（keydown→rAF）冒充帧预算（keydown→paint），v0.11.3 已移除；全仓无 keydown→paint 测量 | 目标线无趋势可记录 | 需新增采样脚本（见 [debt.md](../debt.md)） |
| dogfood 一周 | ✅ 已创建（docs/m4/dogfood.md） | — | — |
| 黄金样例重生成 | ❌ 未完成：`expected/fixture.pdf` 未随 `typst-template.typ` 的字体栈变更重生成（入库 PDF 的 `/CreationDate` 是 2026-12-05、嵌入字体无 NotoSerifSC；区间内唯一变化的黄金产物是 `fixture.docx`，且字节数不变） | 字体就位时黄金对拍必红 / 字体未就位时整体 SKIP | 字体就位后跑 `accept-m3-export.sh --update` + 人工复核（见 [debt.md](../debt.md)） |
| P3 FileTree 虚拟化 | `.kids` 嵌套组需 DOM 结构重构，超出补丁范围 | 大库性能 | 需独立规划 |
| P4 ViewPane 表格虚拟化 | 同上 | 大视图性能 | 需独立规划 |
