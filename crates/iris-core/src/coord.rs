//! 会话锁与索引句柄的协调（v0.13.0 / M6-2）。
//!
//! 两把锁：**Session 锁**只保护会话状态（取到 handle / 快照即释放）；**索引锁**只保护
//! `Indexer`。领域函数不持锁、签名不出现锁类型；锁内只取 handle，重活放锁外
//! （ADR-0049，见 docs/decisions.md）。

use std::sync::{Arc, Mutex, MutexGuard};

use crate::error::CoreError;
use crate::index::Indexer;
use crate::session::Session;

/// 索引句柄：`Arc<Mutex<Indexer>>` 的 newtype。领域函数只接收它，签名不出现锁类型。
#[derive(Clone)]
pub struct IndexHandle(Arc<Mutex<Indexer>>);

impl IndexHandle {
    /// 从 `Indexer` 直接建句柄（开库、watcher 启动）。
    pub fn from_indexer(indexer: Indexer) -> Self {
        Self(Arc::new(Mutex::new(indexer)))
    }

    /// 从既有 `Arc<Mutex<Indexer>>` 建句柄（迁移期与测试夹具用；当前生产路径都走 `from_indexer`）。
    pub fn from_arc(arc: Arc<Mutex<Indexer>>) -> Self {
        Self(arc)
    }

    /// 取索引锁；毒化 → `CoreError::Internal("索引锁损坏")`。
    pub fn lock(&self) -> Result<MutexGuard<'_, Indexer>, CoreError> {
        self.0
            .lock()
            .map_err(|_| CoreError::Internal("索引锁损坏".into()))
    }

    /// 试取索引锁（不阻塞）：锁被占或毒化都算 `Err`。测试与进度回调用。
    pub fn try_lock(&self) -> Result<MutexGuard<'_, Indexer>, CoreError> {
        self.0
            .try_lock()
            .map_err(|_| CoreError::Internal("索引锁不可用".into()))
    }
}

/// 取会话锁；毒化 → `CoreError::Internal("会话锁损坏")`。
pub fn lock_session(session: &Mutex<Session>) -> Result<MutexGuard<'_, Session>, CoreError> {
    session
        .lock()
        .map_err(|_| CoreError::Internal("会话锁损坏".into()))
}

/// 取会话锁，毒化也取内层值（`attach_event_bridge` 的既有口径：仍要挂事件桥）。
pub fn lock_session_ignoring_poison(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(|e| e.into_inner())
}
