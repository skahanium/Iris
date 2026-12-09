# M1a 结果档案（v0.2.6）

> **归档说明**：本文件是 M1a 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 2026-11-30 · 性能、残余与 M1b 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟；**S** 环境性 SKIP。
> v0.2.0–v0.2.5 证据保持原样；v0.2.4 视觉精修证据在 `evidence/v0.2.4/`；v0.2.5 地基证据在 `evidence/v0.2.5/`；v0.2.6 为自检补丁，不新增 E1，新增崩溃 E2 证据。

## 1. 性能基线（2026-11-30）

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k 扫描 | 记录 | **19.5ms** | E3 |
| 2 | 2k 首索引（含 links） | 记录 | **564.9ms** | E3 |
| 3 | 2k 冷启动 → 可输入 | <1s（spec §4.1 硬门槛） | **900ms**（v0.2.5 debug strict；v0.2.4 为 876ms）；release 端到端 **PARTIAL** | E1/部分 |
| 4 | 30k 保存（写入+索引） | <100ms | **p50 12.4ms / p95 17.1ms**（10） | E3 |
| 5 | 30k 保存（含 ID 仲裁） | 记录 | **p50 12.8ms / p95 13.2ms**（10） | E3 |
| 6 | 30k 击键→下一帧 | <50ms 输入；16ms 帧 M4 | **p95 23ms**（debug 100 样本） | E1 |
| 7 | freeze / link.insert 写路径 | 记录 | **p50 7.0ms / p95 8.0ms** | E3 |
| 8 | links_for_source（2k） | 记录 | **p50 11.7µs / p95 13.2µs** | E3 |
| 9 | backlinks_for（2k） | 记录 | **p50 9.5µs / p95 10.3µs** | E3 |
| 10 | file_list（2k+100 附件） | 记录；1s 内可见 | 查询 **p50 15.3ms / p95 15.6ms**；E1 全链路 **283ms** | E3/E1 |
| 11 | outline（2k） | 记录 | **p50 51.9µs / p95 63.6µs** | E3 |
| 12 | 常驻内存（2k） | <600MB | **128MB**（131,488KB，v0.2.5 debug strict 进程树 RSS） | E1 |
| 13 | `.iris` 体积 | <文本 ×3 | 文本 7.16MB / 索引 6.60MB ≈ **0.92×** | E3 |
| 14 | 规模：2 万篇 / 500MB | 可扫描/索引/查询 | **20,000 篇 / 513,727,000B 文本**，生成 1.9s、扫描 1.7s、索引 259.8s；`.iris` 1,168,409,016B = **2.27×**；测试总耗时 264.6s（v0.2.5 实测） | E2 |

v0.2.6 未改 UI 与性能热路径，上表沿用 v0.2.5 实测；20k/崩溃证据仍在 `evidence/v0.2.5/`。release 端到端见 `evidence/v0.2.3/m1a-release-cold.txt`：脚本已实现真实 ⌘O/⌘P + AX 计时，但本机 AX 探针未取得编辑器焦点，结论 **PARTIAL**。release 冷启动硬门槛不以 debug 数字代替；如需发布级结论，在具备辅助功能权限的基准机上重跑该脚本。

## 2. 完整性与崩溃

| 套件 | 结果 | 等级 |
|---|---|---|
| `crash-write.sh` ×50 | 50/50；真实写入 151 次；无半截文件；临时清理边界正确；索引可重建（v0.2.0 基线） | E2 |
| `crash-app-e1.sh` ×5（v0.2.3） | 自动打开→编辑→⌘S→再编辑→kill -9；完整旧/新内容、审计 begin/commit、pid/hash、索引校验全过；归档 `m1a-crash-*.jsonl` | E1 |
| `disk-full-check.sh`（v0.2.3） | 8MB HFS+ 小卷：1KB 成功、16MB 显式失败、原文件 hash 不变、临时文件清理 | E1 |
| S4/S5/S6 E1 | 验收期间 vault 零写入（预期冻结/插入除外），SHA256 前后一致 | E1 |

