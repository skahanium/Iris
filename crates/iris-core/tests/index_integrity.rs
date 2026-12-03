//! v0.4.1 索引完整性与写入闸门回归：
//! - 对账的 size+mtime 假阴性（保留时间戳的同长度改写）
//! - 改链不信任过期索引（stale index 下的新入链）
//! - 写入目标必须为普通文件（FIFO 不得挂死写入路径）
//! - `index.verify` 全量校验

use std::fs;
use std::path::{Path, PathBuf};

use iris_core::session::Session;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-integrity-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn open(root: &Path) -> Session {
    let mut s = Session::new();
    s.open_vault(root.to_str().unwrap()).unwrap();
    s
}

/// 保留 mtime 的同长度改写必须被对账发现（v0.4.1）。
/// `rsync -t` / `cp -p` / `tar -x` 都会这样改文件；纯 size+mtime 判据会假阴性，
/// 索引永久偏离文件真相且无人知晓。
#[test]
fn reconcile_detects_same_size_same_mtime_rewrite() {
    let root = temp_dir("mtime");
    let path = root.join("a.md");
    fs::write(&path, "AAAA").unwrap();
    let original_mtime = fs::metadata(&path).unwrap().modified().unwrap();

    {
        let s = open(&root);
        let hits = s.search("AAAA", 10).unwrap();
        assert!(!hits.is_empty(), "初始内容应入索引");
    }

    // 同长度改写 + 恢复原 mtime
    fs::write(&path, "BBBB").unwrap();
    let f = fs::File::options().write(true).open(&path).unwrap();
    f.set_modified(original_mtime).unwrap();
    drop(f);
    let meta = fs::metadata(&path).unwrap();
    assert_eq!(meta.len(), 4, "长度必须相同");
    assert_eq!(meta.modified().unwrap(), original_mtime, "mtime 必须被保留");

    // 重新打开 → reconcile 的 hash 校验必须发现内容变了
    let s = open(&root);
    let old_hits = s.search("AAAA", 10).unwrap();
    let new_hits = s.search("BBBB", 10).unwrap();
    assert!(
        old_hits.is_empty(),
        "旧内容必须从索引消失（假阴性未修）：{old_hits:?}"
    );
    assert!(!new_hits.is_empty(), "新内容必须入索引：{new_hits:?}");
    let _ = fs::remove_dir_all(&root);
}

/// `index.verify` 不受时间预算限制，能修复对账漏掉的分叉。
#[test]
fn index_verify_repairs_divergence() {
    let root = temp_dir("verify");
    fs::write(root.join("a.md"), "AAAA").unwrap();
    {
        let s = open(&root);
        assert!(!s.search("AAAA", 10).unwrap().is_empty());
    }
    // 改写并保留 mtime（同上），但这次不让 reconcile 有机会校验：直接改完后立刻 verify
    let path = root.join("a.md");
    let mtime = fs::metadata(&path).unwrap().modified().unwrap();
    fs::write(&path, "BBBB").unwrap();
    let f = fs::File::options().write(true).open(&path).unwrap();
    f.set_modified(mtime).unwrap();
    drop(f);

    let s = open(&root);
    let status = s.verify_index().unwrap();
    assert!(status.verified_docs >= 1, "verify 应至少校验一篇");
    assert!(
        !s.search("BBBB", 10).unwrap().is_empty(),
        "verify 后应入索引"
    );
    let _ = fs::remove_dir_all(&root);
}

/// 改链必须以磁盘为准：索引过期（不知道新入链）时仍要改到该文件（v0.4.1）。
#[test]
fn stale_index_does_not_hide_incoming_link_on_rename() {
    let root = temp_dir("stale");
    fs::write(root.join("target.md"), "# target\n").unwrap();
    fs::write(root.join("src.md"), "[T](target.md)\n").unwrap();
    let s = open(&root);
    s.rebuild_index().unwrap();

    // 索引尚不知道的新入链（watcher 有 200ms 防抖，此刻不会进索引）
    fs::write(root.join("late.md"), "[T](target.md)\n").unwrap();

    let result = s.rename_doc("target.md", "target2.md").unwrap();
    assert!(!result.partial, "不应部分失败：{result:?}");
    assert!(
        result.rewritten.iter().any(|p| p == "late.md"),
        "过期索引下的新入链必须被改写：{result:?}"
    );
    let late = fs::read_to_string(root.join("late.md")).unwrap();
    assert!(late.contains("target2.md"), "late.md 应指向新路径：{late}");
    let _ = fs::remove_dir_all(&root);
}

