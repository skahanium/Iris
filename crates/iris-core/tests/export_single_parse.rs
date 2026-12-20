//! spec §2.8「单一解析」的机械断言（v0.12.0 收口）。
//!
//! 会话级导出先做 mermaid 预检、再导出；两处若各自 `expand_embeds_parsed`，
//! 同一份源文档会被解析两次。这条断言在「复用被删掉」时必须红。

use iris_core::export::filter::ExportTarget;
use iris_core::parser::parse_stats;

fn temp_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("iris-single-parse-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("res")).unwrap();
    std::fs::write(dir.join("doc.md"), "# 目标\n\n嵌入内容。\n").unwrap();
    dir
}

#[test]
fn filter_with_pre_parses_source_only_once() {
    let root = temp_root("pre");
    let src = "# 标题\n\n正文 www.example.com\n";

    let before = parse_stats().parse_doc_calls;
    let (compiled, pre) = iris_core::export::expand_embeds_parsed(&root, "main.md", src).unwrap();
    let after_expand = parse_stats().parse_doc_calls;
    assert_eq!(after_expand - before, 1, "无嵌入文档的展开只解析源文档一次");

    let (out, _) = iris_core::export::filter_document_with_pre(
        &root,
        "main.md",
        src,
        ExportTarget::Typst,
        &[],
        &root.join("res"),
        false,
        Some((compiled.as_str(), pre.as_ref())),
    )
    .unwrap();
    let after_filter = parse_stats().parse_doc_calls;
    assert_eq!(
        after_filter - after_expand,
        1,
        "复用解析结果后，过滤器只解析产物一次（不得二次解析源文档）"
    );
    assert!(out.contains("标题"));
}

#[test]
fn filter_without_pre_parses_source_and_product() {
    let root = temp_root("nopre");
    let src = "# 标题\n\n正文\n";

    let before = parse_stats().parse_doc_calls;
    let _ = iris_core::export::filter_document(
        &root,
        "main.md",
        src,
        ExportTarget::Typst,
        &[],
        &root.join("res"),
        false,
    )
    .unwrap();
    let after = parse_stats().parse_doc_calls;
    assert_eq!(
        after - before,
        2,
        "未传入解析结果时：源文档一次 + 产物一次（对照基准）"
    );
}

/// spec §4.1 硬门槛「单文档解析次数」：一次 open、save、export 对同一文档解析原文不超过 1 次。
///
/// 复用既有 thread-local `parse_stats()`，不新建计数器。
#[test]
fn open_save_export_parse_source_once() {
    use iris_core::model::Actor;
    use iris_core::session::Session;

    let root = temp_root("once");
    let mut session = Session::new();

    let before = parse_stats().parse_doc_calls;
    session.open_vault(root.to_str().unwrap()).unwrap();
    assert_eq!(
        parse_stats().parse_doc_calls - before,
        1,
        "open：同一文档只解析一次"
    );

    let doc = iris_core::vault::read_doc(root.to_str().unwrap(), "doc.md").unwrap();
    let before = parse_stats().parse_doc_calls;
    session
        .save_doc("doc.md", "# 改\n\n新正文。\n", &doc.hash, &Actor::Editor)
        .unwrap();
    assert_eq!(
        parse_stats().parse_doc_calls - before,
        1,
        "save：同一文档只解析一次"
    );

    let src = "# 标题\n\n正文 www.example.com\n";
    let before = parse_stats().parse_doc_calls;
    let (compiled, pre) = iris_core::export::expand_embeds_parsed(&root, "main.md", src).unwrap();
    assert_eq!(
        parse_stats().parse_doc_calls - before,
        1,
        "export：源文档只解析一次"
    );
    let after_expand = parse_stats().parse_doc_calls;
    let (out, _) = iris_core::export::filter_document_with_pre(
        &root,
        "main.md",
        src,
        ExportTarget::Typst,
        &[],
        &root.join("res"),
        false,
        Some((compiled.as_str(), pre.as_ref())),
    )
    .unwrap();
    assert!(out.contains("标题"));
    assert_eq!(
        parse_stats().parse_doc_calls - after_expand,
        1,
        "export：过滤器只解析产物一次，不重解析源文档"
    );
}
