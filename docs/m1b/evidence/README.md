# M1b 证据 manifest

> 版本：v0.3.0（M1b S0–S6）· 证据目录 `v0.3.0/`
> 具体 pass/fail 与验收口径以 [../archive/s3-properties-panel.md](../archive/s3-properties-panel.md)、[../archive/s4-search-fts.md](../archive/s4-search-fts.md)、[../archive/s5-rename-rewrite.md](../archive/s5-rename-rewrite.md) 与 [../acceptance.md](../acceptance.md) 为准；本文件只登记证据来源与边界。

## 本轮证据

| 文件 | 来源 | 用途 |
|---|---|---|
| `m1b-properties-markers.jsonl` | `bash scripts/accept-m1b-properties.sh` | 属性面板 E1：字段载入、四类编辑、非法值拦截、类型引导、撤销、活动缓冲同步、窄屏 |
| `m1b-properties-panel.png` | 同上 | 属性 tab 初始字段与布局 |
| `m1b-properties-edited.png` | 同上 | 写后界面 |
| `m1b-properties-invalid.png` | 同上 | number 非法值就地提示 |
| `m1b-properties-type-bootstrap.png` | 同上 | 无 frontmatter 笔记的类型引导 |
| `m1b-properties-narrow.png` | 同上 | 880px 右栏收起 |
| `m1b-properties-a-final.md` | 同上 | 撤销后的磁盘 frontmatter（注释/顺序保留、tags 删除、其余保留） |
| `m1b-properties-b-final.md` | 同上 | 类型引导后的磁盘 frontmatter |
| `m1b-search-markers.jsonl` | `bash scripts/accept-m1b-search.sh` | 搜索 E1：FTS、多段查询、块定位、短查询、标题命中、零写入 |
| `m1b-search-results.png` | 同上 | FTS 结果面板 |
| `m1b-search-mixed.png` | 同上 | 含空格的多段查询结果 |
| `m1b-search-located.png` | 同上 | 打开结果并定位块 |
| `m1b-search-short.png` | 同上 | 1–2 标量短查询提示 |
| `m1b-search-title.png` | 同上 | 标题命中打开文档 |
| `m1b-search-perf.txt` | `bash scripts/perf-search.sh --strict [--full]` | 2k/20k 搜索预算、短查询与索引体积 |
| `m1b-rename-markers.jsonl` | `bash scripts/accept-m1b-rename.sh` | 改链 E1：20 次改名、活动缓冲重挂、跨目录 move 出链 rebase |
| `m1b-rename-rename-dialog.png` | 同上 | 文件行 ⋯ → 重命名弹窗 |
| `m1b-rename-rename-20.png` | 同上 | 20 次改名后的文件清单 |
| `m1b-rename-move-dialog.png` | 同上 | 移动弹窗 |
| `m1b-rename-rename-error.png` | 同上 | 目标已存在：弹窗就地报错、文件未动 |
| `m1b-rename-alpha.md` | 同上 | 20 次改名后的入链/块引用/嵌入磁盘结果 |
| `m1b-rename-gamma.md` | 同上 | move 后出链与图片重定基结果 |
| `m1b-perf-gui.txt` | `bash scripts/perf-gui.sh --strict --out <目录>`（v0.5.0 起输出目录必须显式指定，不再缺省写本目录） | 2k debug 冷启动/内存/击键 P95 |
| `m1b-properties-perf.txt` | `bash scripts/perf-properties.sh` | 2k 属性读取 P50/P95 与属性索引体积 |
| `m1b-dod-summary.txt` | `bash scripts/accept-m1b-dod.sh` | 120 条 curated 文献/属性/搜索规模摘要 |
| `m1b-dod-markers.jsonl` | 同上 | DoD E1 marker（index/properties/search） |
| `m1b-dod-corpus.png` | 同上 | 120 条语料的属性面板 |
| `m1b-dod-search.png` | 同上 | 全库搜索 limit=50 |

## 边界

- E1 使用 debug 测试钩子；marker 不是生产事件。
- `property_buffer_synced` 只证明写后活动编辑器协调器文本已重挂，不替代磁盘断言；磁盘由脚本中的 Python 断言另证。
- 本轮未重跑 M1a 的 S3–S6 E1、M1a 的 20k/500MB GUI 测试与 release 冷启动；M1b 的 20k 搜索/属性预算见 `m1b-search-perf.txt`，2k GUI/属性见 `m1b-perf-gui.txt`/`m1b-properties-perf.txt`。
- `m1b-search-perf.txt` 为 release 口径：2k 与 20k 均断言 ≥3 标量 P95 <50ms；1–2 标量 2k <100ms、20k 记录；索引体积 <文本 ×3。debug 数值不作为预算证据。
- DoD 语料是人工构造的 `dogfood/m1b/`（120 条），**不是真实个人 dogfood**；真实文献 DoD 标 PARTIAL/curated。
- E1 在 `v0.3.0` 分支上生成，不覆盖 `docs/m1a/evidence/`。
