# v0.4.2 证据目录（v0.4.1 自检补丁）

> 日期：2026-12-04 · 本目录只覆盖 v0.4.2；v0.4.1 与 v0.4.0 的证据保留在各自目录，**不覆盖**
> （docs/README.md 维护规则 8）。

## 为什么有 v0.4.2

v0.4.1 合入后做了一轮「对照计划与契约的自检」，发现**三处「契约已写、实现未改」的不一致**
（违反 AGENTS 铁律 3「与契约冲突的实现视为缺陷」），以及两处 UI 未消费新契约、一项计划内
语料补强未做：

| 项 | v0.4.1 的状态 | v0.4.2 处置 |
|---|---|---|
| spec v0.31「排序时缺失值恒在尾部」 | **未实现**：`cmp_sort` 仍把 null 当最小值，`sort: rating asc` 会把无 rating 的笔记顶到表头 | `eval_query` 排序对 null 固定在尾部，不随 asc/desc 翻转；金样自洽求值器拆出 `cmp_sort_value`（谓词仍用 null 最小的 `cmp_value`） |
| spec v0.31「`created/modified` 按本地时区」 | **未实现**：`epoch_ms_to_date` 仍按 UTC，东八区凌晨会显示前一天 | 新增 `epoch_ms_to_local`（Unix `localtime_r`，失败回退 UTC）；`auto_row_name` 同口径 |
| commands.md「`view.state` 列宽数值一律钳制不报错」 | **未实现**：按 `u32` 反序列化，小数/负数都 `INVALID_PARAMS` | 命令层接受任意有限数值并交给 `clamp_width`；非数值仍 `INVALID_PARAMS`；非法列名仍必须报错 |
| spec v0.31「界面在 `row_type` 缺失时必须禁用新建行」 | **未消费**：按钮只看 `onAddRow` | ViewPane 按 `folder` + `row_type` 禁用并给出准确 tooltip |
| spec v0.31「`visible=false` 时必须提示并提供打开入口」 | **未消费**：`addViewRow` 只弹「已新建行」 | toast 说明「当前查询条件未包含它」+ 「打开」动作 |
| 计划 G4-7 语料边界用例 | **未做** | 新增 `bom.md` / `crlf.md` / `empty.md` / `emoji-zwj.md` / `nfd-body.md` / `malformed-frontmatter.md` 及期望文件，`corpus.rs` 加存在性自检并把下限提到 10 |
| 计划「明确不做」项登记 §7.2 | **只登记了 trailer 一项** | 补登 9 项（dialect 只读、note_ref 改链、BOM 保留、F_FULLFSYNC、跨进程写锁、大库渲染、击键解析、⌘P fuzzy、导出管线） |

## 脚本与产出

| 脚本 | 覆盖 | 产出 | 等级 |
|---|---|---|---|
| `scripts/gates.sh docs/m2/evidence/v0.4.2/gates.txt` | 全部门禁原始输出 | `gates.txt`（14 项全 PASS） | 门禁 |

## 证据边界

- 门禁原始输出可复跑：`bash scripts/gates.sh docs/m2/evidence/v0.4.2/gates.txt`。
- 边界语料的期望文件由 `IRIS_UPDATE_CORPUS=1 cargo test -p iris-core --test corpus` 生成；
  生成时既有 4 个 `.expected.json` **未被改写**（git status 只出现新增文件），
  说明 comrak 关默认特性与本次改动未改变既有解析口径。
- E1 窗口级仍未复跑（无 GUI 会话），与 v0.4.1 同口径，见 [../v0.4.1/README.md](../v0.4.1/README.md)。
- 已知缺口（不冒充已修）：编辑器 `textBlocks()` 与内核对 trailer 的块边界归属仍不一致，
  见 [architecture.md](../../../architecture.md) §7.2。
