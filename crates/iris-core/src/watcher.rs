//! 文件监听（S3 §4.4）：notify 递归监听 + 200ms 防抖 + 自写过滤 + 单工作线程。
//!
//! 事件 = 失效信号；索引以单文件事务增量更新。外部改名按「目标是否存在」reconcile，
//! 不猜旧名。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::error::CoreError;
use crate::event::{ChangeKind, EventSink, KernelEvent, SelfWriteLog};
use crate::index::Indexer;
use crate::path::is_md;

const DEBOUNCE: Duration = Duration::from_millis(200);

pub struct WatcherHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    #[allow(dead_code)]
    watcher: RecommendedWatcher,
}

impl Drop for WatcherHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// 启动监听。`index` 与会话共享；自写记录用于过滤自身写入事件。
pub fn start(
    root: PathBuf,
    index: Arc<Mutex<Indexer>>,
    self_writes: Arc<SelfWriteLog>,
    sink: EventSink,
) -> Result<WatcherHandle, CoreError> {
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let _ = tx.send(res);
    })
    .map_err(|e| CoreError::Internal(e.to_string()))?;
    watcher
        .watch(&root, RecursiveMode::Recursive)
        .map_err(|e| CoreError::Internal(e.to_string()))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let root2 = root.clone();
    let join = std::thread::Builder::new()
        .name("iris-watcher".into())
        .spawn(move || run_loop(root2, rx, index, self_writes, sink, stop2))
        .map_err(|e| CoreError::Internal(e.to_string()))?;

    Ok(WatcherHandle {
        stop,
        join: Some(join),
        watcher,
    })
}

