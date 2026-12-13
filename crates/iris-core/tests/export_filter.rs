//! M3 S2 导出过滤器单测（渲染期改写语义；管线/黄金样例见 tests/export_pipeline.rs）。
//!
//! 覆盖：编号同源、块 ID 锚点/剥离、跨文档降级、callout（含内部交叉引用/图片的
//! 嵌套替换）、嵌入展开与 vault 边界、脚注重复引用同号、图片预物化与越界/远程/
//! 符号链接拒绝、mermaid 内容哈希 key、HTML 合并表（rowspan 续格 / 属性引号 /
//! 实体与 typst 转义）、书签唯一性。

use std::fs;
use std::path::{Path, PathBuf};

use iris_core::export::filter::{
    ExportAsset, ExportTarget, expand_embeds, filter_document, mermaid_sources, mermaid_sources_in,
};

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s2-filter-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(root.join("res")).unwrap();
    root
}

/// 1×1 PNG（物化需要真实可读文件）。
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

/// 过滤（**默认 numbering=false**，与 v0.8.0 偏好默认一致）。
fn filter(target: ExportTarget, root: &Path, text: &str) -> String {
    filter_numbered(target, root, text, false)
}

/// 过滤并显式指定是否写章节编号（v0.8.0，spec v0.45 §2.8）。
fn filter_numbered(target: ExportTarget, root: &Path, text: &str, numbering: bool) -> String {
    filter_document(
        root,
        "main.md",
        text,
        target,
        &[],
        &root.join("res"),
        numbering,
    )
    .unwrap()
}

fn filter_with(
    target: ExportTarget,
    root: &Path,
    text: &str,
    assets: &[ExportAsset],
) -> Result<String, iris_core::error::CoreError> {
    filter_document(
        root,
        "main.md",
        text,
        target,
        assets,
        &root.join("res"),
        false,
    )
}

#[test]
fn numbering_baked_and_crossrefs_target_specific() {
    let root = temp_dir("num");
    fs::write(root.join("a.png"), TINY_PNG).unwrap();
    let src = "# 一\n\n## 二 {#sec:b}\n\n![甲](a.png){#fig:a}\n\nTable: 表题 {#tbl:t}\n\n| x |\n|---|\n| 1 |\n\n见 [@fig:a] [@tbl:t] [@sec:b]。\n";
    let typst = filter_numbered(ExportTarget::Typst, &root, src, true);
    assert!(typst.contains("# 1 一"), "{typst}");
    assert!(typst.contains("## 1.1 二 {#sec:b}"), "{typst}");
    // 图片已物化为临时目录里的 bare 名（Pandoc 看不到 vault 路径）；
    // v0.12.0：reader 关闭 implicit_figures 后图题注显式发 raw typst figure + label。
    assert!(
        typst.contains("#figure(") && typst.contains("image(\"asset-"),
        "{typst}"
    );
    assert!(typst.contains("alt: \"图 1 · 甲\""), "{typst}");
    assert!(typst.contains(") <fig:a>"), "{typst}");
    assert!(!typst.contains("(a.png)"), "{typst}");
    assert!(typst.contains("Table: 表 1 · 表题 {#tbl:t}"), "{typst}");
    assert!(typst.contains("[图 1](#fig:a)"), "{typst}");
    assert!(typst.contains("[表 1](#tbl:t)"), "{typst}");
    assert!(typst.contains("[1.1 节](#sec:b)"), "{typst}");

    let docx = filter_numbered(ExportTarget::Docx, &root, src, true);
    assert!(docx.contains("REF rf_fig_a"), "{docx}");
    assert!(docx.contains("REF rf_tbl_t"), "{docx}");
    assert!(docx.contains("REF rf_sec_b"), "{docx}");
    // 「1.1 节」= 域缓存「1.1」+ 域外字面量「 节」（Word 显示为 1.1 节）
    assert!(
        docx.contains("1.1</w:fldSimple>") && docx.contains(" 节"),
        "{docx}"
    );
    assert!(docx.contains("w:bookmarkStart"), "{docx}");
    assert!(!docx.contains("[@fig:a]"), "{docx}");
    // 无 `{#sec:id}` 的标题不写书签（避免同名 `rf_sec_h`）
    assert!(!docx.contains("rf_sec_h"), "{docx}");
}

