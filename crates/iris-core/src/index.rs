//! 派生索引（S3 §4.1）：`.iris/index.sqlite3`，documents + blocks。
//!
//! 索引是缓存不是数据（spec I1/I2）：随时可从 vault 重建，任何损坏都以删库重建处理。

use std::path::Path;
use std::time::UNIX_EPOCH;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;
use crate::parser::{BlockKind, parse_doc};
use crate::vault::{DocMeta, mtime_ms};
use crate::write::cleanup_temp_files;

pub const SCHEMA_VERSION: &str = "2";

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct IndexStatus {
    pub state: String,
    pub done: usize,
    pub total: usize,
    pub docs: usize,
    pub blocks: usize,
    pub parse_errors: usize,
    /// 索引不可用原因（state == "unavailable" 时）
    #[ts(optional)]
    pub reason: Option<String>,
}

/// 只读块查询结果（S0 §4.2 / §5）。`block_id` 只返回 effective ID；
/// 重复或非法候选在索引里已降级为 NULL。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BlockRecord {
    pub doc: String,
    pub address: String,
    pub block_id: Option<String>,
    pub kind: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct IndexOutcome {
    pub rel_path: String,
    pub parse_error: Option<String>,
    /// 符号链接/越界等缓存不可索引路径；不写 documents 行
    pub skipped: Option<String>,
}

pub struct Indexer {
    conn: Connection,
    /// rebuild / reconcile 进度
    done: usize,
    total: usize,
}

