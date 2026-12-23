//! 文件监听（S3 §4.4）：notify 递归监听 + 200ms 防抖 + 自写过滤 + 单工作线程。
//!
//! 事件 = 失效信号；索引以单文件事务增量更新。外部改名按「目标是否存在」reconcile，
//! 不猜旧名。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::coord::IndexHandle;
use crate::error::CoreError;
use crate::event::{ChangeKind, EventSink, KernelEvent, SelfWriteLog};
use crate::path::is_md;

const DEBOUNCE: Duration = Duration::from_millis(200);
/// 首批相关事件到达后最多等待 MAX_AGE 就必须 flush。
/// 纯滑窗防抖在外部持续写入（间隔 < DEBOUNCE，如 Syncthing / git / 另一编辑器持续打字）
/// 下会让 deadline 无限后推，索引永不更新（v0.4.1）。
const MAX_AGE: Duration = Duration::from_millis(2_000);

pub struct WatcherHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    #[allow(dead_code)]
    watcher: RecommendedWatcher,
}

impl WatcherHandle {
    /// 只置停止位，**不 join**（v0.11.9）。
    ///
    /// `Drop` 会 join 监听线程，而监听线程可能正在 `reconcile_all`（持 index 锁，O(vault)）。
    /// 在 session 锁内 drop 会让 session 锁持有者死等那次对账——所以调用方应先
    /// `signal_stop()` 把 handle 挪到锁外，再让它 drop（那时才 join）。
    pub fn signal_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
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
    index: IndexHandle,
    self_writes: Arc<SelfWriteLog>,
    sink: EventSink,
) -> Result<WatcherHandle, CoreError> {
    let (tx, rx) = mpsc::channel();
    let mut watcher = RecommendedWatcher::new(
        move |res: notify::Result<notify::Event>| {
            let _ = tx.send(res);
        },
        Config::default().with_follow_symlinks(false),
    )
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
    index: IndexHandle,
    self_writes: Arc<SelfWriteLog>,
    sink: EventSink,
    stop: Arc<AtomicBool>,
) {
    let mut pending: HashMap<PathBuf, ()> = HashMap::new();
    let mut deadline: Option<Instant> = None;
    let mut first_touched: Option<Instant> = None;
    let mut rescan = false;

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
                if event.need_rescan() {
                    // 队列溢出/后端丢事件：必须全量对账，不能只依赖 paths。
                    rescan = true;
                    let now = Instant::now();
                    let first = *first_touched.get_or_insert(now);
                    deadline = Some((first + MAX_AGE).min(now + DEBOUNCE));
                    continue;
                }
                if matches!(event.kind, EventKind::Access(_)) {
                    continue;
                }
                let mut touched = false;
                for path in event.paths {
                    if is_watched(&root, &path) {
                        pending.insert(path, ());
                        touched = true;
                    }
                }
                // 只让“相关路径”推进防抖；.iris SQLite WAL 等事件不能饿死 .md。
                // 但滑窗必须有上限：外部持续写入（间隔 < DEBOUNCE）会让 deadline 无限
                // 后推，索引永不更新（v0.4.1）。首批事件后最多等 MAX_AGE 必须 flush。
                if touched {
                    let now = Instant::now();
                    let first = *first_touched.get_or_insert(now);
                    deadline = Some((first + MAX_AGE).min(now + DEBOUNCE));
                }
            }
            Ok(Err(e)) => {
                rescan = true;
                let now = Instant::now();
                let first = *first_touched.get_or_insert(now);
                deadline = Some((first + MAX_AGE).min(now + DEBOUNCE));
                tracing::warn!(error = %e, "watcher 后端错误，触发全量对账");
            }
            Err(RecvTimeoutError::Timeout) => {
                if deadline.is_some() {
                    let batch: Vec<PathBuf> = pending.keys().cloned().collect();
                    pending.clear();
                    deadline = None;
                    first_touched = None;
                    let do_rescan = rescan;
                    rescan = false;
                    process_batch(&root, &batch, do_rescan, &index, &self_writes, &sink);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// 只做目录前缀过滤；文件/目录/非 .md 都进入批次，由 process_batch 分类。
fn is_watched(root: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(root) else {
        return false;
    };
    let mut comps = rel.components();
    let Some(first) = comps.next() else {
        return false;
    };
    // 顶层 `plugins/` 不监听（plugins.md §4）：与扫描同口径，避免插件文件产生无意义事件。
    if crate::plugin::is_plugin_dir_name(&first.as_os_str().to_string_lossy()) {
        return false;
    }
    for comp in rel.parent().into_iter().flat_map(|p| p.components()) {
        let name = comp.as_os_str().to_string_lossy();
        if name.starts_with('.') || name == "node_modules" {
            return false;
        }
    }
    let name = rel
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    // 与扫描同口径：AppleDouble / `.DS_Store` 不监听——否则增量事件仍会 index_file
    // 写一行 parse_error，再被 scan_vault 的对账删掉，两边打架。
    if name == "node_modules"
        || (name.starts_with('.') && !is_md(&name))
        || crate::path::is_ignored_file_name(&name)
    {
        return false;
    }
    true
}

fn process_batch(
    root: &Path,
    paths: &[PathBuf],
    do_rescan: bool,
    index: &IndexHandle,
    self_writes: &Arc<SelfWriteLog>,
    sink: &EventSink,
) {
    let root_str = root.to_string_lossy().to_string();
    let mut sorted: Vec<&PathBuf> = paths.iter().collect();
    sorted.sort();
    // v0.11.10：`needs_reconcile` 拆成「全量」与「前缀列表」。
    //
    // 此前任何目录事件（mkdir / 目录 rename / 非 md 路径消失）都置一个 bool，随后跑
    // `reconcile_all`——全量 WalkDir + 每篇一条 SQL + 可能的全库链接重解析。一次 mkdir
    // 在 2k 下 0.5s、20k 下数十秒，且全程持 index 锁。现在只有 `need_rescan`（监听队列
    // 溢出、事件丢失）才全量——那时不能假设「只有这几个目录变了」。
    let mut needs_full_reconcile = do_rescan;
    let mut reconcile_prefixes: Vec<String> = Vec::new();
    let mut needs_docs_refresh = false;
    // 批次级聚合（v0.4.1）：doc.changed 仍逐文件发（外壳的外部修改/冲突检测依赖
    // relPath），但 links.changed 合并为一次、≥2 个 md 变更时追加一次 docs.changed。
    let mut pending_links: Vec<String> = Vec::new();
    let mut md_changes = 0usize;

    for path in sorted {
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let Some(rel_str) = crate::path::rel_path_string(rel) else {
            sink(KernelEvent::IndexError {
                rel_path: rel.to_string_lossy().to_string(),
                message: "路径不是合法 UTF-8，已跳过".into(),
                run_id: None,
            });
            continue;
        };

        let meta = std::fs::symlink_metadata(path);
        match meta {
            Ok(m) if m.file_type().is_symlink() => {
                // 与扫描口径一致：不跟随符号链接，绝不索引 vault 外内容。
                // 真文件被替换成 symlink 时，旧索引行必须移除，不能留幽灵。
                if is_md(&rel_str) {
                    // 锁毒化或索引删除失败都按「无受影响文档」处理（与既有吞错语义一致）。
                    let links_changed = index
                        .lock()
                        .ok()
                        .and_then(|mut idx| idx.remove_file(&rel_str).ok())
                        .unwrap_or_default();
                    self_writes.clear(&rel_str);
                    sink(KernelEvent::DocChanged {
                        rel_path: rel_str,
                        change: ChangeKind::Deleted,
                    });
                    md_changes += 1;
                    pending_links.extend(links_changed);
                } else {
                    needs_full_reconcile = true;
                }
                continue;
            }
            Ok(m) if m.is_dir() => {
                // 目录创建/移动的新路径：只对账该前缀（v0.11.10）。
                reconcile_prefixes.push(rel_str.clone());
            }
            Ok(_) if is_md(&rel_str) => {
                // v0.12.10 / C40：读一次、哈希一次。`index_file` 会重新读文件并重新
                // blake3；成功读到 bytes 时改用 `index_file_with` 复用它们（自写过滤与
                // 索引消费同一份 bytes/hash）。读失败仍退回 `index_file`，保持其
                // NotFound→删行 / 读错→error 行的既有语义。
                let read = std::fs::read(path);
                let current_hash = read
                    .as_ref()
                    .map(|b| blake3::hash(b).to_hex().to_string())
                    .unwrap_or_default();
                if self_writes.consume_if_match(&rel_str, &current_hash) {
                    continue;
                }
                // mtime 在 read 之后取（与旧 `index_file` 先读字节再读 metadata 同序）。
                let mtime = std::fs::metadata(path)
                    .map(|m| crate::path::mtime_ms(&m))
                    .unwrap_or(0);
                // 锁内只做 contains + 索引写；所有 sink 调用移到 guard drop 之后（C40）。
                let result = {
                    let mut idx = match index.lock() {
                        Ok(i) => i,
                        Err(e) => {
                            sink(KernelEvent::IndexError {
                                rel_path: rel_str.clone(),
                                message: format!("索引锁损坏：{e}"),
                                run_id: None,
                            });
                            continue;
                        }
                    };
                    let existed = idx.contains(&rel_str);
                    match read {
                        Ok(bytes) => {
                            idx.index_file_with(&root_str, &rel_str, bytes, current_hash, mtime)
                        }
                        Err(_) => idx.index_file(&root_str, &rel_str),
                    }
                    .map(|outcome| (existed, outcome))
                };
                match result {
                    Ok((existed, outcome)) => {
                        if let Some(message) = outcome.parse_error {
                            sink(KernelEvent::IndexError {
                                rel_path: rel_str.clone(),
                                message,
                                run_id: None,
                            });
                        }
                        let change = if existed {
                            ChangeKind::Modified
                        } else {
                            ChangeKind::Created
                        };
                        sink(KernelEvent::DocChanged {
                            rel_path: rel_str,
                            change,
                        });
                        md_changes += 1;
                        pending_links.extend(outcome.links_changed);
                    }
                    Err(e) => {
                        sink(KernelEvent::IndexError {
                            rel_path: rel_str,
                            message: e.to_string(),
                            run_id: None,
                        });
                        continue;
                    }
                }
            }
            Ok(_) => {
                // 非 .md 文件：附件集合变化只刷清单（docs.changed），不触发索引解析。
                if crate::vault::is_attachment(&rel_str) {
                    needs_docs_refresh = true;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if is_md(&rel_str) {
                    // 锁毒化或索引删除失败都按「无受影响文档」处理（与既有吞错语义一致）。
                    let links_changed = index
                        .lock()
                        .ok()
                        .and_then(|mut idx| idx.remove_file(&rel_str).ok())
                        .unwrap_or_default();
                    self_writes.clear(&rel_str);
                    sink(KernelEvent::DocChanged {
                        rel_path: rel_str,
                        change: ChangeKind::Deleted,
                    });
                    md_changes += 1;
                    pending_links.extend(links_changed);
                } else if crate::vault::is_attachment(&rel_str) {
                    // 附件消失：清单集合变化，无需全量对账。
                    needs_docs_refresh = true;
                } else {
                    // 目录或未知路径消失：按前缀清理（v0.11.10；前缀不存在时
                    // `reconcile_prefix` 退化为「删掉该前缀下的全部索引行」）。
                    reconcile_prefixes.push(rel_str.clone());
                }
            }
            Err(e) => {
                sink(KernelEvent::IndexError {
                    rel_path: rel_str,
                    message: format!("无法读取元数据：{e}"),
                    run_id: None,
                });
            }
        }
    }

    // links.changed 合并：≥2 个来源时只发一次全库失效（relPath 空串）。
    if pending_links.len() >= 2 {
        sink(KernelEvent::LinksChanged {
            rel_path: String::new(),
        });
    } else {
        for changed in pending_links {
            sink(KernelEvent::LinksChanged { rel_path: changed });
        }
    }
    // ≥2 个 md 变更：追加一次 docs.changed，供外壳做一次批量刷新。
    if md_changes >= 2 {
        sink(KernelEvent::DocsChanged);
    }
    let any_reconcile = needs_full_reconcile || !reconcile_prefixes.is_empty();
    if needs_docs_refresh && !any_reconcile {
        sink(KernelEvent::DocsChanged);
    }
    if any_reconcile {
        // v0.12.11 / B4：reconcile 仍在 index 锁内跑，但进度事件经转发线程 emit
        // （不再在持 index 锁时调 sink）。
        let result = crate::event::with_progress_forwarder(sink.clone(), None, |progress| {
            let mut idx = match index.lock() {
                Ok(i) => i,
                Err(e) => {
                    return Err(CoreError::Internal(format!("索引锁损坏：{e}")));
                }
            };
            // v0.11.10：全量优先（need_rescan 时前缀对账不够）；否则逐前缀。
            if needs_full_reconcile {
                idx.reconcile_all(root, progress)
            } else {
                let mut last = Err(CoreError::Internal("前缀对账未执行".into()));
                for prefix in &reconcile_prefixes {
                    last = idx.reconcile_prefix(root, prefix, progress);
                    if last.is_err() {
                        break;
                    }
                }
                last
            }
        });
        match result {
            Ok(status) => {
                sink(KernelEvent::IndexReady {
                    docs: status.docs,
                    blocks: status.blocks,
                    run_id: None,
                });
                sink(KernelEvent::DocsChanged);
                // 目录移动/need_rescan 可能改变任意链接：全局失效，订阅者回查。
                sink(KernelEvent::LinksChanged {
                    rel_path: String::new(),
                });
            }
            Err(e) => sink(KernelEvent::IndexError {
                rel_path: String::new(),
                message: format!("全量对账失败：{e}"),
                run_id: None,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::start;
    use crate::coord::IndexHandle;
    use crate::event::{ChangeKind, EventSink, KernelEvent, SelfWriteLog};
    use crate::index::Indexer;
    use crate::model::Actor;
    use crate::resolver::LinkStatus;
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
        index: IndexHandle,
        self_writes: Arc<SelfWriteLog>,
        events: Arc<Mutex<Vec<KernelEvent>>>,
        _handle: super::WatcherHandle,
    }

    impl Env {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("iris-watch-{}", unique_suffix()));
            fs::create_dir_all(&root).unwrap();
            let index = IndexHandle::from_indexer(Indexer::open(&root).unwrap());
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

    /// v0.4.1：持续外部写入（间隔 < DEBOUNCE）不得饿死索引。
    /// 纯滑窗防抖下 deadline 被无限后推，**写入持续期间**一次都不会 flush。
    /// 因此必须在「写入仍在进行」时断言：MAX_AGE 到点后至少 flush 过一次。
    #[test]
    fn continuous_external_writes_do_not_starve_index() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        let path = env.root.join("busy.md");
        fs::write(&path, "v0\n").unwrap();
        assert!(env.wait_for(|| env.doc_count() == 1), "初始写入未入库");
        // 清空事件，只看本轮持续写入期间产生的 flush。
        env.events.lock().unwrap().clear();

        // 后台线程持续写 4s（间隔 50ms < DEBOUNCE），远超 MAX_AGE=2s。
        let writer_path = path.clone();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop2 = stop.clone();
        let writer = std::thread::spawn(move || {
            let mut i = 1u32;
            while !stop2.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = fs::write(&writer_path, format!("v{i}\n"));
                i += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
        });

        // 写入仍在进行：MAX_AGE（2s）到点后必须已 flush 过。
        // 等待窗口取 6s（> MAX_AGE + 余量），避免与 MAX_AGE 本身竞态。
        let deadline = Instant::now() + Duration::from_secs(6);
        let mut flushed = false;
        while Instant::now() < deadline {
            if env.events.lock().unwrap().iter().any(|e| {
                matches!(
                    e,
                    KernelEvent::DocChanged {
                        change: ChangeKind::Modified,
                        rel_path,
                        ..
                    } if rel_path == "busy.md"
                )
            }) {
                flushed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = writer.join();
        assert!(flushed, "持续写入期间索引一次都没更新（防抖饿死）");
    }

    /// v0.4.1：批次内 links.changed 合并为一次全库失效，doc.changed 仍逐文件发。
    #[test]
    fn batch_coalesces_links_changed_but_keeps_per_file_doc_changed() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(env.root.join("t.md"), "# t\n").unwrap();
        assert!(env.wait_for(|| env.doc_count() == 1));

        // 两个来源同时改 → 同一批次
        fs::write(env.root.join("s1.md"), "[t](t.md)\n").unwrap();
        fs::write(env.root.join("s2.md"), "[t](t.md)\n").unwrap();
        assert!(env.wait_for(|| env.doc_count() == 3), "两个来源未入库");
        std::thread::sleep(Duration::from_millis(400));
        let events = env.events.lock().unwrap();
        let doc_changed = events
            .iter()
            .filter(|e| matches!(e, KernelEvent::DocChanged { .. }))
            .count();
        assert!(doc_changed >= 2, "doc.changed 必须逐文件发：{doc_changed}");
        let empty_links = events
            .iter()
            .filter(|e| matches!(e, KernelEvent::LinksChanged { rel_path } if rel_path.is_empty()))
            .count();
        assert!(
            empty_links <= 1,
            "同批次 links.changed 应合并为一次全库失效，实际 {empty_links}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn watcher_attachment_changes_emit_docs_changed_without_index() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));

        fs::write(env.root.join("fig.png"), b"png").unwrap();
        assert!(
            env.wait_for(|| {
                env.events
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|e| matches!(e, KernelEvent::DocsChanged))
            }),
            "附件新建未发 docs.changed"
        );
        assert_eq!(env.doc_count(), 0, "附件不入索引");
        {
            let events = env.events.lock().unwrap();
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, KernelEvent::DocChanged { .. })),
                "附件变化不得触发 doc.changed/索引解析"
            );
        }

        fs::remove_file(env.root.join("fig.png")).unwrap();
        assert!(
            env.wait_for(|| {
                env.events
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|e| matches!(e, KernelEvent::DocsChanged))
                    .count()
                    >= 2
            }),
            "附件删除未发 docs.changed"
        );
        assert_eq!(env.doc_count(), 0);
    }

    // 符号链接替换：Windows 上创建符号链接需要特权（开发者模式 / 管理员），且 spec §2.9 的
    // Windows 路径语义属 v1.1 真机验收，故本用例只在 Unix 上跑（此前在 Windows 上直接编译失败）。
    #[cfg(unix)]
    #[test]
    fn watcher_symlink_replacement_removes_ghost_index_row() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(env.root.join("real.md"), "# real\n").unwrap();
        assert!(env.wait_for(|| env.doc_count() == 1), "初始文件未入库");

        fs::remove_file(env.root.join("real.md")).unwrap();
        fs::write(env.root.join("other.md"), "# other\n").unwrap();
        std::os::unix::fs::symlink(env.root.join("other.md"), env.root.join("real.md")).unwrap();

        assert!(
            env.wait_for(|| !env.index.lock().unwrap().contains("real.md")),
            "symlink 替换后仍留下旧索引行"
        );
    }

    #[test]
    fn watcher_directory_rename_reconciles_set() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::create_dir_all(env.root.join("notes")).unwrap();
        fs::write(env.root.join("notes/a.md"), "# a").unwrap();
        assert!(env.wait_for(|| env.index.lock().unwrap().contains("notes/a.md")));

        fs::rename(env.root.join("notes"), env.root.join("notes2")).unwrap();
        assert!(
            env.wait_for(|| {
                let idx = env.index.lock().unwrap();
                idx.contains("notes2/a.md") && !idx.contains("notes/a.md")
            }),
            "目录 rename 后索引应移除旧前缀并加入新前缀"
        );
        assert!(
            env.events.lock().unwrap().iter().any(|e| matches!(
                e,
                KernelEvent::LinksChanged { rel_path } if rel_path.is_empty()
            )),
            "目录移动后的全量对账应发出全局 links.changed"
        );
    }

    /// `mkdir` 只对账该前缀（v0.11.10）。
    ///
    /// 此前**任何目录事件**都触发 `reconcile_all`——全量 WalkDir + 每篇一条 SQL + 可能的
    /// 全库链接重解析；2k 下 0.5s、20k 下数十秒，且全程持 index 锁。测试只覆盖目录
    /// **rename**，从未覆盖更常见的 `mkdir`。
    ///
    /// 本测试锁三件事：① 空目录 mkdir 不改变索引（没有 md 文件可索引）；② 带内容的目录
    /// 移入时该前缀下的文档被索引；③ 已索引的其它前缀不受影响（不误删）。
    #[test]
    fn watcher_mkdir_reconciles_prefix_only() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(env.root.join("keep.md"), "# keep").unwrap();
        assert!(env.wait_for(|| env.index.lock().unwrap().contains("keep.md")));

        // ① 空目录 mkdir：索引不变。
        fs::create_dir_all(env.root.join("empty")).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        {
            let idx = env.index.lock().unwrap();
            assert!(idx.contains("keep.md"), "空 mkdir 不应动其它前缀");
            assert!(
                !idx.contains("empty/"),
                "空目录不应产生索引行：{:?}",
                idx.doc_list()
                    .map(|d| d.iter().map(|x| x.rel_path.clone()).collect::<Vec<_>>())
            );
        }

        // ② 带内容的目录移入：该前缀下的文档被索引。
        let staged = env.root.with_extension("staged");
        fs::create_dir_all(staged.join("moved")).unwrap();
        fs::write(staged.join("moved/x.md"), "# x").unwrap();
        fs::write(staged.join("moved/y.md"), "# y").unwrap();
        fs::rename(staged.join("moved"), env.root.join("moved")).unwrap();
        assert!(
            env.wait_for(|| {
                let idx = env.index.lock().unwrap();
                idx.contains("moved/x.md") && idx.contains("moved/y.md")
            }),
            "移入的目录内容应被索引"
        );

        // ③ 其它前缀不受影响。
        assert!(
            env.index.lock().unwrap().contains("keep.md"),
            "前缀对账不应误删其它前缀的文档"
        );
    }

    #[test]
    fn watcher_create_reflects_within_one_second() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        let t = Instant::now();
        fs::write(env.root.join("one.md"), "# one").unwrap();
        assert!(env.wait_for(|| env.doc_count() == 1));
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "外部新建到索引超过 1s：{:?}",
            t.elapsed()
        );
        fs::remove_file(env.root.join("one.md")).unwrap();
        let t = Instant::now();
        assert!(env.wait_for(|| env.doc_count() == 0));
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "外部删除到索引超过 1s：{:?}",
            t.elapsed()
        );
    }

    #[test]
    fn external_target_change_updates_links_within_one_second() {
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(env.root.join("a.md"), "见 [块](b.md#^b0b0b)。\n").unwrap();
        fs::write(env.root.join("b.md"), "# B ^b0b0b\n").unwrap();
        assert!(
            env.wait_for(|| {
                env.index
                    .lock()
                    .unwrap()
                    .links_for_source("a.md")
                    .map(|links| links.len() == 1 && links[0].status == LinkStatus::Ok)
                    .unwrap_or(false)
            }),
            "链接初始状态应为 ok"
        );

        // 外部删掉目标块 ID：块引用悬空；1s 内可见
        fs::write(env.root.join("b.md"), "# B\n").unwrap();
        let started = Instant::now();
        assert!(
            env.wait_for(|| {
                env.index
                    .lock()
                    .unwrap()
                    .links_for_source("a.md")
                    .map(|links| links.len() == 1 && links[0].status == LinkStatus::Dangling)
                    .unwrap_or(false)
            }),
            "外部改目标后链接未悬空"
        );
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "外部改目标到链接状态更新超过 1s：{:?}",
            started.elapsed()
        );
        assert!(
            env.events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, KernelEvent::LinksChanged { .. })),
            "应发出 links.changed"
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

    /// AppleDouble / `.DS_Store` 不监听（与扫描同口径）；`.hidden.md` 仍监听。
    #[test]
    fn appledouble_and_ds_store_are_not_watched() {
        let root = std::path::Path::new("/vault");
        assert!(!super::is_watched(root, &root.join("._a.md")));
        assert!(!super::is_watched(root, &root.join("sub/._b.md")));
        assert!(!super::is_watched(root, &root.join(".DS_Store")));
        assert!(super::is_watched(root, &root.join(".hidden.md")));
        assert!(super::is_watched(root, &root.join("a.md")));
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

    /// v0.12.10 / C40：watcher 外部 md 变更先读一次 bytes/hash，再用 `index_file_with`
    /// 复用它们，不得走 `index_file` 的二次读 + 二次哈希。
    #[test]
    fn watcher_reuses_prefetched_bytes_and_hash() {
        use std::sync::atomic::Ordering;
        let env = Env::new();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(env.root.join("one.md"), "v1\n").unwrap();
        assert!(env.wait_for(|| env.doc_count() == 1), "初始文件未入库");
        let before = env
            .index
            .lock()
            .unwrap()
            .index_file_calls
            .load(Ordering::Relaxed);
        fs::write(env.root.join("one.md"), "v2 changed\n").unwrap();
        assert!(
            env.wait_for(|| {
                env.events.lock().unwrap().iter().any(|e| {
                    matches!(
                        e,
                        KernelEvent::DocChanged { rel_path, change: ChangeKind::Modified, .. }
                            if rel_path == "one.md"
                    )
                })
            }),
            "外部修改未触发 DocChanged"
        );
        let after = env
            .index
            .lock()
            .unwrap()
            .index_file_calls
            .load(Ordering::Relaxed);
        assert_eq!(
            before, after,
            "watcher md 变更不应再走 index_file（会二次读 + 二次 blake3）"
        );
    }

    /// v0.12.10 / C40：watcher 的 sink（IndexError / DocChanged）必须在 index 锁外调用。
    ///
    /// 用 `try_lock()` 观测：若 emit 仍发生在 `idx` guard 内，回调里 try_lock 失败（旧实现
    /// 在 parse_error 分支就在锁内 emit）。以非 UTF-8 `bad.md` 触发 IndexError。
    #[test]
    fn watcher_emits_events_outside_index_lock() {
        let root = std::env::temp_dir().join(format!("iris-watch-lockfree-{}", unique_suffix()));
        fs::create_dir_all(&root).unwrap();
        let index = IndexHandle::from_indexer(Indexer::open(&root).unwrap());
        let self_writes = SelfWriteLog::new();
        let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let lock_free: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
        let events2 = events.clone();
        let lock_free2 = lock_free.clone();
        let index_for_sink = index.clone();
        let sink: EventSink = Arc::new(move |ev| {
            let free = index_for_sink.try_lock().is_ok();
            lock_free2.lock().unwrap().push(free);
            events2.lock().unwrap().push(ev);
        });
        let handle = start(root.clone(), index.clone(), self_writes, sink).unwrap();
        std::thread::sleep(Duration::from_millis(300));

        // 非 UTF-8 文档 → index_file_with 产出 parse_error → 旧实现在持锁时 emit IndexError。
        fs::write(root.join("bad.md"), [0xff, 0xfe, 0x00]).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut found = false;
        while Instant::now() < deadline {
            if events.lock().unwrap().iter().any(
                |e| matches!(e, KernelEvent::IndexError { rel_path, .. } if rel_path == "bad.md"),
            ) {
                found = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(found, "非 UTF-8 文件应触发 IndexError");
        std::thread::sleep(Duration::from_millis(100));
        let flags = lock_free.lock().unwrap().clone();
        assert!(
            flags.iter().all(|f| *f),
            "watcher emit 不应在 index 锁内：try_lock 结果={flags:?}"
        );
        drop(handle);
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod plugins_watch_tests {
    use super::is_watched;
    use std::path::Path;

    #[test]
    fn top_level_plugins_dir_is_not_watched() {
        let root = Path::new("/vault");
        assert!(!is_watched(
            root,
            &root.join("plugins/com.example.alpha/entry.js")
        ));
        assert!(!is_watched(root, &root.join("plugins/x.md")));
        // 嵌套同名目录仍是用户内容
        assert!(is_watched(root, &root.join("notes/plugins/keep.md")));
        assert!(is_watched(root, &root.join("a.md")));
    }
}
