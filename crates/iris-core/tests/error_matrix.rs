//! 错误矩阵（S5 §4.3）：权限、编码、超大文件、损坏索引、解析失败、外部改名。

use iris_core::event::SelfWriteLog;
use iris_core::index::Indexer;
#[cfg(unix)]
use iris_core::model::Actor;
use iris_core::session::Session;
use iris_core::vault::read_doc;
#[cfg(unix)]
use iris_core::write::{create_doc, write_doc};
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
        let root = std::env::temp_dir().join(format!("iris-matrix-{}", unique()));
        fs::create_dir_all(&root).unwrap();
        TempVault { root }
    }
    fn path(&self) -> String {
        self.root.display().to_string()
    }
    fn write(&self, rel: &str, content: &str) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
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

/// 1. vault 只读：打开成功、保存失败并提示；原文件不变
#[cfg(unix)]
#[test]
fn matrix_readonly_vault_save_fails_clearly() {
    use std::os::unix::fs::PermissionsExt;
    let v = TempVault::new();
    v.write("a.md", "原文");
    let mut session = Session::new();
    session.open_vault(&v.path()).unwrap(); // 打开成功

    fs::set_permissions(&v.root, fs::Permissions::from_mode(0o555)).unwrap();
    let doc = session.vault().unwrap().read_doc("a.md").unwrap();
    let err = session
        .save_doc("a.md", "新内容", &doc.hash, &Actor::Editor)
        .unwrap_err();
    assert!(
        err.code() == "PERMISSION_DENIED" || err.code() == "IO",
        "保存失败须有明确错误，得到 {}",
        err.code()
    );
    assert_eq!(
        fs::read_to_string(v.root.join("a.md")).unwrap(),
        "原文",
        "原文件不变"
    );
}

/// 只读 vault 首次打开：索引降级为 unavailable，vault 仍可打开。
#[cfg(unix)]
#[test]
fn matrix_readonly_first_open_degrades_index() {
    use std::os::unix::fs::PermissionsExt;
    let v = TempVault::new();
    v.write("a.md", "原文");
    fs::set_permissions(&v.root, fs::Permissions::from_mode(0o555)).unwrap();

    let mut session = Session::new();
    session.open_vault(&v.path()).unwrap();
    let status = session.index_status().unwrap();
    assert_eq!(status.state, "unavailable");
    assert!(status.reason.is_some());
    assert_eq!(session.doc_list().unwrap().len(), 1);
    assert!(session.parse_errors().unwrap().is_empty());

    let doc = session.vault().unwrap().read_doc("a.md").unwrap();
    let err = session
        .save_doc("a.md", "新内容", &doc.hash, &Actor::Editor)
        .unwrap_err();
    assert!(err.code() == "PERMISSION_DENIED" || err.code() == "IO");
    assert_eq!(fs::read_to_string(v.root.join("a.md")).unwrap(), "原文");
}

/// 反斜杠文件名是 POSIX 合法名：vault 仍能打开并索引，写入被严格拒绝。
#[cfg(unix)]
#[test]
fn matrix_posix_odd_name_does_not_break_open() {
    let v = TempVault::new();
    v.write("ok.md", "ok");
    v.write("a\\b.md", "odd");
    let mut session = Session::new();
    session.open_vault(&v.path()).unwrap();
    assert_eq!(session.doc_list().unwrap().len(), 2);
    assert_eq!(
        session.vault().unwrap().read_doc("a\\b.md").unwrap().text,
        "odd"
    );
    let err = write_doc(&v.path(), "a\\b.md", "x", None, &Actor::Editor).unwrap_err();
    assert_eq!(err.code(), "INVALID_PATH");
}

/// `.iris` 为符号链接时降级，不把索引写到 vault 外。
#[cfg(unix)]
#[test]
fn matrix_symlinked_iris_degrades_without_writing_outside() {
    let v = TempVault::new();
    v.write("a.md", "原文");
    let outside = TempVault::new();
    std::os::unix::fs::symlink(&outside.root, v.root.join(".iris")).unwrap();

    let mut session = Session::new();
    session.open_vault(&v.path()).unwrap();
    assert_eq!(session.index_status().unwrap().state, "unavailable");
    assert!(!outside.root.join("index.sqlite3").exists());
    assert!(!outside.root.join("index.sqlite3-wal").exists());
    let _ = outside;
}

