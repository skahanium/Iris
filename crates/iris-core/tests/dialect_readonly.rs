//! M3 S1 E2：dialect 只读模式（spec §2.7）。
//!
//! `dialect >` 应用支持 → 只读打开 + 告警，全部 vault 写命令返回 READ_ONLY
//! （`.iris` 本地状态与索引不受限）；`dialect <` 支持 → 提示迁移、不自动改写。

use std::fs;
use std::path::PathBuf;

use iris_core::error::CoreError;
use iris_core::session::{SUPPORTED_DIALECT, Session};

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s1-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn vault_with_dialect(
    tag: &str,
    iris_yaml: Option<&str>,
) -> (PathBuf, Session, iris_core::vault::VaultInfo) {
    let root = temp_dir(tag);
    fs::write(root.join("note.md"), "# 笔记\n\n正文。\n").unwrap();
    if let Some(y) = iris_yaml {
        fs::write(root.join("iris.yaml"), y).unwrap();
    }
    let mut session = Session::new();
    let info = session.open_vault(&root.to_string_lossy()).unwrap();
    (root, session, info)
}

#[test]
fn higher_dialect_opens_read_only_and_rejects_writes() {
    let (root, session, info) = vault_with_dialect(
        "high",
        Some("dialect: 2\ntypes:\n  note:\n    properties:\n      title: text\n"),
    );
    assert!(
        info.warnings
            .iter()
            .any(|w| w.kind == iris_core::vault::ScanWarningKind::Dialect
                && w.path == "iris.yaml"
                && w.message.contains("只读")),
        "高 dialect 必须带只读告警：{:?}",
        info.warnings
    );

    // vault 写命令显式拒绝
    let err = session
        .save_doc(
            "note.md",
            "# 笔记\n\n改写。\n",
            "hash",
            &iris_core::model::Actor::User,
        )
        .unwrap_err();
    assert_eq!(err.code(), "READ_ONLY");
    let err = session.create_doc("", "new.md", "x").unwrap_err();
    assert_eq!(err.code(), "READ_ONLY");
    let err = session.rename_doc("note.md", "renamed.md").unwrap_err();
    assert_eq!(err.code(), "READ_ONLY");
    let err = session.freeze_block("note.md", "#1/¶1").unwrap_err();
    assert_eq!(err.code(), "READ_ONLY");

    // 文件零写入
    assert_eq!(
        fs::read_to_string(root.join("note.md")).unwrap(),
        "# 笔记\n\n正文。\n"
    );
}

#[test]
fn lower_dialect_warns_migration_but_stays_writable() {
    let (root, session, info) = vault_with_dialect("low", Some("dialect: 0\n"));
    assert!(
        info.warnings
            .iter()
            .any(|w| w.kind == iris_core::vault::ScanWarningKind::Dialect
                && w.message.contains("迁移")),
        "低 dialect 必须提示迁移：{:?}",
        info.warnings
    );
    let result = session
        .create_doc("", "w.md", "# 可写\n")
        .expect("低 dialect 不得只读");
    assert!(result.1.hash.len() > 10);
    assert!(root.join("w.md").exists());
}

#[test]
fn no_dialect_key_is_fully_writable() {
    let (_root, session, info) = vault_with_dialect(
        "none",
        Some("types:\n  note:\n    properties:\n      title: text\n"),
    );
    assert!(
        !info
            .warnings
            .iter()
            .any(|w| w.kind == iris_core::vault::ScanWarningKind::Dialect),
        "无 dialect 键不告警：{:?}",
        info.warnings
    );
    session.create_doc("", "w.md", "# 可写\n").unwrap();
}

#[test]
fn supported_dialect_constant_is_1() {
    assert_eq!(SUPPORTED_DIALECT, 1, "spec §2.7：当前 dialect 1");
    let e = CoreError::ReadOnly("x".into());
    assert_eq!(e.code(), "READ_ONLY");
}

/// fail-closed：`dialect` 键存在但无法解析为整数 → 按未知方言只读 + 告警。
#[test]
fn unparsable_dialect_fails_closed_to_read_only() {
    for (tag, yaml) in [
        ("quoted", "dialect: \"2\"\n"),
        ("garbage", "dialect: 2x\n"),
        ("float", "dialect: 1.5\n"),
    ] {
        let (root, session, info) = vault_with_dialect(tag, Some(yaml));
        assert!(
            info.warnings
                .iter()
                .any(|w| w.kind == iris_core::vault::ScanWarningKind::Dialect
                    && w.message.contains("无法解析")),
            "{tag}: 不可解析 dialect 必须告警：{:?}",
            info.warnings
        );
        let err = session.create_doc("", "new.md", "x").unwrap_err();
        assert_eq!(err.code(), "READ_ONLY", "{tag} 必须只读");
        assert!(!root.join("new.md").exists(), "{tag} 不得写入");
    }
}

/// 坏 YAML 里带 `dialect` 键同样 fail-closed（解析在到达 dialect 行前中止）。
#[test]
fn malformed_registry_with_dialect_key_is_read_only() {
    // 第 3 行是顶层缩进行 → 解析报错中止；dialect 键在其后，仍须 fail-closed
    let (root, session, info) = vault_with_dialect(
        "malformed",
        Some("types:\n  note:\n    properties:\n      title: text\n bad_indent: x\ndialect: 2\n"),
    );
    assert!(
        info.warnings
            .iter()
            .any(|w| w.kind == iris_core::vault::ScanWarningKind::Dialect),
        "{:?}",
        info.warnings
    );
    let err = session.create_doc("", "new.md", "x").unwrap_err();
    assert_eq!(err.code(), "READ_ONLY");
    assert!(!root.join("new.md").exists());
}

/// 反例：注册表坏但**没有** dialect 键 → 不触发 fail-closed（不得因类型区损坏而锁库）。
#[test]
fn malformed_registry_without_dialect_key_stays_writable() {
    let (root, session, info) = vault_with_dialect(
        "malformed-nodialect",
        Some("types:\n  note:\n    properties:\n      title: text\n bad_indent: x\n"),
    );
    assert!(
        !info
            .warnings
            .iter()
            .any(|w| w.kind == iris_core::vault::ScanWarningKind::Dialect),
        "无 dialect 键不得触发方言只读：{:?}",
        info.warnings
    );
    session.create_doc("", "w.md", "# 可写\n").unwrap();
    assert!(root.join("w.md").exists());
}
