---
kind: transient
owner: skahanium
review_when: M6-9 收口时（验收通过并写入结论归宿后删除）
---

# M6-9 · 性能与规模测量

本文回答：本阶段要做什么、依赖什么、改哪些契约文档、怎么验收、不做什么。
本文不回答：实现细节（见提交信息）；性能预算条款（见 [spec.md](../spec.md) §4.1）；债项判定（见 [debt.md](../debt.md)）。

## 1. 范围

- **记录口径与留档**：扩现有 `xtask perf` 与 `xtask scale`（不新增子命令）——加 `--out`（写记录，缺省落 `target/iris-evidence/{perf,scale}-<tree>.txt`，拒覆盖已跟踪文件）与 `--compare <上一次记录>`（verdict 段必须零 diff，数值漂移记录、`>10%` 标注）。记录含 tree / 机器 / 口径 / 每项 tier 与 verdict / 数值 / 已知偏差。20k 记录线、无 `limit` 视图形态、hub-note（1000 入链）保存形态都进记录项；**断言一行不改**。
- **GUI 测量装置**：`xtask perf --gui`（opt-in，不进门禁、不进 CI、零新依赖）驱动既有 in-app 探针（`perf-probe` 特性 + `IRIS_TEST_*` + `test_config` / `test_marker` + `onPerf` / `onPerfFrame` / `onPerfPaint`），测冷启动 / 常驻内存 / 输入 P95（硬门槛）与 `frame_proxy_p95_ms` / `paint_p95_ms`（目标线）。`--strict` 只判三项硬门槛，永不判 paint。`paint` 不可得时记 `unavailable`，**不得用 frame_proxy 冒充**。
- C41：docx 文本层抽取遇 `<w:br />` 插行（现状只认无空格的 `<w:br/>`，Pandoc 实际产出带空格形态），并重生成两份 `.docx.txt` 基线。
- C45：`src/shared/ime.ts` 换可注入时钟，且孤儿 `compositionend`（自上次复位以来没有配对的 `compositionstart`）不再武装宽限窗口。
- G25：只补测量与记录；是否转为硬门槛须另立 ADR。

## 2. 依赖

- 前置：M6-1（解析次数与生产环）。
- 后置：无直接后置。

## 3. 契约文档改动清单

| 文档 | 小节 | 改什么 |
|---|---|---|
| spec.md | §4.1「发布门外人工验收」 | **一句措辞订正**：GUI 三项与帧预算由 `xtask perf --gui` 手动驱动并留档（opt-in、不进发布门、不进 CI、仍无自动门）。预算、阈值、口径数值一字不改（G25 口径若要改须另立 ADR） |
| spec-history.md | v0.52 行 | 追加一句（补丁不升 spec 版本号）；不改其它行 |
| decisions.md | ADR-0057 | 追加「修正」行：装置以 `xtask perf --gui` 回归，`perf-gui.sh` 等载体仍不恢复，「不设 GUI 性能自动门」的决定不变 |
| debt.md | C41、C45、G0、G25 | C41 / C45 改写为已修；G0 补「已有装置、不进发布门」；G25 仍登记 |
| tests/golden/m3-export/README.md | 布局说明 | 第 22–23 行「文本层抽取不断行（见 debt C41）」改为已插行的新口径 |

## 4. 实施步骤（分提交计划）

1. 开档：分支 `branch-v0.13.4` + 版本五处 bump + 本文落定决定 + roadmap §1.3 行。
2. 记录口径：`perf` / `scale` 的 argv 解析（未知参数 exit 2）、按用例捕获并回显、记录组装、`--out` / `--compare`、复用 `gates::is_git_tracked`、`cargo test -p xtask` 单测。
3. GUI 装置：`perf --gui`（构建 / `xtask gen-vault` 夹具 / 冷启动 + 内存 / 真实击键 P95 + frame proxy + paint / `--strict` / 记录与已知偏差）+ spec §4.1 一句 + spec-history + ADR-0057 修正。
4. C41：`docx_text_layer` 在标签扫描里处理 `w:br`（删掉字面 `<w:br/>` 替换以免双换行）+ `IRIS_UPDATE_GOLDEN_TEXT_ONLY=1`（只从已入库 `.docx` 重算 `.docx.txt`，不重新导出、不碰二进制金样）+ 两份基线重生成与人工复核。
5. C45：`ime.ts` 时钟单源（`setImeClockForTests` / `imeNow`）+ 孤儿 end 规则 + `createImeTracker` 统一 `CommandPalette` / `UnifiedSearch`（消除第二份 IME 语义）+ 测试更新；`App.test.tsx` 两处派发前归零先移除再验证。
6. 收口：两轮测量留档与漂移记录、debt / m6 README / docs README / roadmap 收口、删本文（提交信息声明归宿）。

## 5. 验收清单

- 同一 tree 两次测量的 **verdict 段零 diff**（`--compare` 机械判定），数值漂移与 `>10%` 标注已写入记录，结果留档。
- `xtask perf --gui` 至少产出一份完整记录（冷启动 / 内存 / 输入 P95 / frame_proxy / paint 或如实的 `unavailable`）；环境不具备时如实记录，不补写、不伪造。
- C41、C45 处置改写；G0 处置补「已有装置、不进发布门」；G25 仍登记。
- `pnpm test` 连续 3 轮全绿（C45 的「单跑绿、全量偶发红」形态）。
- 本阶段不新增常驻断言。

## 6. 不做

- 不新增 xtask 子命令、不新增 CI job / 步骤、不新增门禁规则（doc-check / boundaries）、不新增常驻断言。
- 不把 20k 转为硬门槛；不改 spec 的预算、阈值与口径数值；不动 `view_perf.rs` / `scale_20k` / `benches/m0.rs` 的任何断言与语料。
- 不恢复 `perf-gui.sh` / `perf-release-blackbox.sh` / `perf-headless.sh` 等已删载体；不在 `scripts/` 新增文件；不重引入 ADR-0054 已删的机器负载守卫与步数断言。
- 不新增 IPC / 命令 / 事件；不改磁盘契约。
- 不扩 20k hub-note 形态（保持 2k vault / 1000 入链）。

## 7. 结论归宿（收口时填写）

- 契约：spec §4.1 一句措辞订正 + spec-history v0.52 行追加 + ADR-0057 修正行（测量装置本身不进契约）。
- 债项：debt C41、C45 改写为已修；G0 补「已有装置、不进发布门」；G25 仍登记。
- 删除本文件时在提交信息声明上述归宿。