#[test]
fn numbering_off_omits_heading_numbers_and_sec_crossref_uses_text() {
    // v0.8.0（spec v0.45 §2.8）：numbering=false 时不写标题编号、[@sec:id] 写目标
    // 标题文字；图/表题注编号与 [@fig:id]/[@tbl:id] 不受影响。
    let root = temp_dir("numoff");
    fs::write(root.join("a.png"), TINY_PNG).unwrap();
    let src = "# 一\n\n## 二 {#sec:b}\n\n![甲](a.png){#fig:a}\n\nTable: 表题 {#tbl:t}\n\n| x |\n|---|\n| 1 |\n\n见 [@fig:a] [@tbl:t] [@sec:b]。\n";

    let typst = filter(ExportTarget::Typst, &root, src);
    assert!(!typst.contains("# 1 一"), "标题不应带编号：{typst}");
    assert!(!typst.contains("1.1 节"), "章引用不应显示号码：{typst}");
    assert!(
        typst.contains("见 [图 1](#fig:a) [表 1](#tbl:t) 二"),
        "{typst}"
    );
    // 图/表题注编号照旧
    assert!(typst.contains("Table: 表 1 · 表题 {#tbl:t}"), "{typst}");

    let docx = filter(ExportTarget::Docx, &root, src);
    assert!(
        !docx.contains("REF rf_sec_b"),
        "章引用不应写 REF 域：{docx}"
    );
    assert!(docx.contains("REF rf_fig_a"), "{docx}");
    assert!(docx.contains("REF rf_tbl_t"), "{docx}");
    assert!(docx.contains("二"), "{docx}");
}

#[test]
fn bookmarks_unique_for_duplicate_ids() {
    let root = temp_dir("dupbm");
    fs::write(root.join("a.png"), TINY_PNG).unwrap();
    let src = "![甲](a.png){#fig:a}\n\n![乙](a.png){#fig:a}\n\n见 [@fig:a]。\n";
    let docx = filter(ExportTarget::Docx, &root, src);
    assert_eq!(
        docx.matches("w:name=\"rf_fig_a\"").count(),
        1,
        "重复 id 只让首个书签生效：{docx}"
    );
}

#[test]
fn unnumbered_and_dangling_crossrefs_degrade() {
    let root = temp_dir("dangle");
    let src = "## 摘要 {-#sec:abs}\n\n见 [@sec:abs] [@fig:missing]。\n";
    let out = filter(ExportTarget::Typst, &root, src);
    assert!(out.contains("见 摘要 missing（目标已删除）"), "{out}");
    let out = filter(ExportTarget::Docx, &root, src);
    assert!(out.contains("摘要"), "{out}");
    assert!(!out.contains("REF"), "{out}");
}

#[test]
fn block_ids_strip_and_anchor() {
    let root = temp_dir("ids");
    let src = "被引用段。 ^abc12\n\n未引用段。 ^def34\n\n参见[跳转](#^abc12)。\n";
    let out = filter(ExportTarget::Typst, &root, src);
    assert!(out.contains("::: {#abc12}"), "{out}");
    assert!(!out.contains("^abc12"), "{out}");
    assert!(!out.contains("^def34"), "{out}");
    assert!(out.contains("[跳转](#abc12)"), "{out}");
}

#[test]
fn cross_doc_links_degrade_to_annotation() {
    let root = temp_dir("xdoc");
    fs::write(root.join("target.md"), "# 目标章\n\n内容段。 ^b1b1b\n").unwrap();
    let src = "见[快照](target.md#^b1b1b) 与[文档](target.md) 与[死链](gone.md)。\n";
    let out = filter(ExportTarget::Typst, &root, src);
    assert!(out.contains("快照（见《target》§目标章）"), "{out}");
    assert!(out.contains("文档（见《target》）"), "{out}");
    assert!(out.contains("死链（目标已删除）"), "{out}");
}

