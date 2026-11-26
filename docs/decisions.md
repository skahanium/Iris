# 决策记录（ADR）

> 只记录对架构或范围产生实质影响、且推翻过先前假设的决策。常规冻结项见 [spec.md](spec.md)，选型理由见 [architecture.md](architecture.md) §5。

## ADR-0001 · 放弃 UOS 20 arm64 与 Linux 承诺

- 日期：2026-11-24
- 状态：接受
- 背景：项目最初把统信 UOS 20（arm64）列为第三目标平台。UOS 基于较老的 Debian 基线，WebView、glibc、输入法与打包链路均不受项目控制；单人 + AI 的维护预算无法覆盖这条长尾。
- 选项：
  - A. 三平台同时支持，UOS 作为 v1.1 门槛
  - B. 架构全平台约束、发布分级，UOS 后置
  - C. 放弃 UOS 与 Linux 承诺，只做 macOS + Windows
- 决定：C。macOS 为 v1 门槛，Windows 为 v1.1 门槛；Linux/UOS 列为社区方向，不作承诺。
- 后果：
  - 正面：外壳回到 Tauri，跨平台风险收敛到两个成熟平台；导出链不再受 Debian 老库约束；CI 与测试矩阵减半。
  - 负面：信创/政企用户不可用；开源受众缩小到 macOS/Windows。
  - 可逆性：内核无头、数据格式为普通 Markdown；若未来需要 Linux 外壳，可在不重写内核的前提下补，但须重估 WebView 与输入法。
- 重估触发：出现明确的信创用户需求，且有人愿意承担 Linux 平台维护。

## ADR-0002 · PDF 导出改用 Typst，删除 LaTeX/TeX

- 日期：2026-11-24
- 状态：接受
- 背景与选项：见 [architecture.md](architecture.md) §5.1 的"PDF：Typst vs LaTeX"；本 ADR 只记录决定与后果。
- 决定：Typst 为唯一 PDF 后端；docx 仍走 Pandoc；删除 LaTeX/TeX 导出。
- 后果：
  - PDF 编译在进程内完成，Markdown→Typst 仍由随包 Pandoc 转换；整体无 TeX 依赖。
  - 版本以 spec §2.8 为准；升级需黄金样例（docx / typst 源 / PDF）。
  - 交叉引用由自有过滤器映射为 Typst 标签；方言第三形态改为导出映射（Typst / docx）。
- 重估触发：Typst 1.0 发布或破坏性升级；真实文档出现无法绕过的 CJK 或表格问题。

## ADR-0003 · 文件仍是唯一真相，事务型存储只用于写入协调

- 日期：2026-11-26
- 状态：接受
- 背景：写入闸门已做到 `expectedHash` + 提交前复检，但检查与 rename 之间仍有极小竞态窗口（TOCTOU）。未来可能有人提出“把文档放进数据库事务里”来彻底解决。
- 选项：
  - A. 继续文件真相；按需增加单实例锁、跨进程写锁或平台原子交换
  - B. 把文档正文迁入 SQLite/事务型存储，以事务解决写入竞态
  - C. 接受当前乐观并发，仅记录残留
- 决定：A 的渐进路线；B 明确拒绝；C 作为当前基线。
- 后果：
  - 文件的 git/Pandoc/AI 可读性与终身可迁移性不变。
  - 彻底消除静默覆盖需要外部编辑器协作或 OS 级原子交换，v1 不作承诺；单写者锁只能消除 Iris 进程之间的竞态，不能约束外部编辑器。
  - “恢复日志/写前日志”可以放在 `.iris/`，但必须可丢弃、可从 vault 重建；不得成为第二份真相。
- 重估触发：插件运行时落地、多窗口/多 vault 开放、共享 vault 出现真实竞态报告。