## 3. 错误与失效矩阵

八场景全部由 `scripts/accept-s6-errors.sh` 断言并归档 marker/截图；用户可见状态与恢复路径见 [acceptance.md](acceptance.md) S6-4。v0.2.1 新增/修正：

- E3：`index_status.parse_errors=1`（修复打开 vault 后索引状态竞态）。
- E5：只读目录保存 → `doc_save_error`、无 `doc_saved`、文件 hash 不变。
- E6：非法名 → `doc_readonly`、内容不改写。
- E7：目标改名 → 链接转 `dangling`，`snapshot`/`raw` 保留。
- E8：路径逃逸 → `invalid_links` + `〔非法链接 · 路径〕` 占位，正文保留。

## 4. IME 回归

A1–A4 与真实中文输入法组合态通过；A5 真实键入 `[[`，断言无 `completion_opened`。证据：`v0.2.3/m1a-s6-ime.jsonl`、`m1a-s6-ime-composing.png`。
已知输入法行为：候选窗第一项为原文拼音时，Enter 可能上屏拼音文本；这是输入法行为，不记为产品缺陷。

## 5. Curated acceptance corpus（demo，非真实 dogfood）

`dogfood/m1a/` 是仓库内人工构造的样例库（见其 README）。E1 验证：

- 精确 29 条链接（24 块 + 2 嵌入 + 3 文档），全 `ok`；
- 反链 7 条，分组与点击定位回摘录笔记；
- 目标编辑后 `att03` 历史快照不变；
- 现场冻结新块 → `[[联想` 补全插入 → 标准 Markdown、无 wikilink、29→30；
- 除 Attention 与综述笔记外，其余 Markdown hash 全部不变。

**结论：S6-1/S6-2 为 PARTIAL / demo。** 真实个人 dogfood 顺延 M4，不把样例库写成“真实 dogfood”。

## 6. 已知问题与 M1b 输入

| # | 级别 | 项 | 去向 |
|---|---|---|---|
| 1 | 已修 | 索引不可用错误文案重复前缀（「索引不可用：」×3） | v0.2.4 `indexErrorText` 去重 |
| 2 | 摩擦 | 徽记复制产出同文档形态，粘到他文档断链；规划“复制为…”菜单 | M1b 评估 |
| 3 | 边界 | 含 `[[` 文档每键全量 Lezer parse（p95 13.7ms，预算内）；可复用增量树 | 预算破线时做 |
| 4 | 边界 | 嵌入/文件树/反链面板无虚拟化（数百条内可响应） | 数据规模驱动 |
| 5 | 口径 | IME 候选 1 为原文拼音时 Enter 带出拼音文本（输入法行为） | 记录 |
| 6 | 工具 | System Events 对 CJK 键入不可靠；E1 用 CGEvent Unicode 注入（`itype`） | 脚本资产 |
| 7 | 工具 | release 冷启动 AX 自动化需辅助功能权限；本机未稳定取得编辑器焦点 | 基准机/CI 复跑 |
| 8 | 外观 | 非法链接占位已可见，但路径直接显示目标原文（含 `#^id`），样式与缺失附件可再统一 | M1b/M4 评估 |

## 7. 范围声明（M1a 不做）

M1b：rename/move/改链、属性、FTS；M2：视图/设置；M3：导出/表格组件/附件预览；M4：动效收口（条件卸载模态退出、编辑器动画）、深色、标记显隐、字体/强调色偏好、连续一周真实 dogfood。

## 8. v0.2.2 主壳补丁（已被 v0.2.3 取代）

