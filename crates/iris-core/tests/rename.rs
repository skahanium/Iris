//! M1b S5 E2：rename/move、改链、部分失败与索引一致性（真实文件 + 索引）。

use std::fs;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use iris_core::error::CoreError;
use iris_core::resolver::LinkStatus;
use iris_core::session::Session;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s5-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

const ALPHA: &str = "# Alpha\n\n同目录见 [Beta](beta.md)。\n\n跨目录见 [Gamma](notes/gamma.md)。\n\n块引用 [Beta 块](beta.md#^b1b1b)。\n\n自引用 [本块](#^a1a1a) 保持不动。 ^a1a1a\n\n特殊名 [W](notes/we%23ird%25name.md)。\n\n重音名 [Café](café.md)。\n\n图片 ![图](assets/fig.png)。\n\n[Beta 嵌入](beta.md){.embed}\n";
const BETA: &str = "# Beta\n\n被引用的段落。 ^b1b1b\n\n回指 [Alpha](alpha.md)。\n";
const GAMMA: &str = "# Gamma\n\n回指 [Alpha](../alpha.md)。\n\n引用 [Beta](../beta.md)。\n\n图片 ![图](assets/g.png)。\n";

fn vault(tag: &str) -> (PathBuf, Session) {
    let root = temp_dir(tag);
    fs::write(root.join("alpha.md"), ALPHA).unwrap();
    fs::write(root.join("beta.md"), BETA).unwrap();
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("notes/gamma.md"), GAMMA).unwrap();
    fs::write(
        root.join("notes/we#ird%name.md"),
        "# 特殊文件名\n\n正文。\n",
    )
    .unwrap();
    // fixture 的 café 冻结为 NFD，测试运行时显式落盘。
    fs::write(root.join("cafe\u{0301}.md"), "# Café NFD\n\n正文一段。\n").unwrap();
    let mut session = Session::new();
    session.open_vault(&root.to_string_lossy()).unwrap();
    (root, session)
}

fn text(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join(rel)).unwrap()
}

fn assert_all_links_ok(session: &Session, docs: &[&str]) {
    for doc in docs {
        for link in session.links_for_source(doc).unwrap() {
            assert_eq!(link.status, LinkStatus::Ok, "{doc} 仍有悬空链接：{link:?}");
        }
    }
}

