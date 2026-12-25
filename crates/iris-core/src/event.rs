//! 内核事件与写入记录。
//!
//! 事件 = 失效信号（architecture S3）：不保证顺序、不重放、不携带完整数据；
//! 订阅者回查。外壳把 `KernelEvent` 桥接到 Tauri 事件。

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KernelEvent {
    IndexProgress {
        done: usize,
        total: usize,
        /// M6-7D：发起该运行的 runId；watcher / 保存后重索引等非命令来源为 `None`。
        run_id: Option<String>,
    },
    IndexReady {
        docs: usize,
        blocks: usize,
        /// M6-7D：同 `IndexProgress::run_id`。
        run_id: Option<String>,
    },
    IndexError {
        rel_path: String,
        message: String,
        /// M6-7D：同 `IndexProgress::run_id`。
        run_id: Option<String>,
    },
    DocChanged {
        rel_path: String,
        change: ChangeKind,
    },
    /// 链接/反链失效（S1）；rel_path 为来源或受影响目标，订阅者回查。
    LinksChanged { rel_path: String },
    /// 文档集合可能变化（目录移动/删除、need_rescan）；订阅者回查 doc_list。
    DocsChanged,
    /// 导出进度（M3 S2；phase = prepare/filter/pandoc/typst/write，pct 0–100 单调）。
    /// `render` 不在内核发射——mermaid 预渲染在**外壳侧**（collectExportAssets）完成，
    /// 不产生内核进度事件；此前注释里的 `render` 与 commands.md 事件载荷都不一致。
    ExportProgress {
        phase: String,
        pct: u8,
        /// M6-7D：发起该导出的 runId；并发导出靠它互不串线。
        run_id: Option<String>,
    },
    /// 导出完成（M3 S2）；失败不发本事件，以命令错误为准。
    ExportDone {
        path: String,
        format: String,
        /// M6-7D：同 `ExportProgress::run_id`。
        run_id: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Created,
    Modified,
    Deleted,
}

impl KernelEvent {
    /// 事件 wire 名（与 docs/commands.md 事件表、IPC 事件桥逐字一致）。
    pub fn wire_name(&self) -> &'static str {
        match self {
            Self::IndexProgress { .. } => "index.progress",
            Self::IndexReady { .. } => "index.ready",
            Self::IndexError { .. } => "index.error",
            Self::DocChanged { .. } => "doc.changed",
            Self::LinksChanged { .. } => "links.changed",
            Self::DocsChanged => "docs.changed",
            Self::ExportProgress { .. } => "export.progress",
            Self::ExportDone { .. } => "export.done",
        }
    }
}

/// 全部事件 wire 名：插件 manifest 的 `events` 只能订阅这些（plugins.md §1）。
pub const KERNEL_EVENT_NAMES: &[&str] = &[
    "index.progress",
    "index.ready",
    "index.error",
    "doc.changed",
    "links.changed",
    "docs.changed",
    "export.progress",
    "export.done",
];

/// 事件汇：由外壳注入（Tauri emit）或测试收集。
pub type EventSink = Arc<dyn Fn(KernelEvent) + Send + Sync>;

pub fn null_sink() -> EventSink {
    Arc::new(|_| {})
}

/// v0.12.11 / B4：把 `IndexProgress` 事件放到独立转发线程。
///
/// 长任务（open 对账 / verify / watcher reconcile）在持 index 锁期间调用 progress
/// 闭包；若闭包直接 `sink(...)`，`emit` 就在 index 锁内（B3 遗留残余）。本函数让闭包
/// 只做 channel send，由转发线程调 sink；`run` 返回后 drop sender 并 join，保证所有
/// 进度事件先于调用方随后发出的 `IndexReady`/`IndexError`。
pub fn with_progress_forwarder<R>(
    sink: EventSink,
    run_id: Option<&str>,
    run: impl FnOnce(&mut dyn FnMut(usize, usize)) -> R,
) -> R {
    let (tx, rx) = std::sync::mpsc::channel::<(usize, usize)>();
    let owned_run_id = run_id.map(str::to_string);
    let handle = std::thread::Builder::new()
        .name("iris-progress".into())
        .spawn(move || {
            while let Ok((done, total)) = rx.recv() {
                sink(KernelEvent::IndexProgress {
                    done,
                    total,
                    run_id: owned_run_id.clone(),
                });
            }
        })
        .ok();
    let mut progress = move |done: usize, total: usize| {
        let _ = tx.send((done, total));
    };
    let result = run(&mut progress);
    drop(progress);
    if let Some(h) = handle {
        let _ = h.join();
    }
    result
}

/// 自写过滤记录：`rel_path → hash`（写入成功后登记）。
/// watcher 事件到达时 hash 相同 → 自写，丢弃；不同 → 外部修改，照常处理。
#[derive(Default)]
pub struct SelfWriteLog {
    map: RwLock<HashMap<String, String>>,
}

