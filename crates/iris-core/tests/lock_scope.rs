//! 锁作用域验收（v0.11.9）：只读路径不依赖 session 锁。
//!
//! spec §4.1 的冷启动口径是「编辑器已挂载、获得焦点且首个输入事务被接受」——**它本身就
//! 要求 `doc.read` 可用**。而 v0.11.8 之前，每个只读命令都「持 session 锁 → 取 index Arc
//! → 持 index 锁 → 查询」，冷开库期间（`open_vault_impl` 全程持 session 锁跑 reconcile）
//! 全部阻塞。
//!
//! 本测试锁两件事：
//! ① 拿到 `read_parts()` 之后，全部只读工作都能在**不持 session 锁**的情况下完成；
//! ② 另一个线程持 session 锁做长任务时，已取到 parts 的只读路径仍能完成。
//!
//! ② 不用计时断言（那会 flaky），而是让持锁线程**确定性**地阻塞在一个 channel 上，
//! 读线程在它持锁期间完成工作——持锁线程是否被唤醒由测试自己控制。

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use iris_core::session::Session;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-lock-scope-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn build_vault(tag: &str, docs: usize) -> PathBuf {
    let root = temp_dir(tag);
    fs::write(
        root.join("iris.yaml"),
        "dialect: 1\ntypes:\n  source:\n    properties:\n      title: { type: text }\n      status: { type: select, options: [待读, 在读, 已读] }\n",
    )
    .unwrap();
    for i in 0..docs {
        fs::write(
            root.join(format!("doc{i:04}.md")),
            format!(
                "---\ntype: source\ntitle: 文献 {i}\nstatus: {}\n---\n\n## 小节\n\n正文 {i}，关键词 lock-scope。\n",
                ["待读", "在读", "已读"][i % 3]
            ),
        )
        .unwrap();
    }
    root
}

/// ① 拿到 parts 之后，全部只读工作都能在不持 session 锁的情况下完成。
#[test]
fn read_path_completes_without_session_lock() {
    let root = build_vault("no-lock", 50);
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();

    // 锁内只取 parts，随即释放——这正是 IPC 层每个只读命令现在的形状。
    let (index, vault_root) = {
        let guard = &session;
        guard.read_parts().unwrap()
    };
    let index = index.expect("索引应可用");

    // —— 以下全部在**不持 session 锁**的情况下完成 ——
    let doc = iris_core::vault::read_doc(&vault_root, "doc0000.md").unwrap();
    assert!(doc.text.contains("lock-scope"), "doc_read 应读到正文");

    let list = iris_core::session::file_list_with(&vault_root, Some(&index), None).unwrap();
    assert_eq!(list.entries.len(), 50, "file_list 应列出全部文档");

    let hits = iris_core::session::search_with(&index, "lock-scope", 50).unwrap();
    assert!(!hits.is_empty(), "search 应命中");

    let outline = iris_core::session::outline_with(&index, "doc0000.md").unwrap();
    assert!(!outline.is_empty(), "outline 应非空");

    let links = iris_core::session::links_for_source_with(&index, "doc0000.md").unwrap();
    assert!(links.is_empty(), "无链接文档应返回空");

    let views = iris_core::session::views_list_with(&index).unwrap();
    assert!(views.is_empty(), "无视图笔记应返回空");

    let props = iris_core::session::properties_get_with(&index, &vault_root, "doc0000.md").unwrap();
    assert!(!props.properties.is_empty(), "properties 应非空");

    let missing = iris_core::session::missing_assets_with(&vault_root, "doc0000.md").unwrap();
    assert!(missing.is_empty());

    let invalid = iris_core::session::invalid_links_with(&vault_root, "doc0000.md").unwrap();
    assert!(invalid.is_empty());

    let types = iris_core::session::types_get_with(&vault_root).unwrap();
    assert!(!types.types.is_empty(), "types 应非空");

    let _ = fs::remove_dir_all(&root);
}

/// ② 另一个线程持 session 锁做长任务时，已取到 parts 的只读路径仍能完成。
///
/// 持锁线程确定性地阻塞在 channel 上（不靠 sleep），读线程在它持锁期间完成全部只读工作。
#[test]
fn reads_proceed_while_session_lock_is_held() {
    let root = build_vault("held-lock", 50);
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let session = Arc::new(Mutex::new(session));

    let (index, vault_root) = session.lock().unwrap().read_parts().unwrap();
    let index = index.expect("索引应可用");

    let (held_tx, held_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let session_for_holder = Arc::clone(&session);

    // 持锁线程：拿住 session 锁，通知主线程「已持锁」，然后等放行。
    let holder = std::thread::spawn(move || {
        let _guard = session_for_holder.lock().unwrap();
        held_tx.send(()).unwrap();
        release_rx.recv().unwrap();
    });

    // 等持锁线程确认已持锁。
    held_rx.recv().unwrap();

    // —— 此时 session 锁被占用；只读路径仍须可用（不碰 session）——
    let doc = iris_core::vault::read_doc(&vault_root, "doc0007.md").unwrap();
    assert!(doc.text.contains("lock-scope"));
    let list = iris_core::session::file_list_with(&vault_root, Some(&index), None).unwrap();
    assert_eq!(list.entries.len(), 50);
    let hits = iris_core::session::search_with(&index, "lock-scope", 50).unwrap();
    assert!(!hits.is_empty());
    let outline = iris_core::session::outline_with(&index, "doc0007.md").unwrap();
    assert!(!outline.is_empty());

    // 放行持锁线程并回收。
    release_tx.send(()).unwrap();
    holder.join().unwrap();

    let _ = fs::remove_dir_all(&root);
}

/// ③ 长任务的 parts 也只需锁内取一次（`rebuild` / `verify` 不改 Session 任何字段）。
#[test]
fn long_op_parts_need_no_session_after_fetch() {
    let root = build_vault("long-op", 20);
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();

    let (index, vault_root, sink) = session.long_op_parts().unwrap();
    // 释放 session（`session` 仍在此作用域，但下面的调用不碰它）。
    let status =
        iris_core::session::rebuild_index_with(&index, &vault_root, sink, None, None).unwrap();
    assert_eq!(status.docs, 20, "rebuild 应索引全部文档");
    assert!(status.blocks > 0);

    // rebuild 之后再取一次 parts 做 verify（索引句柄跨重建仍有效）。
    let (index2, root2, sink2) = session.long_op_parts().unwrap();
    let verified =
        iris_core::session::verify_index_with(&index2, &root2, sink2, None, None).unwrap();
    assert_eq!(verified.docs, 20);

    let _ = fs::remove_dir_all(&root);
}