fn run_loop(
    root: PathBuf,
    rx: Receiver<notify::Result<notify::Event>>,
    index: Arc<Mutex<Indexer>>,
    self_writes: Arc<SelfWriteLog>,
    sink: EventSink,
    stop: Arc<AtomicBool>,
) {
    let mut pending: HashMap<PathBuf, ()> = HashMap::new();
    let mut deadline: Option<Instant> = None;

    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let timeout = match deadline {
            Some(d) => d
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1)),
            None => Duration::from_millis(200),
        };
        match rx.recv_timeout(timeout) {
            Ok(Ok(event)) => {
                if matches!(event.kind, EventKind::Access(_)) {
                    continue;
                }
                for path in event.paths {
                    if is_watched(&root, &path) {
                        pending.insert(path, ());
                    }
                }
                deadline = Some(Instant::now() + DEBOUNCE);
            }
            Ok(Err(_)) => {}
            Err(RecvTimeoutError::Timeout) => {
                if deadline.is_some() {
                    let batch: Vec<PathBuf> = pending.keys().cloned().collect();
                    pending.clear();
                    deadline = None;
                    process_batch(&root, &batch, &index, &self_writes, &sink);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn is_watched(root: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(root) else {
        return false;
    };
    // 只跳过中间的 dot 目录与 node_modules（与 S1 扫描一致）；
    // 文件名以 `.` 开头但后缀为 .md 的照常处理。
    let mut comps: Vec<&std::ffi::OsStr> = rel.components().map(|c| c.as_os_str()).collect();
    if comps.is_empty() {
        return false;
    }
    let file_name = comps.pop().unwrap();
    for comp in comps {
        let name = comp.to_string_lossy();
        if name.starts_with('.') || name == "node_modules" {
            return false;
        }
    }
    is_md(&file_name.to_string_lossy())
}

fn process_batch(
    root: &Path,
    paths: &[PathBuf],
    index: &Arc<Mutex<Indexer>>,
    self_writes: &Arc<SelfWriteLog>,
    sink: &EventSink,
) {
    let root_str = root.to_string_lossy().to_string();
    let mut sorted: Vec<&PathBuf> = paths.iter().collect();
    sorted.sort();
    for path in sorted {
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().to_string();
        let exists = path.is_file();

        if exists {
            let current_hash = std::fs::read(path)
                .map(|b| blake3::hash(&b).to_hex().to_string())
                .unwrap_or_default();
            // 自写过滤：hash 相同 → 自己写的，直接索引已由写路径完成，丢弃事件
            if self_writes.consume_if_match(&rel_str, &current_hash) {
                continue;
            }
            let change = {
                let mut idx = match index.lock() {
                    Ok(i) => i,
                    Err(_) => continue,
                };
                let existed = idx.contains(&rel_str);
                match idx.index_file(&root_str, &rel_str) {
                    Ok(outcome) => {
                        if let Some(message) = outcome.parse_error {
                            sink(KernelEvent::IndexError {
                                rel_path: rel_str.clone(),
                                message,
                            });
                        }
                        if existed {
                            ChangeKind::Modified
                        } else {
                            ChangeKind::Created
                        }
                    }
                    Err(_) => continue,
                }
            };
            sink(KernelEvent::DocChanged {
                rel_path: rel_str,
                change,
            });
        } else {
            if let Ok(mut idx) = index.lock() {
                idx.remove_file(&rel_str);
            }
            sink(KernelEvent::DocChanged {
                rel_path: rel_str,
                change: ChangeKind::Deleted,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::start;
    use crate::event::{ChangeKind, EventSink, KernelEvent, SelfWriteLog};
    use crate::index::Indexer;
    use crate::model::Actor;
    use crate::session::Session;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn unique_suffix() -> String {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        format!(
            "{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        )
    }

    struct Env {
        root: PathBuf,
        index: Arc<Mutex<Indexer>>,
        self_writes: Arc<SelfWriteLog>,
        events: Arc<Mutex<Vec<KernelEvent>>>,
        _handle: super::WatcherHandle,
    }

    impl Env {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("iris-watch-{}", unique_suffix()));
            fs::create_dir_all(&root).unwrap();
            let index = Arc::new(Mutex::new(Indexer::open(&root).unwrap()));
            let self_writes = SelfWriteLog::new();
            let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
            let events2 = events.clone();
            let sink: EventSink = Arc::new(move |ev| {
                events2.lock().unwrap().push(ev);
            });
            let handle = start(root.clone(), index.clone(), self_writes.clone(), sink).unwrap();
            Env {
                root,
                index,
                self_writes,
                events,
                _handle: handle,
            }
        }

        fn wait_for<F: Fn() -> bool>(&self, cond: F) -> bool {
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if cond() {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            false
        }

        fn doc_count(&self) -> usize {
            self.index.lock().unwrap().status().docs
        }
    }

    impl Drop for Env {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn watcher_tracks_create_modify_delete_rename() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300)); // 让监听器就位

        // create
        fs::write(env.root.join("a.md"), "# a\n").unwrap();
        assert!(
            env.wait_for(|| env.doc_count() == 1),
            "create 未在 2s 内反映"
        );
        assert!(env.events.lock().unwrap().iter().any(|e| matches!(
            e,
            KernelEvent::DocChanged {
                change: ChangeKind::Created,
                ..
            }
        )));

        // modify
        fs::write(env.root.join("a.md"), "# a\n改\n").unwrap();
        assert!(env.wait_for(|| {
            env.events.lock().unwrap().iter().any(|e| matches!(
                e,
                KernelEvent::DocChanged { change: ChangeKind::Modified, rel_path, .. } if rel_path == "a.md"
            ))
        }), "modify 事件未到");

        // rename（按存在性 reconcile：to 入库、from 移除）
        fs::rename(env.root.join("a.md"), env.root.join("b.md")).unwrap();
        assert!(
            env.wait_for(|| {
                let idx = env.index.lock().unwrap();
                idx.contains("b.md") && !idx.contains("a.md")
            }),
            "rename 后索引不一致"
        );
    }

    #[test]
    fn watcher_delete_removes_from_index() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(env.root.join("x.md"), "x").unwrap();
        assert!(env.wait_for(|| env.doc_count() == 1));
        fs::remove_file(env.root.join("x.md")).unwrap();
        assert!(env.wait_for(|| env.doc_count() == 0), "delete 未反映");
        assert!(env.events.lock().unwrap().iter().any(|e| matches!(
            e,
            KernelEvent::DocChanged {
                change: ChangeKind::Deleted,
                ..
            }
        )));
    }

    #[test]
    fn self_write_events_filtered() {
        // 与会话同构：写路径登记 hash；watcher 事件 hash 相同即丢弃
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        let content = "# 自写\n";
        // 模拟写路径：写文件 + 登记 hash + 直接索引
        let written = {
            let root = env.root.to_string_lossy().to_string();
            let mut idx = env.index.lock().unwrap();
            crate::write::write_doc(&root, "s.md", content, None, &Actor::User).unwrap();
            let outcome = idx.index_file(&root, "s.md").unwrap();
            let hash = std::fs::read(env.root.join("s.md"))
                .map(|b| blake3::hash(&b).to_hex().to_string())
                .unwrap();
            let _ = outcome;
            hash
        };
        env.self_writes.note("s.md", &written);

        std::thread::sleep(Duration::from_millis(600)); // 等防抖窗口过去
        let doc_changed = env
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, KernelEvent::DocChanged { rel_path, .. } if rel_path == "s.md"))
            .count();
        assert_eq!(doc_changed, 0, "自写事件应被过滤");
        assert_eq!(env.doc_count(), 1, "索引已由写路径更新");
    }

    #[test]
    fn external_change_within_window_not_silently_dropped() {
        // B2 口径：自写后外部又改了 → 事件不能被误杀
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        let root = env.root.to_string_lossy().to_string();
        crate::write::write_doc(&root, "e.md", "v1", None, &Actor::User).unwrap();
        let h1 = {
            let mut idx = env.index.lock().unwrap();
            idx.index_file(&root, "e.md").unwrap();
            std::fs::read(env.root.join("e.md"))
                .map(|b| blake3::hash(&b).to_hex().to_string())
                .unwrap()
        };
        env.self_writes.note("e.md", &h1);
        // 外部立刻改写（在自写记录未消费前）
        fs::write(env.root.join("e.md"), "v2-external").unwrap();
        assert!(env.wait_for(|| {
            env.events.lock().unwrap().iter().any(|e| matches!(
                e,
                KernelEvent::DocChanged { rel_path, change: ChangeKind::Modified, .. } if rel_path == "e.md"
            ))
        }), "外部修改被自写过滤误杀");
    }

    #[test]
    fn dot_file_md_is_watched_like_scan() {
        // 与 S1 扫描口径一致：根层 `.x.md` 收录；dot 目录内跳过
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(env.root.join(".hidden.md"), "x").unwrap();
        fs::create_dir_all(env.root.join(".skip")).unwrap();
        fs::write(env.root.join(".skip").join("y.md"), "y").unwrap();
        assert!(
            env.wait_for(|| {
                let idx = env.index.lock().unwrap();
                idx.contains(".hidden.md")
            }),
            ".hidden.md 应被监听收录"
        );
        assert!(!env.index.lock().unwrap().contains(".skip/y.md"));
    }

    #[test]
    fn session_save_does_not_emit_doc_changed() {
        // 会话写路径：直接索引 + 自写登记（方案 §6 条目 7）
        let root = std::env::temp_dir().join(format!("iris-watch-{}", unique_suffix()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), "# a").unwrap();
        let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let events2 = events.clone();
        let mut session = Session::new();
        session.attach_sink(Arc::new(move |ev| events2.lock().unwrap().push(ev)));
        session.open_vault(root.to_str().unwrap()).unwrap();
        events.lock().unwrap().clear();
        let doc = session.vault().unwrap().read_doc("a.md").unwrap();
        session
            .save_doc("a.md", "# a\n\n改", &doc.hash, &Actor::Editor)
            .unwrap();
        std::thread::sleep(Duration::from_millis(600));
        let dup = events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, KernelEvent::DocChanged { .. }))
            .count();
        assert_eq!(dup, 0, "保存后不应产生重复索引事件");
        let _ = fs::remove_dir_all(&root);
    }
}