- 顶部 tab 栏统一文档标签、侧栏开关、面板开关；侧栏头只保留库名；右栏内部删除重复收起按钮。
- 打开 vault 入口收进 `文件 > 打开文件夹…` 与 `⌘O`；`文件 > 关闭标签页` 走宿主 UI。
- 标签为**单活动编辑器**语义：切换前保存并重新读盘，不保留每标签撤销栈/光标；关闭脏标签失败不关闭。
- 底部状态栏恢复设置齿轮；设置面板本体仍归 M2，当前只提示。
- 性能口径不变（v0.2.2 未改变索引/保存/解析热路径）；主壳 E1 证据见 [evidence/v0.2.2/m1a-shell-tabs.txt](evidence/v0.2.2/m1a-shell-tabs.txt)。
- 新增前端口径：25 文件 / 213 passed + 1 skipped；S3/S4/S5/S6 在新主壳下回归通过。

## 9. v0.2.3 主壳与文件树补丁

- 窗口使用 macOS titlebar overlay；红绿灯、侧栏开关、文档标签与面板开关同层；删除侧栏 vault header。
- 文件树按 File Tree Alternative 结构：文件夹工具条 + 树 + 单线分隔 + 文件工具条 + 文件夹标题 + 文件清单；文件行 1px 分隔。
- `folder.create`（内部，must-not-exist）与 `FileList.folders` 落地；空文件夹可见；`FileEntry.mtime_ms` 支持按修改时间排序。
- 文件工具条：关闭文件面板、显示/隐藏子文件夹文件、名称搜索（含 `all:`）、文件排序、新建笔记（当前文件夹）；文件夹工具条：新建文件夹、排序、全部折叠/展开。
- 工具条状态按 vault 持久化到 localStorage；侧栏折叠不丢 FileTree 展开状态。
- 性能：bench 2k 索引 564.9ms、30k 保存 p95 17.1ms、2k 冷启动 debug 876ms、击键 p95 21ms、内存 132MB；S5 2k 文件清单 283ms。
- E1：`accept-shell-tabs.sh`、`accept-shell-tree.sh`；证据 `evidence/v0.2.3/`。

## 10. v0.2.4 视觉与交互精修

- 顶栏：38px border-box；tab 固定 168×30、圆角 6；chrome 按钮 24×24；红绿灯 `trafficLightPosition.y=21` 与栏中心对齐（实测 18.5 vs 19）。
- 文件树：工具条 32px 平铺 + 底部发丝线；文件夹标题 28px 左对齐；树/文件行 28px；计数 11px mono 无胶囊；附件徽标 26×16；去掉文件面板关闭后的“死路”，新增“显示文件清单”。
- 交互：文件树 `aria-activedescendant` + 独立 tree/listbox 光标；菜单锚定触发按钮、Esc/外点/方向键/勾选；四类浮层统一 portal、焦点陷阱、`inert`、`aria-modal`。
- 窄屏：≤880px 右栏自动收起、面板开关禁用；左栏 160–480、右栏 200–420 可拖拽并记忆。
- 可读性：`--text-secondary` 在 shell/paper 上 5.46/6.14:1；`--muted` 只留图标/装饰；状态栏改为左右分组 + tabular nums + 错误 popover。
- 动效：hover/状态 120ms；浮层进入 160ms；右栏退出 160ms；toast 退出 120ms；`prefers-reduced-motion` 生效。
- 门禁：前端 28 文件 / 233 passed + 1 skipped；Rust 未改，214 passed / 5 ignored。
- 证据：`evidence/v0.2.4/m1a-shell-tabs.*`、`m1a-shell-tree.*`、`m1a-chrome-zoom.png`、`m1a-tree-*.png`。
- 已知取舍：条件卸载模态退出即时关闭；编辑器标题排版、语法标记显隐、深色主题仍归 M4。

## 11. v0.2.5 地基收口

