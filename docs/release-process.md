---
kind: contract
owner: skahanium
review_when: 版本纪律、门禁分层或打包流程变更时
---

# 发布流程

本文回答：一个版本从分支到 `main` 与 tag 要经过哪些步骤、每一步的入口与判定是什么、哪些事现在不做。
本文不回答：契约条款（见 [spec.md](spec.md)）；版本级别的判据与分支命名规则（见 [AGENTS.md](../AGENTS.md)）；发布门槛是否立项（见 [decisions.md](decisions.md) ADR-0053）。

## 1. 结论

Iris 当前没有对外发布。发布门槛未立项（[ADR-0053](decisions.md)），签名与公证没有实操。

本文描述的是**版本合入流程**：每个版本在自己的版本分支上完成，合入 `main`，补打 tag。这条流程对补丁、小版本、大版本一视同仁。

## 2. 版本分支

- 每次开发从 `main` 新建 `branch-vMAJOR.MINOR.PATCH`。分支名就是该分支要交付的目标版本。
- 开分支后先做两件事：版本号五处同步到目标版本（`xtask version-check` 校验）；[roadmap.md](roadmap.md) §1.3 写上这个版本分支的一行。
- 版本级别按改动的性质定，不按规模定。判据见 [AGENTS.md](../AGENTS.md)「版本级别怎么定」。
- 纯文档、规则、门禁、CI 改动可以直提 `main`，不走版本分支，也不打 tag。

## 3. 门禁三层

| 层级 | 入口 | 做什么 | 什么时候跑 |
|---|---|---|---|
| commit | `cargo run -p xtask -- gates --tier commit` | 机械检查：版本一致、fmt、clippy、类型检查、lint、boundaries、doc-check、design-check | 每次提交前后；脏树可跑 |
| behavior | `cargo run -p xtask -- gates --tier behavior` | 编译与行为：全量测试、绑定漂移、`pnpm test`、`pnpm build`、`xtask perf` | 合入 `main` 之前 |
| release | `cargo run -p xtask -- gates --tier release` | commit ∪ behavior ∪ 视觉回归；写证据，拒脏树 | 版本验收时 |

门禁按改动风险取舍：提交只跑会被本次改动破坏的检查，行为与视觉门禁在触及对应契约时跑。版本验收的发布门不因此降低。

behavior 层会把原始输出写到 `target/iris-evidence/behavior-<tree>.txt`。证据按 git tree 哈希命名，不入库。

## 4. 合入 main

1. 在版本分支上跑 `gates --tier behavior`，确认全绿。
2. 跑 `cargo run -p xtask -- verify-merge`。它校验当前 tree 的 behavior 证据为全绿；证据与 tree 不匹配就拒绝。
3. 合并到 `main`。提交信息写明合入的是哪个版本分支。
4. 在 `main` 上用一次纯文档提交把 roadmap §1.3 的状态改成「已合入，未打 tag」。
5. 在合入提交上打 annotated tag：`git tag -a vMAJOR.MINOR.PATCH -m "…"`。
6. 再用一次纯文档提交把状态改成「已合入，tag 保留」。
7. 删除版本分支。内容已在 `main` 与 tag 里，删除不丢历史。

CI 是异步兜底，不是合入前置条件。`main` 的 push 会触发 behavior 与 heavy 两个 job；合入前以本地证据为准。

## 5. 状态行与 tag 的事实一致

roadmap §1.3 是版本状态的唯一记载。四个状态词的用法：

- `branch-vX.Y.Z（进行中）`：分支已开，尚未合入。
- `已合入，未打 tag`：合入之后、补打 tag 之前。
- `已合入，tag 保留`：tag 已打，且仓库里确实有这个 tag。
- `待建（阶段 …）`：roadmap 已占位，分支尚未开。

`xtask doc-check` 的规则 27 把分支名列与 `git tag` 双向对拍：写了「tag 保留」却没有 tag，或者写了「未打 tag」却已有 tag，都会阻断。

## 6. 打包

```bash
cargo run -p xtask -- export-deps   # 下载 Pandoc 与字体并校验 sha256（幂等）
pnpm tauri build                    # 产出 .dmg
```

- `export-deps` 按 `export-pins.json` 下载 Pandoc 与两款 Noto 字体，校验 zip 与可执行文件的 sha256，并精确匹配 `pandoc --version` 首行。已就位时跳过下载。
- `tauri.conf.json` 的 `bundle.resources` 把 Pandoc 与字体目录随包分发。
- 产物未签名、未公证。签名与公证属于发布门槛，未立项；本地构建的应用可以直接打开，分发到其他机器时 Gatekeeper 可能拦截。

## 7. 随包组件的许可义务

随包分发的组件的许可清单与义务，唯一维护处是 [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md)。当前有一条未闭合的义务：`export-deps` 尚未把许可文本纳入校验或复制，任何对外分发前应补齐，见 [debt.md](debt.md) C50。

项目自身的许可见 [LICENSE](../LICENSE)；许可决定见 [decisions.md](decisions.md) ADR-0063。

## 8. 现在不做的事

- 签名与公证的实操。
- 发布平台、账号体系、自动更新。
- Windows 安装包的真机验收。
- 把 v1.0.0 或 v1.1 作为阶段序列的目标。

以上四项都以发布门槛立项为前提，立项须另立 ADR 并独立验收。

## 9. 收到缺陷报告时

缺陷模板在 `.github/ISSUE_TEMPLATE/bug_report.yml`。处理顺序：

1. 对照 [spec.md](spec.md) 判断是不是「实现与契约冲突」。是的话按缺陷处理，不改契约。
2. 判断是否触及磁盘文件。文件是唯一真相；涉及文件被改写或丢失的报告优先。
3. 复现后登记为债项或直接修复。修复走版本分支；债项写进 [debt.md](debt.md)，不在 issue 里维护状态。
