# M1b S5 · rename/move 与 links.rewrite

> **归档说明（v0.3.1）**：本文是 M1b 的历史施工记录，保留当时的步骤、契约解释与证据路径，**不作为当前契约**。当前入口见 [../README.md](../README.md)；验收结论见 [../acceptance.md](../acceptance.md)，性能与残余见 [../results.md](../results.md)。

> 所属：M1b · 依赖：S1 · 规模：M（4–5 天） · 状态：**S5 实现、E1 与门禁通过，待评审确认**
> 总纲：[plan.md](../plan.md) · 契约：[spec §2.4/§2.9](../../spec.md) · 命令：[commands.md](../../commands.md)

## 1. 目标

重命名/移动文件后，全库引用仍然存活：只改链接 destination，保留显示文本、快照、fragment 与嵌入语义；中途失败显式报告并可幂等重试。

## 2. 做与不做

### 做

- `doc.rename(path, newName)`、`doc.move(path, newFolder)`：校验、冲突、原子 rename、会话/索引更新。
- `links.rewrite(oldPath, newPath)` 内部命令：按目标匹配重写全库链接。
- 出链重定基：`doc.move` 跨目录时，被移文档自身相对出链（含图片/附件目标）按原目标重定基到新目录；`doc.rename` 不换目录，出链不动。
- 失败注入与 `PARTIAL_REWRITE` 返回；幂等重试。
- UI：文件树/命令面板触发 rename/move；打开标签路径同步。
- E1：20 次改名零断链。

### 不做

- 不做跨 vault 移动、批量改名、正则替换。
- 不做外部改名自动修复（仍按悬空展示）。
- 不改写引用式链接定义（`[ref]: path`）；S5 只替换行内 destination 的 path span，Iris 自身只生成行内链接。
- 不做链接预览/撤销 UI（部分失败只提示重试）。
- 不改链接语法或快照规则。

## 3. 前置条件

- S1 索引 links 行与路径身份稳定；S5 不依赖 FTS。
- v0.2.5 的路径校验、symlink 拒绝、NFC 键、写入闸门不改。
- S0 已定稿 rename 冲突、大小写-only 与改链失败语义。

## 4. 施工步骤

### 4.1 rename/move 文件操作

- 校验：
  - 源必须是已存在 `.md`；目标是 vault 内路径；
  - 拒绝非 `.md`、`.iris`/dot 目录、symlink 组件、目标已存在；
  - NFC 重名拒绝；大小写-only 重命名排除源文件自身，必要时用临时名两步完成；
  - `newName` 只允许文件名，`newFolder` 只允许目录路径。
- 使用 `std::fs::rename`（同 vault 同卷），保留 mode/xattr；失败返回具体错误。
- 成功后：
  - 更新 Session 当前文档/打开标签路径；
  - 触发索引更新与 `docs.changed`/`links.changed`；
  - 写审计事件（Actor）。
- 失败：文件不动；不产生半改名。

### 4.2 links.rewrite

- 输入 oldPath/newPath；计算受影响文档：
  - 解析每条链接，按 resolver 得到目标；目标等于 oldPath 的才改；
  - 同文档 `#^id` 不改；embed/fragment/显示文本/快照保持不变；
  - 只替换 destination 的 path span，保留原相对路径风格（同目录/`../`）。
- 写入：
  - 收集所有新内容与 expectedHash；逐文件 `write_doc`；
  - 任一失败返回 `PARTIAL_REWRITE { rewritten, failed }`，已成功的保留；
  - 重试幂等：再次运行只处理仍指向 oldPath 的链接。
- 顺序：先 rename 文件，再 rewrite；返回 `{path, partial, rewritten, failed}`（公共命令成功 + 部分报告），内部 `links.rewrite` 可返回 `PARTIAL_REWRITE`。
- 崩溃残留：rename 与改链之间崩溃可能留下悬空链接；M1b 不引入 journal、不自动重放，M2 评估 repair。重试仅在进程内 `partial` 结果可用。
- 活动文档：被改链波及的活动文档先 `ensureSaved`，写后 `readDoc` → `attachDoc` 重挂缓冲；其他打开标签只更新路径/从磁盘重读。
- 索引：写后更新 links/backlinks；外部改名仍按悬空处理。

### 4.3 UI

- 文件树文件行 `⋯` 菜单/右键菜单与命令面板提供“重命名”“移动”；弹窗预填当前文件名/目录，复用现有浮层焦点与错误语言。
- 打开标签：被改名文档路径更新；活动文档重挂后保存使用新路径（CM6 撤销栈重置，需在 UI 说明）；其他标签切回时从磁盘读取。
- 失败：`partial`/`PARTIAL_REWRITE` toast 显示已完成/失败数量与“重试改链”入口；不谎报成功。
- 空名/非法名/冲突就地提示，不关闭弹窗。

### 4.4 测试

- 20 次连续 rename：所有链接 `ok`、无反链丢失、磁盘 hash 符合预期。
- 跨目录 move（入链改写 + 出链 rebase，含图片/附件目标）、相对路径、`#`/`%` 文件名、NFC/大小写冲突。
- 同文档块引用/嵌入不变；目标块 fragment 保留。
- 部分失败注入（只读/冲突/写入失败）：返回清单；进程内重试后收敛；进程崩溃残留写入 results。
- 外部改名仍为悬空；不自动修。
- 活动文档 B 含指向 A 的链接：重命名 A 后 B 缓冲/hash 同步，自动保存不回滚改链。

## 5. 验收

| 项 | 通过条件 |
|---|---|
| E1 | 20 次改名零断链；打开标签/保存路径正确；被改链活动文档缓冲/hash 同步 |
| 安全 | 冲突/非法名/symlink/非 md 拒绝；失败不覆盖；大小写-only 允许且不产生双文件 |
| 部分失败 | `doc.rename` 返回 `{path,partial,rewritten,failed}`；`links.rewrite` 清单准确；进程内重试幂等 |
| 链接语义 | 显示文本/快照/fragment/embed 不变；同文档 `#^id` 不动 |
| 崩溃残留 | 进程在 rename/rewrite 之间崩溃时悬空可见，不自动重放；写入 results |
| 测试 | Rust 改链/路径测试 + App 集成；`accept-m1b-rename.sh` |
| 门禁 | fmt/clippy/test、typecheck/lint/build、check-version/boundaries |

## 6. 风险与退出

- **风险**：多文件改链中途崩溃导致部分链接旧路径；路径相对风格被改坏。
- **缓解**：按文件写、显式部分失败、幂等重试；destination span 替换不重排全文。
- **退出**：DoD 的 20 次改名 E1 通过；S6 只需收口，不再改链接语义。