/// 只重算受影响的候选 ID：全库唯一 → effective；否则降级为 NULL。
///
/// 不能对每次保存都 `UPDATE` 全表：2k 篇带 ID 的笔记会把重建从 ~300ms 拖到
/// 秒级（O(n²)）。单文件写入只会改变“该文件旧/新候选 ID”的唯一性。
fn refresh_candidate(conn: &Connection, id: &str) -> Result<(), CoreError> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM blocks WHERE id_candidate = ?1",
            params![id],
            |r| r.get(0),
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    if count == 1 {
        conn.execute(
            "UPDATE blocks SET block_id = id_candidate WHERE id_candidate = ?1",
            params![id],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    } else {
        conn.execute(
            "UPDATE blocks SET block_id = NULL WHERE id_candidate = ?1",
            params![id],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    }
    Ok(())
}

fn document_candidate_ids(conn: &Connection, doc_id: i64) -> Result<Vec<String>, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT id_candidate FROM blocks
             WHERE doc_id = ?1 AND id_candidate IS NOT NULL",
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![doc_id], |r| r.get::<_, String>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

impl Indexer {
    /// 建 `.iris/`、开库、校验 schema、清理过期临时文件。损坏则删库重建。
    pub fn open(root: &Path) -> Result<Self, CoreError> {
        let iris_dir = root.join(".iris");
        if crate::write::reject_symlink(&iris_dir).is_err() {
            return Err(CoreError::IndexUnavailable(
                ".iris 是符号链接，拒绝写入索引".into(),
            ));
        }
        std::fs::create_dir_all(&iris_dir).map_err(|e| {
            CoreError::IndexUnavailable(format!("无法创建 .iris（只读 vault？）：{e}"))
        })?;
        cleanup_temp_files(&root.to_string_lossy());
        let db_path = iris_dir.join("index.sqlite3");
        for suffix in ["", "-wal", "-shm"] {
            let mut p = db_path.as_os_str().to_owned();
            p.push(suffix);
            if crate::write::reject_symlink(std::path::Path::new(&p)).is_err() {
                return Err(CoreError::IndexUnavailable(
                    "索引数据库文件是符号链接，拒绝使用".into(),
                ));
            }
        }
        let conn = match Self::connect(&db_path) {
            Ok(conn) => conn,
            Err(e) => {
                // 损坏/不可写：删文件重建（索引可丢弃，不触碰 vault）
                let _ = std::fs::remove_file(&db_path);
                Self::connect(&db_path).map_err(|e2| {
                    CoreError::IndexUnavailable(format!("无法打开索引数据库：{e}; {e2}"))
                })?
            }
        };
        let mut me = Self {
            conn,
            done: 0,
            total: 0,
        };
        if me.ensure_schema().is_err() {
            // 损坏（含 WAL 残留）：删库重建，不触碰 vault
            drop(me);
            remove_db_files(&db_path);
            let conn = Self::connect(&db_path)
                .map_err(|e| CoreError::IndexUnavailable(format!("无法重建索引数据库：{e}")))?;
            let mut me = Self {
                conn,
                done: 0,
                total: 0,
            };
            me.ensure_schema()
                .map_err(|e| CoreError::IndexUnavailable(format!("无法建立索引 schema：{e}")))?;
            return Ok(me);
        }
        Ok(me)
    }

    fn connect(db_path: &Path) -> Result<Connection, CoreError> {
        let conn = Connection::open(db_path).map_err(|e| CoreError::Internal(e.to_string()))?;
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        conn.pragma_update(None, "foreign_keys", "ON").ok();
        Ok(conn)
    }

    fn ensure_schema(&mut self) -> Result<(), CoreError> {
        // 首次建库时 meta 表不存在：任何读取失败都按「无 schema」重建
        let version: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        if version.as_deref() == Some(SCHEMA_VERSION) {
            return Ok(());
        }
        // schema 不匹配：清空重建（派生数据，不做迁移）
        let tx = self
            .conn
            .transaction()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS blocks;
             DROP TABLE IF EXISTS documents;
             DROP TABLE IF EXISTS meta;",
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE documents (
               id            INTEGER PRIMARY KEY,
               path          TEXT NOT NULL UNIQUE,
               title         TEXT NOT NULL,
               size          INTEGER NOT NULL,
               mtime_ms      INTEGER NOT NULL,
               hash          TEXT NOT NULL,
               indexed_at_ms INTEGER NOT NULL,
               parse_status  TEXT NOT NULL DEFAULT 'ok',
               parse_error   TEXT
             );
             CREATE TABLE blocks (
               id            INTEGER PRIMARY KEY,
               doc_id        INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
               heading_index INTEGER NOT NULL,
               ordinal       INTEGER NOT NULL,
               kind          TEXT NOT NULL,
               level         INTEGER,
               start_byte    INTEGER NOT NULL,
               end_byte      INTEGER NOT NULL,
               start_utf16   INTEGER NOT NULL,
               end_utf16     INTEGER NOT NULL,
               text          TEXT NOT NULL,
               block_id      TEXT,
               id_candidate  TEXT,
               id_start_byte INTEGER,
               id_end_byte   INTEGER,
               id_start_utf16 INTEGER,
               id_end_utf16  INTEGER
             );
             CREATE INDEX idx_blocks_doc ON blocks(doc_id, heading_index, ordinal);
             CREATE INDEX idx_blocks_block_id ON blocks(block_id);
             CREATE INDEX idx_blocks_id_candidate ON blocks(id_candidate);",
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('schema_version', ?1)",
            params![SCHEMA_VERSION],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.commit().map_err(|e| CoreError::Internal(e.to_string()))
    }

    /// 单文件事务：upsert document、删旧 blocks、插新 blocks。
    pub fn index_file(&mut self, root: &str, rel_path: &str) -> Result<IndexOutcome, CoreError> {
        let path = match crate::path::resolve_read_target(root, rel_path) {
            Ok(Some(path)) => path,
            Ok(None) => {
                self.remove_file(rel_path);
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: None,
                    skipped: Some("文件不存在".into()),
                });
            }
            Err(CoreError::InvalidPath) => {
                self.remove_file(rel_path);
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: None,
                    skipped: Some("符号链接或路径越界，已跳过".into()),
                });
            }
            Err(e) => {
                let msg = format!("无法解析路径：{e}");
                self.upsert_error(rel_path, rel_path, 0, 0, "", &msg)?;
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: Some(msg),
                    skipped: None,
                });
            }
        };
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.remove_file(rel_path);
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: None,
                    skipped: Some("文件不存在".into()),
                });
            }
            Err(e) => {
                let msg = format!("无法读取：{e}");
                self.upsert_error(rel_path, rel_path, 0, 0, "", &msg)?;
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: Some(msg),
                    skipped: None,
                });
            }
        };
        let size = bytes.len();
        let mtime = std::fs::metadata(&path).map(|m| mtime_ms(&m)).unwrap_or(0);
        let hash = blake3::hash(&bytes).to_hex().to_string();
        let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
        let title = crate::path::normalize_nfc(name.strip_suffix(".md").unwrap_or(name));

        let text = match String::from_utf8(bytes) {
            Ok(t) => t,
            Err(_) => {
                let msg = "文档不是 UTF-8 编码".to_string();
                self.upsert_error(rel_path, &title, size, mtime, &hash, &msg)?;
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: Some(msg),
                    skipped: None,
                });
            }
        };
        // 块偏移必须与编辑器缓冲同坐标系（read_doc 同口径：去 BOM、CRLF→LF）
        let stripped = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
        let normalized = stripped.replace("\r\n", "\n");

        let parsed = parse_doc(&normalized);
        // frontmatter 未闭合：整篇按正文处理并标错（spec §2.5）；
        // 硬解析失败（上方编码错误）才清空 blocks（S3 §4.4 M0 策略）。
        let parse_status = if parsed.frontmatter_error.is_some() {
            "error"
        } else {
            "ok"
        };
        let parse_error = parsed.frontmatter_error.clone();

        let tx = self
            .conn
            .transaction()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        tx.execute(
            "INSERT INTO documents (path, title, size, mtime_ms, hash, indexed_at_ms, parse_status, parse_error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(path) DO UPDATE SET
               title = excluded.title, size = excluded.size, mtime_ms = excluded.mtime_ms,
               hash = excluded.hash, indexed_at_ms = excluded.indexed_at_ms,
               parse_status = excluded.parse_status, parse_error = excluded.parse_error",
            params![rel_path, title, size as i64, mtime, hash, now, parse_status, parse_error],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        let doc_id: i64 = tx
            .query_row(
                "SELECT id FROM documents WHERE path = ?1",
                params![rel_path],
                |r| r.get(0),
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let old_ids = document_candidate_ids(&tx, doc_id)?;
        tx.execute("DELETE FROM blocks WHERE doc_id = ?1", params![doc_id])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut new_ids = std::collections::HashSet::new();
        for b in &parsed.blocks {
            let candidate = b.block_id.as_ref().map(|i| i.id.clone());
            if let Some(id) = &candidate {
                new_ids.insert(id.clone());
            }
            tx.execute(
                "INSERT INTO blocks (doc_id, heading_index, ordinal, kind, level, start_byte, end_byte, start_utf16, end_utf16, text,
                                     block_id, id_candidate, id_start_byte, id_end_byte, id_start_utf16, id_end_utf16)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    doc_id,
                    b.heading_index as i64,
                    b.ordinal as i64,
                    kind_str(b.kind),
                    b.level.map(|l| l as i64),
                    b.start_byte as i64,
                    b.end_byte as i64,
                    b.start_utf16 as i64,
                    b.end_utf16 as i64,
                    b.text,
                    candidate,
                    candidate,
                    b.block_id.as_ref().map(|i| i.start_byte as i64),
                    b.block_id.as_ref().map(|i| i.end_byte as i64),
                    b.block_id.as_ref().map(|i| i.start_utf16 as i64),
                    b.block_id.as_ref().map(|i| i.end_utf16 as i64),
                ],
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        }
        // 只有本文件旧/新候选 ID 的唯一性会变；逐 ID 增量重算。
        let mut affected: std::collections::HashSet<String> = old_ids.into_iter().collect();
        affected.extend(new_ids);
        for id in affected {
            refresh_candidate(&tx, &id)?;
        }
        tx.commit()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        Ok(IndexOutcome {
            rel_path: rel_path.to_string(),
            parse_error,
            skipped: None,
        })
    }

    fn upsert_error(
        &mut self,
        rel_path: &str,
        title: &str,
        size: usize,
        mtime: i64,
        hash: &str,
        message: &str,
    ) -> Result<(), CoreError> {
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let tx = self
            .conn
            .transaction()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute(
            "INSERT INTO documents (path, title, size, mtime_ms, hash, indexed_at_ms, parse_status, parse_error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'error', ?7)
             ON CONFLICT(path) DO UPDATE SET
               title = excluded.title, size = excluded.size, mtime_ms = excluded.mtime_ms,
               hash = excluded.hash, indexed_at_ms = excluded.indexed_at_ms,
               parse_status = 'error', parse_error = excluded.parse_error",
            params![rel_path, title, size as i64, mtime, hash, now, message],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        let doc_id: i64 = tx
            .query_row(
                "SELECT id FROM documents WHERE path = ?1",
                params![rel_path],
                |r| r.get(0),
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute("DELETE FROM blocks WHERE doc_id = ?1", params![doc_id])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.commit().map_err(|e| CoreError::Internal(e.to_string()))
    }

    pub fn remove_file(&mut self, rel_path: &str) {
        let doc_id: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM documents WHERE path = ?1",
                params![rel_path],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        let old_ids = doc_id
            .and_then(|id| document_candidate_ids(&self.conn, id).ok())
            .unwrap_or_default();
        let _ = self
            .conn
            .execute("DELETE FROM documents WHERE path = ?1", params![rel_path]);
        // 本文件删掉后，其他文件里同 ID 的候选可能恢复为 effective。
        for id in old_ids {
            let _ = refresh_candidate(&self.conn, &id);
        }
    }

    pub fn contains(&self, rel_path: &str) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM documents WHERE path = ?1",
                params![rel_path],
                |_| Ok(()),
            )
            .optional()
            .map(|r| r.is_some())
            .unwrap_or(false)
    }

    pub fn has_effective_block_id(&self, id: &str) -> Result<bool, CoreError> {
        self.conn
            .query_row(
                "SELECT 1 FROM blocks WHERE block_id = ?1 LIMIT 1",
                params![id],
                |_| Ok(()),
            )
            .optional()
            .map(|r| r.is_some())
            .map_err(|e| CoreError::Internal(e.to_string()))
    }

    /// 按 `(doc, address)` 只读查询块；地址是索引内部形态 `#3/¶2`。
    pub fn block_get(
        &self,
        rel_path: &str,
        heading_index: u32,
        ordinal: u32,
    ) -> Result<BlockRecord, CoreError> {
        self.conn
            .query_row(
                "SELECT d.path, b.heading_index, b.ordinal, b.block_id, b.kind,
                        b.start_byte, b.end_byte, b.start_utf16, b.end_utf16, b.text
                 FROM blocks b JOIN documents d ON d.id = b.doc_id
                 WHERE d.path = ?1 AND b.heading_index = ?2 AND b.ordinal = ?3",
                params![rel_path, heading_index as i64, ordinal as i64],
                block_record_from_row,
            )
            .optional()
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .ok_or(CoreError::NotFound)
    }

    /// 按 effective block ID 只读查询；候选（重复/非法）永不命中。
    pub fn block_get_by_id(&self, id: &str) -> Result<BlockRecord, CoreError> {
        self.conn
            .query_row(
                "SELECT d.path, b.heading_index, b.ordinal, b.block_id, b.kind,
                        b.start_byte, b.end_byte, b.start_utf16, b.end_utf16, b.text
                 FROM blocks b JOIN documents d ON d.id = b.doc_id
                 WHERE b.block_id = ?1 LIMIT 1",
                params![id],
                block_record_from_row,
            )
            .optional()
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .ok_or(CoreError::NotFound)
    }

    /// 冻结 ID 分配前的全库候选检查：候选也算占用，避免新 ID 与手写冲突。
    pub fn has_block_id_candidate(&self, id: &str) -> Result<bool, CoreError> {
        self.conn
            .query_row(
                "SELECT 1 FROM blocks WHERE id_candidate = ?1 LIMIT 1",
                params![id],
                |_| Ok(()),
            )
            .optional()
            .map(|r| r.is_some())
            .map_err(|e| CoreError::Internal(e.to_string()))
    }

    /// 全量重建：清空两表，扫描全部 `.md` 逐文件索引；每 50 个回调进度。
    pub fn rebuild(
        &mut self,
        root: &Path,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<IndexStatus, CoreError> {
        let info = crate::vault::scan_vault(root)?;
        self.conn
            .execute("DELETE FROM documents", [])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        self.conn
            .execute("DELETE FROM blocks", [])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let total = info.docs.len();
        self.total = total;
        self.done = 0;
        let root_str = root.to_string_lossy().to_string();
        for (i, doc) in info.docs.iter().enumerate() {
            self.index_file(&root_str, &doc.rel_path)?;
            self.done = i + 1;
            if self.done.is_multiple_of(50) || self.done == total {
                progress(self.done, total);
            }
        }
        Ok(self.status())
    }

    /// 全量对账：目录 rename/删除、need_rescan 等无法按单文件处理的场景。
    pub fn reconcile_all(
        &mut self,
        root: &Path,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<IndexStatus, CoreError> {
        let info = crate::vault::scan_vault(root)?;
        self.reconcile(root, &info.docs, progress)
    }

    /// 打开时对账：新增/变更（size/mtime）重索引，消失的行删除。
    pub fn reconcile(
        &mut self,
        root: &Path,
        docs: &[DocMeta],
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<IndexStatus, CoreError> {
        let total = docs.len();
        self.total = total;
        self.done = 0;
        let root_str = root.to_string_lossy().to_string();

        let mut seen = std::collections::HashSet::new();
        for (i, doc) in docs.iter().enumerate() {
            seen.insert(doc.rel_path.clone());
            let stale: Option<(i64, i64)> = self
                .conn
                .query_row(
                    "SELECT size, mtime_ms FROM documents WHERE path = ?1",
                    params![doc.rel_path],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let changed = match stale {
                None => true,
                Some((size, mtime)) => size != doc.size as i64 || mtime != doc.mtime_ms,
            };
            if changed {
                self.index_file(&root_str, &doc.rel_path)?;
            }
            self.done = i + 1;
            if self.done.is_multiple_of(50) || self.done == total {
                progress(self.done, total);
            }
        }
        // 清理消失的文档行
        let stale_paths: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT path FROM documents")
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            rows.filter_map(|r| r.ok())
                .filter(|p| !seen.contains(p))
                .collect()
        };
        for p in stale_paths {
            self.remove_file(&p);
        }
        Ok(self.status())
    }

    pub fn status(&self) -> IndexStatus {
        let docs: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
            .unwrap_or(0);
        let blocks: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM blocks", [], |r| r.get(0))
            .unwrap_or(0);
        let parse_errors: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM documents WHERE parse_status = 'error'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let state = if self.total > 0 && self.done < self.total {
            "indexing"
        } else {
            "ready"
        };
        IndexStatus {
            state: state.to_string(),
            done: self.done,
            total: self.total,
            docs: docs as usize,
            blocks: blocks as usize,
            parse_errors: parse_errors as usize,
            reason: None,
        }
    }

    /// 视图/树/⌘P 的文档清单（查询 = 真相）。
    pub fn doc_list(&self) -> Result<Vec<DocMeta>, CoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, title, size, mtime_ms FROM documents ORDER BY path")
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DocMeta {
                    rel_path: r.get(0)?,
                    title: r.get(1)?,
                    size: r.get::<_, i64>(2)? as u64,
                    mtime_ms: r.get(3)?,
                })
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Internal(e.to_string()))
    }

    /// 解析错误清单（状态栏可展开列表）。
    pub fn parse_errors(&self) -> Result<Vec<(String, String)>, CoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, COALESCE(parse_error, '') FROM documents WHERE parse_status = 'error' ORDER BY path")
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Internal(e.to_string()))
    }
}

