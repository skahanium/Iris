# v0.11.11 管线与解析器冗余 · 结果

> 对照 [v0.11.10](../v0.11.10/result.md)。本版本**零行为变化**：不新增命令、不改数据
> 模型、不改任何预算阈值、不改用户可见能力面。原始输出见同目录各 `.txt`。
>
> **20k 与 GUI 性能对照不在本版做**，留到序列收口（v0.11.13）统一测一次。本版只过
> correctness 门禁与语料双侧对拍，外加 behavior 层自带的 2k 无头性能（逐版回归检查）。

**测量机**：Apple M2 / macOS 27.2.1 · rustc 1.94.0 · node v26.15.0 · pnpm 11.3.0

## 0. 改了什么

| 提交 | 内容 |
|---|---|
| `df34b78` | 版本分支 + 五处版本号 + roadmap §1.3 + debt §0.9 建点偏离 |
| `e615a6a` | 导出管线：一次导出从 4 次解析降到 1–2 次 |
| `0c1f8e5` | 解析器：去掉三遍整树 `NodeValue` 拷贝 + 两处 O(块×文档) |

**导出**（`crates/iris-core/src/export/`）：① `resolve_doc_link` 把 `parse_doc` 挪到两条
早退之后——无 `#^id` fragment 的普通跨文档链接（最常见形态）此前白解析一次整篇；
② `expand_embeds_parsed` 无嵌入时交出本层已解析的 `ParsedDoc`，`filter_markdown` /
`mermaid_sources` 复用（同时覆盖 `export_assets_get` 走的 `mermaid_sources_in`）；
③ `verify_images_materialized` 与 `collect_resources` 共享产物的那一次解析；
④ `PdfWorld` 持 `&BTreeMap` 而非 `resources.clone()`。

**解析器**（`crates/iris-core/src/parser.rs`）：① 4 处
`child.data.borrow().value.clone()` 改作用域内 `match &data.value`（三个全树遍历此前各
把整棵 AST 深拷贝一遍）；② `utf16_of` 换 `Utf16Cursor` 单调游标（O(带 ID 块数 × 文档
长度) → O(文档长度)）；③ trailer 匹配内层的 `rfind('\n')` 提到循环外按块预计算。

**插件接缝全部未动**：`check_expected` 一字未改；`Actor::Plugin` /
`Registry.plugins_enabled` / `CommandVisibility` / S1–S12 均未触碰。

## 1. 门禁

```
gates.sh --tier commit    18 步  failed=0 skipped=0
gates.sh --tier behavior   9 步  failed=0 skipped=1（黄金样例对拍：pypdf 不可用，既有环境条件）
iris-core 全量测试        305 + 各集成测试全绿
语料双侧对拍（铁律 6）    Rust 侧 corpus / m1b / m2 / m3 / m3_table 共 22 例；TS 侧 vitest 66 文件 694 测试
```

## 2. 2k 无头性能（behavior 层自带，逐版回归检查）

| 指标 | v0.11.10 | v0.11.11 | 预算 |
|---|---|---|---|
| `index_2k_cold`（3000 篇含链接） | 0.531s | **0.508s** | — |
| `scan_2k` | 29.6ms | 29.4ms | — |
| `save_30k` p95 | 16.5ms | 17.8ms | < 100ms ✓ |
| `save_id_2k` p95 | 16.4ms | 15.5ms | < 100ms ✓ |
| `save_hub_1000_inbound` p95 | 21.6ms | 23.6ms | < 100ms ✓ |
| `view_query_2k` p95 | 0.58ms | 0.64ms | < 50ms ✓ |
| `search_2k` p95 长 / 短 / 混合 | 0.77 / 0.64 / 1.10ms | 0.77 / 0.65 / 1.09ms | < 50ms ✓ |

全部达标。`save_*` 是 10 样本、亚毫秒到二十毫秒量级的测量，±10% 属既有噪声（v0.11.8 已
记录同型波动）；本版**不宣称改善**，只确认无回归。导出与解析器的实际收益要到 v0.11.13
的完整对照才量得出来——它们本来就是减浪费，不是追预算。

## 3. 一条被实测否证的前提（防后人再踩）

原计划里有两项依赖「`blocks` 按 `start_byte` 有序」：`attach_links` 的 `partition_point`
二分、未引用脚注定义的滑动窗口。**该前提为假**——comrak 开启脚注扩展后把脚注定义追加到
文档根末尾，实测 `引用它[^a]。/ [^a]: 脚注内容。/ 后面的正文段落。` 得到块起点
`[0, 41, 18]`（非单调）。块互不重叠，所以线性 `position` 仍正确，但二分会错；且
`tests/corpus/` 的 13 个 `.md` 语料脚注定义全在文末，94 例对拍照不到这个形状。

两项已剔除，`attach_links` 上方留了注释说明。

## 4. 明确不做（v0.11.14 补记）

本节是**补记**：三项「不做」的理由此前只写在 `roadmap.md` §1.3 的 v0.11.11 行与提交
`0c1f8e5` 的信息里，本文件漏了。已核对：内容与那两处一致，未改动任何已记录的数字。

| 项 | 不做的理由 |
|---|---|
| 字体 `OnceLock` 缓存（`pdf.rs` 每次导出重载 ~43MB 字体） | 会给「导出中途改 `IRIS_FONTS`」留一个静默用错字体的口子，而 PDF 导出 264ms / 预算 10s，余量 40× |
| `resolve_doc_link` / `materialize_one` 的 HashMap 记忆化 | 为非预算路径加 `RefCell` 状态；真正的浪费已被「`parse_doc` 挪到两条早退之后」消掉——无 `#^id` fragment 的普通跨文档链接此前白解析一次整篇 |
| 合并 3 个 AST 遍历（`collect_links` / `collect_dialect_inlines` / `collect_nested_headings`） | 去掉 `value.clone()` 后遍历只剩指针追踪，30k 字文档约省 100µs，而保存 p95 是 16.5ms / 预算 100ms——为 0.6% 重排三个函数不划算 |

## 5. 已知残余

- v0.11.7–v0.11.11 都**没有独立的 release 证据**；按 debt §0.5 的先例，本轮序列收口时
  只给末端版本打 tag。
