//! M3 S1 E2：frontmatter note_ref/note_refs 视为入链（spec §2.4 / v0.32）。
//!
//! - rename/move 改写 note_ref（标量）与 note_refs（列表逐项）；MoveOutgoing 不重定基。
//! - 反链（backlinks_for）包含属性来源（kind = note_ref，source_block 空串）。
//! - 未声明为 note_ref 的键不改（与「未知类型不写」同口径）。

use std::fs;
use std::path::PathBuf;

use iris_core::resolver::LinkKind;
use iris_core::session::Session;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s1-ref-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(root.join("文献")).unwrap();
    fs::create_dir_all(root.join("notes")).unwrap();
    root
}

fn vault(tag: &str) -> (PathBuf, Session) {
    let root = temp_dir(tag);
    fs::write(
        root.join("iris.yaml"),
        "dialect: 1\ntypes:\n  source:\n    properties:\n      title: text\n      related: note_ref\n      refs: note_refs\n",
    )
    .unwrap();
    fs::write(root.join("文献/target.md"), "# 目标\n\n正文。\n").unwrap();
    fs::write(root.join("文献/other.md"), "# 其他\n\n正文。\n").unwrap();
    fs::write(
        root.join("holder.md"),
        "---\ntype: source\ntitle: 持有者\nrelated: 文献/target.md\nrefs: [\"文献/target.md\", \"文献/other.md\"]\ntext_same: 文献/target.md\n---\n\n# 持有者\n\n正文引用 [目标](文献/target.md)。\n",
    )
    .unwrap();
    let mut session = Session::new();
    session.open_vault(&root.to_string_lossy()).unwrap();
    (root, session)
}

#[test]
fn rename_rewrites_note_ref_and_list_items() {
    let (root, session) = vault("rename");
    let result = session.rename_doc("文献/target.md", "renamed.md").unwrap();
    assert!(!result.partial, "改链不应失败：{:?}", result);
    assert!(result.rewritten.contains(&"holder.md".to_string()));
    let holder = fs::read_to_string(root.join("holder.md")).unwrap();
    assert!(
        holder.contains("related: 文献/renamed.md"),
        "标量未改写：{holder}"
    );
    assert!(
        holder.contains("refs: [文献/renamed.md, 文献/other.md]"),
        "列表未逐项改写：{holder}"
    );
    assert!(
        holder.contains("text_same: 文献/target.md"),
        "非 note_ref 键不得改写：{holder}"
    );
    assert!(
        holder.contains("](文献/renamed.md)"),
        "正文链接同改：{holder}"
    );
}

#[test]
fn move_keeps_note_ref_targets_but_content_links_rebase() {
    let (root, session) = vault("move");
    let result = session.move_doc("holder.md", "notes").unwrap();
    assert!(!result.partial, "{:?}", result);
    let holder = fs::read_to_string(root.join("notes/holder.md")).unwrap();
    assert!(
        holder.contains("related: 文献/target.md"),
        "note_ref 是 vault 相对路径，move 不重定基：{holder}"
    );
    assert!(
        holder.contains("](../文献/target.md)"),
        "正文相对出链应重定基：{holder}"
    );
}

#[test]
fn backlinks_include_note_ref_sources() {
    let (_root, session) = vault("backlinks");
    let records = session.backlinks_for("文献/target.md", None).unwrap();
    let refs: Vec<_> = records
        .iter()
        .filter(|r| r.kind == LinkKind::NoteRef)
        .collect();
    assert!(
        refs.iter().any(|r| r.source_doc == "holder.md"
            && r.source_block.is_empty()
            && r.source_text.contains("related")),
        "标量 note_ref 应进反链：{records:?}"
    );
    assert!(
        refs.iter().any(|r| r.source_text.contains("refs")),
        "note_refs 列表应进反链：{records:?}"
    );
    // 块级反链不受影响
    assert!(
        records
            .iter()
            .any(|r| r.kind == LinkKind::Doc && r.source_doc == "holder.md"),
        "{records:?}"
    );
}