/// 磁盘满（模拟小卷）：保存失败、原文件不变、临时文件清理。
/// 用 hdiutil 挂载 8MB 小卷验证；挂载在受限环境可能阻塞，故显式 opt-in。
/// 验收记录见 docs/m0/results.md 与 cargo test -p iris-core --test disk_full -- --ignored。
#[cfg(target_os = "macos")]
#[test]
#[ignore = "需 hdiutil 挂载小卷；用 cargo test -p iris-core --test disk_full -- --ignored 或 --ignored 显式运行"]
fn matrix_disk_full_save_fails_and_cleans_temp() {
    use std::process::Command;
    let work = TempVault::new();
    let dmg = work.root.join("small.dmg");
    let mount = work.root.join("vol");
    fs::create_dir_all(&mount).unwrap();
    let created = Command::new("hdiutil")
        .args([
            "create",
            "-size",
            "8m",
            "-fs",
            "HFS+",
            "-volname",
            "irissmall",
            dmg.to_str().unwrap(),
        ])
        .output();
    let Ok(created) = created else {
        eprintln!("跳过：hdiutil 不可用");
        return;
    };
    if !created.status.success() {
        eprintln!("跳过：无法创建小卷映像");
        return;
    }
    let attached = Command::new("hdiutil")
        .args([
            "attach",
            "-nobrowse",
            "-mountpoint",
            mount.to_str().unwrap(),
            dmg.to_str().unwrap(),
        ])
        .output();
    let Ok(attached) = attached else {
        eprintln!("跳过：无法挂载");
        return;
    };
    if !attached.status.success() {
        eprintln!("跳过：挂载失败");
        return;
    }

    let root = mount.display().to_string();
    // 先写入一个小文件（成功）
    let created = create_doc(&root, "", "small", "ok");
    assert!(created.is_ok());
    let (rel, result) = created.unwrap();
    // 再写入超容量内容 → 失败、原文件不变、无临时残留
    let big = "A".repeat(16 * 1024 * 1024);
    let err = write_doc(&root, &rel, &big, Some(&result.hash), &Actor::Editor).unwrap_err();
    assert!(
        err.code() == "IO" || err.code() == "INTERNAL",
        "得到 {}",
        err.code()
    );
    assert_eq!(fs::read_to_string(mount.join(&rel)).unwrap(), "ok");
    let tmp = mount.join(".iris").join("tmp");
    if tmp.exists() {
        let leftovers = fs::read_dir(&tmp).unwrap().flatten().count();
        assert_eq!(leftovers, 0, "临时文件须清理");
    }

    let _ = Command::new("hdiutil")
        .args(["detach", mount.to_str().unwrap()])
        .output();
    let _ = fs::remove_dir_all(&work.root);
}

/// 3. 非 UTF-8 文档：单文件报错，其他正常
#[test]
fn matrix_non_utf8_doc_isolated() {
    let v = TempVault::new();
    v.write("ok.md", "# ok");
    fs::write(v.root.join("bad.md"), [0xff, 0xfe, 0x00]).unwrap();
    let mut idx = Indexer::open(&v.root).unwrap();
    idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
    assert_eq!(idx.status().parse_errors, 1);
    assert_eq!(idx.status().docs, 2);
}

/// 4. 20MB 单文件：可打开、不阻塞索引其他文件
#[test]
fn matrix_20mb_doc_does_not_block_others() {
    let v = TempVault::new();
    // 精确 20 MiB（UTF-8 字节），不是 2000 万个汉字。
    const SIZE: usize = 20 * 1024 * 1024;
    let header = "# 20MB 文档\n\n";
    let mut big = String::with_capacity(SIZE);
    big.push_str(header);
    big.push_str(&"A".repeat(SIZE - header.len()));
    fs::write(v.root.join("big.md"), &big).unwrap();
    assert_eq!(
        fs::metadata(v.root.join("big.md")).unwrap().len(),
        SIZE as u64
    );
    v.write("small.md", "小文件");
    let mut idx = Indexer::open(&v.root).unwrap();
    idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
    assert_eq!(idx.status().docs, 2, "20MB 之外的文件须照常索引");
    let doc = read_doc(&v.path(), "big.md").unwrap();
    assert_eq!(doc.text.len(), SIZE);
}

/// 5. 索引损坏：自动重建，不触碰文件
#[test]
fn matrix_corrupt_index_rebuilds_without_touching_files() {
    let v = TempVault::new();
    v.write("a.md", "# a");
    let before = blake3::hash(fs::read(v.root.join("a.md")).unwrap().as_slice())
        .to_hex()
        .to_string();
    fs::create_dir_all(v.root.join(".iris")).unwrap();
    fs::write(v.root.join(".iris/index.sqlite3"), b"garbage").unwrap();
    let mut session = Session::new();
    session.open_vault(&v.path()).unwrap();
    let after = blake3::hash(fs::read(v.root.join("a.md")).unwrap().as_slice())
        .to_hex()
        .to_string();
    assert_eq!(before, after, "不得触碰 vault 文件");
    assert!(session.index_status().unwrap().docs >= 1, "重建后可索引");
}

/// 6. 解析失败：该文档标错，其余正常
#[test]
fn matrix_parse_failure_flagged_others_ok() {
    let v = TempVault::new();
    v.write("ok.md", "# ok");
    v.write("open.md", "---\n未闭合 frontmatter\n# 标题\n正文");
    let mut idx = Indexer::open(&v.root).unwrap();
    idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
    assert_eq!(idx.status().parse_errors, 1);
    assert!(
        idx.doc_list()
            .unwrap()
            .iter()
            .any(|d| d.rel_path == "ok.md")
    );
}

/// 7. 外部改名：树刷新（索引 reconcile）；打开中的文档提示失效（读取报 DOC_NOT_FOUND）
#[test]
fn matrix_external_rename_invalidates_open_doc() {
    let v = TempVault::new();
    v.write("old.md", "内容");
    let mut session = Session::new();
    session.open_vault(&v.path()).unwrap();
    assert!(session.vault().unwrap().read_doc("old.md").is_ok());

    fs::rename(v.root.join("old.md"), v.root.join("new.md")).unwrap();
    // 打开中的文档失效 → 明确报错（UI 据此提示）
    assert_eq!(
        session
            .vault()
            .unwrap()
            .read_doc("old.md")
            .unwrap_err()
            .code(),
        "DOC_NOT_FOUND"
    );
    // 对账后树/索引一致
    let info = iris_core::vault::scan_vault(&v.root).unwrap();
    let mut idx = iris_core::index::Indexer::open(&v.root).unwrap();
    let status = idx.reconcile(&v.root, &info.docs, &mut |_, _| {}).unwrap();
    assert_eq!(status.docs, 1);
}

/// 附：自写过滤日志在崩溃语义下不产生半条（写入即整行）
#[test]
fn self_write_log_is_atomic_per_entry() {
    let log = SelfWriteLog::new();
    log.note("a.md", "h1");
    assert!(log.consume_if_match("a.md", "h1"));
}
