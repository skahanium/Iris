//! 路径规范全项测试（S5 §4.2 / spec §2.9）。
//! 契约：spec §2.9 跨平台路径与文件名规范。

#[cfg(unix)]
use iris_core::model::Actor;
use iris_core::path::{normalize_nfc, resolve_rel, validate_rel_path};
#[cfg(unix)]
use iris_core::vault::scan_vault;
use iris_core::vault::{DocMeta, ScanWarningKind, detect_conflicts};
use iris_core::write::create_doc;
#[cfg(unix)]
use iris_core::write::write_doc;
use std::fs;
use std::path::PathBuf;

fn unique() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!(
        "{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    )
}

struct TempVault {
    root: PathBuf,
}

impl TempVault {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("iris-paths-{}", unique()));
        fs::create_dir_all(&root).unwrap();
        TempVault { root }
    }
    fn path(&self) -> String {
        self.root.display().to_string()
    }
}

impl Drop for TempVault {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.root, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn meta(rel: &str) -> DocMeta {
    DocMeta {
        rel_path: rel.to_string(),
        title: String::new(),
        size: 0,
        mtime_ms: 0,
    }
}

/// 1. NFC / NFD 同名 → 扫描报警（duplicate_nfc），创建拒绝
#[test]
fn item1_nfc_nfd_conflict_warned_and_create_rejected() {
    let nfd = "cafe\u{301}.md";
    let nfc = "caf\u{e9}.md";
    let warnings = detect_conflicts(&[meta(nfd), meta(nfc)]);
    assert_eq!(warnings.len(), 2);
    assert!(
        warnings
            .iter()
            .all(|w| w.kind == ScanWarningKind::DuplicateNfc)
    );

    // NFD 文件已存在时，创建 NFC 名 → DOC_EXISTS（NFC 归一后同名）
    let v = TempVault::new();
    fs::write(v.root.join(nfd), b"x").unwrap();
    let err = create_doc(&v.path(), "", "cafe\u{301}", "").unwrap_err();
    assert_eq!(err.code(), "DOC_EXISTS");
}

/// 2. 仅大小写不同 → 报警；创建拒绝
#[test]
fn item2_case_conflict_warned_and_create_rejected() {
    let warnings = detect_conflicts(&[meta("Note.md"), meta("note.md")]);
    assert_eq!(warnings.len(), 2);
    assert!(
        warnings
            .iter()
            .all(|w| w.kind == ScanWarningKind::CaseConflict)
    );

    let v = TempVault::new();
    create_doc(&v.path(), "", "Note", "").unwrap();
    assert_eq!(
        create_doc(&v.path(), "", "note", "").unwrap_err().code(),
        "DOC_EXISTS"
    );
}

/// 3. Windows 保留名 → 创建拒绝
#[test]
fn item3_reserved_names_rejected() {
    let v = TempVault::new();
    for name in [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM9", "LPT1", "LPT9", "con.md", "nul.md",
    ] {
        assert_eq!(
            create_doc(&v.path(), "", name, "").unwrap_err().code(),
            "INVALID_NAME",
            "{name} 应拒绝"
        );
    }
}

/// 4. 非法字符 `<>:"/\|?*` → 创建拒绝
#[test]
fn item4_illegal_chars_rejected() {
    let v = TempVault::new();
    for name in [
        "a<b", "a>b", "a:b", "a\"b", "a|b", "a?b", "a*b", "a\\b", "a/b",
    ] {
        assert_eq!(
            create_doc(&v.path(), "", name, "").unwrap_err().code(),
            "INVALID_NAME",
            "{name} 应拒绝"
        );
    }
}

/// 5. `..` 逃逸、绝对路径、符号链接越界 → 读取/写入拒绝
#[test]
fn item5_escape_and_symlink_refused() {
    let v = TempVault::new();
    assert!(validate_rel_path("../x.md").is_err());
    assert!(validate_rel_path("/etc/passwd").is_err());
    assert!(resolve_rel(&v.path(), "../../etc/passwd").is_err());
    assert_eq!(read_doc_err(&v.path(), "../x.md"), "INVALID_PATH");

    // 符号链接越界：读写均拒
    let outside = TempVault::new();
    fs::write(outside.root.join("secret.md"), b"s").unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.root.join("secret.md"), v.root.join("link.md")).unwrap();
        assert_eq!(read_doc_err(&v.path(), "link.md"), "INVALID_PATH");
        let err = write_doc(&v.path(), "link.md", "x", None, &Actor::Editor).unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
    }
}

fn read_doc_err(root: &str, rel: &str) -> String {
    iris_core::vault::read_doc(root, rel)
        .unwrap_err()
        .code()
        .to_string()
}

/// 6. 链接写入 NFC、解析 NFC（M1 前备好）
#[test]
fn item6_link_paths_normalize_nfc_both_ways() {
    let nfd = "docs/cafe\u{301}.md";
    let nfc = "docs/caf\u{e9}.md";
    assert_eq!(normalize_nfc(nfd), normalize_nfc(nfc));
    assert_eq!(normalize_nfc(nfc), nfc);
    // 写入侧归一：同一条链接的两种形态归一后相等 → 解析可互相命中
    assert_eq!(
        normalize_nfc("[x](docs/cafe\u{301}.md)"),
        normalize_nfc("[x](docs/caf\u{e9}.md)")
    );
}

/// 7. 非 UTF-8 文件名 → 跳过并警告，不崩溃
#[cfg(unix)]
#[test]
fn item7_non_utf8_filename_skipped_with_warning() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let v = TempVault::new();
    fs::write(v.root.join("ok.md"), b"ok").unwrap();
    if fs::write(v.root.join(OsStr::from_bytes(b"bad\xff.md")), b"x").is_err() {
        // macOS APFS 强制 UTF-8 文件名；显式 SKIP，不在严格 fixture 模式下伪装通过。
        assert!(
            std::env::var("IRIS_FIXTURE_STRICT").is_err(),
            "文件系统拒绝非 UTF-8 文件名，严格 fixture 模式应失败"
        );
        eprintln!("SKIP：文件系统拒绝非 UTF-8 文件名（APFS）");
        let info = scan_vault(&v.root).unwrap();
        assert_eq!(info.docs.len(), 1);
        return;
    }
    let info = scan_vault(&v.root).unwrap();
    assert_eq!(info.docs.len(), 1);
    assert!(
        info.warnings
            .iter()
            .any(|w| w.kind == ScanWarningKind::NonUtf8Path)
    );
}

/// 8a. 非法名（保留名 / 非法字符）→ 扫描报告 invalid_name。
/// 夹具要在磁盘上真的造出非法名，Windows 的 OS 直接拒绝（InvalidFilename），故只在 Unix 上跑。
#[cfg(unix)]
#[test]
fn item8_invalid_name_reported() {
    let v = TempVault::new();
    fs::write(v.root.join("a<b>.md"), b"x").unwrap();
    fs::write(v.root.join("CON.md"), b"x").unwrap();
    let info = scan_vault(&v.root).unwrap();
    let invalid: Vec<_> = info
        .warnings
        .iter()
        .filter(|w| w.kind == ScanWarningKind::InvalidName)
        .collect();
    assert_eq!(invalid.len(), 2, "扫描须报告非法名");
}

/// 8b. 新建拒绝非法名（纯命令层校验，不落盘，平台无关）。
#[test]
fn item8_create_rejected_for_invalid_name() {
    let v = TempVault::new();
    assert_eq!(
        create_doc(&v.path(), "", "x>y", "").unwrap_err().code(),
        "INVALID_NAME"
    );
}
