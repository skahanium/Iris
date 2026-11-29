# S5 · 文件浏览器与附件

> **归档说明（v0.2.1）**：本文是 M1a 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。


> 所属：M1a · 依赖：S4 · 规模：S（1–2 天） · 状态：完成（2026-11-29）
>
> 契约依据：[spec §2.2 / §2.9](../../spec.md)、[roadmap §1.1](../../roadmap.md)
> 设计依据：[1 · 主壳](../../design/mockups/1-shell.html)

## 1. 目标

S5 结束时，侧栏使用设计基线的双栏文件浏览器：上格文件夹树、下格当前文件夹的文件清单；md 可打开，图片/PDF 等附件只读列出路径，不进入块索引；文件变化后树与清单刷新。

## 2. 范围

### 做

- 双栏文件浏览器（文件夹树 + 当前文件夹文件列表）；
- 只读列出 vault 内 md 与常见附件（png/jpg/jpeg/gif/webp/svg/pdf 等，具体白名单在 5.5 定）；
- 附件显示**文字格式徽标 + 文件名/路径**，不做内容预览、不承诺外部打开；
- 非 md 不进入 documents/blocks 索引、不参与全文检索；
- `docs.changed` 刷新；扫描警告保留；
- 侧栏调宽/收起；宽度按应用级偏好记忆（实现可后补，先保证交互）；
- 2k 文档 + 附件可响应；路径逃逸不列出。

### 不做

- 附件预览、PDF 阅读器、图片查看器；
- 附件内容索引/全文检索；
- 外部默认应用打开（可在 M3 前评估）；
- 属性面板（M1b）、设置面板（M2）。

## 3. 前置条件

- S4 完成，文件/块查询稳定；
- 设计屏 1 已评审；
- **设计决策收口**：侧栏收起/调宽入口形态（面板按钮/状态栏/悬停）已确认；
- `scan_vault` 当前只收 `.md`；本步新增“文件清单”只读数据源，不复用 documents 表；
- 路径规则以 spec §2.9 为准。

## 4. 施工步骤

### 4.1 内核：文件清单

- 新增只读 `file_list(folder?)`（不注册为命令）；
- 扫描规则：跳过 `.iris/`、`.git/`、`.` 开头目录、`node_modules/`；不跟随符号链接；
- 返回 `{relPath, kind: md|attachment, size}`；附件不进入 documents/blocks；
- 路径越界/非 UTF-8/非法名沿用扫描警告，不中断列表。

### 4.2 外壳：双栏浏览器

- 上格文件夹树：名称、计数、展开/折叠；
- 下格当前文件夹文件列表：单行、图标/格式徽标、选中态；
- 选中 md → 走现有文档打开/冲刷/冲突流程；
- 选中附件 → 只显示路径/状态，不打开内容；
- 列表刷新后尽量保留选中项；当前 md 被删除时沿用 `doc_missing`。

### 4.3 交互与降级

- 侧栏可拖宽、可收起；宽度应用级偏好（实现可后补）；
- 窄屏（800×560）按设计屏 1 降级；
- 2k 文档树不卡顿；必要时虚拟列表（M0 已允许 500+ 虚拟化）；
- 不改变现有文件树键盘导航语义。

### 4.4 刷新

- `docs.changed`/`doc.changed` 后刷新清单与树；
- 外部新建/删除/目录 rename 在 1 秒内反映；
- 附件变化只刷新清单，不触发索引解析。

## 5. 接口与数据

- 只读：`file_list(folder?) -> FileEntry[]`；
- `FileEntry { rel_path, kind: "md"|"attachment", size }`；
- 不新增命令；md 打开仍走现有 `doc_read`/编辑器；
- 事件：`docs.changed`（集合变化），`doc.changed`（单文件）；
- 错误：路径非法 → `INVALID_PATH`；不可读 → warning，不阻塞。

## 6. 测试清单

### Rust

1. 附件清单包含 md/图片/PDF，不包含隐藏目录；
2. 附件不增加 documents/blocks 计数；
3. symlink 不列出/不越界；
4. 非法名/非 UTF-8 有警告但不崩溃；
5. 目录 rename 后清单更新。

### 前端

1. 双栏树与清单、选中态；
2. md 打开沿用冲突/冲刷；
3. 附件只显示路径，不打开；
4. 侧栏收起/调宽；
5. 2k 树可响应；
6. 外部新建/删除刷新。

### 手动

- 2k vault + 附件：浏览、切换、外部删除、目录 rename；
- 800×560 窄屏侧栏收起。

**结果（2026-11-29）**：Rust 1–5 全部有自动化用例（`file_list_*` 5 项 + watcher 附件事件 1 项）；前端 1–6 有测试（双栏/附件只读/键盘/聚焦/侧栏收起/外部刷新），「md 打开沿用冲突/冲刷」由既有导航守卫与冲突测试覆盖。手动项由 `scripts/accept-s5.sh`（E1）执行——2k 清单 `files_refreshed ms=264`、外部删除 1s 内刷新、窄屏 800×560 截图、全程零写入。

## 7. 验收与演示

**DoD**：

1. 附件出现在浏览器但不增加 docs/blocks 计数；
2. 2k 文档 + 附件可响应；
3. 路径逃逸不列出；
4. 外部变化 1 秒内刷新；
5. 不产生任何写入；
6. 设计屏 1 的核心结构一致。

**演示**：打开含图片/PDF 的 vault → 双栏浏览 → 选中附件只显示路径 → 外部删除 → 清单刷新。

**证据**：`docs/m1a/evidence/m1a-s5-browser.jsonl`、Rust 扫描测试、FileTree/浏览器 Vitest、设计屏 1 截图（普通/窄屏）。