#[test]
fn callout_known_to_div_unknown_stays_quote() {
    let root = temp_dir("callout");
    let src = "> [!warning] 注意\n> 内容。\n\n> [!danger] 未知\n> 保留。\n";
    let out = filter(ExportTarget::Typst, &root, src);
    assert!(out.contains("::: {.callout .warning}"), "{out}");
    assert!(out.contains("**注意**"), "{out}");
    assert!(!out.contains("::: {.callout .danger}"), "{out}");
    assert!(out.contains("> [!danger] 未知"), "{out}");
}

#[test]
fn callout_with_inner_crossref_and_image_does_not_fail() {
    let root = temp_dir("callout-inner");
    fs::write(root.join("a.png"), TINY_PNG).unwrap();
    // callout 区域内含交叉引用与图片：必须先在区域内应用子替换，再整体包 div
    let src = "![甲](a.png){#fig:a}\n\n> [!note] 详见 [@fig:a]\n> ![乙](a.png)\n";
    let out = filter(ExportTarget::Typst, &root, src);
    assert!(out.contains("::: {.callout .note}"), "{out}");
    assert!(out.contains("[图 1](#fig:a)"), "{out}");
    assert!(out.contains("![乙](asset-"), "{out}");
    let docx = filter(ExportTarget::Docx, &root, src);
    assert!(docx.contains("REF rf_fig_a"), "{docx}");
}

#[test]
fn footnote_repeats_share_number() {
    let root = temp_dir("fn");
    let src = "正文[^b] 与 [^a]，再引[^b]。\n\n[^a]: 甲。\n[^b]: 乙。\n";
    let typst = filter(ExportTarget::Typst, &root, src);
    // 首次引用保留原样（Pandoc 生成唯一脚注）；重复引用改为同号上标
    assert!(
        typst
            .contains("正文[^b] 与 [^a]，再引`#text(size: 0.7em, baseline: -0.35em)[1]`{=typst}。"),
        "{typst}"
    );
    assert!(typst.contains("[^a]: 甲。"), "{typst}");
    assert!(typst.contains("[^b]: 乙。"), "{typst}");

    let docx = filter(ExportTarget::Docx, &root, src);
    assert!(
        docx.contains("正文[^b] 与 [^a]，再引`<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:t>1</w:t></w:r>`{=openxml}。"),
        "{docx}"
    );
}

#[test]
fn embeds_expand_recursively_and_dangling_placeholder() {
    let root = temp_dir("embed");
    fs::write(root.join("inner.md"), "# 内层\n\n内层正文。\n").unwrap();
    fs::write(
        root.join("outer.md"),
        "# 外层\n\n[内层](inner.md){.embed}\n\n[缺失](gone.md){.embed}\n",
    )
    .unwrap();
    let text = fs::read_to_string(root.join("outer.md")).unwrap();
    let out = expand_embeds(&root, "outer.md", &text).unwrap();
    assert!(out.contains("内层正文。"), "{out}");
    assert!(out.contains("〔缺失嵌入：gone.md〕"), "{out}");
    assert!(!out.contains("{.embed}"), "{out}");
}

#[test]
fn embeds_respect_vault_boundary_and_block_fragment() {
    let root = temp_dir("embed-bound");
    let outside = temp_dir("embed-outside");
    fs::write(outside.join("secret.md"), "# 机密\n\n不该被读到。\n").unwrap();
    fs::write(
        root.join("note.md"),
        "# 笔记\n\n目标块。 ^b1b1b\n\n另一段。\n",
    )
    .unwrap();
    let src = "[越界](../embed-outside-*/secret.md){.embed}\n\n[绝对](/etc/passwd){.embed}\n\n[块](note.md#^b1b1b){.embed}\n";
    let out = expand_embeds(&root, "main.md", src).unwrap();
    assert!(!out.contains("不该被读到"), "{out}");
    assert!(!out.contains("root:"), "{out}");
    assert!(out.contains("〔缺失嵌入："), "{out}");
    // 块级嵌入只内联该块
    assert!(out.contains("目标块。"), "{out}");
    assert!(!out.contains("另一段。"), "{out}");
}