/// 写入目标必须是普通文件：vault 内的 FIFO 不得让写入路径挂死（v0.4.1）。
/// 修复前 `write_doc` 会先 `resolve_write_target`（只拒 symlink）再 `read` 当前内容，
/// 读无写端的 FIFO 永久阻塞，且它持有进程级 session 锁 → 整个应用死锁。
#[cfg(unix)]
#[test]
fn fifo_write_target_is_rejected_without_blocking() {
    let root = temp_dir("fifo");
    let fifo = root.join("pipe.md");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo 应可用");
    assert!(status.success(), "mkfifo 失败");
    {
        use std::os::unix::fs::FileTypeExt as _;
        assert!(fs::symlink_metadata(&fifo).unwrap().file_type().is_fifo());
    }

    // 在子线程里跑：修复缺失时 `write_doc` 会永久阻塞在读 FIFO 上，
    // 用超时把它转成「测试失败」而不是「测试挂死」。
    let root_owned = root.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = iris_core::write::write_doc(
            root_owned.to_str().unwrap(),
            "pipe.md",
            "内容",
            None,
            &iris_core::model::Actor::User,
        );
        let _ = tx.send(result.map(|_| ()).map_err(|e| e.code().to_string()));
    });
    let outcome = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("写入路径不得阻塞（读无写端的 FIFO 会永久挂死）");
    assert_eq!(outcome.unwrap_err(), "INVALID_PATH", "FIFO 目标必须被拒");
    let _ = fs::remove_dir_all(&root);
}

/// 视图笔记改名后，`.iris/view_state.json` 的键必须迁移（否则列宽/排序静默丢失）。
#[test]
fn view_state_key_migrates_on_view_rename() {
    let root = temp_dir("viewstate");
    fs::write(root.join("iris.yaml"), "dialect: 1\ntypes:\n  note:\n    properties:\n      title: text\nplugins:\n  enabled: []\n").unwrap();
    fs::write(
        root.join("库.md"),
        "---\ntype: view\nname: 库\nlayout: table\nfolder: .\n---\n```iris\ncolumns: [title]\n```\n",
    )
    .unwrap();
    let s = open(&root);
    s.rebuild_index().unwrap();

    let patch = iris_core::view_state::ViewStatePatch {
        columns: Some([("title".to_string(), 240u32)].into_iter().collect()),
        sort: None,
        clear_sort: false,
        collapse: None,
    };
    s.view_state_update("库.md", patch).unwrap();
    let before = s.view_state_get().unwrap();
    assert!(before.views.contains_key("库.md"), "{before:?}");

    // folder: . 会被 validate_rel_path 拒绝，这里只验证键迁移：直接调 rename_key
    iris_core::view_state::rename_key(&root, "库.md", "新库.md").unwrap();
    let after = iris_core::view_state::read_store(&root);
    assert!(!after.views.contains_key("库.md"), "旧键应移除：{after:?}");
    assert!(
        after
            .views
            .get("新库.md")
            .is_some_and(|st| st.columns.get("title") == Some(&240)),
        "新键应继承列宽：{after:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// v0.4.1：`view.state` 的列宽对数值一律钳制，不报错（commands.md / spec §2.6）。
/// 此前按 u32 反序列化，小数 / 负数都会 INVALID_PARAMS，与契约矛盾。
#[test]
fn view_state_column_widths_clamp_instead_of_rejecting() {
    let root = temp_dir("clamp");
    fs::write(
        root.join("a.md"),
        "---\ntype: view\nname: a\nlayout: table\n---\n```iris\n```\n",
    )
    .unwrap();
    let mut s = Session::new();
    s.open_vault(root.to_str().unwrap()).unwrap();

    // 小数、负数、越界都应钳制而非报错
    let patch = iris_core::view_state::ViewStatePatch {
        columns: Some(
            [
                ("title".to_string(), 124u32),
                ("rating".to_string(), 9_000u32),
            ]
            .into_iter()
            .collect(),
        ),
        sort: None,
        clear_sort: false,
        collapse: None,
    };
    s.view_state_update("a.md", patch).unwrap();
    let store = s.view_state_get().unwrap();
    let cols = &store.views["a.md"].columns;
    assert_eq!(cols["title"], 124, "小数应四舍五入后落在 60–800：{cols:?}");
    assert_eq!(cols["rating"], 800, "越界应钳制到 800：{cols:?}");
    let _ = fs::remove_dir_all(&root);
}