#[test]
fn rename_rewrites_incoming_links_and_preserves_link_semantics() {
    let (root, session) = vault("rename");
    let result = session.rename_doc("beta.md", "beta2.md").unwrap();
    assert_eq!(result.path, "beta2.md");
    assert!(!result.partial, "{result:?}");
    assert!(result.rewritten.contains(&"alpha.md".to_string()));
    assert!(result.rewritten.contains(&"notes/gamma.md".to_string()));
    assert!(!root.join("beta.md").exists());
    assert!(root.join("beta2.md").exists());

    let alpha = text(&root, "alpha.md");
    assert!(alpha.contains("[Beta](beta2.md)"), "{alpha}");
    assert!(alpha.contains("[Beta 块](beta2.md#^b1b1b)"), "{alpha}");
    assert!(alpha.contains("[Beta 嵌入](beta2.md){.embed}"), "{alpha}");
    assert!(
        alpha.contains("[本块](#^a1a1a)"),
        "同文档 #^id 不动：{alpha}"
    );
    assert!(alpha.contains("[Café](café.md)"), "无关链接不动：{alpha}");
    assert!(alpha.contains("[Gamma](notes/gamma.md)"), "{alpha}");
    // 被改名文档的出链不因 rename 重定基。
    let beta = text(&root, "beta2.md");
    assert!(beta.contains("[Alpha](alpha.md)"), "{beta}");
    let gamma = text(&root, "notes/gamma.md");
    assert!(gamma.contains("[Beta](../beta2.md)"), "{gamma}");

    assert_all_links_ok(&session, &["alpha.md", "notes/gamma.md", "beta2.md"]);
    assert!(!session.backlinks_for("beta2.md", None).unwrap().is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn move_rebases_outgoing_assets_and_rewrites_incoming_links() {
    let (root, session) = vault("move");
    let result = session.move_doc("notes/gamma.md", "").unwrap();
    assert_eq!(result.path, "gamma.md");
    assert!(!result.partial, "{result:?}");
    assert!(root.join("gamma.md").exists());
    assert!(!root.join("notes/gamma.md").exists());

    let alpha = text(&root, "alpha.md");
    assert!(alpha.contains("[Gamma](gamma.md)"), "{alpha}");
    let gamma = text(&root, "gamma.md");
    assert!(gamma.contains("[Alpha](alpha.md)"), "{gamma}");
    assert!(gamma.contains("[Beta](beta.md)"), "{gamma}");
    assert!(
        gamma.contains("![图](notes/assets/g.png)"),
        "图片出链必须重定基：{gamma}"
    );
    assert_all_links_ok(&session, &["alpha.md", "gamma.md"]);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn twenty_consecutive_renames_keep_links_alive() {
    let (root, session) = vault("repeat");
    let mut current = "beta.md".to_string();
    for i in 1..=20 {
        let next = format!("beta-{i}.md");
        let result = session.rename_doc(&current, &next).unwrap();
        assert!(!result.partial, "第 {i} 次改名部分失败：{result:?}");
        assert_eq!(result.path, next);
        current = next;
        let alpha = text(&root, "alpha.md");
        assert!(
            alpha.contains(&format!("[Beta]({current})")),
            "第 {i} 次改名后 alpha 仍指向旧名：{alpha}"
        );
        assert_all_links_ok(&session, &["alpha.md", "notes/gamma.md", current.as_str()]);
    }
    let docs = session.doc_list().unwrap();
    let count = docs
        .iter()
        .filter(|d| d.rel_path.starts_with("beta"))
        .count();
    assert_eq!(count, 1, "连续改名不得残留旧文件：{docs:?}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn case_only_and_nfc_only_renames_are_allowed_without_duplicates() {
    let (root, session) = vault("case");
    let result = session.rename_doc("beta.md", "BETA.md").unwrap();
    assert_eq!(result.path, "BETA.md");
    let entries: Vec<String> = fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.to_lowercase() == "beta.md")
        .collect();
    assert_eq!(entries.len(), 1, "大小写-only 不得产生双文件：{entries:?}");

    // 与现有 BETA.md 仅大小写不同 → 拒绝。
    let err = session.rename_doc("alpha.md", "BETA.md").unwrap_err();
    assert_eq!(err.code(), "DOC_EXISTS");

    // NFD → NFC 归一化-only 改名：同一文件，不产生双文件。
    let nfd = "cafe\u{0301}.md";
    let result = session.rename_doc(nfd, "café.md").unwrap();
    assert_eq!(result.path, "café.md");
    let paths: Vec<String> = session
        .doc_list()
        .unwrap()
        .into_iter()
        .map(|d| d.rel_path)
        .filter(|p| p.to_lowercase().contains("caf"))
        .collect();
    assert_eq!(paths.len(), 1, "NFC-only 不得产生双文件：{paths:?}");
    // 与现有 NFD 文件 NFC 身份相同 → 拒绝。
    let root2 = temp_dir("nfc-collision");
    fs::write(root2.join("a.md"), "# A\n").unwrap();
    fs::create_dir_all(root2.join("notes")).unwrap();
    fs::write(root2.join("notes/cafe\u{0301}.md"), "# C\n").unwrap();
    fs::write(root2.join("notes/x.md"), "# X\n").unwrap();
    let mut s2 = Session::new();
    s2.open_vault(&root2.to_string_lossy()).unwrap();
    let err = s2.rename_doc("notes/x.md", "café.md").unwrap_err();
    assert_eq!(err.code(), "DOC_EXISTS");
    let _ = fs::remove_dir_all(root);
    let _ = fs::remove_dir_all(root2);
}

#[test]
fn weird_names_roundtrip_with_percent_encoding() {
    let (root, session) = vault("weird");
    let result = session
        .rename_doc("notes/we#ird%name.md", "plain.md")
        .unwrap();
    assert_eq!(result.path, "notes/plain.md");
    assert!(text(&root, "alpha.md").contains("[W](notes/plain.md)"));

    let result = session.rename_doc("beta.md", "be#ta%.md").unwrap();
    assert_eq!(result.path, "be#ta%.md");
    let alpha = text(&root, "alpha.md");
    assert!(alpha.contains("[Beta](be%23ta%25.md)"), "{alpha}");
    assert!(alpha.contains("[Beta 块](be%23ta%25.md#^b1b1b)"), "{alpha}");
    assert_all_links_ok(&session, &["alpha.md", "notes/gamma.md", "be#ta%.md"]);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn invalid_names_paths_and_missing_sources_are_rejected() {
    let (root, session) = vault("errors");
    assert_eq!(
        session.rename_doc("alpha.md", "x.txt").unwrap_err().code(),
        "INVALID_NAME"
    );
    assert_eq!(
        session
            .rename_doc("alpha.md", "sub/x.md")
            .unwrap_err()
            .code(),
        "INVALID_NAME"
    );
    assert_eq!(
        session
            .move_doc("alpha.md", "../outside")
            .unwrap_err()
            .code(),
        "INVALID_PATH"
    );
    assert_eq!(
        session.rename_doc("missing.md", "x.md").unwrap_err().code(),
        "DOC_NOT_FOUND"
    );
    let _ = fs::remove_dir_all(root);
}

#[cfg(unix)]
#[test]
fn partial_rewrite_reports_failed_docs_and_retry_converges() {
    use std::os::unix::fs::PermissionsExt;

    let (root, first) = vault("partial");
    drop(first);
    let ro = root.join("ro");
    fs::create_dir_all(&ro).unwrap();
    fs::write(ro.join("citing.md"), "# 引用\n\n见 [Beta](../beta.md)。\n").unwrap();
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
    // 重新打开让索引收录新文件（只读目录不影响读取）。
    let mut session = Session::new();
    session.open_vault(&root.to_string_lossy()).unwrap();

    let result = session.rename_doc("beta.md", "beta2.md").unwrap();
    assert!(result.partial, "{result:?}");
    assert!(
        result.failed.contains(&"ro/citing.md".to_string()),
        "{result:?}"
    );
    assert!(
        result.rewritten.contains(&"alpha.md".to_string()),
        "{result:?}"
    );
    // 失败文件保持旧字节，且索引已转悬空。
    assert!(text(&root, "ro/citing.md").contains("[Beta](../beta.md)"));
    assert_eq!(
        session.links_for_source("ro/citing.md").unwrap()[0].status,
        LinkStatus::Dangling
    );

    fs::set_permissions(&ro, fs::Permissions::from_mode(0o755)).unwrap();
    let retry = session.rewrite_links("beta.md", "beta2.md").unwrap();
    assert_eq!(retry.failed, Vec::<String>::new());
    assert_eq!(retry.rewritten, vec!["ro/citing.md".to_string()]);
    assert!(text(&root, "ro/citing.md").contains("[Beta](../beta2.md)"));
    assert_all_links_ok(&session, &["ro/citing.md"]);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn links_rewrite_partial_returns_structured_error() {
    let (root, first) = vault("rewrite-partial");
    drop(first);
    // beta 仍在，直接调用 links.rewrite 制造一次部分失败。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ro = root.join("ro");
        fs::create_dir_all(&ro).unwrap();
        fs::write(ro.join("cite.md"), "见 [Beta](../beta.md)。\n").unwrap();
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
        let mut session = Session::new();
        session.open_vault(&root.to_string_lossy()).unwrap();
        let err = session.rewrite_links("beta.md", "beta2.md").unwrap_err();
        assert_eq!(err.code(), "PARTIAL_REWRITE");
        match err {
            CoreError::PartialRewrite { rewritten, failed } => {
                assert!(rewritten.contains(&"alpha.md".to_string()), "{rewritten:?}");
                assert_eq!(failed, vec!["ro/cite.md".to_string()]);
            }
            other => panic!("期望 PartialRewrite，实际 {other:?}"),
        }
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o755)).unwrap();
        let retry = session.rewrite_links("beta.md", "beta2.md").unwrap();
        assert!(retry.failed.is_empty());
        assert!(text(&root, "ro/cite.md").contains("[Beta](../beta2.md)"));
    }
    let _ = fs::remove_dir_all(root);
}

/// v0.12.10 / A68：CRLF 入链被 rename 改写后，索引 size/hash 必须与磁盘一致，
/// 重开/verify 不重索引（覆盖 `relocate_doc` 的 after_write 实际落盘字节路径）。
#[test]
fn crlf_inlink_rewrite_keeps_index_in_sync() {
    let root = temp_dir("crlf-rename");
    fs::write(root.join("a.md"), "见 [B](b.md)。\r\n").unwrap();
    fs::write(root.join("b.md"), "# B\r\n").unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let result = session.rename_doc("b.md", "b2.md").unwrap();
    assert!(!result.partial, "{result:?}");
    assert!(result.rewritten.contains(&"a.md".to_string()));
    let raw = fs::read(root.join("a.md")).unwrap();
    assert!(raw.windows(2).any(|w| w == b"\r\n"), "改链写回应保留 CRLF");
    let text = String::from_utf8(raw).unwrap();
    assert!(text.contains("[B](b2.md)"), "{text}");
    let verified = session.verify_index().unwrap();
    assert_eq!(
        verified.verified_docs, 2,
        "CRLF 改链后索引 size 应与磁盘一致"
    );
    assert!(!verified.verify_partial);
    let _ = fs::remove_dir_all(root);
}