#[test]
fn images_materialized_and_boundary_enforced() {
    let root = temp_dir("img");
    fs::write(root.join("a.png"), TINY_PNG).unwrap();
    fs::write(root.join("a#b.png"), TINY_PNG).unwrap();
    let outside = temp_dir("img-outside");
    fs::write(outside.join("secret.png"), TINY_PNG).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.join("secret.png"), root.join("link.png")).unwrap();

    let src = "![本地](a.png)\n\n![编码](a%23b.png)\n\n![远程](https://example.com/a.png)\n\n![越界](../img-outside-x/secret.png)\n\n![绝对](/etc/passwd)\n\n![缺失](gone.png)\n";
    let out = filter(ExportTarget::Typst, &root, src);
    assert!(out.contains("![本地](asset-"), "{out}");
    assert!(out.contains("![编码](asset-"), "{out}");
    assert!(
        out.contains("〔图片未导出：https://example.com/a.png〕"),
        "{out}"
    );
    assert!(
        out.contains("〔图片未导出：../img-outside-x/secret.png〕"),
        "{out}"
    );
    assert!(out.contains("〔图片未导出：/etc/passwd〕"), "{out}");
    assert!(out.contains("〔图片未导出：gone.png〕"), "{out}");
    // 远程 / 越界目标不得出现在产物里（Pandoc 只看临时目录）
    assert!(!out.contains("example.com/a.png)"), "{out}");

    #[cfg(unix)]
    {
        let out = filter(ExportTarget::Typst, &root, "![符号链接](link.png)\n");
        assert!(out.contains("〔图片未导出：link.png〕"), "{out}");
    }

    // 引用式图片：改写链接引用定义的 dest（单行定义）
    let out = filter(ExportTarget::Typst, &root, "![alt][ref]\n\n[ref]: a.png\n");
    assert!(out.contains("![alt][ref]"), "{out}");
    assert!(out.contains("[ref]: asset-"), "{out}");

    // 未定义的引用按 CommonMark 退化为字面文本（不是图片），不报错也不物化
    let out = filter(ExportTarget::Typst, &root, "![alt][ref]\n");
    assert_eq!(out.trim(), "![alt][ref]", "{out}");
}

#[test]
fn pdf_title_block_from_frontmatter() {
    let root = temp_dir("title");
    let src = "---\ntitle: 注意力机制综述\nauthors: [柯砚, 张三]\ndate: 2026-12-05\n---\n\n# 第一章\n\n正文。\n";
    let typst = filter(ExportTarget::Typst, &root, src);
    assert!(
        typst.contains("#set document(title: \"注意力机制综述\""),
        "{typst}"
    );
    assert!(typst.contains("author: (\"柯砚\", \"张三\",)"), "{typst}");
    assert!(
        typst.contains("date: datetime(year: 2026, month: 12, day: 5)"),
        "{typst}"
    );
    // code 模式回归锁：参数列表里出现 #datetime 会让 typst 编译必炸
    // （v0.36 误发带 # 的形式，金样无 date 从未暴露；S6 彩排打中）
    assert!(!typst.contains("#datetime"), "{typst}");
    assert!(
        typst.contains("#text(size: 20pt, weight: \"bold\")[注意力机制综述]"),
        "{typst}"
    );
    assert!(typst.contains("柯砚、张三 · 2026-12-05"), "{typst}");
    // 标题块插在 frontmatter 之后（frontmatter 仍在文首，Pandoc 才能读到元数据）
    assert!(typst.starts_with("---\n"), "{typst}");

    // docx 侧不注入 typst 原始块（Pandoc 依元数据生成 Title 段）
    let docx = filter(ExportTarget::Docx, &root, src);
    assert!(!docx.contains("{=typst}"), "{docx}");

    // 无 title → 不注入标题块
    let plain = filter(ExportTarget::Typst, &root, "# 一\n\n正文。\n");
    assert!(!plain.contains("#set document"), "{plain}");
}

