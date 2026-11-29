# dogfood/m1a：curated acceptance corpus

这是为 M1a 验收手工构造的**样例语料**（curated acceptance corpus），不是真实个人
dogfood，也不是外部用户数据。它只用于让 E1 脚本在可控内容上验证：

- 块引用、文档链接、独占段落嵌入三种形态同时存在；
- 反链跨文档分组与来源定位；
- 目标编辑不刷新历史快照；
- 现场冻结新块后，`[[` 补全插入标准 Markdown 引用。

因此 S6-1/S6-2 的结论口径是 **PARTIAL / demo**：证明功能在真实应用与真实磁盘上
可工作，不证明长期真实写作中的规模、噪声与习惯适配。真实个人 dogfood 顺延到
M4（见 `docs/roadmap.md` 与 `docs/m1a/results.md`）。

语料为合成文本，不含个人隐私；修改它会影响验收断言，改动前先同步
`scripts/accept-s6-dogfood.sh` 的计数与哈希检查。
