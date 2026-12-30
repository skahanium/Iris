//! 会话状态：替代进程级 `CURRENT_ROOT`，让每个窗口/测试拥有独立 vault。
//!
//! 内核保持无 UI 依赖；会话只持有 `VaultSession` + 派生索引 + 监听器，
//! 事件经 `EventSink` 汇出（外壳桥接到 Tauri 事件）。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;

use crate::coord::IndexHandle;
use crate::error::CoreError;
use crate::event::{EventSink, KernelEvent, SelfWriteLog, null_sink};
use crate::index::{
    BATCH_FILES, BlockRecord, IndexStatus, Indexer, LinkCandidate, LinkRecord, OutlineItem,
};
use crate::model::Actor;
use crate::parser::{Block, BlockKind, is_valid_block_id, parse_doc};
use crate::rename::{
    RenameResult, RewriteMode, RewriteResult, rewrite_document, split_path, validate_new_folder,
    validate_new_name,
};
use crate::resolver::AssetRef;
use crate::vault::{DocMeta, VaultInfo, VaultSession};
use crate::watcher::WatcherHandle;
use crate::write::WriteResult;

/// `property.set` 写回结果（commands 冻结返回 `{hash, key, value}` 的内核形态）。
#[derive(Debug, Clone, Serialize)]
pub struct PropertySetResult {
    pub hash: String,
    pub value: crate::properties::PropertyValue,
}

/// `ext.set` / `ext.remove` 的结果（M6-8E）：`written == false` 表示文本无变化、未写盘；
/// `hash` 为当前磁盘原始字节的 blake3。
#[derive(Debug, Clone, Serialize)]
pub struct PluginExtResult {
    pub hash: String,
    pub written: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FreezeResult {
    pub rel_path: String,
    pub block_id: String,
    pub snapshot: String,
    pub hash: String,
    pub mtime_ms: i64,
}

/// 只读命令所需的最小状态（v0.11.9 拆锁）：索引句柄（`None` = 索引降级）与 vault 根。
pub type ReadParts = (Option<IndexHandle>, String);

#[derive(Default)]
pub struct Session {
    vault: Option<VaultSession>,
    index: Option<IndexHandle>,
    index_unavailable_reason: Option<String>,
    watcher: Option<WatcherHandle>,
    /// 待回收的旧 watcher（v0.11.9）：`open_vault` 只置停止位并挪到这里，
    /// join 由调用方在**释放 session 锁之后**经 `take_retired_watchers` 触发。
    retired_watchers: Vec<WatcherHandle>,
    self_writes: Option<Arc<SelfWriteLog>>,
    sink: Option<EventSink>,
    /// dialect 只读模式原因（spec §2.7）：Some 时全部 vault 写命令拒绝
    read_only_reason: Option<String>,
    /// 开库代数（M6-7C）：每次开库尝试 +1；候选提交时必须与当前代数一致。
    open_epoch: u64,
}

/// 应用支持的方言版本（spec §2.7 `dialect` 字段；v0.5.0 = dialect 1）。
pub const SUPPORTED_DIALECT: i64 = 1;

/// 候选期事件闸门（M6-7C）：提交前丢弃候选库的事件，提交后转发到会话事件汇。
///
/// 候选监听器在提交点之前就在跑（消除「扫描完成 → 开始监听」的漏事件窗口），但它的事件
/// 讲的是一个还没安装的库——闸门把它们丢掉，提交时再打开。
#[derive(Clone, Default)]
struct EventGate {
    target: Arc<Mutex<Option<EventSink>>>,
    /// 候选期缓存的逐文件事件（提交后按序重放）。只存 `doc.changed` / `index.error`：
    /// 全库失效由提交时的 `docs.changed` + `links.changed` 兜底；超上限即丢弃。
    buffered: Arc<Mutex<Vec<KernelEvent>>>,
}

impl EventGate {
    const CAP: usize = 256;

    fn sink(&self) -> EventSink {
        let gate = self.clone();
        Arc::new(move |ev: KernelEvent| {
            let target = gate
                .target
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            match target {
                Some(sink) => sink(ev),
                None => {
                    if matches!(
                        ev,
                        KernelEvent::DocChanged { .. } | KernelEvent::IndexError { .. }
                    ) {
                        let mut buffered = gate.buffered.lock().unwrap_or_else(|e| e.into_inner());
                        if buffered.len() < Self::CAP {
                            buffered.push(ev);
                        }
                    }
                }
            }
        })
    }

    /// 打开闸门：先接上会话事件汇，再按序重放候选期缓存的事件。
    ///
    /// 候选期外部改写会进候选索引，但逐文件 `doc.changed` 不能丢——外壳的外部修改 / 冲突
    /// 检测依赖 `relPath`（commands.md 事件表）。
    fn open(&self, sink: EventSink) {
        let replay = {
            let mut target = self.target.lock().unwrap_or_else(|e| e.into_inner());
            let mut buffered = self.buffered.lock().unwrap_or_else(|e| e.into_inner());
            *target = Some(sink.clone());
            std::mem::take(&mut *buffered)
        };
        for ev in replay {
            sink(ev);
        }
    }
}

/// dialect 只读判定（spec §2.7 / M3 S1）：高于支持 → 只读打开 + 告警；低于支持 → 提示迁移。
/// 返回 `Some(原因)` 即只读。纯函数：候选期算好，提交时才装进 session。
fn dialect_read_only(root: &Path, info: &mut VaultInfo) -> Option<String> {
    let registry = crate::properties::load_registry(root);
    if registry.dialect_unparsed {
        // fail-closed：dialect 键存在但无法解析 → 未知方言，按只读打开并告警
        let reason =
            "iris.yaml 的 dialect 无法解析（未知方言版本）：只读模式，修正 iris.yaml 后再写入"
                .to_string();
        info.warnings.push(crate::vault::ScanWarning {
            kind: crate::vault::ScanWarningKind::Dialect,
            path: "iris.yaml".to_string(),
            message: reason.clone(),
        });
        return Some(reason);
    }
    if let Some(d) = registry.dialect {
        if d > SUPPORTED_DIALECT {
            let reason = format!(
                "vault dialect {d} 高于应用支持 {SUPPORTED_DIALECT}：只读模式，升级 Iris 后再写入"
            );
            info.warnings.push(crate::vault::ScanWarning {
                kind: crate::vault::ScanWarningKind::Dialect,
                path: "iris.yaml".to_string(),
                message: reason.clone(),
            });
            return Some(reason);
        }
        if d < SUPPORTED_DIALECT {
            info.warnings.push(crate::vault::ScanWarning {
                kind: crate::vault::ScanWarningKind::Dialect,
                path: "iris.yaml".to_string(),
                message: format!(
                    "vault dialect {d} 低于应用支持 {SUPPORTED_DIALECT}，建议迁移；不自动改写"
                ),
            });
        }
    }
    None
}

/// 开库候选（M6-7C）：候选 vault / 索引 / 监听器全部在 session 锁外构建，提交点前一个
/// 字节都不进 session。
///
/// `Drop` 停候选监听器：取消、超时、失败都不留候选；旧库与首次开库的「无 vault」状态
/// 都不受影响。
pub struct PendingVault {
    root: PathBuf,
    epoch: u64,
    /// 与当前已打开的 vault 是同一个 root：候选不另起监听器，提交时保留现监听器与自写记录
    /// （它们本就在监听这个 root、写同一个索引库）。
    same_root: bool,
    vault: Option<VaultSession>,
    info: Option<VaultInfo>,
    index: Option<IndexHandle>,
    unavailable_reason: Option<String>,
    watcher: Option<WatcherHandle>,
    self_writes: Option<Arc<SelfWriteLog>>,
    gate: EventGate,
    read_only_reason: Option<String>,
    docs: Vec<DocMeta>,
}

impl PendingVault {
    /// 构建候选（锁外）：校验 → 清临时文件 → 开索引 → 起监听 → 扫描。
    ///
    /// 监听先于扫描启动：扫描期间候选索引锁住排队事件，消除漏事件窗口；候选期事件走闸门，
    /// 不进会话。
    pub fn prepare(
        root: &str,
        epoch: u64,
        cancel: Option<&crate::run::CancelToken>,
    ) -> Result<Self, CoreError> {
        Self::prepare_with(root, epoch, cancel, false)
    }

    /// `same_root`：目标就是当前已打开的 vault（调用方在 session 锁内比对 canonical 路径）。
    /// 此时不另起候选监听器——现有监听器已覆盖这个 root，再起一个只会双写同一索引库。
    pub fn prepare_with(
        root: &str,
        epoch: u64,
        cancel: Option<&crate::run::CancelToken>,
        same_root: bool,
    ) -> Result<Self, CoreError> {
        crate::index::checkpoint(cancel)?;
        crate::vault::validate_root(root)?;
        // 崩溃恢复：由 session 统一清理 .iris/tmp/；索引不可用时也要执行。
        crate::write::cleanup_temp_files(root);
        let root_path = PathBuf::from(root);
        let self_writes = SelfWriteLog::new();
        let gate = EventGate::default();
        let mut me = PendingVault {
            root: root_path.clone(),
            epoch,
            same_root,
            vault: None,
            info: None,
            index: None,
            unavailable_reason: None,
            watcher: None,
            self_writes: Some(self_writes.clone()),
            gate,
            read_only_reason: None,
            docs: Vec::new(),
        };
        match Indexer::open(&root_path) {
            Ok(indexer) => {
                let arc = IndexHandle::from_indexer(indexer);
                let watcher = if same_root {
                    None
                } else {
                    Some(crate::watcher::start(
                        root_path.clone(),
                        arc.clone(),
                        self_writes,
                        me.gate.sink(),
                    )?)
                };
                let (vault, mut info) = VaultSession::open(root)?;
                crate::index::checkpoint(cancel)?;
                me.read_only_reason = dialect_read_only(&root_path, &mut info);
                me.docs = info.docs.clone();
                me.index = Some(arc);
                me.watcher = watcher;
                me.vault = Some(vault);
                me.info = Some(info);
            }
            Err(e) if e.is_index_unavailable() => {
                let (vault, mut info) = VaultSession::open(root)?;
                me.read_only_reason = dialect_read_only(&root_path, &mut info);
                me.unavailable_reason = Some(e.to_string());
                me.docs = info.docs.clone();
                me.vault = Some(vault);
                me.info = Some(info);
            }
            Err(e) => return Err(e),
        }
        Ok(me)
    }

    /// 候选对账（锁外，带取消检查点）。索引不可用时返回 `Ok(None)`。
    ///
    /// 取消 / 超时以 `Err` 返回——调用方必须丢弃候选、不得提交。其它失败按既有口径降级：
    /// 索引是缓存，vault 照常打开。
    pub fn reconcile(
        &mut self,
        cancel: Option<&crate::run::CancelToken>,
    ) -> Result<Option<IndexStatus>, CoreError> {
        let Some(index) = self.index.clone() else {
            return Ok(None);
        };
        let outcome = {
            let mut idx = index.lock()?;
            idx.reconcile_with_cancel(&self.root, &self.docs, &mut |_, _| {}, cancel)
        };
        match outcome {
            Ok(status) => Ok(Some(status)),
            Err(e) if matches!(e, CoreError::RunCancelled | CoreError::RunTimedOut) => Err(e),
            Err(e) => {
                self.unavailable_reason = Some(e.to_string());
                self.index = None;
                if let Some(w) = self.watcher.take() {
                    w.signal_stop();
                }
                Ok(None)
            }
        }
    }

    /// 提交点（session 锁内）：`begin_commit` 做线性化点，然后安装候选。
    ///
    /// 代数不符（更新的开库已开始）时拒绝安装并返回 `UNAVAILABLE`；取消 / 超时在提交点
    /// 之前已经赢得终态时返回 `CANCELLED` / `TIMED_OUT`。
    ///
    /// 失败时候选**不**在本函数内析构：调用方必须在**释放 session 锁之后**再 drop 它
    /// （`Drop` 会 join 候选监听线程，在锁内做会冻结全部 IPC）。
    pub fn commit(
        &mut self,
        session: &mut Session,
        reconciled: Option<IndexStatus>,
        cancel: Option<&crate::run::CancelToken>,
        run_id: Option<&str>,
    ) -> Result<VaultInfo, CoreError> {
        if let Some(token) = cancel {
            token.begin_commit()?;
        }
        let outcome = self.install(session, reconciled, run_id);
        if let Some(token) = cancel {
            match &outcome {
                Ok(_) => token.commit_done(),
                Err(_) => token.fail(),
            }
        }
        outcome
    }

    fn install(
        &mut self,
        session: &mut Session,
        reconciled: Option<IndexStatus>,
        run_id: Option<&str>,
    ) -> Result<VaultInfo, CoreError> {
        if session.open_epoch != self.epoch {
            return Err(CoreError::Unavailable);
        }
        let vault = self
            .vault
            .take()
            .ok_or_else(|| CoreError::Internal("开库候选缺少 vault".into()))?;
        let info = self
            .info
            .take()
            .ok_or_else(|| CoreError::Internal("开库候选缺少扫描结果".into()))?;
        if !self.same_root {
            if let Some(old) = session.watcher.take() {
                old.signal_stop();
                session.retired_watchers.push(old);
            }
            session.watcher = self.watcher.take();
            session.self_writes = self.self_writes.take();
        }
        session.vault = Some(vault);
        session.index = self.index.take();
        session.index_unavailable_reason = self.unavailable_reason.take();
        session.read_only_reason = self.read_only_reason.take();
        self.gate.open(session.sink());
        let sink = session.sink();
        let event_run_id = run_id.map(str::to_string);
        match reconciled {
            Some(status) => sink(KernelEvent::IndexReady {
                docs: status.docs,
                blocks: status.blocks,
                run_id: event_run_id,
            }),
            None => {
                if let Some(reason) = session.index_unavailable_reason.clone() {
                    sink(KernelEvent::IndexError {
                        rel_path: String::new(),
                        message: reason,
                        run_id: event_run_id,
                    });
                }
            }
        }
        // 换库即全库失效：候选期被闸门丢掉的事件由这两条补上。
        sink(KernelEvent::LinksChanged {
            rel_path: String::new(),
        });
        sink(KernelEvent::DocsChanged);
        Ok(info)
    }
}

impl Drop for PendingVault {
    fn drop(&mut self) {
        if let Some(w) = self.watcher.take() {
            w.signal_stop();
        }
    }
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

    /// 打开并替换当前 vault（同步组合；测试 / 内嵌调用）。
    ///
    /// M6-7C：开库分三段——`begin_open`（session 锁内只登记代数）→ `PendingVault::prepare`
    /// 与 `reconcile`（全部在 session 锁外）→ `commit`（提交点才安装）。候选期 session
    /// 保持原状：旧库仍可读，首次开库时仍无 vault。
    pub fn open_vault(&mut self, root: &str) -> Result<VaultInfo, CoreError> {
        let epoch = self.begin_open();
        let same_root = self.is_same_root(root);
        let mut pending = PendingVault::prepare_with(root, epoch, None, same_root)?;
        let reconciled = pending.reconcile(None)?;
        let info = pending.commit(self, reconciled, None, None)?;
        let retired = self.take_retired_watchers();
        drop(retired);
        Ok(info)
    }

    /// 目标是否就是当前已打开的 vault（canonical 路径比对；无法 canonical 时按字面比较）。
    ///
    /// 同 root 重开不需要第二个监听器：现有监听器已在监听它、写同一个索引库。
    pub fn is_same_root(&self, root: &str) -> bool {
        let Some(current) = self.vault.as_ref() else {
            return false;
        };
        match (
            current.root().canonicalize(),
            Path::new(root).canonicalize(),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => current.root() == Path::new(root),
        }
    }

    /// 登记一次开库尝试（session 锁内）：代数 +1，旧库一个字节都不动。
    ///
    /// 代数是提交点的护栏：候选携带它，提交时与当前代数不符即拒绝安装（更新的开库已开始）。
    pub fn begin_open(&mut self) -> u64 {
        self.open_epoch = self.open_epoch.wrapping_add(1);
        self.open_epoch
    }

    /// 取走待回收的旧 watcher（v0.11.9）。调用方**必须在释放 session 锁之后**再让返回值
    /// drop——那时才 join 监听线程。
    pub fn take_retired_watchers(&mut self) -> Vec<crate::watcher::WatcherHandle> {
        std::mem::take(&mut self.retired_watchers)
    }

    pub fn vault(&self) -> Result<&VaultSession, CoreError> {
        self.vault.as_ref().ok_or(CoreError::VaultNotFound)
    }

    pub fn has_vault(&self) -> bool {
        self.vault.is_some()
    }

    pub fn has_index(&self) -> bool {
        self.index.is_some()
    }

    /// dialect 只读闸门（spec §2.7）：只读态下所有 vault 写命令显式拒绝，
    /// 不静默丢弃。`.iris` 本地状态（view.state）与索引重建不受限。
    pub fn ensure_writable(&self) -> Result<(), CoreError> {
        match &self.read_only_reason {
            Some(reason) => Err(CoreError::ReadOnly(reason.clone())),
            None => Ok(()),
        }
    }

    /// 只读 IPC：把 vault 相对附件路径解析为绝对路径（图题注渲染用；前端经
    /// `convertFileSrc` 转 asset URL）。解析失败 / 越界 / 符号链接 → None。
    pub fn asset_url(&self, rel: &str) -> Result<Option<String>, CoreError> {
        asset_url_with(&self.vault()?.root_string(), rel)
    }

    // ==================== M3 S2 导出（spec §2.8） ====================