#[test]
fn mermaid_keys_are_content_hashes_with_bare_source() {
    let root = temp_dir("mermaid");
    let src = "# 标题\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\n```mermaid\nflowchart LR\n  A --> B\n```\n";
    let sources = mermaid_sources(src);
    assert_eq!(sources.len(), 2);
    // 裸源码（不含围栏），外壳可直接交给 mermaid
    assert_eq!(sources[0].1, "flowchart LR\n  A --> B");
    assert!(sources[0].0.starts_with("mm-"));
    // 同源码第二次出现带 `-2`
    assert_eq!(sources[1].0, format!("{}-2", sources[0].0));

    // 缺资源 → 显式失败
    let err = filter_with(ExportTarget::Typst, &root, src, &[]).unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");

    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
    let assets: Vec<ExportAsset> = sources
        .iter()
        .map(|(k, _)| ExportAsset {
            key: k.clone(),
            svg: svg.into(),
        })
        .collect();
    let out = filter_with(ExportTarget::Typst, &root, src, &assets).unwrap();
    assert!(out.contains(&format!("![]({}.svg)", sources[0].0)), "{out}");
    assert!(
        root.join("res")
            .join(format!("{}.svg", sources[0].0))
            .is_file()
    );

    // 非法 SVG → 显式失败
    let bad = vec![ExportAsset {
        key: sources[0].0.clone(),
        svg: "not svg".into(),
    }];
    let err = filter_with(ExportTarget::Typst, &root, src, &bad).unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");
}

