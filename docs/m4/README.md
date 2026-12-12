# M4 入口：打磨（v0.11.0）

> 状态（v0.11.20 订正）：**v0.11.0–v0.11.3 已合入 `main`、未打 tag**（无独立 release 证据，见 [debt.md](../debt.md) §0.5）；**v0.11.4 / v0.11.5 / v0.11.6 已合入 `main` 并打 annotated tag**；**v0.11.7–v0.11.12 已合入 `main`、未打 tag**（无独立 release 证据，见 [debt.md](../debt.md) §0.5）；**v0.11.13（契约订正 + 序列收口）、v0.11.14（发布门自检修复）、v0.11.15（perf 脚本机器负载守卫）、v0.11.16（前端数组 memo 化）、v0.11.17（文档订正 · debt G15 定案）已合入 `main` 并打 annotated tag**；**v0.11.18（文档体系清理）已合入 `main` 并打 annotated tag**；**v0.11.19（前端交互整合：统一搜索 / 顶栏减负 / 命令面板精简 / 文件行去日期列）已合入 `main` 并打 annotated tag**（发布门 28 步全绿零 SKIP + 真机验收证据见 [evidence/v0.11.19](evidence/v0.11.19/)）；**v0.11.20（编辑器列表呈现与缩进：渲染显示符号 / 编号、Tab / Shift+Tab、行首全角空格输入辅助）进行中**——M4 是「最后一轮，不是第一次设计」：把前面各里程碑推后的设计语言修订、新能力面、门禁补强、测试债务与收口项一次做完。**M3e（v0.9.0）已完成「第一次认真设计」**，M4 不再承担它。
> 前置：v0.10.0（M3f）/ v0.10.1（纯文档补丁）/ v0.10.2（代码补丁）已线性合入 `main` 并打 annotated tag。
> 契约：[spec.md](../spec.md)（v0.48）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M4 / §1.3](../roadmap.md) · [debt.md](../debt.md) · [ADR-0036](../decisions.md)（设计语言修订）· [ADR-0037](../decisions.md)（新能力面）· [ADR-0039](../decisions.md)（列表呈现与缩进）

## 1. 范围

### 设计语言修订（ADR-0036）

- **面差判据修订**（引入第三层面）：`--raised` ≠ `--paper`，规则 14 判据扩展
- **hover 极性**：提亮→压暗（规则 15 判据 + `HOVER_OK` 按底面重写）
- **焦点环去朱砂**：`--focus-outline` → `--focus-color`（`--ink` 或 `--info` 派生），规则 18 `STATE_TOKENS` 补入
- **壳色提亮**：`--shell` 浅色 `#e6e2da` → `#ece8e0`（规则 14 限值）
- **数据表格专属结构线**（ADR-0030 重估点）：文档层与视图表的列分隔线

### 新能力面（ADR-0037）

- **设置面板扩项**：字体 / 强调色 / 段首缩进（五项→八项）
- **字体随包**：`NotoSerifSC-VF.ttf` + `@font-face` + CSP `font-src` + 黄金样例重生成
- **删除笔记**：`doc.delete` 命令 + 内核 + UI 入口 + 确认框
- **⌘F 文档内查找**：`@codemirror/search` 集成
- **视图 0 视图空态**（spec §3.5「视图分区」修订）
- **`editor.focusMode`** 注册（专注模式）

### 收口与门禁

- 动效收口（120–200ms 全量审计 + 减少动态效果真机验收）
- 深色主题细节 + mermaid 深色导出修正
- 可访问性收口（a11y 树形状复核）
- 截图回归（1440/1024 长期基线缺口）
- CJK / 页边槽 / 字体栈细节
- 16ms 帧预算（**目标线**，spec §4.2；当前无测量，见 [debt.md](../debt.md)）+ 视图查询 20k 转硬门槛
- 门禁规则 24–26 + B38/B39 + G4/G6
- 测试缺口 C5–C8 + 债务收口 B27/C24
- 一周真实 dogfood + 日志

## 2. 非目标

- 不做 Windows 真机验收（v1.1）
- 不引入插件运行时（ADR-0007/0011 刻意冻结）
- 不拆 `App.tsx` / 不加层级方向门禁 / 不兑现插件运行时 / 不删零引用 binding（推 M5）
- 不做 v1.0 破坏性变更
- 不做 <400px 第三档（spec §3.5 明确裁定不做）

## 3. 契约门槛

1. **spec**：bump v0.48 + §6 登记（设计语言修订 + 设置面板扩项 + 新能力面 + 字体随包）
2. **ADR**：ADR-0036（设计语言修订）+ ADR-0037（新能力面契约）
3. **门禁**：规则 24–26 + 规则 14/15/18/22 判据修订 + 尺寸阶梯 token；`CURRENT_MILESTONE_DIR` → `docs/m4`
4. **commands.md**：`doc.delete` / `editor.focusMode` 登记 + `app.openSettings` 扩项
5. **roadmap**：§1.3 v0.11.0 行 + §1.2 设计轨道

## 4. 验收

- `bash scripts/gates.sh --tier commit`（18 步）全绿
- `bash scripts/gates.sh --tier behavior`（9 步）全绿
- `bash scripts/gates.sh --tier release`（28 步）全绿 + 证据入库
- `node scripts/visual-regression.mjs --update` + `--threshold 0` 复验（张数见该脚本输出；v0.11.0 起 4 档视口，磁盘上 150 张——本行不再复述数字，见 [debt.md](../debt.md)）
- **M4 断言清单脚本：未交付**（`scripts/manual-acceptance-v0.11.0.mjs` 不存在；v0.10.2 那份已归档为 `scripts/archive/manual-acceptance-v0.10.2.mjs`）
- `bash scripts/check-design-consistency.sh --self-test`（新规则正负向夹具）
- 16ms 帧预算（目标线；**当前无 keydown→paint 测量，不构成可验收承诺**）
- 黄金样例三件套重生成后对拍（**未完成**：`expected/fixture.pdf` 未随字体栈变更重生成）
- 一周真实 dogfood + 日志（**进行中**：`docs/m4/dogfood.md` 只有第 1 天，汇总五维全为「待评」）