impl SelfWriteLog {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn note(&self, rel_path: &str, hash: &str) {
        if let Ok(mut map) = self.map.write() {
            map.insert(rel_path.to_string(), hash.to_string());
        }
    }

    pub fn clear(&self, rel_path: &str) {
        if let Ok(mut map) = self.map.write() {
            map.remove(rel_path);
        }
    }

    /// 若记录的 hash 与当前一致则消费记录并返回 true（自写）。
    pub fn consume_if_match(&self, rel_path: &str, current_hash: &str) -> bool {
        if let Ok(mut map) = self.map.write() {
            match map.get(rel_path) {
                Some(h) if h == current_hash => {
                    map.remove(rel_path);
                    true
                }
                Some(_) => {
                    // 外部又改了：记录过期，丢弃记录
                    map.remove(rel_path);
                    false
                }
                None => false,
            }
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ChangeKind, KernelEvent, SelfWriteLog};

    #[test]
    fn self_write_log_matches_and_consumes() {
        let log = SelfWriteLog::new();
        log.note("a.md", "h1");
        assert!(log.consume_if_match("a.md", "h1"));
        // 记录已消费
        assert!(!log.consume_if_match("a.md", "h1"));
    }

    #[test]
    fn self_write_log_external_change_not_dropped() {
        let log = SelfWriteLog::new();
        log.note("a.md", "h1");
        assert!(!log.consume_if_match("a.md", "h2"));
    }

    /// M6-7D：转发器按传入的 runId 发进度；watcher 等非命令来源传 `None`。
    #[test]
    fn progress_forwarder_carries_run_id() {
        use super::{EventSink, with_progress_forwarder};
        use std::sync::{Arc, Mutex};

        type Seen = Vec<(usize, usize, Option<String>)>;

        fn collect(run_id: Option<&str>) -> Seen {
            let seen: Arc<Mutex<Seen>> = Arc::new(Mutex::new(Vec::new()));
            let seen2 = seen.clone();
            let sink: EventSink = Arc::new(move |ev| {
                if let KernelEvent::IndexProgress {
                    done,
                    total,
                    run_id,
                } = ev
                {
                    seen2.lock().unwrap().push((done, total, run_id));
                }
            });
            with_progress_forwarder(sink, run_id, |progress| {
                progress(1, 2);
                progress(2, 2);
            });
            seen.lock().unwrap().clone()
        }

        let scoped = collect(Some("run-a"));
        assert_eq!(scoped.len(), 2);
        assert!(
            scoped
                .iter()
                .all(|(_, _, id)| id.as_deref() == Some("run-a"))
        );
        let watcher = collect(None);
        assert!(watcher.iter().all(|(_, _, id)| id.is_none()));
    }

    #[test]
    fn kernel_event_serde_shape() {
        let ev = KernelEvent::DocChanged {
            rel_path: "a.md".into(),
            change: ChangeKind::Created,
        };
        let json = serde_json::to_value(&ev).unwrap();
        assert_eq!(json["type"], "doc_changed");
        assert_eq!(json["change"], "created");

        let ev = KernelEvent::LinksChanged {
            rel_path: "b.md".into(),
        };
        let json = serde_json::to_value(&ev).unwrap();
        assert_eq!(json["type"], "links_changed");
        assert_eq!(json["rel_path"], "b.md");
    }
}

#[cfg(test)]
mod wire_name_tests {
    use super::*;

    /// 变体与 `KERNEL_EVENT_NAMES` 必须一一对应：manifest 的 `events` 校验依赖它。
    #[test]
    fn every_variant_has_a_registered_wire_name() {
        let samples = [
            KernelEvent::IndexProgress {
                done: 0,
                total: 0,
                run_id: None,
            },
            KernelEvent::IndexReady {
                docs: 0,
                blocks: 0,
                run_id: None,
            },
            KernelEvent::IndexError {
                rel_path: String::new(),
                message: String::new(),
                run_id: None,
            },
            KernelEvent::DocChanged {
                rel_path: String::new(),
                change: ChangeKind::Modified,
            },
            KernelEvent::LinksChanged {
                rel_path: String::new(),
            },
            KernelEvent::DocsChanged,
            KernelEvent::ExportProgress {
                phase: String::new(),
                pct: 0,
                run_id: None,
            },
            KernelEvent::ExportDone {
                path: String::new(),
                format: String::new(),
                run_id: None,
            },
        ];
        let mut names: Vec<&str> = samples.iter().map(|e| e.wire_name()).collect();
        names.sort_unstable();
        let mut expected: Vec<&str> = KERNEL_EVENT_NAMES.to_vec();
        expected.sort_unstable();
        assert_eq!(names, expected);
    }
}
