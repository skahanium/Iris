//! M3 S2 导出过滤器单测（渲染期改写语义；管线/黄金样例见 tests/export_pipeline.rs）。

use std::fs;
use std::path::PathBuf;

use iris_core::export::filter::{
    ExportAsset, ExportTarget, expand_embeds, filter_document, mermaid_sources,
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

fn filter(target: ExportTarget, root: &std::path::Path, text: &str) -> String {
    filter_document(root, "main.md", text, target, &[], &root.join("res")).unwrap()
}

#[test]
fn numbering_baked_and_crossrefs_target_specific() {
    let root = temp_dir("num");
    let src = "# 一\n\n## 二 {#sec:b}\n\n![甲](a.png){#fig:a}\n\nTable: 表题 {#tbl:t}\n\n| x |\n|---|\n| 1 |\n\n见 [@fig:a] [@tbl:t] [@sec:b]。\n";
    let typst = filter(ExportTarget::Typst, &root, src);
    assert!(typst.contains("# 1 一"), "{typst}");
    assert!(typst.contains("## 1.1 二 {#sec:b}"), "{typst}");
    assert!(typst.contains("![图 1 · 甲](a.png){#fig:a}"), "{typst}");
    assert!(typst.contains("Table: 表 1 · 表题 {#tbl:t}"), "{typst}");
    assert!(typst.contains("[图 1](#fig:a)"), "{typst}");
    assert!(typst.contains("[表 1](#tbl:t)"), "{typst}");
    assert!(typst.contains("[1.1 节](#sec:b)"), "{typst}");

    let docx = filter(ExportTarget::Docx, &root, src);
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
fn mermaid_needs_asset_and_writes_svg() {
    let root = temp_dir("mermaid");
    let src = "# 标题\n\n```mermaid\nflowchart LR\n  A --> B\n```\n";
    // 缺资源 → 显式失败
    let err = filter_document(
        &root,
        "main.md",
        src,
        ExportTarget::Typst,
        &[],
        &root.join("res"),
    )
    .unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");

    let sources = mermaid_sources(src);
    assert_eq!(sources.len(), 1);
    let key = sources[0].0.clone();
    assert_eq!(key, "#1/¶2", "{key}");

    let asset = ExportAsset {
        key: key.clone(),
        svg: "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>".into(),
    };
    let out = filter_document(
        &root,
        "main.md",
        src,
        ExportTarget::Typst,
        &[asset],
        &root.join("res"),
    )
    .unwrap();
    assert!(out.contains("![](mermaid-1-2.svg)"), "{out}");
    assert!(root.join("res/mermaid-1-2.svg").is_file());

    // 非法 SVG → 显式失败
    let bad = ExportAsset {
        key: key.clone(),
        svg: "not svg".into(),
    };
    let err = filter_document(
        &root,
        "main.md",
        src,
        ExportTarget::Typst,
        &[bad],
        &root.join("res"),
    )
    .unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");
}
