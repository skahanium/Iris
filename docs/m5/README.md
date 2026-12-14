# M5 入口：语法体系地基（v0.12.0）

> 状态（2026-12-14）：`branch-v0.12.0` **已合入 main 并打 annotated tag `v0.12.0`**——发布门 28 步无 FAIL、无 SKIP（原始输出 [evidence/v0.12.0/gates.txt](evidence/v0.12.0/gates.txt)，结论见同目录 `result.md`）。版本与里程碑状态的唯一记载是 [roadmap.md §1.3](../roadmap.md)。独立补丁 `branch-v0.12.5`（编辑器块分隔呈现）**已合入 main 并打 annotated tag `v0.12.5`**（[evidence/v0.12.5/result.md](evidence/v0.12.5/result.md)）。
> 前置：M4（打磨）以 v0.11.23 收口；DoD 的「连续一周 dogfood」为 **PARTIAL**（1 天），义务转入本阶段持续执行（见 [dogfood.md](dogfood.md)）。v0.11.24 不再发布。
> 契约：[spec.md](../spec.md)（v0.50）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M5 / §1.3](../roadmap.md) · [debt.md](../debt.md) · ADR-0043 / ADR-0044（[decisions.md](../decisions.md)）
> 方案与施工单：[plan.md](plan.md)（长期方案与施工单已按维护规则 8 删除，历史在 tag `v0.12.0` 与提交信息中）

## 范围

- **一块地基**：语法注册表（构造 × 磁盘 / 退化 / 渲染 / 导出 / 写盘 × 语料）+ 语法模型（IR：块 + 构造 span + 掩码 + 诊断，跨侧 UTF-16 坐标）；内核与编辑器从同一注册表派生识别分支。
- **两侧一致**：同一份共享语料由 Rust 与 TS 断言同一 IR；编辑器装饰层只读 IR（v0.12.1 起，白名单只减不增）。
- **导出正确**：reader 方言显式 pin、围栏 info string 归一化、filter 消费 IR（一次 parse）、黄金三件套重拍。
- **视图 / 属性接入**：`iris` 查询块与 `type: view` 键集进注册表与语料（v0.12.2 / v0.12.3）。
- **看守**：注册表完备性、禁止自 parse、语料覆盖、GFM 块级子集外部 oracle（v0.12.4）。

## 版本切片

| 版本 | 级别 | 内容 |
|---|---|---|
| v0.12.0 | 小版本（本里程碑） | 契约 + 注册表 + IR + 内核 + 导出 reader / 围栏 / filter + 门禁接线（S0–S6 已完成） |
| v0.12.1 | 补丁 | 编辑器接入 IR（等价迁移，视觉基线零差异）+ 删除第二套扫描 |
| v0.12.2 | 补丁 | 呈现正确性（引用式链接 / 自动链接 / 实体 / 表格对齐 / `iris` 块） |
| v0.12.3 | 补丁 | 视图 / 属性接入（只读 IPC + 围栏渲染器注册） |
| v0.12.4 | 补丁 | 符合度看守 + 债务清零 + 收口 |

## 当前进度

- S0 开档（M4 收口 / M5 建档 / 版本号 0.12.0）：**完成**。
- S1 契约（ADR-0043 + spec v0.49 + 术语 + 同步面）：**完成**；收口修订 **spec v0.50 + ADR-0044**（reader 分工 / frontmatter 导出策略 / I12 迁移期例外）。
- S2 注册表与 IR 类型（42 项 + 完备性测试 + ts-rs 绑定）：**完成**。
- S3 内核语法模型（掩码 + 构造 span + 影子对拍；`view` 的 iris 扫描收敛到 `syntax::iris`）：**完成**。
- S4 语料 v3（块 + IR，只增不改）+ 逐构造语料（42 条）+ TS 版本门禁：**完成**。
- S5 导出（reader 显式 pin、围栏归一化、裸自动链接分工、图题注 raw figure、逐构造导出断言、黄金三件套重拍）：**完成**；收口修复后已重拍并补人工抽检记录（见 `tests/golden/m3-export/README.md`），**PDF 文本层待基线机补跑**（本机缺 pypdf）。
- S6 门禁接线（R7 语法识别入口白名单 + 自检夹具；注册表/语料/导出断言已在 cargo test 内）：**完成**。
- S7 起（验收与证据）：见 [plan.md](plan.md) §3。