    /// 只读 IPC：mermaid 围栏清单（key=裸源码内容哈希，source=**裸源码**，不含围栏）。
    /// 与过滤器同口径：先展开嵌入，跨文档嵌入的 mermaid 也要预渲染。
    pub fn export_assets_get(&self, rel_path: &str) -> Result<Vec<(String, String)>, CoreError> {
        export_assets_get_with(&self.vault()?.root_string(), rel_path)
    }

    /// 导出目标校验（spec §2.8）：非空、非目录、父目录存在、扩展名与格式一致、
    /// **不得落在 vault 内**（vault 零写入）、不得覆盖源文档。返回规范化绝对路径。
    fn validate_export_dest(root: &Path, dest: &str, format: &str) -> Result<PathBuf, CoreError> {
        if dest.trim().is_empty() {
            return Err(CoreError::InvalidParams);
        }
        let dest_path = Path::new(dest);
        if dest_path.is_dir() {
            return Err(CoreError::InvalidParams);
        }
        let ext = dest_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != format {
            return Err(CoreError::InvalidParams);
        }
        let parent = dest_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or(CoreError::InvalidParams)?;
        if !parent.is_dir() {
            return Err(CoreError::InvalidParams);
        }
        let parent_canon = parent
            .canonicalize()
            .map_err(|_| CoreError::InvalidParams)?;
        let root_canon = root.canonicalize().map_err(|_| CoreError::InvalidParams)?;
        let full = parent_canon.join(dest_path.file_name().ok_or(CoreError::InvalidParams)?);
        if full.starts_with(&root_canon) {
            // 导出不得写入 vault（会触发 watcher/索引，并破坏「vault 零写入」）
            return Err(CoreError::InvalidParams);
        }
        Ok(full)
    }

    /// `export.*` 长任务所需的最小状态（v0.12.11 / B4）：vault root + 事件汇。
    /// IPC 在 session 锁内取它，随即释放锁；导出本体走 `export_doc_with`。
    pub fn export_parts(&self) -> Result<(String, EventSink), CoreError> {
        Ok((self.vault()?.root_string(), self.sink()))
    }

    /// `export.docx` / `export.pdf` / `export.typst`（commands M3 冻结）。
    /// 导出输入是磁盘文本；vault 零写入（图片与 SVG 落临时目录，Drop 清理）；
    /// 成功发 `export.progress`（单调）与 `export.done`，失败不发 done。
    pub fn export_doc(
        &self,
        rel_path: &str,
        dest: &str,
        format: &str,
        assets: Vec<crate::export::ExportAsset>,
        numbering: bool,
    ) -> Result<(String, String), CoreError> {
        let root = self.vault()?.root_string();
        Self::export_doc_with(
            &root,
            self.sink(),
            rel_path,
            dest,
            format,
            assets,
            numbering,
        )
    }

    /// 导出本体（v0.12.11 / B4）：只依赖 vault root 与事件汇，供 session 锁外执行；
    /// `Session::export_doc` 与 IPC 长任务路径共用。
    #[allow(clippy::too_many_arguments)]
    pub fn export_doc_with(
        root: &str,
        sink: EventSink,
        rel_path: &str,
        dest: &str,
        format: &str,
        assets: Vec<crate::export::ExportAsset>,
        numbering: bool,
    ) -> Result<(String, String), CoreError> {
        Self::export_doc_with_cancel(
            root, sink, rel_path, dest, format, assets, numbering, None, None,
        )
    }

    /// M6-7：带取消令牌的导出版本。令牌只在真正提交目标文件前抢占终态。
    #[allow(clippy::too_many_arguments)]
    pub fn export_doc_with_cancel(
        root: &str,
        sink: EventSink,
        rel_path: &str,
        dest: &str,
        format: &str,
        assets: Vec<crate::export::ExportAsset>,
        numbering: bool,
        cancel: Option<&crate::run::CancelToken>,
        run_id: Option<&str>,
    ) -> Result<(String, String), CoreError> {
        if !matches!(format, "docx" | "pdf" | "typst") {
            return Err(CoreError::InvalidParams);
        }
        let root_path = Path::new(root);
        // M6-7B：读盘与预解析之前先看取消 / 超时，别为已作废的运行白干。
        if let Some(token) = cancel {
            token.check()?;
        }
        let dest_path = Self::validate_export_dest(root_path, dest, format)?;
        let doc = crate::vault::read_doc(root, rel_path)?;
        // 临时目录守卫：任何返回路径都清理（含 Pandoc 校验失败）
        let res_dir = crate::export::ExportTempDir::new("iris-export")?;
        // 随包 Pandoc 版本校验（spec §2.8：失败显式 + 可执行修复指引）
        let pandoc = crate::export::resolve_pandoc()?;
        crate::export::check_pandoc_with(&pandoc, cancel)?;
        // 一次解析复用（spec §2.8「单一解析」）：mermaid 预检与导出共用同一次
        // `expand_embeds_parsed`，避免同一份源文档被解析两次（旧实现预检一次、导出再一次）。
        let (compiled, pre_parsed) =
            crate::export::expand_embeds_parsed(root_path, rel_path, &doc.text)?;
        if let Some(token) = cancel {
            token.check()?;
        }
        // 资源 key 必须覆盖展开稿的全部 mermaid 围栏（与 export_assets_get 同口径）
        let mermaid_keys = match &pre_parsed {
            Some(parsed) => crate::export::mermaid_sources_of(parsed),
            None => crate::export::mermaid_sources(&compiled),
        };
        for (key, _) in mermaid_keys {
            if !assets.iter().any(|a| a.key == key) {
                return Err(CoreError::ExportFailed(format!(
                    "mermaid 资源缺失：{key}（先经 export_assets_get 渲染并随 assets 提交）"
                )));
            }
        }
        let event_run_id = run_id.map(str::to_string);
        sink(KernelEvent::ExportProgress {
            phase: "prepare".into(),
            pct: 10,
            run_id: event_run_id.clone(),
        });
        let mut progress = |phase: &str, pct: u8| {
            sink(KernelEvent::ExportProgress {
                phase: phase.to_string(),
                pct,
                run_id: event_run_id.clone(),
            });
        };
        let job = crate::export::ExportJob {
            pandoc: &pandoc,
            root: root_path,
            doc_path: rel_path,
            text: &doc.text,
            dest: &dest_path,
            assets: &assets,
            resource_dir: res_dir.path(),
            numbering,
            pre: Some(crate::export::ExportPre {
                compiled: &compiled,
                parsed: pre_parsed.as_ref(),
            }),
            cancel,
        };
        let result = match format {
            "docx" => crate::export::export_docx(job, &mut progress),
            #[cfg(feature = "export-pdf")]
            "pdf" => crate::export::export_pdf(job, &mut progress),
            #[cfg(not(feature = "export-pdf"))]
            "pdf" => Err(CoreError::ExportDependency(
                "本构建未启用 export-pdf 特性：PDF 导出不可用（docx / typst 源仍可导出）".into(),
            )),
            _ => crate::export::export_typst(job, &mut progress),
        };
        result?;
        sink(KernelEvent::ExportProgress {
            phase: "write".into(),
            pct: 100,
            run_id: event_run_id.clone(),
        });
        let path = dest_path.to_string_lossy().to_string();
        sink(KernelEvent::ExportDone {
            path: path.clone(),
            format: format.to_string(),
            run_id: event_run_id,
        });
        Ok((path, format.to_string()))
    }

    fn index(&self) -> Result<IndexHandle, CoreError> {
        if self.vault.is_none() {
            return Err(CoreError::VaultNotFound);
        }
        self.index.clone().ok_or_else(|| {
            CoreError::IndexUnavailable(
                self.index_unavailable_reason
                    .clone()
                    .unwrap_or_else(|| "索引不可用".into()),
            )
        })
    }

    /// 写入闸门 + 自写登记 + 立即索引（S3 §4.4：保存后直接 index_file，不漏更新）。
    pub fn save_doc(
        &self,
        rel_path: &str,
        content: &str,
        expected_hash: &str,
        actor: &Actor,
    ) -> Result<WriteResult, CoreError> {
        self.ensure_writable()?;
        let root = self.vault()?.root_string();
        let result = crate::write::write_doc(&root, rel_path, content, Some(expected_hash), actor)?;
        self.after_write(
            rel_path,
            &result.hash,
            result.bytes.clone(),
            result.mtime_ms,
        );
        Ok(result)
    }

    /// v0.15.0（doc.saveAsset）：剪贴板图片经写入闸门原子落盘到目标文档同级 `assets/`。
    /// 返回 vault 相对路径；不触索引（非 .md），成功后发 DocsChanged 让外壳刷新文件树。
    pub fn save_asset(
        &self,
        doc: &str,
        ext: &str,
        bytes: &[u8],
        actor: &Actor,
    ) -> Result<String, CoreError> {
        self.ensure_writable()?;
        let root = self.vault()?.root_string();
        let path = crate::write::write_asset(&root, doc, ext, bytes, actor)?;
        let sink = self.sink();
        sink(KernelEvent::DocsChanged);
        Ok(path)
    }

    /// R1：冻结块身份。文本块在行尾追加 ` ^id`；非文本块在块后追加独立行 `^id`。
    /// 已有有效 ID 幂等返回；重复/冲突候选按普通文本保留旧 token 并重新分配
    /// 新的全库唯一 ID（spec §2.3）。
    pub fn freeze_block(&self, rel_path: &str, address: &str) -> Result<FreezeResult, CoreError> {
        self.ensure_writable()?;
        let (heading, ordinal) = parse_block_address(address)?;
        let vault = self.vault()?;
        let doc = vault.read_doc(rel_path)?;
        let parsed = parse_doc(&doc.text);
        let block = parsed
            .blocks
            .iter()
            .find(|b| b.heading_index == heading && b.ordinal == ordinal)
            .ok_or(CoreError::NotFound)?;
        let snapshot = crate::resolver::block_snapshot(&block.text);
        let snapshot_keep_id = crate::resolver::block_snapshot_keep_id(&block.text);

        if let Some(existing) = block.block_id.as_ref() {
            let effective = {
                let index = self.index()?;
                let idx = index
                    .lock()
                    .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
                idx.has_effective_block_id(&existing.id)?
            };
            if effective {
                return Ok(FreezeResult {
                    rel_path: rel_path.to_string(),
                    block_id: existing.id.clone(),
                    snapshot,
                    hash: doc.hash,
                    mtime_ms: doc.mtime_ms,
                });
            }
            // 重复/非法候选按普通文本处理（spec §2.3）：不信任旧标记，
            // 继续分配新的全库唯一 ID 并追加；旧 token 留在正文中。
        }

        let snapshot = if block.block_id.is_some() {
            snapshot_keep_id
        } else {
            snapshot
        };
        let id = {
            let index = self.index()?;
            let idx = index
                .lock()
                .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
            allocate_block_id(&idx, rel_path, &block.text)?
        };
        let (at, marker) = id_insertion(block, &id)?;
        let mut content = doc.text.clone();
        content.insert_str(at, &marker);
        let result = crate::write::write_doc(
            &vault.root_string(),
            rel_path,
            &content,
            Some(&doc.hash),
            &Actor::User,
        )?;
        let hash = result.hash.clone();
        self.after_write(rel_path, &hash, result.bytes, result.mtime_ms);
        Ok(FreezeResult {
            rel_path: rel_path.to_string(),
            block_id: id,
            snapshot,
            hash,
            mtime_ms: result.mtime_ms,
        })
    }

    /// 新建：must-not-exist 语义 + 自写登记 + 立即索引（写入者缺省 `Actor::User`）。
    pub fn create_doc(
        &self,
        folder: &str,
        name: &str,
        content: &str,
    ) -> Result<(String, WriteResult), CoreError> {
        self.create_doc_with_actor(folder, name, content, &Actor::User)
    }

    /// 同 [`Session::create_doc`]，但写入者由调用方给出（M6-8D：插件创建文档记
    /// `Actor::Plugin`）。
    pub fn create_doc_with_actor(
        &self,
        folder: &str,
        name: &str,
        content: &str,
        actor: &Actor,
    ) -> Result<(String, WriteResult), CoreError> {
        self.ensure_writable()?;
        let root = self.vault()?.root_string();
        let (rel_path, result) =
            crate::write::create_doc_with_actor(&root, folder, name, content, actor)?;
        self.after_write(
            &rel_path,
            &result.hash,
            result.bytes.clone(),
            result.mtime_ms,
        );
        Ok((rel_path, result))
    }

    /// 新建文件夹：显式写入命令；成功后发 DocsChanged，避免索引降级时前端无事件。
    pub fn create_folder(&self, parent: &str, name: &str) -> Result<String, CoreError> {
        self.ensure_writable()?;
        let root = self.vault()?.root_string();
        let rel_path = crate::write::create_folder(&root, parent, name, &Actor::User)?;
        let sink = self.sink();
        sink(KernelEvent::DocsChanged);
        Ok(rel_path)
    }

    /// S5：重命名文件并重写入链；文件已改名即成功，改链失败进 `partial/failed`。
    pub fn rename_doc(&self, path: &str, new_name: &str) -> Result<RenameResult, CoreError> {
        self.ensure_writable()?;
        let name = validate_new_name(new_name)?;
        let (dir, _) = split_path(path);
        let new_path = if dir.is_empty() {
            name
        } else {
            format!("{dir}/{name}")
        };
        self.relocate_doc(path, &new_path, false)
    }

    /// S5：移动文件并重写入链 + 被移文档出链重定基。
    pub fn move_doc(&self, path: &str, new_folder: &str) -> Result<RenameResult, CoreError> {
        self.ensure_writable()?;
        let folder = validate_new_folder(new_folder)?;
        let (_, name) = split_path(path);
        let new_path = if folder.is_empty() {
            name.to_string()
        } else {
            format!("{folder}/{name}")
        };
        self.relocate_doc(path, &new_path, true)
    }

    /// v0.11.0（ADR-0037）：删除笔记（物理删除，不可恢复）。
    ///
    /// 写入闸门（v0.11.4 补齐 spec I9）：`ensure_writable`（vault 可写）+ `validate_doc_rel`
    /// （路径安全）+ `expected_hash` 前置条件 + `actor` 审计归因。此前 `commands.md` /
    /// `commands.rs` 的 description / ADR-0037 三处都声称有 actor/expectedHash 闸门，
    /// 实现两者皆无——外部改写后删除会静默销毁较新内容。
    pub fn delete_doc(
        &self,
        path: &str,
        expected_hash: &str,
        actor: &Actor,
    ) -> Result<(), CoreError> {
        self.ensure_writable()?;
        let vault = self.vault()?;
        let root = vault.root_string();
        crate::write::delete_doc(&root, path, expected_hash, actor)?;
        // v0.11.9：毒化/索引不可用不再静默跳过——文件已从磁盘删掉而索引行留着就是幽灵行，
        // 必须让外壳看见（与 after_write 的 IndexError 同范式）。删除本身仍算成功。
        match self.index() {
            Ok(index) => match index.lock() {
                Ok(mut idx) => {
                    let _ = idx.remove_file(path);
                }
                Err(e) => self.sink()(KernelEvent::IndexError {
                    rel_path: path.to_string(),
                    message: format!(
                        "文档已删除，但索引行未移除（索引锁损坏：{e}）；下一次对账会补上"
                    ),
                    run_id: None,
                }),
            },
            Err(e) => self.sink()(KernelEvent::IndexError {
                rel_path: path.to_string(),
                message: format!("文档已删除，但索引行未移除（{e}）；下一次对账会补上"),
                run_id: None,
            }),
        }
        Ok(())
    }

