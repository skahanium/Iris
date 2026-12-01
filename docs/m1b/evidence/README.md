# M1b 证据 manifest

> 版本：v0.3.0（M1b S0–S3；S4–S6 未完成）· 证据目录 `v0.3.0/`
> 具体 pass/fail 与验收口径以 [../s3-properties-panel.md](../s3-properties-panel.md) 与后续 acceptance 为准；本文件只登记证据来源与边界。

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

## 边界

- E1 使用 debug 测试钩子；marker 不是生产事件。
- `property_buffer_synced` 只证明写后活动编辑器协调器文本已重挂，不替代磁盘断言；磁盘由脚本中的 Python 断言另证。
- 本轮未重跑 M1a 的 S3–S6 E1、20k/500MB、release 冷启动；M1b S4–S6 的搜索/改链证据尚未产生。
- E1 在 `v0.3.0` 分支上生成，不覆盖 `docs/m1a/evidence/`。