fn block_record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BlockRecord> {
    let heading_index: i64 = row.get(1)?;
    let ordinal: i64 = row.get(2)?;
    Ok(BlockRecord {
        doc: row.get(0)?,
        address: format!("#{heading_index}/¶{ordinal}"),
        block_id: row.get(3)?,
        kind: row.get(4)?,
        start_byte: row.get::<_, i64>(5)? as usize,
        end_byte: row.get::<_, i64>(6)? as usize,
        start_utf16: row.get::<_, i64>(7)? as usize,
        end_utf16: row.get::<_, i64>(8)? as usize,
        text: row.get(9)?,
    })
}

fn remove_db_files(db_path: &Path) {
    let _ = std::fs::remove_file(db_path);
    let mut wal = db_path.as_os_str().to_owned();
    wal.push("-wal");
    let _ = std::fs::remove_file(std::path::PathBuf::from(wal));
    let mut shm = db_path.as_os_str().to_owned();
    shm.push("-shm");
    let _ = std::fs::remove_file(std::path::PathBuf::from(shm));
}

fn kind_str(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading => "heading",
        BlockKind::Paragraph => "paragraph",
        BlockKind::QuoteParagraph => "quote_paragraph",
        BlockKind::ListItem => "list_item",
        BlockKind::Code => "code",
        BlockKind::Math => "math",
        BlockKind::Table => "table",
        BlockKind::Html => "html",
        BlockKind::Footnote => "footnote",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn unique_suffix() -> String {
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
            let root = std::env::temp_dir().join(format!("iris-idx-{}", unique_suffix()));
            fs::create_dir_all(&root).unwrap();
            TempVault { root }
        }
        fn write_bytes(&self, rel: &str, content: &[u8]) {
            let p = self.root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, content).unwrap();
        }
        fn write(&self, rel: &str, content: &str) {
            let p = self.root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, content).unwrap();
        }
    }

    impl Drop for TempVault {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn rows(index: &Indexer) -> Vec<(String, i64, i64, String)> {
        let mut stmt = index
            .conn
            .prepare("SELECT path, heading_index, ordinal, kind FROM blocks JOIN documents ON documents.id = blocks.doc_id ORDER BY path, heading_index, ordinal")
            .unwrap();
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap();
        rows.map(|r| r.unwrap()).collect()
    }

    #[test]
    fn crlf_offsets_align_with_editor_buffer() {
        // 块偏移必须落在 read_doc 的归一文本（编辑器缓冲）坐标系
        let v = TempVault::new();
        v.write_bytes("crlf.md", "# 标题\r\n\r\n段落一\r\n".as_bytes());
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let doc = crate::vault::read_doc(&v.root.to_string_lossy(), "crlf.md").unwrap();
        let mut stmt = idx
            .conn
            .prepare(
                "SELECT start_byte, end_byte, text FROM blocks ORDER BY heading_index, ordinal",
            )
            .unwrap();
        let blocks: Vec<(i64, i64, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert!(!blocks.is_empty());
        for (start, end, text) in &blocks {
            let slice = &doc.text[*start as usize..*end as usize];
            assert_eq!(slice, text, "块偏移与编辑器缓冲错位");
        }
    }

    #[cfg(unix)]
    #[test]
    fn index_skips_symlink_outside_vault() {
        let v = TempVault::new();
        let outside = TempVault::new();
        v.write("real.md", "# real");
        outside.write("secret.md", "# secret");
        std::os::unix::fs::symlink(outside.root.join("secret.md"), v.root.join("link.md")).unwrap();
        let mut idx = Indexer::open(&v.root).unwrap();
        let outcome = idx
            .index_file(&v.root.to_string_lossy(), "link.md")
            .unwrap();
        assert!(outcome.skipped.is_some());
        assert!(!idx.contains("link.md"));
        assert_eq!(idx.doc_list().unwrap().len(), 0);
    }

    #[test]
    fn block_ids_are_indexed_and_duplicates_demoted_then_restored() {
        let v = TempVault::new();
        v.write("a.md", "# A\n\n段落 ^a1b2c\n");
        v.write("b.md", "# B\n\n段落 ^a1b2c\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        let effective = |idx: &Indexer, path: &str| -> Option<String> {
            idx.conn
                .query_row(
                    "SELECT block_id FROM blocks JOIN documents ON documents.id = blocks.doc_id WHERE documents.path = ?1 AND block_id IS NOT NULL",
                    params![path],
                    |r| r.get(0),
                )
                .optional()
                .unwrap()
        };
        assert_eq!(effective(&idx, "a.md"), None, "重复 ID 必须降级");
        assert_eq!(effective(&idx, "b.md"), None, "重复 ID 必须降级");

        v.write("b.md", "# B\n\n段落 ^z9y8x\n");
        idx.index_file(&v.root.to_string_lossy(), "b.md").unwrap();
        assert_eq!(
            effective(&idx, "a.md").as_deref(),
            Some("a1b2c"),
            "冲突解除后原 ID 应恢复"
        );
        assert_eq!(effective(&idx, "b.md").as_deref(), Some("z9y8x"));
        assert!(idx.has_block_id_candidate("a1b2c").unwrap());
    }

    #[test]
    fn block_get_by_address_and_id_agree() {
        let v = TempVault::new();
        v.write("a.md", "# A\n\n段落 ^abc12\n\n```\nx\n```\n\n^c0de5\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        let by_addr = idx.block_get("a.md", 1, 2).unwrap();
        assert_eq!(by_addr.doc, "a.md");
        assert_eq!(by_addr.address, "#1/¶2");
        assert_eq!(by_addr.block_id.as_deref(), Some("abc12"));
        assert_eq!(by_addr.kind, "paragraph");
        assert_eq!(&by_addr.text[..6], "段落");
        assert_eq!(by_addr.start_byte, 5);
        assert_eq!(by_addr.text.len(), by_addr.end_byte - by_addr.start_byte);

        let by_id = idx.block_get_by_id("abc12").unwrap();
        assert_eq!(by_id, by_addr, "两种查询必须返回同一块");

        let code = idx.block_get_by_id("c0de5").unwrap();
        assert_eq!(code.address, "#1/¶3");
        assert_eq!(code.kind, "code");
        assert_eq!(code.text, "```\nx\n```");
    }

    #[test]
    fn block_get_reports_not_found_and_duplicates_are_never_effective() {
        let v = TempVault::new();
        v.write("a.md", "# A\n\n段落 ^abc12\n");
        v.write("b.md", "# B\n\n段落 ^abc12\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        assert_eq!(
            idx.block_get_by_id("abc12").unwrap_err().code(),
            "NOT_FOUND",
            "重复 ID 降级后不得按 ID 命中"
        );
        assert!(idx.block_get("a.md", 1, 2).unwrap().block_id.is_none());
        assert!(idx.block_get("a.md", 9, 9).is_err());
        assert!(idx.block_get("missing.md", 1, 1).is_err());

        // 冲突解除后恢复 effective
        v.write("b.md", "# B\n\n段落 ^z9y8x\n");
        idx.index_file(&v.root.to_string_lossy(), "b.md").unwrap();
        assert_eq!(
            idx.block_get_by_id("abc12").unwrap().doc,
            "a.md",
            "冲突解除后原 ID 恢复"
        );
    }

    #[test]
    fn removing_duplicate_file_restores_survivor_id() {
        let v = TempVault::new();
        v.write("a.md", "# A\n\n段落 ^abc12\n");
        v.write("b.md", "# B\n\n段落 ^abc12\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(
            idx.block_get_by_id("abc12").unwrap_err().code(),
            "NOT_FOUND",
            "重复候选先降级"
        );

        idx.remove_file("b.md");
        assert_eq!(
            idx.block_get_by_id("abc12").unwrap().doc,
            "a.md",
            "删除重复文件后幸存者恢复 effective"
        );
    }

    #[test]
    fn external_id_removal_is_not_repaired() {
        let v = TempVault::new();
        v.write("a.md", "# A\n\n段落 ^abc12\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(idx.block_get_by_id("abc12").unwrap().doc, "a.md");

        // 外部编辑删掉 ID：重新索引后 effective 消失，文件不得被自动补写
        v.write("a.md", "# A\n\n段落\n");
        idx.index_file(&v.root.to_string_lossy(), "a.md").unwrap();
        assert_eq!(
            idx.block_get_by_id("abc12").unwrap_err().code(),
            "NOT_FOUND"
        );
        assert_eq!(
            fs::read_to_string(v.root.join("a.md")).unwrap(),
            "# A\n\n段落\n",
            "索引不得改写文件"
        );
    }

    #[test]
    fn index_title_strips_only_one_suffix() {
        let v = TempVault::new();
        v.write("a.md.md", "# x");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let list = idx.doc_list().unwrap();
        assert_eq!(list[0].title, "a.md");
    }

    #[test]
    fn reconcile_catches_changes_while_closed() {
        let v = TempVault::new();
        v.write("a.md", "# 一版");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        drop(idx);

        // 应用关闭期间：外部修改 + 新建 + 删除
        v.write("a.md", "# 二版\n\n新增段落");
        v.write("new.md", "新文件");
        // 模拟重新打开：scan 后对账
        let info = crate::vault::scan_vault(&v.root).unwrap();
        let mut idx2 = Indexer::open(&v.root).unwrap();
        idx2.reconcile(&v.root, &info.docs, &mut |_, _| {}).unwrap();
        let paths: Vec<String> = idx2
            .doc_list()
            .unwrap()
            .into_iter()
            .map(|d| d.rel_path)
            .collect();
        assert_eq!(paths, vec!["a.md", "new.md"]);
        let a_blocks = rows(&idx2).into_iter().filter(|r| r.0 == "a.md").count();
        assert!(a_blocks >= 2, "变更文件应被重新索引");
    }

    /// ts-rs 导出索引状态到前端绑定目录。
    #[test]
    fn export_ts_bindings() {
        use ts_rs::TS as _;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        IndexStatus::export_all_to(&dir).unwrap();
        BlockRecord::export_all_to(&dir).unwrap();
    }

    #[test]
    fn rebuild_twice_identical_rows() {
        let v = TempVault::new();
        v.write("a.md", "# A\n正文\n");
        v.write("sub/b.md", "> 引用\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        let s1 = idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let r1 = rows(&idx);
        let s2 = idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let r2 = rows(&idx);
        assert_eq!(r1, r2);
        assert_eq!(s1.docs, s2.docs);
        assert_eq!(s1.blocks, s2.blocks);
    }

    #[test]
    fn rebuild_does_not_write_vault_files() {
        let v = TempVault::new();
        v.write("a.md", "# A\n");
        v.write("b.md", "正文\n");
        let before: Vec<(String, String)> = ["a.md", "b.md"]
            .iter()
            .map(|p| {
                let bytes = fs::read(v.root.join(p)).unwrap();
                (p.to_string(), blake3::hash(&bytes).to_hex().to_string())
            })
            .collect();
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let after: Vec<(String, String)> = ["a.md", "b.md"]
            .iter()
            .map(|p| {
                let bytes = fs::read(v.root.join(p)).unwrap();
                (p.to_string(), blake3::hash(&bytes).to_hex().to_string())
            })
            .collect();
        assert_eq!(before, after);
    }

    #[test]
    fn incremental_updates_only_changed_doc() {
        let v = TempVault::new();
        v.write("a.md", "# A\n");
        v.write("b.md", "# B\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let before_b = rows(&idx)
            .into_iter()
            .filter(|r| r.0 == "b.md")
            .collect::<Vec<_>>();

        v.write("a.md", "# A\n改了\n新增段\n");
        idx.index_file(&v.root.to_string_lossy(), "a.md").unwrap();
        let after_b = rows(&idx)
            .into_iter()
            .filter(|r| r.0 == "b.md")
            .collect::<Vec<_>>();
        assert_eq!(before_b, after_b, "b.md 的块不应变化");
        let a_rows = rows(&idx).into_iter().filter(|r| r.0 == "a.md").count();
        assert!(a_rows >= 2);
    }

    #[test]
    fn corruption_rebuilds_schema() {
        let v = TempVault::new();
        v.write("a.md", "# A\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        drop(idx);
        // 删除 schema_version → 重新 open 应重建 schema 并可再索引
        {
            let conn = Connection::open(v.root.join(".iris").join("index.sqlite3")).unwrap();
            conn.execute("DELETE FROM meta", []).unwrap();
        }
        let mut idx2 = Indexer::open(&v.root).unwrap();
        assert_eq!(idx2.status().docs, 0, "schema 重建后为空库");
        idx2.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(idx2.status().docs, 1);

        // 写坏数据库文件 → 删库重建
        drop(idx2);
        fs::write(
            v.root.join(".iris").join("index.sqlite3"),
            b"not a sqlite file",
        )
        .unwrap();
        let mut idx3 = Indexer::open(&v.root).unwrap();
        idx3.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(idx3.status().docs, 1);
    }

    #[test]
    fn parse_failure_marks_error_and_clears_blocks() {
        let v = TempVault::new();
        v.write("ok.md", "# ok\n");
        v.write_bytes("bad.md", &[0xff, 0xfe, 0x00]);
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let status = idx.status();
        assert_eq!(status.docs, 2);
        assert_eq!(status.parse_errors, 1);
        let bad_blocks = rows(&idx).into_iter().filter(|r| r.0 == "bad.md").count();
        assert_eq!(bad_blocks, 0, "硬解析失败清空 blocks");
        let ok_blocks = rows(&idx).into_iter().filter(|r| r.0 == "ok.md").count();
        assert!(ok_blocks >= 1, "其他文件不受影响");
        assert_eq!(idx.parse_errors().unwrap().len(), 1);
    }

    #[test]
    fn frontmatter_error_marks_but_keeps_blocks() {
        // spec §2.5：无闭合 frontmatter 整篇按正文处理并标错
        let v = TempVault::new();
        v.write("open.md", "---\ntitle: x\n# 标题\n正文\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(idx.status().parse_errors, 1);
        assert!(
            rows(&idx).into_iter().any(|r| r.0 == "open.md"),
            "整篇按正文索引"
        );
    }

    #[test]
    fn id_uniqueness_refresh_is_incremental_at_scale() {
        use std::time::Instant;
        let v = TempVault::new();
        for i in 0..1000 {
            v.write(
                &format!("d{}/n{i}.md", i % 20),
                &format!("# n{i}\n\n正文 ^{i:05}\n"),
            );
        }
        let mut idx = Indexer::open(&v.root).unwrap();
        let started = Instant::now();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let elapsed = started.elapsed();
        println!("1k 带 ID 重建耗时：{elapsed:?}");
        // 旧的全表 UPDATE 在 2k 篇时是秒级；增量刷新应保持百毫秒级。
        assert!(
            elapsed < std::time::Duration::from_secs(5),
            "带 ID 重建疑似 O(n²)：{elapsed:?}"
        );
        let effective: i64 = idx
            .conn
            .query_row(
                "SELECT COUNT(*) FROM blocks WHERE block_id IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(effective, 1000, "每个唯一 ID 都应是 effective");
    }

    #[test]
    fn perf_2k_first_index_and_30k_parse() {
        use std::time::Instant;
        let v = TempVault::new();
        for i in 0..2000 {
            let dir = format!("d{:02}", i % 20);
            v.write(
                &format!("{dir}/note-{i}.md"),
                &format!("# note {i}\n\n正文第 {i} 篇。\n"),
            );
        }
        let mut idx = Indexer::open(&v.root).unwrap();
        let t0 = Instant::now();
        let status = idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let elapsed = t0.elapsed();
        println!("2k 文件首次索引耗时：{elapsed:?}");
        assert_eq!(status.docs, 2000);
        assert!(elapsed < std::time::Duration::from_secs(10));

        let big = "中文段落 with emoji 😀 and **bold**.\n\n".repeat(800); // ~30k+ 字
        v.write("big.md", &big);
        let t1 = Instant::now();
        idx.index_file(&v.root.to_string_lossy(), "big.md").unwrap();
        let parse_elapsed = t1.elapsed();
        println!("30k 字单文档解析+索引耗时：{parse_elapsed:?}");
        assert!(parse_elapsed < std::time::Duration::from_secs(2));
    }
}
