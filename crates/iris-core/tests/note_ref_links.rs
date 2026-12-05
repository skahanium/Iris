//! M3 S1 E2：frontmatter note_ref/note_refs 视为入链（spec §2.4 / v0.32）。
//!
//! - rename/move 改写 note_ref（标量）与 note_refs（列表逐项）；MoveOutgoing 不重定基。
//! - 反链（backlinks_for）包含属性来源（kind = note_ref，source_block 空串）。
//! - 出链（links_for_source）包含属性来源；目标缺失按悬空口径（spec §2.4）。
//! - 未声明为 note_ref 的键不改（与「未知类型不写」同口径）。

use std::fs;
use std::path::PathBuf;

use iris_core::resolver::{LinkKind, LinkStatus};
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

/// `refs` 列表部分命中：文献/target.md 与 文献/other.md 存在，文献/missing.md 缺失。
fn partial_vault(tag: &str) -> (PathBuf, Session) {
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
        "---\ntype: source\ntitle: 持有者\nrelated: 文献/target.md\nrefs: [\"文献/target.md\", \"文献/other.md\", \"文献/missing.md\"]\n---\n\n# 持有者\n\n正文引用 [目标](文献/target.md)。\n",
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

/// 出链侧出口（spec §2.4「值允许暂时缺失，缺失目标按悬空口径展示」）：
/// `links_for_source` 必须列出 frontmatter note_ref/note_refs 出链，目标存在为 Ok。
#[test]
fn links_for_source_lists_existing_note_ref_as_ok() {
    let (_root, session) = vault("outgoing-ok");
    let links = session.links_for_source("holder.md").unwrap();
    let refs: Vec<_> = links
        .iter()
        .filter(|l| l.kind == LinkKind::NoteRef)
        .collect();
    assert_eq!(refs.len(), 3, "标量 1 条 + 列表 2 条：{links:?}");
    assert!(
        refs.iter()
            .all(|l| l.status == LinkStatus::Ok && l.source_block.is_empty()),
        "目标存在应为 Ok 且无块坐标：{refs:?}"
    );
    assert!(
        refs.iter()
            .any(|l| l.target_doc.as_deref() == Some("文献/other.md")),
        "note_refs 列表逐项应各自出链：{refs:?}"
    );
    // 正文链接行为不变：块地址非空、仍为 Doc
    let body: Vec<_> = links.iter().filter(|l| l.kind == LinkKind::Doc).collect();
    assert_eq!(body.len(), 1, "{links:?}");
    assert!(!body[0].source_block.is_empty(), "{body:?}");
    assert_eq!(body[0].status, LinkStatus::Ok);
}

/// 悬空 note_ref 在来源侧可见且标 Dangling（此前内核任何查询都看不到）。
#[test]
fn links_for_source_marks_dangling_note_ref() {
    let (_root, session) = partial_vault("outgoing-dangling");
    let links = session.links_for_source("holder.md").unwrap();
    let dangling: Vec<_> = links
        .iter()
        .filter(|l| l.kind == LinkKind::NoteRef && l.status == LinkStatus::Dangling)
        .collect();
    assert_eq!(dangling.len(), 1, "只有 文献/missing.md 悬空：{links:?}");
    assert_eq!(dangling[0].target_doc.as_deref(), Some("文献/missing.md"));
    assert_eq!(dangling[0].source_doc, "holder.md");
    assert!(dangling[0].source_block.is_empty());
    assert!(dangling[0].source_text.contains("refs"));
}

/// `note_refs` 列表部分命中：命中项 Ok、缺失项 Dangling，两者在同一来源文档共存。
#[test]
fn note_refs_list_partial_hit_splits_ok_and_dangling() {
    let (_root, session) = partial_vault("partial");
    let links = session.links_for_source("holder.md").unwrap();
    let by_target = |target: &str| {
        links
            .iter()
            .find(|l| l.kind == LinkKind::NoteRef && l.target_doc.as_deref() == Some(target))
            .unwrap_or_else(|| panic!("缺 {target} 的 note_ref 出链：{links:?}"))
            .status
    };
    assert_eq!(by_target("文献/target.md"), LinkStatus::Ok);
    assert_eq!(by_target("文献/other.md"), LinkStatus::Ok);
    assert_eq!(by_target("文献/missing.md"), LinkStatus::Dangling);

    // 命中项仍计入目标侧反链
    let backlinks = session.backlinks_for("文献/other.md", None).unwrap();
    assert!(
        backlinks
            .iter()
            .any(|r| r.kind == LinkKind::NoteRef && r.source_doc == "holder.md"),
        "note_refs 命中项应进反链：{backlinks:?}"
    );
}

/// 反链按目标键查询：悬空 note_ref 不会出现在**来源文档**的反链里（刻意）。
///
/// `backlinks_for` 是目标侧查询，悬空目标没有可打开的面板；它的出口是来源侧
/// `links_for_source`（status = Dangling）。按目标路径查询时与正文链接同口径：
/// 返回记录并标 Dangling，不伪造 Ok。
#[test]
fn backlinks_for_never_exposes_dangling_note_ref_from_source_side() {
    let (_root, session) = partial_vault("backlinks-dangling");
    let from_source = session.backlinks_for("holder.md", None).unwrap();
    assert!(
        from_source
            .iter()
            .all(|r| r.kind != LinkKind::NoteRef || r.status == LinkStatus::Ok),
        "来源文档的反链不得带出悬空 note_ref：{from_source:?}"
    );
    assert!(
        !from_source
            .iter()
            .any(|r| r.target_doc.as_deref() == Some("文献/missing.md")),
        "悬空目标无从出现在来源侧反链：{from_source:?}"
    );

    let on_missing = session.backlinks_for("文献/missing.md", None).unwrap();
    let record = on_missing
        .iter()
        .find(|r| r.kind == LinkKind::NoteRef)
        .unwrap_or_else(|| panic!("目标侧应能查到来源：{on_missing:?}"));
    assert_eq!(record.source_doc, "holder.md");
    assert_eq!(
        record.status,
        LinkStatus::Dangling,
        "悬空目标不得标 Ok：{record:?}"
    );
}

/// note_ref 状态翻转必须发 `links.changed`（目标创建后来源侧出链从悬空转 ok）。
#[test]
fn note_ref_target_creation_emits_links_changed() {
    let root = temp_dir("links-changed");
    fs::write(
        root.join("iris.yaml"),
        "dialect: 1\ntypes:\n  source:\n    properties:\n      title: text\n      related: note_ref\n",
    )
    .unwrap();
    fs::write(
        root.join("holder.md"),
        "---\ntype: source\ntitle: 持有者\nrelated: 文献/late.md\n---\n\n# 持有者\n",
    )
    .unwrap();
    let mut session = Session::new();
    let events: std::sync::Arc<std::sync::Mutex<Vec<iris_core::event::KernelEvent>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = events.clone();
    session.attach_sink(std::sync::Arc::new(
        move |e: iris_core::event::KernelEvent| {
            sink.lock().unwrap().push(e);
        },
    ));
    session.open_vault(&root.to_string_lossy()).unwrap();
    // 目标尚不存在：出链悬空
    let out = session.links_for_source("holder.md").unwrap();
    assert!(
        out.iter()
            .any(|l| l.kind == LinkKind::NoteRef && l.status == LinkStatus::Dangling),
        "{out:?}"
    );
    events.lock().unwrap().clear();
    // 目标创建 → 来源文档必须收到 links.changed（note_ref 不在 links 表，需显式通知）
    session
        .create_doc("文献", "late.md", "# 迟到\n\n正文。\n")
        .unwrap();
    let got = events.lock().unwrap().clone();
    assert!(
        got.iter().any(|e| matches!(
            e,
            iris_core::event::KernelEvent::LinksChanged { rel_path } if rel_path == "holder.md"
        )),
        "目标创建后 holder.md 应收到 links.changed：{got:?}"
    );
    let out = session.links_for_source("holder.md").unwrap();
    assert!(
        out.iter()
            .any(|l| l.kind == LinkKind::NoteRef && l.status == LinkStatus::Ok),
        "{out:?}"
    );
}