- **路径身份**：NFC 作为链接/索引键，磁盘原形用于 IO；NFD 文件可读可链。重复 NFC 不再 `LIMIT 1`，相关链接显式悬空并记录扫描警告。所有读写/扫描/索引/监听不跟随符号链接；`doc.create`/`folder.create` 拒绝内部 symlink 目录。
- **链接往返**：路径段 `#`、`%` 编码为 `%23`、`%25`，解析侧在 fragment 切分后解码；`C#.md`、`a%b.md` 可往返。`link.insert` 在目标歧义或不存在时返回悬空，不报假成功。
- **写入元数据**：原子替换保留 Unix mode（失败即保存失败）；macOS 用 `copyfile` 尽力复制 ACL/xattr，失败记录警告；其他平台不承诺 ACL/xattr。v0.2.6 修正为不复制旧 mtime（见 §12）。`doc.save`/`doc.create`/`block.freeze`/`doc.reload` 统一 `.md` 文档闸门。
- **前端会话**：`useDocumentSession` 以单一原子 `{path, coordinator, epoch}` 管理文档作用域；外部修改读取返回后校验会话与 hash，旧读取丢弃；`usePanelQueries` 在切文档时清空旧 outline/backlinks，旧查询不能回填。
- **偏好与恢复**：`prefs.ts` 逐字段校验 `iris.*`，坏数据回退；`seeded` 区分初始态与显式折叠全部；`AppErrorBoundary` 提供“清除界面偏好并重载”，不触碰 vault。
- **门禁**：`perf-gui.sh --strict` 断言冷启动/内存/输入 P95（900ms / 128MB / 23ms）；20k 测试生成 513.7MB 文本并断言索引 2.27×；`crash-app.sh` 每轮等待真实写入，10 轮 19 次；E1 主壳/文件树在 v0.2.5 二进制上重跑。
- **测试**：前端 31 文件 / 245 passed + 1 skipped；Rust 222 passed / 5 ignored。新增 oracle 覆盖外部干净重载、脏缓冲冲突、保存中冲突、并发事件、标签切换保存失败、面板切换、只读与焦点还原。
- **明确未做**：插件 caller/capability（M1b 入口评审）、FileTree 整体拆分（M1b 多选/右键时再做）、release 冷启动（仍 PARTIAL）。
- 证据：`evidence/v0.2.5/`（`m1a-perf-gui.txt`、`m1a-scale-20k.txt`、`m1a-crash-session.txt`、`m1a-shell-tabs.*`、`m1a-shell-tree.*`）。

## 12. v0.2.6 自检补丁

- **发现**：v0.2.5 的 macOS 元数据复制使用 `COPYFILE_METADATA`，会把旧文件 mtime 一起带到新文件。索引对账以 size + mtime 为快速判据；内容变化但字节长度相同时，重启/重建可能把文件误判为未修改，留下旧索引。
- **修复**：只复制 `COPYFILE_ACL | COPYFILE_XATTR`；mode 继续由 `set_permissions` 保留；新文件 mtime 由本次写入自然产生。`write_advances_mtime_on_save` 在旧 flag 下失败（before == after），修复后通过。
- **补测**：`doc_exists_falls_back_to_nfc_when_index_unavailable` 覆盖索引不可用时的 NFC 回退；`commands.test.ts` 增加真实 `SaveCoordinator` + 真实 `docSaveExecutor`、只 mock `invoke` 的保存链路测试。
- **口径修正**：App 级标签切换测试使用受控 coordinator；真实协调器由 `autosave.test.ts` 与上述 `commands.test.ts` 集成覆盖，不再写成“真实/受控”含混表述。
- **崩溃**：v0.2.6 重跑会话级注入 10 轮 / 17 次写入，文件完整、索引可重建；证据 `evidence/v0.2.6/m1a-crash-session.txt`。
- **门禁**：前端 31 文件 / **246 passed + 1 skipped**；Rust **224 passed / 5 ignored**。v0.2.6 不改变 UI 与性能热路径，E1 与 strict 性能沿用 v0.2.5 证据。
- 文档：spec v0.22 增补“写入时间戳”；ADR-0008 记录 mtime 修正；roadmap 增加 v0.2.6。
