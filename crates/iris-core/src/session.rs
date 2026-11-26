//! 会话状态：替代进程级 `CURRENT_ROOT`，让每个窗口/测试拥有独立 vault。
//!
//! 内核保持无 UI 依赖；会话只持有 `VaultSession` + 派生索引 + 监听器，
//! 事件经 `EventSink` 汇出（外壳桥接到 Tauri 事件）。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::error::CoreError;
use crate::event::{EventSink, KernelEvent, SelfWriteLog, null_sink};
use crate::index::{IndexStatus, Indexer};
use crate::model::Actor;
use crate::vault::{DocMeta, VaultInfo, VaultSession};
use crate::watcher::WatcherHandle;
use crate::write::WriteResult;

#[derive(Default)]
pub struct Session {
    vault: Option<VaultSession>,
    index: Option<Arc<Mutex<Indexer>>>,
    watcher: Option<WatcherHandle>,
    self_writes: Option<Arc<SelfWriteLog>>,
    sink: Option<EventSink>,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// 外壳注入事件汇（Tauri emit）；未注入时事件丢弃。
    pub fn attach_sink(&mut self, sink: EventSink) {
        self.sink = Some(sink);
    }

    fn sink(&self) -> EventSink {
        self.sink.clone().unwrap_or_else(null_sink)
    }

    fn self_writes(&self) -> Arc<SelfWriteLog> {
        self.self_writes.clone().unwrap_or_default()
    }

    /// 打开并替换当前 vault：扫描 + 索引对账 + 启动监听；失败保留旧会话。
    pub fn open_vault(&mut self, root: &str) -> Result<VaultInfo, CoreError> {
        let (vault, info) = VaultSession::open(root)?;
        let sink = self.sink();

        // 派生索引：建库/校验 schema/清过期临时文件，然后与磁盘对账
        let mut indexer = Indexer::open(PathBuf::from(root).as_path())?;
        let mut progress = |done: usize, total: usize| {
            sink(KernelEvent::IndexProgress { done, total });
        };
        let status = indexer.reconcile(PathBuf::from(root).as_path(), &info.docs, &mut progress)?;
        let index = Arc::new(Mutex::new(indexer));

        // 监听（对账之后启动，避免与首建竞态）
        let self_writes = SelfWriteLog::new();
        let watcher = crate::watcher::start(
            PathBuf::from(root),
            index.clone(),
            self_writes.clone(),
            sink.clone(),
        )?;

        sink(KernelEvent::IndexReady {
            docs: status.docs,
            blocks: status.blocks,
        });

        self.vault = Some(vault);
        self.index = Some(index);
        self.watcher = Some(watcher);
        self.self_writes = Some(self_writes);
        Ok(info)
    }

    pub fn vault(&self) -> Result<&VaultSession, CoreError> {
        self.vault.as_ref().ok_or(CoreError::VaultNotFound)
    }

    pub fn has_vault(&self) -> bool {
        self.vault.is_some()
    }

    fn index(&self) -> Result<Arc<Mutex<Indexer>>, CoreError> {
        self.index.clone().ok_or(CoreError::VaultNotFound)
    }

    /// 写入闸门 + 自写登记 + 立即索引（S3 §4.4：保存后直接 index_file，不漏更新）。
    pub fn save_doc(
        &self,
        rel_path: &str,
        content: &str,
        expected_hash: &str,
        actor: &Actor,
    ) -> Result<WriteResult, CoreError> {
        let root = self.vault()?.root_string();
        let result = crate::write::write_doc(&root, rel_path, content, Some(expected_hash), actor)?;
        self.after_write(rel_path, &result.hash);
        Ok(result)
    }

    /// 新建：must-not-exist 语义 + 自写登记 + 立即索引。
    pub fn create_doc(
        &self,
        folder: &str,
        name: &str,
        content: &str,
    ) -> Result<(String, WriteResult), CoreError> {
        let root = self.vault()?.root_string();
        let (rel_path, result) = crate::write::create_doc(&root, folder, name, content)?;
        self.after_write(&rel_path, &result.hash);
        Ok((rel_path, result))
    }