    fn relocate_doc(
        &self,
        path: &str,
        new_path: &str,
        moved: bool,
    ) -> Result<RenameResult, CoreError> {
        if !crate::path::is_md(path) {
            return Err(CoreError::InvalidParams);
        }
        crate::path::validate_link_rel(path)?;
        let vault = self.vault()?;
        let root = vault.root_string();
        let registry = crate::properties::load_registry(Path::new(&root));
        let source = vault.read_doc(path)?;
        if new_path == path {
            return Ok(RenameResult {
                path: new_path.to_string(),
                partial: false,
                rewritten: Vec::new(),
                failed: Vec::new(),
            });
        }
        self.check_relocate_target(&root, path, new_path)?;

        let old_nfc = crate::path::normalize_nfc(path);
        let mut sources = self.link_source_docs(&old_nfc)?;
        // 被移动文档自身由 MoveOutgoing/RenameSelf 单独处理；按 NFC 排除，
        // 避免用户传入 NFD/NFC 别名时把旧路径当作入链来源重复写回。
        sources.retain(|source| crate::path::normalize_nfc(source) != old_nfc);
        sources.sort();
        sources.dedup();

        let mut failed: Vec<String> = Vec::new();
        // (写入目标路径, 新文本, 期望 hash)
        let mut planned: Vec<(String, String, String)> = Vec::new();
        for source_path in sources {
            match vault.read_doc(&source_path) {
                Ok(doc) => {
                    match rewrite_document(
                        &doc.text,
                        &source_path,
                        &source_path,
                        path,
                        new_path,
                        RewriteMode::Incoming,
                        Some(&registry),
                    ) {
                        Some(new_text) => planned.push((source_path, new_text, doc.hash)),
                        None => {
                            // 候选来自 frontmatter note_ref 却没能改写（值形态无法定位）：
                            // 显式记失败，不静默漏改（spec §2.4「部分失败显式、可重试」）。
                            if crate::rename::frontmatter_references(&doc.text, &registry, &old_nfc)
                            {
                                failed.push(source_path);
                            }
                        }
                    }
                }
                Err(_) => failed.push(source_path),
            }
        }
        let mode = if moved {
            RewriteMode::MoveOutgoing
        } else {
            RewriteMode::RenameSelf
        };
        if let Some(new_text) = rewrite_document(
            &source.text,
            path,
            new_path,
            path,
            new_path,
            mode,
            Some(&registry),
        ) {
            planned.push((new_path.to_string(), new_text, source.hash.clone()));
        }

        crate::write::rename_doc_path(&root, path, new_path)?;
        // 视图本地状态以视图路径为键：改名/移动后必须迁移，否则列宽/排序/折叠静默丢失
        // （v0.4.1）。失败不影响改名结果（本地状态是可丢弃缓存）。
        if crate::view::is_view_note(&source.text) {
            let _ = crate::view_state::rename_key(std::path::Path::new(&root), path, new_path);
        }

        // 旧路径索引行先移除：让仍指向旧路径的失败文件立刻显示悬空。
        //
        // v0.11.9：毒化不再静默跳过（跳过会留下旧路径的幽灵行）。
        if let Some(index) = self.index.clone() {
            match index.lock() {
                Ok(mut idx) => {
                    // 索引删除失败不阻断改链（索引是可丢弃缓存；下一次对账会补上）。
                    let changed = idx.remove_file(path).unwrap_or_default();
                    drop(idx);
                    for rel in changed {
                        self.sink()(KernelEvent::LinksChanged { rel_path: rel });
                    }
                }
                Err(e) => self.sink()(KernelEvent::IndexError {
                    rel_path: path.to_string(),
                    message: format!("改链已落盘，但旧路径索引行未移除（索引锁损坏：{e}）"),
                    run_id: None,
                }),
            }
        }

        let mut rewritten: Vec<String> = Vec::new();
        for (dest, text, hash) in planned {
            match crate::write::write_doc(&root, &dest, &text, Some(&hash), &Actor::User) {
                Ok(result) => {
                    self.after_write(&dest, &result.hash, result.bytes, result.mtime_ms);
                    rewritten.push(dest);
                }
                Err(_) => failed.push(dest),
            }
        }

        // 无论被移文档是否改写，都要把新路径本身入索引；同时刷新指向新路径的链接。
        //
        // v0.11.9：index 锁只包住 index_file，emit 移到 drop guard 之后（与本函数
        // 上方 :642-653 的旧路径移除同范式，也与 after_write 同口径）。此前这里的
        // emit 全在 index 锁内——重命名会刷新所有指向新路径的链接，hub 文档可达上百条。
        if let Some(index) = self.index.clone() {
            let result = index
                .lock()
                .map_err(|_| ())
                .and_then(|mut idx| idx.index_file(&root, new_path).map_err(|_| ()));
            match result {
                Ok(outcome) => {
                    if let Some(message) = outcome.parse_error {
                        self.sink()(KernelEvent::IndexError {
                            rel_path: new_path.to_string(),
                            message,
                            run_id: None,
                        });
                    }
                    for rel in outcome.links_changed {
                        self.sink()(KernelEvent::LinksChanged { rel_path: rel });
                    }
                }
                Err(()) => self.sink()(KernelEvent::IndexError {
                    rel_path: new_path.to_string(),
                    message: "重命名已落盘，但索引更新失败（索引锁损坏或索引不可用）".into(),
                    run_id: None,
                }),
            }
        }

        rewritten.sort();
        rewritten.dedup();
        failed.sort();
        failed.dedup();
        self.sink()(KernelEvent::DocsChanged);
        self.sink()(KernelEvent::LinksChanged {
            rel_path: String::new(),
        });
        Ok(RenameResult {
            path: new_path.to_string(),
            partial: !failed.is_empty(),
            rewritten,
            failed,
        })
    }

    /// S5：按已解析目标匹配重写全库入链（幂等；不要求 oldPath 仍存在）。
    pub fn rewrite_links(
        &self,
        old_path: &str,
        new_path: &str,
    ) -> Result<RewriteResult, CoreError> {
        self.ensure_writable()?;
        for path in [old_path, new_path] {
            if !crate::path::is_md(path) {
                return Err(CoreError::InvalidParams);
            }
            crate::path::validate_link_rel(path)?;
        }
        if old_path == new_path {
            return Ok(RewriteResult {
                rewritten: Vec::new(),
                failed: Vec::new(),
            });
        }
        let vault = self.vault()?;
        let root = vault.root_string();
        let registry = crate::properties::load_registry(Path::new(&root));
        let old_nfc = crate::path::normalize_nfc(old_path);
        let mut sources = self.link_source_docs(&old_nfc)?;
        sources.sort();
        sources.dedup();
        let mut rewritten: Vec<String> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        for source_path in sources {
            match vault.read_doc(&source_path) {
                Ok(doc) => {
                    let new_text = rewrite_document(
                        &doc.text,
                        &source_path,
                        &source_path,
                        old_path,
                        new_path,
                        RewriteMode::Incoming,
                        Some(&registry),
                    );
                    let Some(new_text) = new_text else {
                        // 候选来自 frontmatter note_ref 却没能改写：显式记失败，不静默漏改
                        if crate::rename::frontmatter_references(&doc.text, &registry, &old_nfc) {
                            failed.push(source_path);
                        }
                        continue;
                    };
                    match crate::write::write_doc(
                        &root,
                        &source_path,
                        &new_text,
                        Some(&doc.hash),
                        &Actor::User,
                    ) {
                        Ok(result) => {
                            self.after_write(
                                &source_path,
                                &result.hash,
                                result.bytes,
                                result.mtime_ms,
                            );
                            rewritten.push(source_path);
                        }
                        Err(_) => failed.push(source_path),
                    }
                }
                Err(_) => failed.push(source_path),
            }
        }
        rewritten.sort();
        rewritten.dedup();
        failed.sort();
        failed.dedup();
        if failed.is_empty() {
            Ok(RewriteResult { rewritten, failed })
        } else {
            Err(CoreError::PartialRewrite { rewritten, failed })
        }
    }

