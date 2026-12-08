# M3e 结果档案（v0.9.0）

> 2026-12-08 · 残余与 v0.10.0 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：`docs/m3e/evidence/v0.9.0/`；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/`、`docs/m3/evidence/v0.5.0…v0.8.1` 证据。

## 1. 视觉指标（改版前后实测）

| # | 项 | 改版前（v0.8.1 实测） | 目标 | 实测 | 等级 |
|---|---|---|---|---|---|
| 1 | 相邻面对比度（paper ↔ shell） | 1.12 : 1 | ≥ 1.2 : 1 | 待填 | E3 |
| 2 | 外壳层 1px 结构线 | 78 处 | 0 | 待填 | E3 |
| 3 | hover 态可见度 | 1.06 : 1 | ≥ 1.15 : 1 | 待填 | E3 |
| 4 | 最小字号 token | 10px / 11px | ≥ 12px | 待填 | E3 |
| 5 | 状态 token 派生自 `--accent` | 5 个 | 0 | 待填 | E3 |
| 6 | 圆角档数 | 5（3/4/6/8/999） | 2（6/10）+ pill | 待填 | E3 |

## 2. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k vault 冷启动 | < 1000ms（spec §4.1） | 待填 | E3 |
| 2 | 常驻内存 RSS | < 600MB | 待填 | E3 |
| 3 | 击键 P95（100 样本） | < 50ms（硬门槛） | 待填 | E3 |
| 4 | 长文输入延迟 | 正文 / 公式内 P95 < 50ms | 待填 | E3 |

## 3. 残余与边界

（施工中，随步骤回填）

## 4. v0.10.0 输入

- **字体随包**：`scripts/export-pins.json` 加 `NotoSerifSC-VF.ttf`（必须 glyf TTF；CFF CID OTF 会被 typst-pdf 转成空轮廓 Type3）；`scripts/fetch-export-deps.sh` 泛化遍历 `fonts`（当前硬编码单键）；`crates/iris-core/resources/typst-template.typ` 加衬线族名（family 名写错 = 导出硬失败）；前端 woff2 子集 + `@font-face` + CSP `font-src`（当前不含 `asset:`）+ `assetProtocol.scope`；**OFL 许可证文本**（仓库当前无任何许可证文件）；黄金样例重生成（`accept-m3-export.sh --update` + 人工复核）；`docs/platforms.md` 承诺的「字体加载失败回退系统 CJK 并在状态栏提示」当前零实现。
