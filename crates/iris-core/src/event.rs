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
    },
    IndexReady {
        docs: usize,
        blocks: usize,
    },
    IndexError {
        rel_path: String,
        message: String,
    },
    DocChanged {
        rel_path: String,
        change: ChangeKind,
    },
    /// 链接/反链失效（S1）；rel_path 为来源或受影响目标，订阅者回查。
    LinksChanged {
        rel_path: String,
    },
    /// 文档集合可能变化（目录移动/删除、need_rescan）；订阅者回查 doc_list。
    DocsChanged,
    /// 导出进度（M3 S2；phase = prepare/filter/pandoc/typst/write，pct 0–100 单调）。
    /// `render` 不在内核发射——mermaid 预渲染在**外壳侧**（collectExportAssets）完成，
    /// 不产生内核进度事件；此前注释里的 `render` 与 commands.md 事件载荷都不一致。
    ExportProgress {
        phase: String,
        pct: u8,
    },
    /// 导出完成（M3 S2）；失败不发本事件，以命令错误为准。
    ExportDone {
        path: String,
        format: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Created,
    Modified,
    Deleted,
}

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
    run: impl FnOnce(&mut dyn FnMut(usize, usize)) -> R,
) -> R {
    let (tx, rx) = std::sync::mpsc::channel::<(usize, usize)>();
    let handle = std::thread::Builder::new()
        .name("iris-progress".into())
        .spawn(move || {
            while let Ok((done, total)) = rx.recv() {
                sink(KernelEvent::IndexProgress { done, total });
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