    fn after_write(&self, rel_path: &str, hash: &str) {
        let self_writes = self.self_writes();
        self_writes.note(rel_path, hash);
        let sink = self.sink();
        let Ok(index) = self.index() else { return };
        let Ok(mut idx) = index.lock() else { return };
        let Ok(root) = self.vault().map(|v| v.root_string()) else {
            return;
        };
        if let Ok(outcome) = idx.index_file(&root, rel_path)
            && let Some(message) = outcome.parse_error
        {
            sink(KernelEvent::IndexError {
                rel_path: rel_path.to_string(),
                message,
            });
        }
    }

    /// 全量重建（index.rebuild）：进度事件 + 完成事件。
    pub fn rebuild_index(&self) -> Result<IndexStatus, CoreError> {
        let root = PathBuf::from(self.vault()?.root_string());
        let index = self.index()?;
        let sink = self.sink();
        let mut progress = |done: usize, total: usize| {
            sink(KernelEvent::IndexProgress { done, total });
        };
        let status = {
            let mut idx = index
                .lock()
                .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
            idx.rebuild(&root, &mut progress)?
        };
        sink(KernelEvent::IndexReady {
            docs: status.docs,
            blocks: status.blocks,
        });
        Ok(status)
    }

    pub fn index_status(&self) -> Result<IndexStatus, CoreError> {
        let index = self.index()?;
        let idx = index
            .lock()
            .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
        Ok(idx.status())
    }

    /// 查询 = 真相：文档清单走索引（树刷新、⌘P 数据源）。
    pub fn doc_list(&self) -> Result<Vec<DocMeta>, CoreError> {
        let index = self.index()?;
        let idx = index
            .lock()
            .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
        idx.doc_list()
    }

    pub fn parse_errors(&self) -> Result<Vec<(String, String)>, CoreError> {
        let index = self.index()?;
        let idx = index
            .lock()
            .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
        idx.parse_errors()
    }
}

#[cfg(test)]
mod tests {
    fn unique_suffix() -> String {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        format!(
            "{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        )
    }

    use super::Session;
    use crate::event::{KernelEvent, SelfWriteLog};
    use crate::model::Actor;
    use std::fs;
    use std::sync::{Arc, Mutex};

    fn temp_vault() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("iris-session-{}", unique_suffix()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), b"# a").unwrap();
        root
    }

    #[test]
    fn no_vault_is_reported() {
        let session = Session::new();
        assert!(!session.has_vault());
        assert_eq!(session.vault().unwrap_err().code(), "VAULT_NOT_FOUND");
    }

    #[test]
    fn open_replaces_vault_and_reads() {
        let root = temp_vault();
        let mut session = Session::new();
        let info = session.open_vault(root.to_str().unwrap()).unwrap();
        assert_eq!(info.docs.len(), 1);
        assert!(session.has_vault());
        assert_eq!(
            session.vault().unwrap().read_doc("a.md").unwrap().text,
            "# a"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn open_indexes_and_lists() {
        let root = temp_vault();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let status = session.index_status().unwrap();
        assert_eq!(status.docs, 1);
        assert!(status.blocks >= 1);
        assert_eq!(session.doc_list().unwrap().len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn save_indexes_immediately_and_filters_self_write() {
        let root = temp_vault();
        let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let events2 = events.clone();
        let mut session = Session::new();
        session.attach_sink(Arc::new(move |ev| {
            events2.lock().unwrap().push(ev);
        }));
        session.open_vault(root.to_str().unwrap()).unwrap();
        events.lock().unwrap().clear();

        let doc = session.vault().unwrap().read_doc("a.md").unwrap();
        let result = session
            .save_doc("a.md", "# a\n\n新内容", &doc.hash, &Actor::Editor)
            .unwrap();
        assert_ne!(result.hash, doc.hash);
        // 保存后立即进索引
        assert_eq!(session.index_status().unwrap().docs, 1);
        // 自写不产生 doc.changed
        let has_doc_changed = events
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, KernelEvent::DocChanged { .. }));
        assert!(!has_doc_changed);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn self_write_log_shared_semantics() {
        // 与 watcher 共享的记录：note 后 hash 相同应被消费
        let log = SelfWriteLog::new();
        log.note("a.md", "h");
        assert!(log.consume_if_match("a.md", "h"));
    }
}
