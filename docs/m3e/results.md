# M3e 结果档案（v0.9.0）

> 2026-12-08 · 残余与 v0.10.0 输入的唯一维护处 · 总验收见 [acceptance.md](acceptance.md)
> 证据分级：**E1** 真实应用 + 真实 vault + 磁盘/审计；**E2** 内核/会话；**E3** bench/模拟。
> 证据目录：`docs/m3e/evidence/v0.9.0/`；不覆盖 `docs/m1a/`、`docs/m1b/`、`docs/m2/`、`docs/m3/evidence/v0.5.0…v0.8.1` 证据。

## 1. 视觉指标（改版前后实测）

| # | 项 | 改版前（v0.8.1 实测） | 目标 | 实测 | 等级 |
|---|---|---|---|---|---|
| 1 | 相邻面对比度（paper ↔ shell） | 1.12 : 1 | ≥ 1.2 : 1 | **1.27 : 1**（浅）/ **1.26 : 1**（深） | E3 |
| 2 | 外壳层 1px 结构线 | 78 处 | 0 | **0**（白名单：数据表格 / 代码块 / chips / 落区虚线 / Windows 窗口边缘） | E3 |
| 3 | hover 态可见度 | 1.06 : 1 | ≥ 1.15 : 1 | **1.18 : 1**（浅）/ **1.24 : 1**（深） | E3 |
| 4 | 最小字号 token | 10px / 11px | ≥ 12px | **12px**（`--fs-12`；10px 与 11px 两档已删） | E3 |
| 5 | 状态 token 派生自 `--accent` | 5 个 | 0 | **0**（`--hover` / `--press` / `--selection` / `--cursor-ring` 全部中性派生） | E3 |
| 6 | 圆角档数 | 5（3/4/6/8/999） | 2（6/10）+ pill | **2（`--r-1` 6px / `--r-2` 10px）+ `--r-pill`** | E3 |

## 2. 性能基线

| # | 项 | 预算/口径 | 实测 | 等级 |
|---|---|---|---|---|
| 1 | 2k vault 冷启动 | < 1000ms（spec §4.1） | 待填 | E3 |
| 2 | 常驻内存 RSS | < 600MB | 待填 | E3 |
| 3 | 击键 P95（100 样本） | < 50ms（硬门槛） | 待填 | E3 |
| 4 | 长文输入延迟 | 正文 / 公式内 P95 < 50ms | 待填 | E3 |

## 3. 残余与边界

- **正文衬线仍走系统回退**（macOS `Songti SC`；Windows 落系统衬线）——`platforms.md` §4 已写实；随包子集与导出一致性归 v0.10.0。
- **当前块标记是行粒度**（CM6 `highlightActiveLine`），不是块粒度；多行块只标光标所在行。
- **`visual-baseline-win32/` 已删**（55 张全部对着旧设计）；该平台现在显式 SKIP（exit 77），v1.1 真机验收时重拍。
- **mockup 是结构稿**：1-shell 侧栏与 6-settings 控件已重画，其余 8 屏靠 `shared.css` 继承新 token；像素真相是 59 张视觉基线与 E1 截图。
- **视觉基线里的树焦点环是假象**：`__vr.click` 用 `el.click()`（合成点击，不置「上次输入为指针」标志），
  随后的 `treeRef.current.focus()` 因此匹配 `:focus-visible`，基线拍到整棵树的红框。真实鼠标点击后
  指针标志已置位，程序化聚焦**不**匹配 `:focus-visible`，键盘用户才看得到那圈环（那是需要的）。
  要让基线更贴近真实交互，需把 `__vr.click` 改成真实指针事件——本轮未做（会动全部 59 张）。
- **`accept-shell-tree.sh` / `accept-m2-settings.sh` 未在本机实跑**：两者需要真实 Tauri 应用 + macOS GUI（System Events 指针点击）；已按新结构改写并通过 `bash -n` 语法检查，真机复跑属发布门。

## 4. 本轮修掉的两个既有缺陷（旧双栏设计里不可见）

1. **默认展开一级的播种把 `seededRef.current = true` 写在 `setExpanded` 的 updater 里**——React StrictMode 双调用 updater 做纯性检查，第二次看到 ref 已为 true 就走「剪除」分支并拿原始空 `prev` 返回空集。副作用已移出 updater。
2. **重开库时 `fileEntries` 短暂为空 → `folderPaths` 为空集 → 剪除分支把展开态整个清空**。现在 `folderPaths` 为空时不剪除。
3. **`icons.tsx` 的 `Icon` 只接 `size` / `className`，caret 的 `data-open` 被静默丢弃**——「单图标 + CSS rotate」那条注释描述的行为从未生效，caret 恒为收起态。已透传。

这三个缺陷在旧的双栏设计里都不可见（文件清单不依赖 `expanded`；caret 的旋转只影响观感），单窗格递归树把它们暴露了。

## 4. v0.10.0 输入

- **字体随包**：`scripts/export-pins.json` 加 `NotoSerifSC-VF.ttf`（必须 glyf TTF；CFF CID OTF 会被 typst-pdf 转成空轮廓 Type3）；`scripts/fetch-export-deps.sh` 泛化遍历 `fonts`（当前硬编码单键）；`crates/iris-core/resources/typst-template.typ` 加衬线族名（family 名写错 = 导出硬失败）；前端 woff2 子集 + `@font-face` + CSP `font-src`（当前不含 `asset:`）+ `assetProtocol.scope`；**OFL 许可证文本**（仓库当前无任何许可证文件）；黄金样例重生成（`accept-m3-export.sh --update` + 人工复核）；`docs/platforms.md` 承诺的「字体加载失败回退系统 CJK 并在状态栏提示」当前零实现。