## 7.1 DoD 核验（2026-11-29）

| DoD | 证据 |
|---|---|
| 1 附件出现但不增加 docs/blocks 计数 | `attachments_do_not_enter_documents_or_blocks` + E1 `files_refreshed`（md 2 + 附件 2）与 `index_ready docs=2` 对照（`m1a-s5-disk.txt`） |
| 2 2k 文档 + 附件可响应 | E1 2000 md + 100 附件 `files_refreshed ms=264`（`m1a-s5-browser.jsonl` / `m1a-s5-perf.txt`） |
| 3 路径逃逸不列出 | `file_list_skips_symlinks_and_never_escalates`（vault 内外 symlink 均不列）+ E1 `evil.png` 不在 `files_refreshed` |
| 4 外部变化 1 秒内刷新 | E1 外部删除 `paper.pdf` → 1s 内 `files_refreshed` 附件 2→1；watcher 附件事件 `watcher_attachment_changes_emit_docs_changed_without_index` |
| 5 不产生任何写入 | E1 a.md/notes/b.md SHA256 前后一致（`m1a-s5-disk.txt`） |
| 6 设计屏 1 核心结构一致 | `m1a-s5-normal.png`（双栏/开态文件夹图标/计数/分隔条/`«` 收起）、`m1a-s5-attachment.png`（格式徽标 + 只读路径条）、`m1a-s5-narrow.png`（800×560） |

## 8. 风险与回退

- **范围膨胀**：附件预览/打开不属于 M1a；只做清单。
- **性能**：全文件扫描可能拖慢；只扫描当前目录/轻量 stat，2k 记录耗时。
- **路径安全**：复用 `scan_vault` 的过滤/警告；不跟随 symlink。
- **设计未决**：侧栏收起入口未定则先保留现有按钮，不阻塞清单功能。
- **M0 兼容**：不得改变 documents 索引口径，附件不能进入全文搜索。

## 9. 交付物

- 文件清单只读 IPC/类型
- 双栏 FileTree/文件列表组件
- 侧栏收起/调宽
- 测试与证据
- 设计屏 1 实现截图

## 10. 证据与设计对照

| 项 | 位置 |
|---|---|
| 设计屏 | `docs/design/mockups/1-shell.html` |
| marker | `m1a-s5-browser.jsonl` |
| 性能 | 2k 树/清单响应记录 |
| 截图 | 双栏普通/窄屏/附件选中 |
| 契约 | spec §2.2 文件清单只读边界 |

## 11. 实施记录（2026-11-29）

### 11.1 内核

- `vault::list_files(root, folder)` + `FileEntry { rel_path, kind: md|attachment, size }` / `FileList { entries, warnings }`：扫描规则与 `scan_vault` 同口径（跳过 dot 目录/node_modules、不跟随 symlink、非 UTF-8/非法名记警告不中断）；附件白名单 `png/jpg/jpeg/gif/webp/svg/pdf`（spec §2.2 口径）；`folder=""` 为根层、其余为目录直下文件；非法 folder → `INVALID_PATH`；
- 附件不进 documents/blocks（只列不算索引）；`is_attachment` 公开供 watcher 复用；
- watcher：附件新建/删除发 `docs.changed`（集合变化，不触发索引解析），目录/未知路径仍走全量对账；事件口径按方案 §5；
- `session::file_list` + IPC `file_list(folder?)` + TS 绑定（`FileEntry`/`FileKind`/`FileList`）；commands.md 只读 IPC 表登记。

### 11.2 外壳：双栏浏览器

- `tree.ts` 重写为文件夹树（递归 md/附件计数、展开集合、当前目录清单 md 前附件后）；`FileTree.tsx` 重写为双栏（设计屏 1）：上格文件夹树（开/关两态线性图标、名称加粗、笔记数、子层引导、caret 展开）、`⌟` 可拖分隔条、下格文件清单（md 折角页图标、附件文字格式徽标、选中朱砂侧线）；
- 选中附件只显示「只读附件 · 路径」状态条，不打开内容；md 走现有 `selectDoc`（冲刷/冲突/缺失语义不变）；
- 双击文件夹聚焦（只看该夹，`‹ 返回全部` 再回）；扫描警告沿用可展开框；
- 侧栏 `«` 收起 / `»` 展开、拖拽调宽（160–480px），宽度记忆 `localStorage`（应用级偏好，M2 设置面板可再收编）；
- 键盘语义保持 ↑↓ 移动、Enter 折叠文件夹或打开文档；游标移入文件夹即同步当前目录（双栏下文件格跟随）。

### 11.3 测试与证据

- Rust：179 lib + 21 集成全绿（+`file_list_*` 5、watcher 附件事件 1）；
- 前端：23 文件 193 测试（tree 纯逻辑 4、FileTree 双栏 7、App 集成 2）；
- E1：`scripts/accept-s5.sh`（清单断言、docs 计数对照、附件选中 marker、外部删除刷新、SHA256 零写入、2k 响应、普通/窄屏/附件截图）。

## 12. 已知边界

- 附件只列不算：不做预览/PDF 阅读/外部打开（M3 前再评估）；存在附件不做行内预览（沿用 S4 边界）；
- 附件白名单为图片 + pdf；其他扩展名（zip/txt 等）不列出；
- 清单为一次性全库扫描（每次刷新重扫）；超大 vault（万级文件）的增量刷新留后续；
- 文件格未做虚拟化（单目录数百文件内可响应；数千行同目录留后续）；
- 宽度记忆用 localStorage，未进设置面板（M2 收编）；`⌫` 删除文件、拖拽移动等文件操作不做（M1b 改链阶段再评估）。

