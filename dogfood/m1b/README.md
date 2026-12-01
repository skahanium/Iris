# M1b 100+ 条文献语料（curated）

> **性质：人工构造的 acceptance corpus，不是真实个人 dogfood。**
> M1b DoD 的真实文献积累仍为 PARTIAL；本目录只证明 100+ 条属性文档下的
> 属性读取、面板编辑、搜索与改链功能/磁盘正确性。

- 120 条 `文献/lit-NNN.md`，每条 9 个属性：`title/authors/year/rating/status/tags/published/reviewed/related`，覆盖 text/number/date/checkbox/select/multi_select/note_ref。
- `iris.yaml` 为 `literature` 类型注册表。
- 前 10 条含 `[下一条](lit-NNN.md)` 链接；6 条 `related` 指向 `文献/lit-000.md`。
- 验收脚本：`scripts/accept-m1b-dod.sh`（复制到临时 vault，不修改本目录）。