#[test]
fn mermaid_corpus_matches_shared_fixture() {
    // 铁律 6：内核与外壳消费同一份语料（外壳侧见 src/ipc/__tests__/exportAssets.test.ts）
    let raw = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/m3-mermaid.json"),
    )
    .unwrap();
    let corpus: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let cases = corpus["cases"].as_array().expect("cases");
    assert!(cases.len() >= 3, "语料不少于 3 例");
    for case in cases {
        let md = case["markdown"].as_str().unwrap();
        let got = mermaid_sources(md);
        let want: Vec<(String, String)> = case["expect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["key"].as_str().unwrap().to_string(),
                    e["source"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(got, want, "case {}", case["name"]);
    }
}

#[test]
fn mermaid_sources_in_covers_embedded_docs() {
    let root = temp_dir("mermaid-embed");
    fs::write(
        root.join("inner.md"),
        "# 内层\n\n```mermaid\ngraph TD\n  X --> Y\n```\n",
    )
    .unwrap();
    let src = "# 外层\n\n[内层](inner.md){.embed}\n\n```mermaid\nflowchart LR\n  A --> B\n```\n";
    let sources = mermaid_sources_in(&root, "main.md", src).unwrap();
    assert_eq!(sources.len(), 2, "{sources:?}");
    assert!(sources.iter().any(|(_, s)| s.contains("graph TD")));
}

#[test]
fn html_table_merge_rowspan_quotes_entities_and_escaping() {
    let root = temp_dir("html");
    // rowspan 续格 + 单引号属性 + 实体 + typst 标记字符 + 大小写变化的字符
    let html = "<table>\n  <tr><th colspan='2'>合并表头</th></tr>\n  <tr><td rowspan=\"2\">跨两行</td><td>A&amp;B</td></tr>\n  <tr><td>C# İ</td></tr>\n</table>\n";
    let typst = filter(ExportTarget::Typst, &root, html);
    assert!(typst.contains("table.cell(colspan: 2)"), "{typst}");
    assert!(typst.contains("table.cell(rowspan: 2)"), "{typst}");
    assert!(typst.contains("A&B"), "{typst}");
    assert!(typst.contains("C\\# İ"), "{typst}");

    let docx = filter(ExportTarget::Docx, &root, html);
    assert!(docx.contains("<w:gridSpan w:val=\"2\"/>"), "{docx}");
    assert!(docx.contains("<w:vMerge w:val=\"restart\"/>"), "{docx}");
    // 纵向合并的续格必须补 `<w:vMerge/>`，否则 Word 里合并丢失
    assert!(docx.contains("<w:vMerge/>"), "{docx}");
    assert!(docx.contains("A&amp;B"), "{docx}");
    assert!(!docx.contains("&amp;amp;"), "{docx}");
}

#[test]
fn html_table_with_caption_gets_figure_label() {
    // S7 真实报告首验：表题注 + HTML 合并表（升格形态）此前在 Typst 侧丢 label，
    // `[@tbl:…]` 会引用不存在的 label 导致 PDF 编译失败。题注必须包进
    // `#figure(..., kind: table)` 并挂 `<tbl:id>`，与 GFM 表的 Pandoc 产物同形。
    let root = temp_dir("html-caption");
    let src = "Table: 合并表题 {#tbl:merged}\n\n<table>\n  <tr><th colspan=\"2\">合并表头</th></tr>\n  <tr><td>A</td><td>B</td></tr>\n</table>\n\n见 [@tbl:merged]。\n";
    let typst = filter(ExportTarget::Typst, &root, src);
    assert!(typst.contains("#figure("), "{typst}");
    assert!(typst.contains("caption: [表 1 · 合并表题]"), "{typst}");
    assert!(typst.contains("<tbl:merged>"), "{typst}");
    assert!(typst.contains("[表 1](#tbl:merged)"), "{typst}");
    assert!(
        !typst.contains("Table: 合并表题"),
        "题注行不得残留为孤立段落：{typst}"
    );

    let docx = filter(ExportTarget::Docx, &root, src);
    assert!(docx.contains("rf_tbl_merged"), "{docx}");
    assert!(docx.contains("REF rf_tbl_merged"), "{docx}");
    assert!(docx.contains("表 1"), "{docx}");
    assert!(docx.contains("· 合并表题"), "{docx}");
}

#[test]
fn html_table_bad_structure_fails_explicitly() {
    let root = temp_dir("html-bad");
    let err = filter_with(ExportTarget::Typst, &root, "<table></table>\n", &[]).unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");
}

#[test]
fn crossref_after_entity_replaced_at_source_span() {
    let root = temp_dir("xref-entity");
    let src = "&amp; 见 [@fig:a]\n\n![x](a.png){#fig:a}\n";
    let typst = filter(ExportTarget::Typst, &root, src);
    assert!(typst.contains("[图 1](#fig:a)"), "{typst}");
    assert!(!typst.contains("&a[图"), "替换必须落在源 span：{typst}");
    assert!(
        typst.contains("&amp; 见"),
        "实体文本不得被 span 漂移吃掉：{typst}"
    );
}

#[test]
fn escaped_crossref_not_replaced() {
    let root = temp_dir("xref-escaped");
    let src = "正文 \\[@fig:a]\n\n![x](a.png){#fig:a}\n";
    let typst = filter(ExportTarget::Typst, &root, src);
    assert!(!typst.contains("[图 1](#fig:a)"), "{typst}");
    assert!(typst.contains("\\[@fig:a]"), "{typst}");
}

#[test]
fn html_table_full_named_entities_and_invalid_numeric() {
    let root = temp_dir("html-entities");
    let html = "<table><tr><td>&copy; &mdash; &NotEqualTilde;</td></tr></table>\n";
    let typst = filter(ExportTarget::Typst, &root, html);
    assert!(typst.contains("© — ≂̸"), "{typst}");
    assert!(!typst.contains("&amp;copy;"), "{typst}");

    let docx = filter(ExportTarget::Docx, &root, html);
    assert!(docx.contains("© — ≂̸"), "{docx}");

    let bad = filter_with(
        ExportTarget::Typst,
        &root,
        "<table><tr><td>&#0;</td></tr></table>\n",
        &[],
    )
    .unwrap_err();
    assert_eq!(bad.code(), "EXPORT_FAILED");
    assert!(bad.to_string().contains("实体越界"), "{bad}");
}

#[test]
fn html_table_subset_outside_constructs_fail_explicitly() {
    let root = temp_dir("html-subset");
    for (tag, html) in [
        (
            "caption",
            "<table><caption>题注</caption><tr><td>A</td></tr></table>\n",
        ),
        (
            "colgroup",
            "<table><colgroup><col></colgroup><tr><td>A</td></tr></table>\n",
        ),
        ("inner-tag", "<table><tr><td><b>A</b></td></tr></table>\n"),
        (
            "cell-attr",
            "<table><tr><td align=\"right\">A</td></tr></table>\n",
        ),
        (
            "table-attr",
            "<table class=\"x\"><tr><td>A</td></tr></table>\n",
        ),
    ] {
        let err = filter_with(ExportTarget::Typst, &root, html, &[]).unwrap_err();
        assert_eq!(err.code(), "EXPORT_FAILED", "{tag}");
        let msg = err.to_string();
        assert!(msg.contains("HTML 表格含导出不支持的构造"), "{tag}: {msg}");
    }
}

#[test]
fn html_table_attr_tokenizer_matches_editor_rules() {
    let root = temp_dir("html-attr-tokenizer");
    // 空白变体合法，两侧都必须放行
    let ok = "<table><tr><td colspan = 2>A</td></tr></table>\n";
    let out = filter(ExportTarget::Typst, &root, ok);
    assert!(out.contains("colspan: 2"), "{out}");

    // 非单个整数 / 裸属性：两侧都拒绝
    for html in [
        "<table><tr><td colspan=\"1 2\">A</td></tr></table>\n",
        "<table><tr><td colspan>A</td></tr></table>\n",
        "<table><tr><td colspan=\"+2\">A</td></tr></table>\n",
        "<table><tr><td colspan=\"1-2\">A</td></tr></table>\n",
        "<table><tr><td colspan=2\u{a0}rowspan=1>A</td></tr></table>\n",
    ] {
        let err = filter_with(ExportTarget::Typst, &root, html, &[]).unwrap_err();
        assert_eq!(err.code(), "EXPORT_FAILED", "{html}");
    }
}

#[test]
fn html_table_subset_gate_does_not_panic_on_cjk_truncation() {
    let root = temp_dir("html-subset-cjk");
    for html in [
        "<table data-title=\"中文中文中文中文中文中文中文\"><tr><td>x</td></tr></table>\n",
        "<table><tr><td 备注1中文 colspan=2>x</td></tr></table>\n",
        "<table><tr><td é中中中é colspan=2>x</td></tr></table>\n",
    ] {
        let err = filter_with(ExportTarget::Typst, &root, html, &[]).unwrap_err();
        assert_eq!(err.code(), "EXPORT_FAILED", "{html}");
    }
}

#[test]
fn expanded_parse_is_reused_when_there_are_no_embeds() {
    // spec §2.8「单一解析」：无嵌入时 expand 的顶层解析结果直接交给过滤器。
    let root = temp_dir("reuse");
    let src = "# 标题\n\n正文\n";
    let (compiled, pre) =
        iris_core::export::filter::expand_embeds_parsed(&root, "main.md", src).unwrap();
    assert_eq!(compiled, src);
    assert!(pre.is_some(), "无嵌入时应透传顶层 ParsedDoc");

    fs::write(root.join("doc.md"), "# 目标\n\n嵌入内容。\n").unwrap();
    let with_embed = "# 目标\n\n[嵌入](doc.md)\n";
    let (compiled, pre) =
        iris_core::export::filter::expand_embeds_parsed(&root, "main.md", with_embed).unwrap();
    assert!(compiled.contains("嵌入内容"), "{compiled}");
    assert!(pre.is_none(), "有嵌入时编译稿变化，必须重新解析");
}

#[test]
fn fenced_code_multiword_info_is_normalized_for_pandoc() {
    let root = temp_dir("fence");
    let src = "```rust title=\"demo\" linenos\nfn main() {}\n```\n";
    let out = filter_numbered(ExportTarget::Typst, &root, src, false);
    assert!(out.contains("```{.rust}"), "{out}");
    assert!(
        !out.contains("title="),
        "info string 其余词按 GFM 语义丢弃：{out}"
    );

    // callout 内部围栏同样归一化（callout 会整块重写，不能漏）。
    let in_callout = "> [!note] 标题\n> ```python linenums\n> print(1)\n> ```\n";
    let out = filter_numbered(ExportTarget::Typst, &root, in_callout, false);
    assert!(out.contains("```{.python}"), "{out}");
}
