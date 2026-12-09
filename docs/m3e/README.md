# M3e 入口：设计兑现（v0.9.0）

> **归档说明**：本文件是 M3e 的历史记录，非当前契约（[docs/README.md](../README.md) 维护规则 8）；剩余项与承接见 [debt.md](../debt.md)。

> 状态：**v0.9.0 已合入 `main` 并打 annotated tag；补丁 v0.9.1（`branch-v0.9.1`，s3–s8）已完成、待验收合入**——v0.9.0 把「砚」从「只兑现了外壳底色」做成一套真的设计语言：外壳零结构线、面差可分辨、hover 可见、朱砂只用于「可跳转的引用」与「当前块」、字号有真层级、浮层有纵深；并把这些变成门禁判据。验收矩阵见 [acceptance.md](acceptance.md)，残余/M4 输入见 [results.md](results.md)。**本里程碑已收口，当前里程碑是 [M3f](../m3f/README.md)（v0.10.0）**——其中「外壳零结构线」一条已由 [ADR-0033](../decisions.md) 修订为「面差为 0 的相邻区域用 1px 线划分」。
> 前置：M3d（v0.8.0–v0.8.1）已合入 `main` 并打 annotated tag、同名分支已删除（[m3d/README.md](../m3d/README.md)）。
> 契约：[spec.md](../spec.md)（v0.46）· [commands.md](../commands.md) · [platforms.md](../platforms.md) · [roadmap §M3e](../roadmap.md) · [ADR-0030](../decisions.md) · [设计基线](../design/README.md)

## 1. 范围

- **面与线**：外壳（顶栏 / 侧栏 / 右栏 / 状态栏 / 浮层）零 1px 结构线；相邻面对比度 ≥ 1.2:1；线只保留在文档层（表格、引用、分割线）。
- **墨与朱砂**：墨三档（正文 / 次要 / 图标），第三档只给图标与装饰；朱砂只用于「可跳转的引用」（链接、脚注标记、交叉引用）与「当前块」左槽线。
- **选中语言**：由「朱砂左线 + 粉底」改为**面表达**（外壳上一块纸白）；状态 token 不再派生自 `--accent`。
- **浮层层级**：模态浮层一级投影（卡片与面板仍禁止投影，不破反模式红线）。
- **字号与尺度**：字号七档（12 / 13 / 14 / 17 / 22 / 28 / 40），删 10px 与 11px 两档；顶栏 44 / 行 32 / 面板 tab 38 / 状态栏 30。
- **侧栏**：两个窗格合并为单窗格递归树；工具栏 9 个无标签图标收为 2 个。
- **门禁**：设计一致性门禁新增质量规则（相邻面 / hover / 外壳零线 / 最小字号 / 状态不得派生自强调色）。
- **正文衬线**：契约落定 `--font-prose` 为衬线；**随包子集与导出一致性归 M4**（原写 v0.10.0，v0.10.0 定为 M3f 后改期，见 [debt.md](../debt.md) B14）。

## 2. 非目标

- **字体随包**（pins / `fetch-export-deps.sh` 泛化 / `typst-template.typ` / 前端 `@font-face` / CSP / OFL 许可证 / 黄金样例重生成 / `platforms.md` 的字体回退提示）——归 **v0.10.0**；**v0.10.0 定为 M3f 后改期 M4（v0.11.0）**，见 [debt.md](../debt.md) B14。理由：导出链路把 typst warning 转成 Err（`crates/iris-core/src/export/pdf.rs`），family 名写错会让所有 PDF 导出硬失败；且运行时 `@font-face` 通路在仓库里不存在。视觉发布不被字体链路阻塞。
- 字体 / 强调色 / 段首缩进作为**设置项**（M4）。
- Windows 视觉基线重拍（v1.1）。
- 页边槽宽度、800×560 完整降级（M4）。

## 3. 契约门槛

1. **spec**：§3.5 修订（色 / 界面尺度 / elevation / 选中语言 / 字号阶梯 / 新增字体栈条款 / 当前块左槽线）+ §6 登记 v0.46。
2. **ADR**：[ADR-0030](../decisions.md)——含对 `roadmap.md` §1.1「S4 纯外观是最低缺陷等级」与 M4「不再第一次认真设计」的**归属冲突裁定**。
3. **platforms**：字体承诺改为「正文衬线；随包子集后续交付」，当前状态写实；订正 `spec.md` 中与实际字体文件不符的族名。
4. **设计资产**：方向稿入库 `docs/design/`；10 屏 mockup + `shared.css` 按新 token 重画（补齐既有缺口：strong/em 与 `--text-marker`）。
5. **门禁**：`check-doc-sync.sh` 当前里程碑迁到 `docs/m3e`（M3d 降为历史档案）；`check-design-consistency.sh` 新增质量规则并扩 `parse_hex`（alpha 合成 + `color-mix`）。

## 4. v0.9.0 施工步骤

| 步骤 | 内容 |
|---|---|
| S0 | 版本升 0.9.0；`docs/m3e/` 三件套骨架；doc-sync 当前里程碑迁 `docs/m3e` |
| S1 | 契约：ADR-0030 / spec 升版（§3.5 修订 + §6 登记）/ platforms / roadmap（M3e + M4 顺延 v0.10.0）/ 指针行同步 |
| S2 | 设计资产：方向稿入库、10 屏 mockup + `shared.css` 重画、design/README 新章节 |
| S3 | token 层：`tokens.css` 重写取值 + 删死 token + `motion.ts` / `renderMermaid.ts` 兜底表同步 |
| S4 | 组件层：FileTree 单窗格 / TopBar / StatusBar / 右栏 / 设置 / 浮层 / `editor.css` |
| S5 | 门禁：质量规则 14–18 + `parse_hex` 扩展 + 自检夹具 + `LEGACY_ALLOW` 清理 |
| S6 | 验收与基线：验收脚本更新、视觉基线重拍 + 零容差复验 |
| S7 | 清理：无人引用的旧资产（`原型/`、旧 mockup、旧基线、死 token / 死规则 / 死状态） |
| S8 | 门禁全绿 + 证据入库 + 人工复核（浅/深 × 1440/1024/768） |