    /// 找出所有链向 `target_nfc` 的来源文档。
    ///
    /// **始终以磁盘为准**（v0.4.1）：索引可能因 size+mtime 对账假阴性而永久偏离，
    /// 也可能因 watcher 防抖滞后；改链若信任索引，会漏改新入链并返回 `partial: false`
    /// ——用户看到「成功」而链接已悬空。改链是低频操作，全库解析的代价可接受。
    /// 索引结果仅作为并集补充（覆盖磁盘扫描读不到的文件）。
    fn link_source_docs(&self, target_nfc: &str) -> Result<Vec<String>, CoreError> {
        // v0.12.10 / C40：20k rename 实测中位 1.47s（B3 before harness），瓶颈是对全库
        // 逐篇 `read_doc` + `parse_doc` 的单线程扫描。这里按纯函数并行化（与
        // `write_batches` 同一 rayon 用法）；**仍以磁盘为准**、不改为只信索引，语义不变。
        use rayon::prelude::*;
        let vault = self.vault()?;
        let info = crate::vault::scan_vault(vault.root())?;
        let registry = crate::properties::load_registry(vault.root());
        let mut out: Vec<String> = info
            .docs
            .par_iter()
            .filter_map(|doc| {
                let content = vault.read_doc(&doc.rel_path).ok()?;
                let parsed = parse_doc(&content.text);
                let hit = parsed.links.iter().any(|link| {
                    matches!(
                        crate::resolver::resolve_target(
                            &doc.rel_path,
                            &link.target,
                            link.embed
                        ),
                        Ok(Some(resolved)) if resolved.target_doc_nfc == target_nfc
                    )
                }) || crate::rename::frontmatter_references(
                    &content.text,
                    &registry,
                    target_nfc,
                );
                hit.then(|| doc.rel_path.clone())
            })
            .collect();
        // v0.11.9：索引侧补充失败不再静默跳过——跳过会漏改指向目标的入链。
        if let Some(index) = self.index.clone() {
            match index.lock() {
                Ok(idx) => match idx.source_docs_linking_to(target_nfc) {
                    Ok(paths) => {
                        for p in paths {
                            if !out.contains(&p) {
                                out.push(p);
                            }
                        }
                    }
                    Err(e) => self.sink()(KernelEvent::IndexError {
                        rel_path: target_nfc.to_string(),
                        message: format!("改链候选的索引补充失败（{e}）"),
                        run_id: None,
                    }),
                },
                Err(e) => self.sink()(KernelEvent::IndexError {
                    rel_path: target_nfc.to_string(),
                    message: format!("改链候选的索引补充失败（索引锁损坏：{e}）"),
                    run_id: None,
                }),
            }
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// 目标冲突与大小写/归一化别名检查；允许源文件自身（大小写-only 改名）。
    fn check_relocate_target(
        &self,
        root: &str,
        old_path: &str,
        new_path: &str,
    ) -> Result<(), CoreError> {
        let (dir, name) = split_path(new_path);
        if dir.is_empty() {
            if !Path::new(root).is_dir() {
                return Err(CoreError::InvalidPath);
            }
        } else {
            crate::path::resolve_dir_in_root(root, dir).map_err(|e| match e {
                CoreError::NotFound => CoreError::InvalidPath,
                other => other,
            })?;
        }
        let old_real =
            crate::path::resolve_read_target(root, old_path)?.ok_or(CoreError::DocNotFound)?;
        let target = crate::path::resolve_write_target(root, new_path)?;
        let parent = if dir.is_empty() {
            PathBuf::from(root)
        } else {
            crate::path::resolve_rel(root, dir)?
        };
        let wanted = crate::path::normalize_nfc(name).to_lowercase();
        for entry in std::fs::read_dir(&parent)? {
            let entry = entry?;
            let existing = entry.file_name().to_string_lossy().to_string();
            if crate::path::normalize_nfc(&existing).to_lowercase() != wanted {
                continue;
            }
            let same = entry
                .path()
                .canonicalize()
                .map(|p| p == old_real)
                .unwrap_or(false);
            if !same {
                return Err(CoreError::DocExists);
            }
        }
        match std::fs::symlink_metadata(&target) {
            Ok(meta) if meta.file_type().is_symlink() => Err(CoreError::InvalidPath),
            Ok(_) => {
                let same = std::fs::canonicalize(&target)
                    .map(|p| p == old_real)
                    .unwrap_or(false);
                if same {
                    Ok(())
                } else {
                    Err(CoreError::DocExists)
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// 写入后更新索引并发射事件。
    ///
    /// v0.11.8：新增 `bytes` / `mtime_ms` 参数——调用方（六个写入口）手里都握着刚写下去
    /// 的内容，`WriteResult` 又握着 hash 与 mtime，所以索引侧不必再读一遍文件、也不必再
    /// 哈希一遍。此前 `index_file` 的那次整文件读 + 整文件 blake3 是纯冗余。
    ///
    /// v0.12.10 / A68：`bytes` 必须是 `WriteResult.bytes`（实际落盘字节，含 CRLF 编码），
    /// 不再是编辑器的 LF 文本——否则 `documents.size` 会比磁盘小，下次开库误重索引。
    fn after_write(&self, rel_path: &str, hash: &str, bytes: Vec<u8>, mtime_ms: i64) {
        let self_writes = self.self_writes();
        self_writes.note(rel_path, hash);
        let sink = self.sink();
        let Ok(index) = self.index() else {
            // 索引不可用是已知降级；写入本身仍成功。
            return;
        };
        let Ok(root) = self.vault().map(|v| v.root_string()) else {
            return;
        };
        // v0.11.9：index 锁**只**包住 index_file_with，emit 全部移到 drop guard 之后。
        //
        // 此前 `idx` guard 活到函数末尾，三处 `sink(...)` 都在 index 锁内——而 sink 是
        // `app_handle.emit`（JSON 序列化 + 投递到 webview），hub note 保存可能发上百个
        // LinksChanged。emit 期间持 index 锁会阻塞 search / outline / backlinks 等全部
        // 索引读。`relocate_doc:637-645` 早已是正确范式（drop 后 emit），`:659-679` 不是。
        let result = {
            let mut idx = match index.lock() {
                Ok(idx) => idx,
                Err(e) => {
                    sink(KernelEvent::IndexError {
                        rel_path: rel_path.to_string(),
                        message: format!("索引锁损坏：{e}"),
                        run_id: None,
                    });
                    return;
                }
            };
            idx.index_file_with(&root, rel_path, bytes, hash.to_string(), mtime_ms)
        };
        match result {
            Ok(outcome) => {
                if let Some(message) = outcome.parse_error {
                    sink(KernelEvent::IndexError {
                        rel_path: rel_path.to_string(),
                        message,
                        run_id: None,
                    });
                }
                // S3 强化：与 watcher 路径同口径合并——≥2 个受影响文档时发一条空 relPath，
                // 避免 hub note 保存发射上百个事件（watcher.rs:324-332 早已这么做）。
                let mut links_changed = outcome.links_changed;
                if links_changed.len() >= 2 {
                    links_changed = vec![String::new()];
                }
                for changed in links_changed {
                    sink(KernelEvent::LinksChanged { rel_path: changed });
                }
            }
            Err(e) => {
                // 让 watcher 后续事件仍能重试，不被自写过滤吞掉。
                self_writes.clear(rel_path);
                sink(KernelEvent::IndexError {
                    rel_path: rel_path.to_string(),
                    message: format!("保存已落盘，但索引更新失败：{e}"),
                    run_id: None,
                });
            }
        }
    }

    /// 全量重建（index.rebuild）：进度事件 + 完成事件。
    /// 全量内容 hash 校验（v0.4.1）：不受对账时间预算限制，逐篇读内容比对
    /// `documents.hash`，不一致即重索引。用于「怀疑索引与文件真相分叉」时的一次性校正，
    /// 以及 nightly 规模门。
    pub fn verify_index(&self) -> Result<IndexStatus, CoreError> {
        verify_index_with(
            &self.index()?,
            &self.vault()?.root_string(),
            self.sink(),
            None,
            None,
        )
    }

    pub fn rebuild_index(&self) -> Result<IndexStatus, CoreError> {
        rebuild_index_with(
            &self.index()?,
            &self.vault()?.root_string(),
            self.sink(),
            None,
            None,
        )
    }

    pub fn index_status(&self) -> Result<IndexStatus, CoreError> {
        index_status_with(
            &self.vault()?.root_string(),
            self.index.as_ref(),
            self.index_unavailable_reason.clone(),
        )
    }

    /// 查询 = 真相：有索引时走索引；索引不可用时回退到磁盘扫描。
    pub fn doc_list(&self) -> Result<Vec<DocMeta>, CoreError> {
        doc_list_with(&self.vault()?.root_string(), self.index.as_ref())
    }

    /// 只读块查询：只查索引，不回退磁盘。索引不可用时明确 INDEX_UNAVAILABLE。
    pub fn block_get(&self, rel_path: &str, address: &str) -> Result<BlockRecord, CoreError> {
        block_get_with(&self.index()?, rel_path, address)
    }

    /// 只读块查询：按 effective ID；非法 ID 形态直接 INVALID_PARAMS。
    pub fn block_get_by_id(&self, id: &str) -> Result<BlockRecord, CoreError> {
        block_get_by_id_with(&self.index()?, id)
    }

    /// 只读：光标 UTF-16 偏移所在块（S2 block.freeze/copyLink）。
    pub fn block_at(&self, rel_path: &str, offset: usize) -> Result<BlockRecord, CoreError> {
        block_at_with(&self.index()?, rel_path, offset)
    }

    /// 只读：文档大纲（S4 §4.1）。索引不可用时 INDEX_UNAVAILABLE；
    /// 文档不存在 NOT_FOUND；无标题返回空列表。
    pub fn outline(&self, rel_path: &str) -> Result<Vec<OutlineItem>, CoreError> {
        outline_with(&self.index()?, rel_path)
    }

    /// 只读：缺失附件（S4 §4.4）。图片/非 md 链接目标不在磁盘，或路径非法
    /// （逃逸，运行时不跳转）；URL 不算。只读磁盘，索引不可用时仍可用。
    pub fn missing_assets(&self, rel_path: &str) -> Result<Vec<AssetRef>, CoreError> {
        missing_assets_with(&self.vault()?.root_string(), rel_path)
    }

    /// 只读：非法/逃逸的 Markdown 链接（S6 E8）。不读索引，返回 raw + 原目标。
    pub fn invalid_links(&self, rel_path: &str) -> Result<Vec<AssetRef>, CoreError> {
        invalid_links_with(&self.vault()?.root_string(), rel_path)
    }

    /// 只读：文件清单（S5 §4.1）。folder 缺省列全库（含子目录）；附件只列不算索引。
    /// `tags` 从索引装配（`tag:` 过滤，M2 S4）；索引不可用时 tags 为空。
    pub fn file_list(&self, folder: Option<&str>) -> Result<crate::vault::FileList, CoreError> {
        file_list_with(&self.vault()?.root_string(), self.index.as_ref(), folder)
    }

    pub fn doc_exists(&self, rel_path: &str) -> Result<bool, CoreError> {
        if self.index.is_none() {
            let wanted = crate::path::normalize_nfc(rel_path);
            return Ok(crate::vault::scan_vault(self.vault()?.root())?
                .docs
                .iter()
                .any(|d| crate::path::normalize_nfc(&d.rel_path) == wanted));
        }
        let index = self.index()?;
        let idx = index
            .lock()
            .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
        idx.doc_exists(rel_path)
    }

    /// 链接插入用：只有目标键唯一命中时才返回 raw path；NFC 重名视为歧义。
    pub fn doc_path_unique(&self, rel_path: &str) -> Result<Option<String>, CoreError> {
        if self.index.is_none() {
            let wanted = crate::path::normalize_nfc(rel_path);
            let matches: Vec<String> = crate::vault::scan_vault(self.vault()?.root())?
                .docs
                .into_iter()
                .filter(|d| crate::path::normalize_nfc(&d.rel_path) == wanted)
                .map(|d| d.rel_path)
                .collect();
            return Ok(if matches.len() == 1 {
                matches.into_iter().next()
            } else {
                None
            });
        }
        let index = self.index()?;
        let idx = index
            .lock()
            .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
        idx.doc_path_unique(rel_path)
    }

    /// 只读：`[[` 补全候选（S2）。
    pub fn link_candidates(
        &self,
        source_doc: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<LinkCandidate>, CoreError> {
        link_candidates_with(&self.index()?, source_doc, query, limit)
    }

    /// 只读：来源文档的链接（S1 §5）。
    pub fn links_for_source(&self, rel_path: &str) -> Result<Vec<LinkRecord>, CoreError> {
        links_for_source_with(&self.index()?, rel_path)
    }

    /// 只读：目标文档/块的反链（S1 §5）；含悬空记录。
    pub fn backlinks_for(
        &self,
        rel_path: &str,
        block_id: Option<&str>,
    ) -> Result<Vec<LinkRecord>, CoreError> {
        backlinks_for_with(&self.index()?, rel_path, block_id)
    }

    /// 只读：视图清单（M2 S2）：`type: view` 笔记。索引不可用 `INDEX_UNAVAILABLE`。
    pub fn views_list(&self) -> Result<Vec<crate::index::ViewListItem>, CoreError> {
        views_list_with(&self.index()?)
    }

    /// 只读：视图本地状态（M2 S3，ADR-0014）；坏文件/缺失回默认。
    pub fn view_state_get(&self) -> Result<crate::view_state::ViewStateStore, CoreError> {
        view_state_get_with(&self.vault()?.root_string())
    }

    /// 写视图本地状态（M2 S3）：只写 `.iris/view_state.json`，不写 vault。
    pub fn view_state_update(
        &self,
        view_path: &str,
        patch: crate::view_state::ViewStatePatch,
    ) -> Result<crate::view_state::ViewStateStore, CoreError> {
        let vault = self.vault()?;
        // 顺带剪掉孤儿键：索引可用时以 views_list 为准（v0.4.1）。
        let known: Option<Vec<String>> = match self.index.clone() {
            Some(i) => match i.lock() {
                Ok(idx) => idx
                    .views_list()
                    .ok()
                    .map(|views| views.into_iter().map(|v| v.path).collect()),
                Err(_) => None,
            },
            None => None,
        };
        match known {
            Some(known) => {
                crate::view_state::update_store_pruned(vault.root(), view_path, patch, &known)
            }
            None => crate::view_state::update_store(vault.root(), view_path, patch),
        }
    }

    /// 新建视图笔记（M2 S5；v0.4.1 起支持可选 `row_type`）。
    ///
    /// `name` / `folder` / `row_type` 走 §2.5 的 canonical YAML 序列化，避免 `#` 等字符
    /// 被当成注释而让值静默变 null。给了 `row_type` 时模板同时写 `row_type` 与
    /// `where: type = "<row_type>"`，使新建行开箱可用；不给时视图不声明行类型，
    /// `view.addRow` 会显式失败（ADR-0015），界面据此禁用「新建行」。
    pub fn view_create(
        &self,
        folder: &str,
        name: &str,
        row_type: Option<&str>,
    ) -> Result<(String, crate::write::WriteResult), CoreError> {
        self.view_create_with_actor(folder, name, row_type, &Actor::User)
    }

    /// 同 [`Session::view_create`]，但写入者由调用方给出（M6-8D：插件记 `Actor::Plugin`）。
    pub fn view_create_with_actor(
        &self,
        folder: &str,
        name: &str,
        row_type: Option<&str>,
        actor: &Actor,
    ) -> Result<(String, crate::write::WriteResult), CoreError> {
        self.ensure_writable()?;
        let folder = folder.trim().trim_end_matches('/');
        if folder.is_empty() || name.trim().is_empty() {
            return Err(CoreError::InvalidParams);
        }
        let name = name.trim();
        let row_type = row_type.map(str::trim).filter(|t| !t.is_empty());
        if let Some(t) = row_type {
            let registry =
                crate::properties::load_registry(std::path::Path::new(self.vault()?.root()));
            if !registry.is_empty() && !registry.types.contains_key(t) {
                return Err(CoreError::InvalidParams);
            }
        }
        let yaml_name = crate::properties::canonical_scalar_string(name);
        let yaml_folder = crate::properties::canonical_scalar_string(folder);
        let mut fm =
            format!("---\ntype: view\nname: {yaml_name}\nlayout: table\nfolder: {yaml_folder}\n");
        // v0.15.2 步骤 05：模板给**可读示例查询**而不是 `columns: [title]` 空壳——
        // `limit` 让新建即打开也不做全库量级的行集装配，`columns` 保持窄列（spec §2.6）。
        // 排序用 `created desc`（虚字段，本地日期粒度，spec §2.6）：新建行日期更新时排在
        // 旧笔记之前。同日并列由 `title asc` 决定；若同日已有超过 `limit` 且标题更靠前的
        // 行，新建行仍可能落在 `limit` 之外——此时 view.addRow 如实返回 `visible=false`，
        // 界面按既有契约提示并提供打开入口，不假装可见。
        let mut iris = String::from("sort: created desc, title asc\ncolumns: [title]\nlimit: 20\n");
        let mut guide = String::from("示例查询：按创建日期倒序（最近创建的在前），只列前 20 条。");
        if let Some(t) = row_type {
            let yaml_type = crate::properties::canonical_scalar_string(t);
            fm.push_str(&format!("row_type: {yaml_type}\n"));
            // where 与 row_type 保持一致：视图只看该类型，新行也落在该类型。
            iris = format!(
                "where: type = {yaml_type}\nsort: created desc, title asc\ncolumns: [title]\nlimit: 20\n"
            );
            guide.push_str("「新建行」会按 `folder` 新建一篇该类型的笔记。");
        }
        // 引导写在 `iris` 块**之后**：内核把它当视图说明（view_note_model 的 explanation），
        // 界面在表格下方显示；块内保持唯一，磁盘形态不变。
        guide.push_str(
            "改 `where` / `sort` / `columns` / `limit` 后保存，视图立刻按新查询刷新；需要看板时加 `group` 并把 `layout` 改成 `board`。点工具条「编辑源码」即可修改这段查询。",
        );
        fm.push_str("---\n\n```iris\n");
        let content = format!("{fm}{iris}```\n\n{guide}\n");
        self.create_doc_with_actor(folder, name, &content, actor)
    }

    /// 按视图 `folder` 新建行笔记（M2 S5；v0.4.1 起按 ADR-0015 定行类型）。
    ///
    /// 行类型取视图 `row_type`，缺省从 `where` 的 `type =` 唯一候选推导；两者都不可得
    /// （或类型未在注册表声明）时返回 `INVALID_PARAMS`——**绝不创建类型未注册、
    /// 因而属性不可编辑的行**。同时预填顶层 `and` 链上的等值条件。
    /// 返回 `(rel_path, write_result, visible)`：`visible` 表示新行是否进入当前行集。
    pub fn view_add_row(
        &self,
        view_path: &str,
    ) -> Result<(String, crate::write::WriteResult, bool), CoreError> {
        self.view_add_row_with_actor(view_path, &Actor::User)
    }

    /// 同 [`Session::view_add_row`]，但写入者由调用方给出（M6-8D）。
    pub fn view_add_row_with_actor(
        &self,
        view_path: &str,
        actor: &Actor,
    ) -> Result<(String, crate::write::WriteResult, bool), CoreError> {
        self.ensure_writable()?;
        if view_path.trim().is_empty() || !view_path.ends_with(".md") {
            return Err(CoreError::InvalidParams);
        }
        let doc = self.vault()?.read_doc(view_path).map_err(|e| match e {
            CoreError::DocNotFound => CoreError::NotFound,
            CoreError::InvalidPath => CoreError::InvalidParams,
            other => other,
        })?;
        if !crate::view::is_view_note(&doc.text) {
            return Err(CoreError::NotFound);
        }
        let (spec, _errors, _warnings) = crate::view::parse_view_note(&doc.text);
        let folder = spec
            .folder
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .ok_or(CoreError::InvalidParams)?;

        let prefill = crate::view::derive_row_prefill(&spec.query);
        let row_type = spec.row_type.clone().or(prefill.row_type.clone());
        let Some(row_type) = row_type else {
            // 无法确定行类型：显式失败，而不是造一个不可编辑的行（ADR-0015）。
            return Err(CoreError::InvalidParams);
        };
        // 注册表声明了类型却不含该类型 → 拒绝（注册表为空时放行：此时全部笔记都不可类型化写）。
        let registry = crate::properties::load_registry(std::path::Path::new(self.vault()?.root()));
        if !registry.is_empty() && !registry.types.contains_key(&row_type) {
            return Err(CoreError::InvalidParams);
        }

        let mut content = String::from("---\n");
        content.push_str(&format!(
            "type: {}\n",
            crate::properties::canonical_scalar_string(&row_type)
        ));
        for (field, lit) in &prefill.equalities {
            let value = match lit {
                crate::view::Lit::Str(s) => crate::properties::canonical_scalar_string(s),
                crate::view::Lit::Num(n) => n.to_string(),
                crate::view::Lit::Bool(b) => b.to_string(),
                crate::view::Lit::List(_) => continue,
            };
            content.push_str(&format!("{field}: {value}\n"));
        }
        content.push_str("---\n");

        let name = auto_row_name();
        let (rel, write) = self.create_doc_with_actor(folder, &name, &content, actor)?;
        // visible：新建行不保证满足 where 的范围条件（如 rating >= 4），如实回报。
        let visible = self
            .view_query(view_path)
            .map(|r| r.rows.iter().any(|row| row.path == rel))
            .unwrap_or(false);
        Ok((rel, write, visible))
    }

    /// 只读：视图查询（M2 S2，commands 冻结）。
    /// 查询语法错误**不是** IPC 失败：`errors` 非空 + 空行集返回。
    /// 未知 layout 等可降级情形进 `warnings`，不清行集（spec v0.29）。
    /// 非 `type: view` 笔记视同视图不存在（`NOT_FOUND`）。
    ///
    /// v0.4.1：外壳可先取 `view_query_parts` 再调 `view_query_with`，把重活放在
    /// session 锁之外——此前整段查询（读视图笔记 + 全量行集装配 + 求值）都持全局
    /// session 锁，会阻塞 `doc.save` 等全部 IPC，威胁 §4.1「保存 <100ms」。
    pub fn view_query(&self, view_path: &str) -> Result<crate::view::ViewQueryResult, CoreError> {
        let (index, root) = self.view_query_parts()?;
        view_query_with(&index, &root, view_path)
    }

    /// 视图查询所需的最小状态：索引句柄与 vault 根（v0.4.1 锁外求值）。
    ///
    /// `view_note_model` 的最小状态：只要 vault 根（纯文件读，不要求索引可用）。
    pub fn view_note_root(&self) -> Result<String, CoreError> {
        Ok(self.vault()?.root_string())
    }

    /// 视图笔记模型（v0.12.15 / B6b，ADR-0043 决定 7）：与 `view_query` 同级的只读入口。
    pub fn view_note_model(
        &self,
        view_path: &str,
    ) -> Result<crate::view::ViewNoteModel, CoreError> {
        let root = self.view_note_root()?;
        view_note_model_with(&root, view_path)
    }

    pub fn view_query_parts(&self) -> Result<(IndexHandle, String), CoreError> {
        let index = self.index()?;
        let root = self.vault()?.root_string();
        Ok((index, root))
    }

    /// 长任务（重建 / 校验索引）所需的最小状态（v0.11.9 拆锁）：索引句柄、vault 根、事件汇。
    ///
    /// 与 `read_parts` 同范式，差别是**要求索引可用**（这两个命令的 `when` 就是 `HasIndex`）。
    pub fn long_op_parts(&self) -> Result<(IndexHandle, String, EventSink), CoreError> {
        Ok((self.index()?, self.vault()?.root_string(), self.sink()))
    }

    /// 索引不可用原因（v0.11.9：`index_status_with` 的参数）。
    pub fn index_unavailable_reason(&self) -> Option<&str> {
        self.index_unavailable_reason.as_deref()
    }

    /// 只读命令所需的最小状态：索引句柄与 vault 根（v0.11.9 锁外求值）。
    ///
    /// 与 `view_query_parts` 同范式，差别是**不要求索引可用**——`doc_read` /
    /// `asset_url` / `missing_assets` / `invalid_links` / `view_state_get` / `types_get`
    /// 这类只碰 vault 磁盘的只读命令在索引降级时仍须可用。
    ///
    /// 拆锁后调用方只在 session 锁内取这两个值，重活（`fs::read` + `blake3` + 解析 /
    /// 行集装配）在锁外做——冷开库期间 `doc_read` 因此可用，而 spec §4.1 的冷启动口径
    /// （「编辑器已挂载、获得焦点且首个输入事务被接受」）本身就要求它可用。
    pub fn read_parts(&self) -> Result<ReadParts, CoreError> {
        let root = self.vault()?.root_string();
        Ok((self.index.clone(), root))
    }

    /// 只读：文档属性快照（M1b S1，commands 冬结）。
    /// 索引不可用 `INDEX_UNAVAILABLE`；文档不存在 `DOC_NOT_FOUND`；
    /// 坏 frontmatter 不伪装成功——`properties` 为空、`warnings` 携带可展示说明。
    /// 读取时按当前 `iris.yaml` 注册表重解析类型并校验值。
    pub fn properties_get(
        &self,
        rel_path: &str,
    ) -> Result<crate::properties::PropertiesSnapshot, CoreError> {
        properties_get_with(&self.index()?, &self.vault()?.root_string(), rel_path)
    }

    /// 只读：全文检索（M1b S4）。索引不可用 → `INDEX_UNAVAILABLE`。
    pub fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<crate::search::SearchHit>, CoreError> {
        search_with(&self.index()?, query, limit)
    }

    /// 只读：类型注册表快照（M1b S1）。不依赖索引；
    /// `iris.yaml` 缺失 = 空注册表；malformed → `INVALID_REGISTRY`。
    pub fn types_get(&self) -> Result<crate::properties::TypesSnapshot, CoreError> {
        types_get_with(&self.vault()?.root_string())
    }

    /// `property.set` 单键安全写回（M1b S2，commands 冻结）。
    ///
    /// 只改目标键值区/独占行；`value` 为 null 删除该键；缺失键插入（无 frontmatter
    /// 时文首建块）。冲突 `WRITE_CONFLICT`；非法值/未声明属性 `INVALID_PROPERTY`；
    /// 坏 frontmatter/unsupported 目标键 `INVALID_FRONTMATTER`。
    /// 写经 `write_doc`（mode/mtime/原子写），写后自写登记并立即索引。
    pub fn set_property(
        &self,
        rel_path: &str,
        key: &str,
        value: &crate::properties::PropertyValue,
        expected_hash: &str,
    ) -> Result<PropertySetResult, CoreError> {
        self.ensure_writable()?;
        crate::properties::validate_property_key(key)?;
        let root = self.vault()?.root_string();
        let doc = self.vault()?.read_doc(rel_path)?;
        if doc.hash != expected_hash {
            return Err(CoreError::WriteConflict {
                current: Some(doc.hash),
            });
        }
        let parsed = crate::parser::parse_doc(&doc.text);
        if parsed.frontmatter_error.is_some() {
            return Err(CoreError::InvalidFrontmatter);
        }
        let fm = crate::properties::parse(&doc.text, parsed.body_offset);
        if fm.error.is_some() {
            return Err(CoreError::InvalidFrontmatter);
        }
        if fm.entries.iter().any(|e| e.key == key && e.unsupported) {
            return Err(CoreError::InvalidFrontmatter);
        }
        let note_type = fm
            .entries
            .iter()
            .find(|e| e.key == "type")
            .and_then(|e| match &e.value {
                crate::properties::PropertyValue::Text(s) => Some(s.clone()),
                _ => None,
            });
        let registry = crate::properties::load_registry(Path::new(&root));
        let (canonical, echo) = match value {
            crate::properties::PropertyValue::Null => {
                (None, crate::properties::PropertyValue::Null)
            }
            v => {
                let (text, normalized) = crate::properties::canonical_for_write(
                    &registry,
                    note_type.as_deref(),
                    key,
                    v,
                )?;
                (Some(text), normalized)
            }
        };
        let new_text =
            crate::properties::apply_property(&doc.text, &parsed, key, canonical.as_deref())?;
        if new_text == doc.text {
            // 幂等：目标已是该值（或删除缺失键）→ 不重写磁盘
            return Ok(PropertySetResult {
                hash: doc.hash,
                value: echo,
            });
        }
        let result = crate::write::write_doc(
            &root,
            rel_path,
            &new_text,
            Some(expected_hash),
            &crate::model::Actor::Editor,
        )?;
        let hash = result.hash.clone();
        self.after_write(rel_path, &hash, result.bytes, result.mtime_ms);
        Ok(PropertySetResult { hash, value: echo })
    }

    /// 插件扩展键单键写回（M6-8E，plugins.md §3「ext 值」）：只改自己的键 `ext.<pluginId>`。
    ///
    /// `value = None` 删除该键；否则只收字符串 / 数 / 布尔 / 字符串数组（对象、嵌套数组、
    /// `null` → `InvalidProperty`），不经类型注册表。写前提与 frontmatter 口径同
    /// [`Session::set_property`]（冲突 `WriteConflict`；坏 frontmatter / 目标键 unsupported
    /// `InvalidFrontmatter`；文本不变不写盘）；其余字节（BOM、行尾、其他键）保持不变。
    /// 候选文本落盘前先按 `ext.get` 的同一套解析做无损读回校验（[`verify_ext_roundtrip`]）：
    /// 无法无损表示的值一律 `InvalidProperty` 且不写盘。
    /// 写入者记 `Actor::Plugin`；写后自写登记并立即索引。
    pub(crate) fn set_plugin_ext(
        &self,
        rel_path: &str,
        plugin_id: &str,
        value: Option<&serde_json::Value>,
        expected_hash: &str,
    ) -> Result<PluginExtResult, CoreError> {
        self.ensure_writable()?;
        let key = format!("ext.{plugin_id}");
        crate::properties::validate_property_key(&key)?;
        let root = self.vault()?.root_string();
        let doc = self.vault()?.read_doc(rel_path)?;
        if doc.hash != expected_hash {
            return Err(CoreError::WriteConflict {
                current: Some(doc.hash),
            });
        }
        let parsed = parse_doc(&doc.text);
        if parsed.frontmatter_error.is_some() {
            return Err(CoreError::InvalidFrontmatter);
        }
        let fm = crate::properties::parse(&doc.text, parsed.body_offset);
        let own = fm.entries.iter().filter(|e| e.key == key).count();
        if fm.error.is_some() || own > 1 || fm.entries.iter().any(|e| e.key == key && e.unsupported)
        {
            return Err(CoreError::InvalidFrontmatter);
        }
        let canonical = match value {
            None => None,
            Some(v) => Some(ext_canonical_text(v)?),
        };
        let mut new_text =
            crate::properties::apply_property(&doc.text, &parsed, &key, canonical.as_deref())?;
        // 落盘前按 `ext.get` 的同一套解析校验：写进去的值必须能原样读回，且不得把 frontmatter
        // 写坏（canonical flow 列表对含 `,` / `[` / `{` / `]` / `}` 的元素无法无损表示）。
        verify_ext_roundtrip(&new_text, &key, value)?;
        if new_text == doc.text {
            // 幂等：键已是该值（或删除缺席键）→ 不重写磁盘
            return Ok(PluginExtResult {
                hash: doc.hash,
                written: false,
            });
        }
        // `read_doc` 已去 BOM：原文带 BOM 时补回，保证「其余字节保持不变」（行尾由
        // `write_doc` 按原文恢复）。
        if raw_has_bom(&root, rel_path)? {
            new_text.insert(0, '\u{FEFF}');
        }
        let result = crate::write::write_doc(
            &root,
            rel_path,
            &new_text,
            Some(expected_hash),
            &Actor::Plugin(plugin_id.to_string()),
        )?;
        let hash = result.hash.clone();
        self.after_write(rel_path, &hash, result.bytes, result.mtime_ms);
        Ok(PluginExtResult {
            hash,
            written: true,
        })
    }

    pub fn parse_errors(&self) -> Result<Vec<(String, String)>, CoreError> {
        if self.index.is_none() {
            self.vault()?;
            return Ok(Vec::new());
        }
        parse_errors_with(Some(&self.index()?))
    }
}

/// 行创建自动名 `未命名-YYYYMMDD-HHmmss`（本地时区；commands 冻结）。
/// 视图查询（v0.4.1：可在 session 锁外调用）。
///
/// 只依赖索引句柄与 vault 根：读视图笔记走 `vault::read_doc`（自由函数），
/// 注册表按 root 重新装载，行集按查询的必要条件收窄装配。
/// 读视图笔记并判定准入（`view_query_with` / `view_note_model_with` 共用，v0.12.15 / B6b）。
///
/// 路径校验、读盘错误映射、非视图 `NOT_FOUND`、疑似视图放行四处**必须**只有一个实现：
/// 两个只读投影（行集 / 笔记结构）的准入语义与 `errors` 口径不允许分叉。
/// 返回 `(全文, 是否疑似视图)`。
fn read_view_note(root: &str, view_path: &str) -> Result<(String, bool), CoreError> {
    if view_path.trim().is_empty() || !view_path.ends_with(".md") {
        return Err(CoreError::InvalidParams);
    }
    let doc = crate::vault::read_doc(root, view_path).map_err(|e| match e {
        CoreError::DocNotFound => CoreError::NotFound,
        CoreError::InvalidPath => CoreError::InvalidParams,
        other => other,
    })?;
    if !crate::view::is_view_note(&doc.text) {
        // 疑似视图（spec v0.31）：frontmatter 无法解析但正文含 `iris` 块时，返回结构化
        // `errors`（行集为空）而不是 `NOT_FOUND`——否则用户只会看到「视图不存在」，
        // 无从得知是 frontmatter 坏了。
        let parsed = crate::parser::parse_doc(&doc.text);
        let fm = crate::properties::parse_doc_frontmatter(&doc.text, &parsed);
        let fm_broken = parsed.frontmatter_error.is_some() || fm.error.is_some();
        let (iris_src, block_errors, _line) = crate::view::extract_iris_block(&doc.text);
        let has_iris = !iris_src.is_empty() || !block_errors.is_empty();
        if !(fm_broken && has_iris) {
            return Err(CoreError::NotFound);
        }
        return Ok((doc.text, true));
    }
    Ok((doc.text, false))
}

/// 疑似视图时保证 `errors` 里有可读原因（与 `view_query` 同一句文案，v0.12.15 / B6b）。
fn ensure_suspected_error(errors: &mut Vec<String>, suspected: bool) {
    if suspected && errors.is_empty() {
        errors.push("frontmatter 无法解析，无法确认 `type: view`".to_string());
    }
}

/// 只读：视图笔记模型（v0.12.15 / B6b，ADR-0043 决定 7）。纯文件读，不需要索引句柄；
/// 准入与错误映射走 `read_view_note`，与 `view_query_with` 完全同源。
pub fn view_note_model_with(
    root: &str,
    view_path: &str,
) -> Result<crate::view::ViewNoteModel, CoreError> {
    let (text, suspected) = read_view_note(root, view_path)?;
    let mut model = crate::view::view_note_model(&text);
    ensure_suspected_error(&mut model.errors, suspected);
    Ok(model)
}

pub fn view_query_with(
    index: &IndexHandle,
    root: &str,
    view_path: &str,
) -> Result<crate::view::ViewQueryResult, CoreError> {
    let (text, suspected) = read_view_note(root, view_path)?;
    let (spec, mut errors, mut warnings) = crate::view::parse_view_note(&text);
    ensure_suspected_error(&mut errors, suspected);
    let narrowing = crate::view::derive_row_narrowing(&spec.query);
    let (rows, excluded_parse_errors) = {
        let mut idx = index
            .lock()
            .map_err(|_| CoreError::Internal("索引锁损坏".into()))?;
        let rows = idx.view_rows_for(&narrowing)?;
        // 计数与行集装配取**同一把锁内的同一快照**：解析失败的笔记不入行集（spec §2.6），
        // 界面顶部提示的条数必须与这一次查询看到的索引一致，不能是上一次刷新的残留。
        (rows, idx.parse_error_count())
    };
    let (mut out_rows, mut truncated) = crate::view::eval_query(&spec.query, &rows);
    if !errors.is_empty() {
        // 仅结构化查询错误清行集；warnings 不清（未知 layout 回退 table 等）。
        out_rows.clear();
        truncated = false;
    }
    // 服务端行数上限（spec §4.1）：无 `limit` 子句时也不得超过 MAX_VIEW_ROWS，
    // 避免 20k vault 一次把全部行序列化过 IPC。
    if errors.is_empty()
        && spec.query.limit.is_none()
        && out_rows.len() > crate::view::MAX_VIEW_ROWS
    {
        out_rows.truncate(crate::view::MAX_VIEW_ROWS);
        truncated = true;
    }
    let columns = crate::view::result_columns(&spec.query, &out_rows);
    let name = spec.name.clone().unwrap_or_else(|| {
        std::path::Path::new(view_path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| view_path.to_string())
    });
    // group 字段类型校验（S4）：应为 select / multi_select；不符记警告不清行集。
    // 只对行集里实际出现的类型告警，避免注册表里无关类型刷屏。
    if let Some(group) = spec.query.group.as_deref() {
        let registry = crate::properties::load_registry(std::path::Path::new(root));
        let mut present_types: Vec<String> = Vec::new();
        for row in &out_rows {
            if let Some(serde_json::Value::String(t)) = row.fields.get("type")
                && !present_types.contains(t)
            {
                present_types.push(t.clone());
            }
        }
        for type_name in present_types {
            let Some(type_def) = registry.types.get(&type_name) else {
                continue;
            };
            if let Some(def) = type_def.properties.get(group)
                && def.type_ != "select"
                && def.type_ != "multi_select"
            {
                warnings.push(format!(
                    "group 字段 `{group}` 在类型 `{type_name}` 中为 `{}`（应为 select/multi_select）",
                    def.type_
                ));
            }
        }
    }
    // errors / warnings 各自去重（不能共用一个集合，否则同文案 warning 会被吞掉）。
    let mut seen_errors = std::collections::HashSet::new();
    let mut seen_warnings = std::collections::HashSet::new();
    errors.retain(|e| seen_errors.insert(e.clone()));
    warnings.retain(|w| seen_warnings.insert(w.clone()));
    // row_type 返回「view.addRow 将实际使用的类型」：声明值优先，否则 where 推导值。
    // 两者都不可得时为 null，界面必须禁用「新建行」（commands.md / ADR-0015）。
    let effective_row_type = spec
        .row_type
        .clone()
        .or_else(|| crate::view::derive_row_prefill(&spec.query).row_type);
    Ok(crate::view::ViewQueryResult {
        name,
        layout: spec.layout,
        group: spec.query.group.clone(),
        folder: spec.folder.clone(),
        row_type: effective_row_type,
        columns,
        rows: out_rows,
        errors,
        warnings,
        truncated,
        excluded_parse_errors,
    })
}

fn auto_row_name() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    // 本地时区（与 created/modified 同口径，spec v0.31）。
    let (y, mo, d, h, mi, s) = crate::view::epoch_ms_to_local(ms);
    // 秒级时间戳在同一秒内连点两次会撞名（DOC_EXISTS）；补一个进程内递增序号。
    // 序号从 0 起，仅在同秒内出现第二个及以后的行时才会出现在名字里。
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    if seq == 0 {
        format!("未命名-{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}")
    } else {
        format!("未命名-{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}-{seq}")
    }
}

// ── 锁外只读查询（v0.11.9 拆锁）──────────────────────────────────────────
//
// 与 `view_query_with` 同范式：调用方在 session 锁内用 `Session::read_parts()` 取
// `(Option<IndexHandle>, String)`，重活（索引锁内的查询、磁盘读、注册表解析）
// 全部在 session 锁外做。此前每个只读命令都「持 session 锁 → 取 index Arc → 持 index 锁
// → 查询」，冷开库期间（`open_vault_impl` 全程持 session 锁跑 reconcile）全部阻塞——
// 而 spec §4.1 的冷启动口径本身就要求 `doc.read` 可用。
//
// `Session` 上的同名方法保留（内部委托到这些自由函数），既有调用点与测试不受影响。

pub fn block_get_with(
    index: &IndexHandle,
    rel_path: &str,
    address: &str,
) -> Result<BlockRecord, CoreError> {
    let (heading, ordinal) = parse_block_address(address)?;
    index.lock()?.block_get(rel_path, heading, ordinal)
}

pub fn block_get_by_id_with(index: &IndexHandle, id: &str) -> Result<BlockRecord, CoreError> {
    let id = id.strip_prefix('^').unwrap_or(id);
    if !is_valid_block_id(id) {
        return Err(CoreError::InvalidParams);
    }
    index.lock()?.block_get_by_id(id)
}

pub fn block_at_with(
    index: &IndexHandle,
    rel_path: &str,
    offset: usize,
) -> Result<BlockRecord, CoreError> {
    index.lock()?.block_at(rel_path, offset)
}

/// 大纲：文档不存在报 `NotFound`（与 `Session::outline` 同语义，但 `doc_exists` 与
/// `outline` 在**同一次** index 锁内完成，避免两次加锁之间状态变化）。
pub fn outline_with(index: &IndexHandle, rel_path: &str) -> Result<Vec<OutlineItem>, CoreError> {
    let idx = index.lock()?;
    if !idx.doc_exists(rel_path)? {
        return Err(CoreError::NotFound);
    }
    idx.outline(rel_path)
}

pub fn link_candidates_with(
    index: &IndexHandle,
    source_doc: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<LinkCandidate>, CoreError> {
    index.lock()?.link_candidates(source_doc, query, limit)
}

pub fn links_for_source_with(
    index: &IndexHandle,
    rel_path: &str,
) -> Result<Vec<LinkRecord>, CoreError> {
    index.lock()?.links_for_source(rel_path)
}

pub fn backlinks_for_with(
    index: &IndexHandle,
    rel_path: &str,
    block_id: Option<&str>,
) -> Result<Vec<LinkRecord>, CoreError> {
    index.lock()?.backlinks_for(rel_path, block_id)
}

pub fn views_list_with(index: &IndexHandle) -> Result<Vec<crate::index::ViewListItem>, CoreError> {
    index.lock()?.views_list()
}

pub fn search_with(
    index: &IndexHandle,
    query: &str,
    limit: usize,
) -> Result<Vec<crate::search::SearchHit>, CoreError> {
    index.lock()?.search(query, limit)
}

pub fn parse_errors_with(index: Option<&IndexHandle>) -> Result<Vec<(String, String)>, CoreError> {
    match index {
        None => Ok(Vec::new()),
        Some(index) => index.lock()?.parse_errors(),
    }
}

/// 属性快照：文档不存在报 `DocNotFound`；注册表按 vault 根加载（不碰索引）。
pub fn properties_get_with(
    index: &IndexHandle,
    root: &str,
    rel_path: &str,
) -> Result<crate::properties::PropertiesSnapshot, CoreError> {
    let props = {
        let idx = index.lock()?;
        if !idx.doc_exists(rel_path)? {
            return Err(CoreError::DocNotFound);
        }
        idx.doc_properties(rel_path)?
    };
    let registry = crate::properties::load_registry(std::path::Path::new(root));
    // 与 `Session::properties_get` 逐字同口径：`value_json` 反序列化失败按 Null，
    // `parse_error` 插到 warnings 首位。
    let rows: Vec<(String, crate::properties::PropertyValue, bool)> = props
        .rows
        .iter()
        .map(|r| {
            let value = match serde_json::from_str::<serde_json::Value>(&r.value_json) {
                Ok(v) => crate::properties::PropertyValue::from_json(&v),
                Err(_) => crate::properties::PropertyValue::Null,
            };
            (r.key.clone(), value, r.unsupported)
        })
        .collect();
    let mut snap = crate::properties::snapshot_from_rows(rel_path, &rows, &registry);
    if let Some(err) = props.parse_error {
        snap.warnings.insert(0, err);
    }
    Ok(snap)
}

// ── 锁外 vault 只读（v0.11.9 拆锁）────────────────────────────────────────
//
// 这六个方法只碰 vault 磁盘、不碰索引，所以锁内取 root 字符串即可。

pub fn export_assets_get_with(
    root: &str,
    rel_path: &str,
) -> Result<Vec<(String, String)>, CoreError> {
    let doc = crate::vault::read_doc(root, rel_path)?;
    crate::export::mermaid_sources_in(Path::new(root), rel_path, &doc.text)
}

pub fn asset_url_with(root: &str, rel: &str) -> Result<Option<String>, CoreError> {
    match crate::path::resolve_read_target(root, rel) {
        Ok(opt) => Ok(opt.map(|p| p.to_string_lossy().to_string())),
        // 越界 / 符号链接 / 非法路径按「无法解析的附件」返回 None（commands.md 口径），
        // 不作为命令错误上抛
        Err(crate::error::CoreError::InvalidPath) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn missing_assets_with(root: &str, rel_path: &str) -> Result<Vec<AssetRef>, CoreError> {
    let doc = crate::vault::read_doc(root, rel_path)?;
    let parsed = parse_doc(&doc.text);
    let mut out = Vec::new();
    for asset in parsed.assets {
        match crate::resolver::resolve_asset_target(rel_path, &asset.target) {
            Ok(None) => continue,
            Ok(Some(path)) => {
                if !matches!(crate::path::resolve_existing_nfc(root, &path), Ok(Some(_))) {
                    out.push(AssetRef {
                        raw: asset.raw,
                        path,
                    });
                }
            }
            Err(_) => out.push(AssetRef {
                raw: asset.raw,
                path: asset.target.clone(),
            }),
        }
    }
    Ok(out)
}

pub fn invalid_links_with(root: &str, rel_path: &str) -> Result<Vec<AssetRef>, CoreError> {
    let doc = crate::vault::read_doc(root, rel_path)?;
    let parsed = parse_doc(&doc.text);
    let mut out = Vec::new();
    for link in parsed.links {
        if crate::resolver::resolve_target(rel_path, &link.target, link.embed).is_err() {
            out.push(AssetRef {
                raw: link.raw,
                path: link.target,
            });
        }
    }
    Ok(out)
}

pub fn view_state_get_with(root: &str) -> Result<crate::view_state::ViewStateStore, CoreError> {
    Ok(crate::view_state::read_store(Path::new(root)))
}

pub fn types_get_with(root: &str) -> Result<crate::properties::TypesSnapshot, CoreError> {
    let registry = crate::properties::load_registry(Path::new(root));
    if registry.malformed {
        return Err(CoreError::InvalidRegistry);
    }
    Ok(registry.snapshot())
}

/// 文件清单：全量 WalkDir + 按索引装配 tags（v0.11.9 锁外）。
///
/// 此前整个 O(vault) 磁盘遍历都在 session 锁内——冷开库期间 `file_list` 因此不可用，
/// 而文件树是首屏就要的东西。
pub fn file_list_with(
    root: &str,
    index: Option<&IndexHandle>,
    folder: Option<&str>,
) -> Result<crate::vault::FileList, CoreError> {
    let mut list = crate::vault::list_files(Path::new(root), folder)?;
    if let Some(index) = index {
        let idx = index.lock()?;
        if let Ok(tags_map) = idx.tags_by_path() {
            for entry in &mut list.entries {
                let nfc = crate::path::normalize_nfc(&entry.rel_path);
                if let Some(tags) = tags_map.get(&nfc).or_else(|| tags_map.get(&entry.rel_path)) {
                    entry.tags = tags.clone();
                }
            }
        }
    }
    Ok(list)
}

/// ext 值 → canonical YAML 文本（plugins.md §3：字符串 / 数 / 布尔 / 字符串数组；其余一律
/// `InvalidProperty`——删除走 `ext.remove`，不接受 `null`）。不经类型注册表。
fn ext_canonical_text(v: &serde_json::Value) -> Result<String, CoreError> {
    match v {
        serde_json::Value::Null => Err(CoreError::InvalidProperty),
        serde_json::Value::Bool(b) => Ok(b.to_string()),
        serde_json::Value::Number(n) => Ok(n.to_string()),
        serde_json::Value::String(s) => Ok(crate::properties::canonical_scalar_string(s)),
        serde_json::Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match item.as_str() {
                    Some(s) => out.push(s.to_string()),
                    None => return Err(CoreError::InvalidProperty),
                }
            }
            Ok(crate::properties::canonical_flow_list(&out))
        }
        serde_json::Value::Object(_) => Err(CoreError::InvalidProperty),
    }
}

/// 磁盘原始字节是否以 UTF-8 BOM 开头（`read_doc` 已剥掉，单键写回时需补回）。
fn raw_has_bom(root: &str, rel_path: &str) -> Result<bool, CoreError> {
    let Some(real) = crate::path::resolve_read_target(root, rel_path)? else {
        return Err(CoreError::DocNotFound);
    };
    let mut file = std::fs::File::open(&real)?;
    let mut prefix = [0u8; 3];
    let mut n = 0;
    while n < 3 {
        match std::io::Read::read(&mut file, &mut prefix[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n == 3 && prefix == [0xEF, 0xBB, 0xBF])
}

/// ext 候选文本的无损读回校验（M6-8E）：按 `ext.get` 的同一套解析重新解析，要求
/// frontmatter 仍可解析、目标键恰好一条（删除则缺席）、不是 unsupported、且读回值与入参
/// 逐字相等。不满足一律 `InvalidProperty` 且不写盘——原文档在写前已通过 pre-check
/// （可解析、目标键 ≤1 条且非 unsupported），因此这里的任何失败都源自本次的值：canonical
/// 文本无法无损表示的形态（数组元素含 `,` / `[` / `{` / `]` / `}` 等）不会落盘，
/// 也不会把 frontmatter 写坏。
fn verify_ext_roundtrip(
    text: &str,
    key: &str,
    value: Option<&serde_json::Value>,
) -> Result<(), CoreError> {
    let parsed = parse_doc(text);
    if parsed.frontmatter_error.is_some() {
        return Err(CoreError::InvalidProperty);
    }
    let fm = crate::properties::parse(text, parsed.body_offset);
    if fm.error.is_some() {
        return Err(CoreError::InvalidProperty);
    }
    let own: Vec<_> = fm.entries.iter().filter(|e| e.key == key).collect();
    if own.iter().any(|e| e.unsupported) || own.len() > 1 {
        return Err(CoreError::InvalidProperty);
    }
    match value {
        None if own.is_empty() => Ok(()),
        Some(v) if own.len() == 1 && &own[0].value.json() == v => Ok(()),
        _ => Err(CoreError::InvalidProperty),
    }
}

/// 索引状态（v0.11.9 锁外）。索引不可用时回退全量扫描。
pub fn index_status_with(
    root: &str,
    index: Option<&IndexHandle>,
    unavailable_reason: Option<String>,
) -> Result<IndexStatus, CoreError> {
    let Some(index) = index else {
        let docs = crate::vault::scan_vault(Path::new(root))?.docs.len();
        return Ok(IndexStatus {
            state: "unavailable".into(),
            done: 0,
            total: 0,
            docs,
            blocks: 0,
            parse_errors: 0,
            reason: unavailable_reason,
            verified_docs: 0,
            verify_partial: false,
        });
    };
    Ok(index.lock()?.status())
}

/// 文档清单（v0.11.9 锁外）。索引不可用时回退全量扫描。
pub fn doc_list_with(root: &str, index: Option<&IndexHandle>) -> Result<Vec<DocMeta>, CoreError> {
    match index {
        None => Ok(crate::vault::scan_vault(Path::new(root))?.docs),
        Some(index) => index.lock()?.doc_list(),
    }
}

// ── 锁外长任务（v0.11.9 拆锁）────────────────────────────────────────────
//
// `rebuild_index` / `verify_index` 只读 root + index Arc + sink，**不改 Session 任何
// 字段**——所以它们可以整体移出 session 锁。20k 重建实测 72s，此前那 72s 内全部 IPC
// （含 `doc_read` / `file_list` / `command_list`）都冻结在 session 锁上。
//
// 注意：重建期间 **index 锁**仍被 `Indexer::rebuild` 全程持有，所以依赖索引的读
// （search / outline / backlinks）仍会等；本项解放的是不依赖索引的那批——文件树、
// 文档读取、命令面板——它们恰好是首屏要的东西。

/// 提交点：把影子库换入现库，并做一次有预算的对账校正。
///
/// 换入用 `begin_commit` 做线性化点——之后的取消 / 超时都不能再撤下。校正的必要性：
/// 影子运行期间 watcher 可能已把新写入索引进现库，整库换入会覆盖它们；用与开库同口径
/// 的对账把「磁盘与索引不一致」的文档补回来（零变更时不写库）。
fn commit_shadow(
    index: &IndexHandle,
    shadow: crate::index::ShadowIndex,
    root_path: &Path,
    cancel: Option<&crate::run::CancelToken>,
) -> Result<IndexStatus, CoreError> {
    if let Some(token) = cancel {
        token.begin_commit()?;
    }
    let result = (|| {
        let mut live = index.lock()?;
        if let Err(e) = live.adopt_shadow(&shadow) {
            // 备份中止时目标库的状态不确定（可能停在半截）。索引是可丢弃缓存：就地重开一个
            // 干净的库，让本会话继续可用（后续对账补齐），错误照旧上抛。
            if let Ok(fresh) = Indexer::open(root_path) {
                *live = fresh;
            }
            return Err(e);
        }
        let reconciled = live.reconcile_all(root_path, &mut |_, _| {})?;
        Ok(reconciled)
    })();
    if let Some(token) = cancel {
        match &result {
            Ok(_) => token.commit_done(),
            Err(_) => token.fail(),
        }
    }
    result
}

/// 全量重建（`index.rebuild`，M6-7B 起在影子库上执行）。
///
/// 影子库让重建期间依赖索引的读（search / outline / backlinks / view）不再冻结：锁只在
/// 提交点被取一次。取消 / 超时发生在提交点之前时，影子被丢弃、现库一个字节都不动。
pub fn rebuild_index_with(
    index: &IndexHandle,
    root: &str,
    sink: EventSink,
    cancel: Option<&crate::run::CancelToken>,
    run_id: Option<&str>,
) -> Result<IndexStatus, CoreError> {
    let root_path = Path::new(root);
    crate::index::checkpoint(cancel)?;
    let mut shadow = Indexer::open_shadow_empty(root_path)?;
    let docs = shadow.indexer_mut().rebuild_prepare(root_path)?;
    crate::index::checkpoint(cancel)?;
    for chunk in docs.chunks(BATCH_FILES) {
        let (done, total) = shadow.indexer_mut().rebuild_apply_chunk(root_path, chunk)?;
        if done.is_multiple_of(50) || done == total {
            sink(KernelEvent::IndexProgress {
                done,
                total,
                run_id: run_id.map(str::to_string),
            });
        }
        crate::index::checkpoint(cancel)?;
    }
    let _ = shadow.indexer_mut().rebuild_finish()?;
    crate::index::checkpoint(cancel)?;
    let mut status = commit_shadow(index, shadow, root_path, cancel)?;
    // 重建不做内容校验：提交后的校正对账只补回影子运行期间的变化，不计入 verified_docs。
    status.verified_docs = 0;
    status.verify_partial = false;
    sink(KernelEvent::IndexReady {
        docs: status.docs,
        blocks: status.blocks,
        run_id: run_id.map(str::to_string),
    });
    sink(KernelEvent::LinksChanged {
        rel_path: String::new(),
    });
    // 提交后的校正对账可能补回 / 清掉文档行：文档集合失效同样要通知订阅者回查。
    sink(KernelEvent::DocsChanged);
    Ok(status)
}

/// 全量内容 hash 校验（`index.verify`，M6-7B 起在现库副本影子上执行）。
///
/// `verified_docs` / `verify_partial` 取自影子上的全量校验（不受对账时间预算限制），
/// 换入后的校正对账不覆盖这两个字段。
pub fn verify_index_with(
    index: &IndexHandle,
    root: &str,
    sink: EventSink,
    cancel: Option<&crate::run::CancelToken>,
    run_id: Option<&str>,
) -> Result<IndexStatus, CoreError> {
    let root_path = Path::new(root);
    crate::index::checkpoint(cancel)?;
    let mut shadow = {
        let live = index.lock()?;
        Indexer::open_shadow_from(root_path, &live)?
    };
    let verified = crate::event::with_progress_forwarder(sink.clone(), run_id, |progress| {
        shadow
            .indexer_mut()
            .verify_hashes_with(root_path, progress, cancel)
    })?;
    crate::index::checkpoint(cancel)?;
    let mut status = commit_shadow(index, shadow, root_path, cancel)?;
    status.verified_docs = verified.verified_docs;
    status.verify_partial = verified.verify_partial;
    sink(KernelEvent::IndexReady {
        docs: status.docs,
        blocks: status.blocks,
        run_id: run_id.map(str::to_string),
    });
    sink(KernelEvent::LinksChanged {
        rel_path: String::new(),
    });
    sink(KernelEvent::DocsChanged);
    Ok(status)
}

fn parse_block_address(address: &str) -> Result<(u32, u32), CoreError> {
    let rest = address.strip_prefix('#').ok_or(CoreError::InvalidParams)?;
    let (heading, ordinal) = rest.split_once("/¶").ok_or(CoreError::InvalidParams)?;
    let heading = heading
        .parse::<u32>()
        .map_err(|_| CoreError::InvalidParams)?;
    let ordinal = ordinal
        .parse::<u32>()
        .map_err(|_| CoreError::InvalidParams)?;
    if ordinal == 0 {
        return Err(CoreError::InvalidParams);
    }
    Ok((heading, ordinal))
}

fn id_insertion(block: &Block, id: &str) -> Result<(usize, String), CoreError> {
    let text_kind = matches!(
        block.kind,
        BlockKind::Heading | BlockKind::Paragraph | BlockKind::QuoteParagraph | BlockKind::ListItem
    );
    if text_kind {
        // Setext 标题的 ID 落在下划线之前的内容末行，否则会把下划线改成正文。
        let at = if block.kind == BlockKind::Heading {
            crate::parser::setext_content_end(&block.text)
                .map_or(block.end_byte, |end| block.start_byte + end)
        } else {
            block.end_byte
        };
        Ok((at, format!(" ^{id}")))
    } else {
        // 冻结统一写 canonical 形态（块后空行 + 独立 `^id` 行）。parser 对
        // 单换行与空行两种 trailer 均识别（spec §2.3）；空行形态对公式/HTML/
        // 脚注块最稳，不依赖紧邻行的归属判定。
        Ok((block.end_byte, format!("\n\n^{id}\n")))
    }
}

fn allocate_block_id(index: &Indexer, rel_path: &str, text: &str) -> Result<String, CoreError> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for _ in 0..10_000 {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let seed = format!("{rel_path}:{text}:{started}:{n}");
        let hash = blake3::hash(seed.as_bytes());
        let mut value = u32::from_le_bytes(hash.as_bytes()[..4].try_into().unwrap());
        const ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
        let mut id = String::with_capacity(5);
        for _ in 0..5 {
            id.push(ALPHABET[(value % 36) as usize] as char);
            value /= 36;
        }
        if !index.has_block_id_candidate(&id)? {
            return Ok(id);
        }
    }
    Err(CoreError::Internal("无法分配唯一块 ID".into()))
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
    use crate::parser::BlockKind;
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
    fn doc_exists_falls_back_to_nfc_when_index_unavailable() {
        let root = temp_vault();
        fs::write(root.join("e\u{301}.md"), "# NFD\n").unwrap();
        let mut session = Session::new();
        session.vault = Some(
            crate::vault::VaultSession::open(root.to_str().unwrap())
                .unwrap()
                .0,
        );
        session.index = None;

        assert!(
            session.doc_exists("é.md").unwrap(),
            "索引不可用时也必须按 NFC 找到 NFD 文件"
        );
        assert!(!session.doc_exists("missing.md").unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn freeze_block_is_idempotent_and_writes_valid_inline_id() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "# A\n\n段落\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let first = session.freeze_block("a.md", "#1/¶2").unwrap();
        assert_eq!(first.block_id.len(), 5);
        assert!(
            first
                .block_id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        );
        let text = fs::read_to_string(root.join("a.md")).unwrap();
        assert!(text.contains(&format!("段落 ^{}", first.block_id)));
        let hash_after = crate::vault::read_doc(root.to_str().unwrap(), "a.md")
            .unwrap()
            .hash;

        let second = session.freeze_block("a.md", "#1/¶2").unwrap();
        assert_eq!(second.block_id, first.block_id);
        assert_eq!(second.hash, hash_after);
        assert!(
            fs::read_to_string(root.join("a.md"))
                .unwrap()
                .matches('^')
                .count()
                == 1
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn freeze_duplicate_id_is_reallocated_as_plain_text() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "# A\n\n甲 ^abc12\n").unwrap();
        fs::write(root.join("b.md"), "# B\n\n乙 ^abc12\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();

        let result = session.freeze_block("a.md", "#1/¶2").unwrap();
        assert_ne!(result.block_id, "abc12", "冲突候选必须重新分配");
        assert_eq!(result.block_id.len(), 5);
        assert!(result.snapshot.contains("^abc12"), "冲突 token 是普通正文");
        let text = fs::read_to_string(root.join("a.md")).unwrap();
        assert!(text.contains("甲 ^abc12"));
        assert!(text.contains(&format!(" ^{}", result.block_id)));
        let parsed = crate::parser::parse_doc(&text);
        let paragraph = parsed
            .blocks
            .iter()
            .find(|block| block.text.starts_with("甲"))
            .expect("段落");
        assert_eq!(
            paragraph.block_id.as_ref().map(|id| id.id.as_str()),
            Some(result.block_id.as_str())
        );

        // 幂等：冲突路径重分配后，再次冻结走 effective 早退，不追加第二个 ID。
        let again = session.freeze_block("a.md", "#1/¶2").unwrap();
        assert_eq!(again.block_id, result.block_id);
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), text);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn freeze_non_text_conflict_trailer_reallocates_and_keeps_old_line() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "```\nx\n```\n^abc12\n").unwrap();
        fs::write(root.join("b.md"), "# B\n\n乙 ^abc12\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();

        let result = session.freeze_block("a.md", "#0/¶1").unwrap();
        assert_ne!(result.block_id, "abc12", "冲突候选必须重新分配");
        let text = fs::read_to_string(root.join("a.md")).unwrap();
        assert!(
            text.contains(&format!("\n\n^{}\n", result.block_id)),
            "新 ID 走 canonical trailer：{text:?}"
        );
        assert!(text.contains("^abc12"), "旧 token 按普通文本保留");
        let parsed = crate::parser::parse_doc(&text);
        let code = parsed
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Code)
            .expect("代码块");
        assert_eq!(
            code.block_id.as_ref().map(|id| id.id.as_str()),
            Some(result.block_id.as_str()),
            "冻结 ID 必须挂在代码块上"
        );
        let orphan = parsed
            .blocks
            .iter()
            .find(|b| b.text.contains("^abc12"))
            .expect("旧 token 残留为普通文本块");
        assert!(orphan.block_id.is_none(), "残留 token 不得成为 ID");

        // 幂等：再冻结返回同一 ID 且不改文件。
        let again = session.freeze_block("a.md", "#0/¶1").unwrap();
        assert_eq!(again.block_id, result.block_id);
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), text);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn freeze_non_text_block_uses_trailer_line() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "```\nx\n```\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let result = session.freeze_block("a.md", "#0/¶1").unwrap();
        let text = fs::read_to_string(root.join("a.md")).unwrap();
        assert!(
            text.contains(&format!("\n\n^{}\n", result.block_id)),
            "非文本块 trailer 必须与块隔空行：{text:?}"
        );
        let parsed = crate::parser::parse_doc(&text);
        assert_eq!(parsed.blocks.len(), 1, "trailer 不应成为正文块");
        assert_eq!(
            parsed.blocks[0].block_id.as_ref().unwrap().id,
            result.block_id
        );

        // 幂等：再冻结不追加第二个 trailer，也不改文件。
        let again = session.freeze_block("a.md", "#0/¶1").unwrap();
        assert_eq!(again.block_id, result.block_id);
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), text);
        assert_eq!(text.matches('^').count(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn freeze_allocates_globally_unique_ids() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "# A\n\n段一\n").unwrap();
        fs::write(root.join("b.md"), "# B\n\n段二\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let a = session.freeze_block("a.md", "#1/¶2").unwrap();
        let b = session.freeze_block("b.md", "#1/¶2").unwrap();
        assert_ne!(a.block_id, b.block_id, "冻结必须全库唯一");
        assert_eq!(session.block_get_by_id(&a.block_id).unwrap().doc, "a.md");
        assert_eq!(session.block_get_by_id(&b.block_id).unwrap().doc, "b.md");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn block_queries_read_index_and_validate_addressing() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "# A\n\n段落 ^abc12\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();

        let by_addr = session.block_get("a.md", "#1/¶2").unwrap();
        let by_id = session.block_get_by_id("abc12").unwrap();
        assert_eq!(by_addr, by_id);
        assert_eq!(by_id.address, "#1/¶2");
        assert_eq!(by_id.doc, "a.md");
        // 允许带 `^` 的前缀，存储形态仍是 5 位
        assert_eq!(session.block_get_by_id("^abc12").unwrap(), by_addr);

        assert_eq!(
            session.block_get("a.md", "1/¶2").unwrap_err().code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            session.block_get("a.md", "#1/0").unwrap_err().code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            session.block_get_by_id("ABCDE").unwrap_err().code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            session.block_get_by_id("zzzzz").unwrap_err().code(),
            "NOT_FOUND"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn block_queries_fail_loudly_when_index_unavailable() {
        let root = std::env::temp_dir().join(format!("iris-noindex-{}", unique_suffix()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), "# A\n\n段落 ^abc12\n").unwrap();
        // `.iris` 是普通文件：索引无法建立，vault 仍以降级态打开
        fs::write(root.join(".iris"), b"not a directory").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        assert!(!session.has_index());
        assert_eq!(
            session.block_get("a.md", "#1/¶2").unwrap_err().code(),
            "INDEX_UNAVAILABLE"
        );
        assert_eq!(
            session.block_get_by_id("abc12").unwrap_err().code(),
            "INDEX_UNAVAILABLE"
        );
        assert_eq!(
            session.links_for_source("a.md").unwrap_err().code(),
            "INDEX_UNAVAILABLE"
        );
        assert_eq!(
            session.backlinks_for("a.md", None).unwrap_err().code(),
            "INDEX_UNAVAILABLE"
        );
        assert_eq!(
            session.outline("a.md").unwrap_err().code(),
            "INDEX_UNAVAILABLE"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn invalid_links_reports_escape_and_absolute_targets() {
        let root = temp_vault();
        fs::write(
            root.join("a.md"),
            "[逃逸](../out.md) 与 [绝对](/tmp/x.md) 与 [反斜杠](a\\b.md) 与 [正常](b.md) 与 [外链](https://e.com/x.md)。\n",
        )
        .unwrap();
        fs::write(root.join("b.md"), "# B\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let invalid = session.invalid_links("a.md").unwrap();
        let raws: Vec<&str> = invalid.iter().map(|a| a.raw.as_str()).collect();
        assert!(raws.contains(&"[逃逸](../out.md)"), "{raws:?}");
        assert!(raws.contains(&"[绝对](/tmp/x.md)"), "{raws:?}");
        assert!(raws.contains(&"[反斜杠](a\\b.md)"), "{raws:?}");
        assert!(!raws.contains(&"[正常](b.md)"), "合法链接不报");
        assert!(!raws.iter().any(|r| r.contains("https")), "URL 不报");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_assets_reports_absent_attachments_and_illegal_paths() {
        let root = temp_vault();
        fs::create_dir_all(root.join("assets")).unwrap();
        fs::write(root.join("assets/fig.png"), b"png").unwrap();
        fs::write(
            root.join("a.md"),
            "![有图](assets/fig.png)\n\n![缺图](assets/missing.png)\n\n[附件](files/x.pdf)\n\n[网页](https://e.com/i.png)\n\n[逃逸](../out.png)\n\n见 [文档](b.md)。\n",
        )
        .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();

        let missing = session.missing_assets("a.md").unwrap();
        let raws: Vec<&str> = missing.iter().map(|a| a.raw.as_str()).collect();
        assert!(raws.contains(&"![缺图](assets/missing.png)"), "{raws:?}");
        assert!(raws.contains(&"[附件](files/x.pdf)"), "{raws:?}");
        assert!(raws.contains(&"[逃逸](../out.png)"), "非法路径也占位提示");
        assert!(!raws.iter().any(|r| r.contains("fig.png")), "存在附件不报");
        assert!(!raws.iter().any(|r| r.contains("https")), "URL 不报");
        assert!(
            !raws.iter().any(|r| r.contains("b.md")),
            "md 目标走悬空，不进附件"
        );
        let escape = missing.iter().find(|a| a.raw.contains("逃逸")).unwrap();
        assert_eq!(escape.path, "../out.png");
        assert_eq!(
            session.missing_assets("nope.md").unwrap_err().code(),
            "DOC_NOT_FOUND"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn outline_reads_index_and_strips_heading_markers() {
        let root = temp_vault();
        fs::write(
            root.join("a.md"),
            "# 一 ^a0a0a\n\n正文\n\n## 二\n\n无题段落\n",
        )
        .unwrap();
        fs::write(root.join("b.md"), "只有正文\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();

        let items = session.outline("a.md").unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text, "一");
        assert_eq!(items[0].level, 1);
        assert_eq!(items[0].block_id.as_deref(), Some("a0a0a"));
        assert_eq!(items[0].address, "#1/¶1");
        assert_eq!(items[1].text, "二");
        assert_eq!(items[1].address, "#2/¶1");
        assert!(session.outline("b.md").unwrap().is_empty(), "无标题返回空");
        assert_eq!(session.outline("nope.md").unwrap_err().code(), "NOT_FOUND");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn freeze_setext_heading_inserts_before_underline() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "标题\n=====\n").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let result = session.freeze_block("a.md", "#1/¶1").unwrap();
        let text = fs::read_to_string(root.join("a.md")).unwrap();
        assert_eq!(text, format!("标题 ^{}\n=====\n", result.block_id));
        let parsed = crate::parser::parse_doc(&text);
        assert_eq!(parsed.blocks[0].kind, BlockKind::Heading);
        assert_eq!(
            parsed.blocks[0].block_id.as_ref().unwrap().id,
            result.block_id
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn link_queries_and_links_changed_on_save() {
        let root = temp_vault();
        fs::write(root.join("a.md"), "见 [块](b.md#^b0b0b)。\n").unwrap();
        fs::write(root.join("b.md"), "# B ^b0b0b\n").unwrap();
        let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let events2 = events.clone();
        let mut session = Session::new();
        session.attach_sink(Arc::new(move |ev| {
            events2.lock().unwrap().push(ev);
        }));
        session.open_vault(root.to_str().unwrap()).unwrap();

        let links = session.links_for_source("a.md").unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].target_block.as_deref(), Some("b0b0b"));
        assert_eq!(
            session.backlinks_for("b.md", None).unwrap().len(),
            1,
            "目标文档反链"
        );
        assert_eq!(
            session.backlinks_for("b.md", Some("b0b0b")).unwrap().len(),
            1,
            "目标块反链"
        );

        events.lock().unwrap().clear();
        let doc = session.vault().unwrap().read_doc("a.md").unwrap();
        let next = format!("{}新增 [文档](b.md)。\n", doc.text);
        session
            .save_doc("a.md", &next, &doc.hash, &Actor::Editor)
            .unwrap();
        assert!(
            events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, KernelEvent::LinksChanged { .. })),
            "保存后应发出 links.changed"
        );
        assert_eq!(session.links_for_source("a.md").unwrap().len(), 2);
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
    fn save_30k_document_under_100ms() {
        let root = temp_vault();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let content = "中文段落 with emoji 😀 and **bold**.\n\n".repeat(800);
        let (rel, result) = session.create_doc("", "big", &content).unwrap();
        let mut hash = result.hash;
        for _ in 0..3 {
            let next = format!("{content}\n\n改");
            let t = std::time::Instant::now();
            let r = session
                .save_doc(&rel, &next, &hash, &Actor::Editor)
                .unwrap();
            let elapsed = t.elapsed();
            hash = r.hash;
            // 并行 debug 测试只做回归保护；spec 的 100ms 由 release bench 判定。
            assert!(
                elapsed < std::time::Duration::from_millis(250),
                "30k 保存含索引 debug 并行超 250ms，实际 {elapsed:?}"
            );
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn crlf_save_index_matches_disk_and_reconcile_verifies() {
        let root = temp_vault();
        fs::write(
            root.join("a.md"),
            b"# a\r\n\r\n\xe6\xae\xb5\xe8\x90\xbd\r\n",
        )
        .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let doc = session.vault().unwrap().read_doc("a.md").unwrap();
        let next = "# a\n\n改了\n";
        let result = session
            .save_doc("a.md", next, &doc.hash, &Actor::Editor)
            .unwrap();
        let disk = fs::read(root.join("a.md")).unwrap();
        assert!(disk.windows(2).any(|w| w == b"\r\n"), "保存应保留 CRLF");
        assert_eq!(result.bytes, disk, "WriteResult.bytes 必须等于实际落盘字节");
        let arc = session.index.clone().unwrap();
        let mut idx = arc.lock().unwrap();
        let (size, hash) = idx.document_size_hash_for_test("a.md").unwrap();
        assert_eq!(
            size as usize,
            disk.len(),
            "documents.size 必须是磁盘字节数（A68）"
        );
        assert_eq!(hash, blake3::hash(&disk).to_hex().to_string());
        // 重开对账等价：对同一 Indexer 再跑 reconcile，应只做 hash 校验而非重索引。
        let info = crate::vault::scan_vault(&root).unwrap();
        let status = idx.reconcile(&root, &info.docs, &mut |_, _| {}).unwrap();
        assert_eq!(status.verified_docs, 1, "CRLF 保存后重开对账不应重索引");
        assert!(!status.verify_partial);
        drop(idx);
        let mut reopened = Session::new();
        reopened.open_vault(root.to_str().unwrap()).unwrap();
        let verified = reopened.verify_index().unwrap();
        assert_eq!(verified.verified_docs, 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn crlf_freeze_block_index_matches_disk_and_reconcile_verifies() {
        let root = temp_vault();
        fs::write(
            root.join("a.md"),
            b"```\r\nx\r\n```\r\n\r\n\xe6\xad\xa3\xe6\x96\x87\r\n",
        )
        .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let result = session.freeze_block("a.md", "#0/\u{00b6}1").unwrap();
        assert!(!result.block_id.is_empty());
        let disk = fs::read(root.join("a.md")).unwrap();
        assert!(
            disk.windows(2).any(|w| w == b"\r\n"),
            "freeze 写回应保留 CRLF"
        );
        let arc = session.index.clone().unwrap();
        let mut idx = arc.lock().unwrap();
        let (size, hash) = idx.document_size_hash_for_test("a.md").unwrap();
        assert_eq!(size as usize, disk.len());
        assert_eq!(hash, blake3::hash(&disk).to_hex().to_string());
        let info = crate::vault::scan_vault(&root).unwrap();
        let status = idx.reconcile(&root, &info.docs, &mut |_, _| {}).unwrap();
        assert_eq!(status.verified_docs, 1, "freeze 后重开对账不应重索引");
        drop(idx);
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-7C：候选在提交点前不安装——旧库仍可读、候选事件不进会话；提交后才换库。
    #[test]
    fn open_vault_candidate_is_not_installed_until_commit() {
        let old_root = temp_vault();
        let new_root = vault_with_docs("staged-new", 3);
        let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let events2 = events.clone();
        let sink: crate::event::EventSink = Arc::new(move |ev| events2.lock().unwrap().push(ev));
        let mut session = Session::new();
        session.attach_sink(sink);
        session.open_vault(old_root.to_str().unwrap()).unwrap();
        events.lock().unwrap().clear();

        let epoch = session.begin_open();
        let mut pending =
            crate::session::PendingVault::prepare(new_root.to_str().unwrap(), epoch, None).unwrap();
        assert_eq!(
            session.vault().unwrap().root(),
            old_root.as_path(),
            "候选期旧库必须仍可读"
        );
        assert_eq!(
            session.vault().unwrap().read_doc("a.md").unwrap().text,
            "# a"
        );
        let reconciled = pending.reconcile(None).unwrap();
        assert!(reconciled.is_some(), "索引可用时候选对账应产出状态");
        assert!(
            events.lock().unwrap().is_empty(),
            "候选期不得向会话发事件（闸门关闭）"
        );
        assert_eq!(session.vault().unwrap().root(), old_root.as_path());

        let info = pending
            .commit(&mut session, reconciled, None, None)
            .unwrap();
        assert_eq!(info.docs.len(), 3);
        assert_eq!(session.vault().unwrap().root(), new_root.as_path());
        assert!(session.vault().unwrap().read_doc("d0000.md").is_ok());
        let evs = events.lock().unwrap();
        assert!(
            evs.iter()
                .any(|e| matches!(e, KernelEvent::IndexReady { .. })),
            "提交后应发 IndexReady"
        );
        assert!(
            evs.iter()
                .any(|e| matches!(e, KernelEvent::LinksChanged { .. })),
            "换库即全库链接失效"
        );
        assert!(
            evs.iter().any(|e| matches!(e, KernelEvent::DocsChanged)),
            "换库即文档集合失效"
        );
        drop(evs);
        drop(session);
        let _ = fs::remove_dir_all(&old_root);
        let _ = fs::remove_dir_all(&new_root);
    }

    /// M6-7C：提交点前取消——旧库原封不动，候选随 Drop 清理。
    #[test]
    fn open_vault_cancel_before_commit_keeps_previous_vault() {
        use crate::run::CancelToken;
        let old_root = temp_vault();
        let new_root = vault_with_docs("staged-cancel", 5);
        let mut session = Session::new();
        session.open_vault(old_root.to_str().unwrap()).unwrap();
        let epoch = session.begin_open();
        let mut pending =
            crate::session::PendingVault::prepare(new_root.to_str().unwrap(), epoch, None).unwrap();
        let reconciled = pending.reconcile(None).unwrap();
        let token = CancelToken::new();
        token.cancel();
        let err = pending
            .commit(&mut session, reconciled, Some(&token), None)
            .unwrap_err();
        assert_eq!(err.code(), "CANCELLED");
        assert_eq!(session.vault().unwrap().root(), old_root.as_path());
        assert_eq!(
            session.vault().unwrap().read_doc("a.md").unwrap().text,
            "# a",
            "取消后旧库仍可读写"
        );
        drop(session);
        let _ = fs::remove_dir_all(&old_root);
        let _ = fs::remove_dir_all(&new_root);
    }

    /// M6-7C：超时与取消同口径——提交点前超时同样不动旧库。
    #[test]
    fn open_vault_timeout_before_commit_keeps_previous_vault() {
        use crate::run::CancelToken;
        let old_root = temp_vault();
        let new_root = vault_with_docs("staged-timeout", 5);
        let mut session = Session::new();
        session.open_vault(old_root.to_str().unwrap()).unwrap();
        let epoch = session.begin_open();
        let mut pending =
            crate::session::PendingVault::prepare(new_root.to_str().unwrap(), epoch, None).unwrap();
        let reconciled = pending.reconcile(None).unwrap();
        let token = CancelToken::new();
        assert!(token.timeout());
        let err = pending
            .commit(&mut session, reconciled, Some(&token), None)
            .unwrap_err();
        assert_eq!(err.code(), "TIMED_OUT");
        assert_eq!(session.vault().unwrap().root(), old_root.as_path());
        drop(session);
        let _ = fs::remove_dir_all(&old_root);
        let _ = fs::remove_dir_all(&new_root);
    }

    /// M6-7C：首次开库在提交点前取消——不留半成品 vault。
    #[test]
    fn first_open_cancel_leaves_no_vault() {
        use crate::run::CancelToken;
        let root = vault_with_docs("staged-first-cancel", 4);
        let mut session = Session::new();
        let epoch = session.begin_open();
        let mut pending =
            crate::session::PendingVault::prepare(root.to_str().unwrap(), epoch, None).unwrap();
        let reconciled = pending.reconcile(None).unwrap();
        let token = CancelToken::new();
        token.cancel();
        let err = pending
            .commit(&mut session, reconciled, Some(&token), None)
            .unwrap_err();
        assert_eq!(err.code(), "CANCELLED");
        assert!(!session.has_vault(), "首次开库取消后不得留下半成品 vault");
        assert!(session.vault().is_err());
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-7C：代数护栏——被更新的开库取代的候选不得安装。
    #[test]
    fn stale_candidate_cannot_install() {
        let old_root = temp_vault();
        let new_root = vault_with_docs("staged-stale", 2);
        let mut session = Session::new();
        session.open_vault(old_root.to_str().unwrap()).unwrap();
        let stale_epoch = session.begin_open();
        let mut pending =
            crate::session::PendingVault::prepare(new_root.to_str().unwrap(), stale_epoch, None)
                .unwrap();
        let reconciled = pending.reconcile(None).unwrap();
        let _newer = session.begin_open();
        let err = pending
            .commit(&mut session, reconciled, None, None)
            .unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");
        assert_eq!(session.vault().unwrap().root(), old_root.as_path());
        drop(session);
        let _ = fs::remove_dir_all(&old_root);
        let _ = fs::remove_dir_all(&new_root);
    }

    /// v0.12.11 / B4：`rebuild_index_with` 按批释放 index 锁——批间 emit 进度时
    /// `try_lock` 成功；旧实现全程持锁时该断言失败。
    #[test]
    fn rebuild_index_with_releases_lock_between_batches() {
        use crate::session::rebuild_index_with;
        let root = std::env::temp_dir().join(format!("iris-rebuild-lock-{}", unique_suffix()));
        fs::create_dir_all(&root).unwrap();
        for i in 0..(crate::index::BATCH_FILES + 5) {
            fs::write(
                root.join(format!("d{i:04}.md")),
                format!("# D{i}\n\n正文 {i}。\n"),
            )
            .unwrap();
        }
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let (index, root_str) = session.read_parts().unwrap();
        let index = index.unwrap();
        let flags: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
        let flags2 = flags.clone();
        let index2 = index.clone();
        let sink: crate::event::EventSink = Arc::new(move |ev| {
            if matches!(ev, KernelEvent::IndexProgress { .. }) {
                flags2.lock().unwrap().push(index2.try_lock().is_ok());
            }
        });
        let status = rebuild_index_with(&index, &root_str, sink, None, None).unwrap();
        assert_eq!(status.docs, crate::index::BATCH_FILES + 5);
        let flags = flags.lock().unwrap().clone();
        assert!(!flags.is_empty(), "应收到 rebuild 进度事件");
        assert!(
            flags.iter().all(|f| *f),
            "rebuild 进度必须在批间释放 index 锁之后 emit：try_lock 结果={flags:?}"
        );
        drop(session);
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-7B：`.iris/tmp/` 里残留的影子库文件名（取消 / 成功路径都必须为空）。
    fn shadow_leftovers(root: &std::path::Path) -> Vec<String> {
        let dir = root.join(".iris").join("tmp");
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("index-shadow-") {
                    out.push(name);
                }
            }
        }
        out
    }

    fn vault_with_docs(tag: &str, n: usize) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("iris-{tag}-{}", unique_suffix()));
        fs::create_dir_all(&root).unwrap();
        for i in 0..n {
            fs::write(
                root.join(format!("d{i:04}.md")),
                format!("# D{i}\n\n正文 {i}。\n"),
            )
            .unwrap();
        }
        root
    }

    /// M6-7D：事件带 runId 归属；取消一个运行不影响另一个。
    #[test]
    fn events_carry_run_id_and_cancel_is_per_run() {
        use crate::run::CancelToken;
        use crate::session::rebuild_index_with;
        let root_a = vault_with_docs("runid-a", 120);
        let root_b = vault_with_docs("runid-b", 40);
        let mut session_a = Session::new();
        session_a.open_vault(root_a.to_str().unwrap()).unwrap();
        let (index_a, root_a_str, _sink_a) = session_a.long_op_parts().unwrap();
        let mut session_b = Session::new();
        session_b.open_vault(root_b.to_str().unwrap()).unwrap();
        let (index_b, root_b_str, _sink_b) = session_b.long_op_parts().unwrap();

        fn run_id_of(ev: &KernelEvent) -> Option<&str> {
            match ev {
                KernelEvent::IndexProgress { run_id, .. }
                | KernelEvent::IndexReady { run_id, .. }
                | KernelEvent::IndexError { run_id, .. } => run_id.as_deref(),
                _ => None,
            }
        }

        // A：进度一到就取消——A 必须在提交点前停下。
        let seen_a: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_a2 = seen_a.clone();
        let token_a = CancelToken::new();
        let cancel_on_progress = token_a.clone();
        let sink_a: crate::event::EventSink = Arc::new(move |ev| {
            if matches!(ev, KernelEvent::IndexProgress { .. }) {
                cancel_on_progress.cancel();
            }
            seen_a2.lock().unwrap().push(ev);
        });
        let err = rebuild_index_with(&index_a, &root_a_str, sink_a, Some(&token_a), Some("run-a"))
            .unwrap_err();
        assert_eq!(err.code(), "CANCELLED");

        // B：不带令牌，照常跑完——A 的取消不影响它。
        let seen_b: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_b2 = seen_b.clone();
        let sink_b: crate::event::EventSink = Arc::new(move |ev| seen_b2.lock().unwrap().push(ev));
        let status =
            rebuild_index_with(&index_b, &root_b_str, sink_b, None, Some("run-b")).unwrap();
        assert_eq!(status.docs, 40);

        let evs_a = seen_a.lock().unwrap();
        assert!(!evs_a.is_empty(), "A 应发出过进度事件");
        assert!(
            evs_a.iter().all(|e| run_id_of(e) != Some("run-b")),
            "A 的事件里不得出现 B 的 runId"
        );
        assert!(
            evs_a.iter().any(|e| run_id_of(e) == Some("run-a")),
            "A 的事件应带 run-a"
        );
        let evs_b = seen_b.lock().unwrap();
        assert!(
            evs_b
                .iter()
                .filter(|e| matches!(
                    e,
                    KernelEvent::IndexProgress { .. } | KernelEvent::IndexReady { .. }
                ))
                .all(|e| run_id_of(e) == Some("run-b")),
            "B 的进度 / 完成事件都应带 run-b"
        );
        drop(session_a);
        drop(session_b);
        let _ = fs::remove_dir_all(&root_a);
        let _ = fs::remove_dir_all(&root_b);
    }

    /// M6-7E 夹具：在提交点前抢占终态（超时或用户取消），跑完四条长任务并断言
    /// 「终态正确 + 零副作用」——影子库、导出目标、候选 vault 一个都不落。
    fn assert_long_tasks_preempted_before_commit(
        expected_code: &'static str,
        preempt: impl Fn(&crate::run::CancelToken) + Send + Sync + 'static,
    ) {
        use crate::run::CancelToken;
        use crate::session::{rebuild_index_with, verify_index_with};

        fn err_of<T>(result: Result<T, crate::error::CoreError>) -> crate::error::CoreError {
            match result {
                Ok(_) => panic!("抢占终态的长任务不得成功"),
                Err(e) => e,
            }
        }
        // 入口预抢占与「运行中抢占」共用同一个抢占动作（后者要搬进 sink 闭包）。
        let preempt = Arc::new(preempt);

        // 1) index.rebuild / 2) index.verify：影子不得换入现库、不得残留影子文件。
        for verify in [false, true] {
            let root = vault_with_docs("preempt-index", 60);
            let mut session = Session::new();
            session.open_vault(root.to_str().unwrap()).unwrap();
            let (index, root_str, _sink) = session.long_op_parts().unwrap();
            // 现库打标记：抢占终态后它必须仍然缺席。
            index.lock().unwrap().remove_file("d0000.md").unwrap();
            let token = CancelToken::new();
            preempt(&token);
            let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
            let events2 = events.clone();
            let sink: crate::event::EventSink =
                Arc::new(move |ev| events2.lock().unwrap().push(ev));
            let err = if verify {
                verify_index_with(&index, &root_str, sink, Some(&token), None)
            } else {
                rebuild_index_with(&index, &root_str, sink, Some(&token), None)
            }
            .unwrap_err();
            assert_eq!(err.code(), expected_code);
            assert!(
                !index.lock().unwrap().contains("d0000.md"),
                "影子不得换入现库"
            );
            assert!(shadow_leftovers(&root).is_empty(), "不得残留影子库");
            assert!(
                !events
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|e| matches!(e, KernelEvent::IndexReady { .. })),
                "抢占终态不得发 IndexReady"
            );
            drop(session);
            let _ = fs::remove_dir_all(&root);
        }

        // 3) export.*（三种格式）：目标文件不落盘，临时目录不留残余。
        //    三条导出共用同一入口检查点，所以 pdf / typst 也在覆盖内——此前只测 docx。
        for format in ["docx", "pdf", "typst"] {
            let root = vault_with_docs("preempt-export", 3);
            let dest_dir =
                std::env::temp_dir().join(format!("iris-preempt-dest-{}", unique_suffix()));
            fs::create_dir_all(&dest_dir).unwrap();
            let dest = dest_dir.join(format!("out.{format}"));
            let token = CancelToken::new();
            preempt(&token);
            let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
            let events2 = events.clone();
            let sink: crate::event::EventSink =
                Arc::new(move |ev| events2.lock().unwrap().push(ev));
            let err = Session::export_doc_with_cancel(
                root.to_str().unwrap(),
                sink,
                "d0000.md",
                dest.to_str().unwrap(),
                format,
                Vec::new(),
                false,
                Some(&token),
                None,
            )
            .unwrap_err();
            assert_eq!(err.code(), expected_code, "format = {format}");
            assert!(!dest.exists(), "抢占终态不得落目标文件（{format}）");
            let leftovers: Vec<String> = fs::read_dir(&dest_dir)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| e.file_name().to_string_lossy().to_string())
                        .filter(|n| n.contains(".iris-tmp-"))
                        .collect()
                })
                .unwrap_or_default();
            assert!(
                leftovers.is_empty(),
                "不得残留导出临时文件（{format}）：{leftovers:?}"
            );
            assert!(
                !events
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|e| matches!(e, KernelEvent::ExportDone { .. })),
                "抢占终态不得发 ExportDone（{format}）"
            );
            let _ = fs::remove_dir_all(&root);
            let _ = fs::remove_dir_all(&dest_dir);
        }

        // 3b) 运行中被抢占（重建）：进度一到就抢占——现库不动、影子清理、不发 IndexReady。
        //     入口预抢占之外的第二种时点：证明「提交点前任何时刻被抢占」都零副作用。
        {
            let root = vault_with_docs("preempt-midrun", 120);
            let mut session = Session::new();
            session.open_vault(root.to_str().unwrap()).unwrap();
            let (index, root_str, _sink) = session.long_op_parts().unwrap();
            index.lock().unwrap().remove_file("d0000.md").unwrap();
            let token = CancelToken::new();
            let preempt2 = preempt.clone();
            let token2 = token.clone();
            let events: Arc<Mutex<Vec<KernelEvent>>> = Arc::new(Mutex::new(Vec::new()));
            let events2 = events.clone();
            let sink: crate::event::EventSink = Arc::new(move |ev| {
                if matches!(ev, KernelEvent::IndexProgress { .. }) {
                    preempt2(&token2);
                }
                events2.lock().unwrap().push(ev);
            });
            let err = err_of(rebuild_index_with(
                &index,
                &root_str,
                sink,
                Some(&token),
                None,
            ));
            assert_eq!(err.code(), expected_code);
            assert!(
                !index.lock().unwrap().contains("d0000.md"),
                "运行中被抢占也不得换入影子"
            );
            assert!(shadow_leftovers(&root).is_empty(), "不得残留影子库");
            assert!(
                !events
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|e| matches!(e, KernelEvent::IndexReady { .. })),
                "运行中被抢占不得发 IndexReady"
            );
            drop(session);
            let _ = fs::remove_dir_all(&root);
        }

        // 4) app.openVault：旧库不动；首次开库不留半成品 vault。
        {
            let old_root = temp_vault();
            let new_root = vault_with_docs("preempt-open", 4);
            let mut session = Session::new();
            session.open_vault(old_root.to_str().unwrap()).unwrap();
            let token = CancelToken::new();
            preempt(&token);
            let epoch = session.begin_open();
            let err = err_of(crate::session::PendingVault::prepare(
                new_root.to_str().unwrap(),
                epoch,
                Some(&token),
            ));
            assert_eq!(err.code(), expected_code);
            assert_eq!(session.vault().unwrap().root(), old_root.as_path());
            assert_eq!(
                session.vault().unwrap().read_doc("a.md").unwrap().text,
                "# a"
            );
            drop(session);

            // 首次开库：抢占终态后仍无 vault。
            let mut fresh = Session::new();
            let token = CancelToken::new();
            preempt(&token);
            let epoch = fresh.begin_open();
            let err = err_of(crate::session::PendingVault::prepare(
                new_root.to_str().unwrap(),
                epoch,
                Some(&token),
            ));
            assert_eq!(err.code(), expected_code);
            assert!(!fresh.has_vault(), "首次开库被抢占后不得留下半成品 vault");
            let _ = fs::remove_dir_all(&old_root);
            let _ = fs::remove_dir_all(&new_root);
        }
    }

    /// M6-7 复核：同 root 重开不另起候选监听器，提交后保留原监听器与自写记录
    /// （否则会出现两个监听器双写同一索引库；取消还可能把现库改在半路）。
    #[test]
    fn same_root_reopen_keeps_existing_watcher() {
        let root = vault_with_docs("same-root", 3);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        assert!(session.watcher.is_some(), "首次开库应有监听器");
        let epoch = session.begin_open();
        assert!(session.is_same_root(root.to_str().unwrap()));
        let mut pending =
            crate::session::PendingVault::prepare_with(root.to_str().unwrap(), epoch, None, true)
                .unwrap();
        assert!(pending.watcher.is_none(), "同 root 候选不得另起监听器");
        let reconciled = pending.reconcile(None).unwrap();
        let info = pending
            .commit(&mut session, reconciled, None, None)
            .unwrap();
        assert_eq!(info.docs.len(), 3);
        assert!(session.watcher.is_some(), "提交后必须仍有监听器");
        drop(session);
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-7E 常驻断言（1/2 · 超时取消）：四条长任务在提交点前被超时打断时，一律以
    /// `TIMED_OUT` 结束且不留半成品。
    ///
    /// 理由：spec §3.2 的「提交点前被抢占终态不得留下副作用」在超时一侧的可执行形式——
    /// 超时与用户取消同走一台状态机，宿主计时器到点即抢占；影子库、导出目标、候选 vault
    /// 都不允许因超时落地。
    #[test]
    fn long_tasks_time_out_before_commit_without_side_effects() {
        assert_long_tasks_preempted_before_commit("TIMED_OUT", |token| {
            assert!(token.timeout(), "超时必须赢得终态");
        });
    }

    /// M6-7E 常驻断言（2/2 · 用户取消）：四条长任务在提交点前被用户取消时，一律以
    /// `CANCELLED` 结束且不留半成品。
    ///
    /// 理由：与超时同一台状态机的取消一侧——`command_cancel` 受理不等于已停住，命令仍以
    /// `CANCELLED` 或更早的成功为准；这条断言把「取消必达终态 + 零副作用」钉在四条长任务上。
    #[test]
    fn long_tasks_cancel_before_commit_without_side_effects() {
        assert_long_tasks_preempted_before_commit("CANCELLED", |token| {
            token.cancel();
        });
    }

    /// M6-7B：重建在提交点前被取消——现库不动、影子被清理、不发 IndexReady。
    #[test]
    fn rebuild_cancel_before_commit_keeps_live_index_and_drops_shadow() {
        use crate::run::CancelToken;
        use crate::session::rebuild_index_with;
        let root = vault_with_docs("rebuild-cancel", 120);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let (index, root_str, _sink) = session.long_op_parts().unwrap();
        // 现库打标记：删掉一篇的索引行；提交前取消时它必须仍然缺席。
        index.lock().unwrap().remove_file("d0000.md").unwrap();
        assert!(!index.lock().unwrap().contains("d0000.md"));

        let token = CancelToken::new();
        let cancel_token = token.clone();
        let ready = Arc::new(Mutex::new(false));
        let ready2 = ready.clone();
        let sink: crate::event::EventSink = Arc::new(move |ev| match ev {
            KernelEvent::IndexProgress { .. } => {
                cancel_token.cancel();
            }
            KernelEvent::IndexReady { .. } => {
                *ready2.lock().unwrap() = true;
            }
            _ => {}
        });
        let err = rebuild_index_with(&index, &root_str, sink, Some(&token), None).unwrap_err();
        assert_eq!(err.code(), "CANCELLED");
        assert!(
            !index.lock().unwrap().contains("d0000.md"),
            "取消后现库不得被影子覆盖"
        );
        assert!(!*ready.lock().unwrap(), "取消不得发 IndexReady");
        assert!(shadow_leftovers(&root).is_empty(), "取消后不得残留影子库");
        drop(session);
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-7B：超时与取消走同一台状态机——超时同样不动现库、清影子、不发 IndexReady。
    #[test]
    fn rebuild_timeout_before_commit_keeps_live_index_and_drops_shadow() {
        use crate::run::CancelToken;
        use crate::session::rebuild_index_with;
        let root = vault_with_docs("rebuild-timeout", 120);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let (index, root_str, _sink) = session.long_op_parts().unwrap();
        index.lock().unwrap().remove_file("d0000.md").unwrap();

        let token = CancelToken::new();
        let timeout_token = token.clone();
        let ready = Arc::new(Mutex::new(false));
        let ready2 = ready.clone();
        let sink: crate::event::EventSink = Arc::new(move |ev| match ev {
            KernelEvent::IndexProgress { .. } => {
                timeout_token.timeout();
            }
            KernelEvent::IndexReady { .. } => {
                *ready2.lock().unwrap() = true;
            }
            _ => {}
        });
        let err = rebuild_index_with(&index, &root_str, sink, Some(&token), None).unwrap_err();
        assert_eq!(err.code(), "TIMED_OUT");
        assert!(!index.lock().unwrap().contains("d0000.md"));
        assert!(!*ready.lock().unwrap());
        assert!(shadow_leftovers(&root).is_empty());
        drop(session);
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-7B：校验的入口检查点——已超时的运行不得建影子、不得动现库。
    #[test]
    fn verify_timeout_at_entry_keeps_live_index_and_drops_shadow() {
        use crate::run::CancelToken;
        use crate::session::verify_index_with;
        let root = vault_with_docs("verify-timeout", 40);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let (index, root_str, _sink) = session.long_op_parts().unwrap();
        index.lock().unwrap().remove_file("d0000.md").unwrap();

        let token = CancelToken::new();
        assert!(token.timeout());
        let err = verify_index_with(
            &index,
            &root_str,
            crate::event::null_sink(),
            Some(&token),
            None,
        )
        .unwrap_err();
        assert_eq!(err.code(), "TIMED_OUT");
        assert!(!index.lock().unwrap().contains("d0000.md"));
        assert!(shadow_leftovers(&root).is_empty());
        drop(session);
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-7B：成功路径同样不留影子（重建与校验各跑一次）。
    #[test]
    fn shadow_index_is_removed_after_success() {
        let root = vault_with_docs("shadow-success", 30);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let rebuilt = session.rebuild_index().unwrap();
        assert_eq!(rebuilt.docs, 30);
        assert!(shadow_leftovers(&root).is_empty(), "重建后不得残留影子库");
        let verified = session.verify_index().unwrap();
        assert_eq!(verified.docs, 30);
        assert!(shadow_leftovers(&root).is_empty(), "校验后不得残留影子库");
        drop(session);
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
