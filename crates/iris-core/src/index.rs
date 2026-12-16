//! 派生索引（S3 §4.1）：`.iris/index.sqlite3`，documents + blocks。
//!
//! 索引是缓存不是数据（spec I1/I2）：随时可从 vault 重建，任何损坏都以删库重建处理。

use std::collections::HashSet;
use std::path::Path;
use std::time::UNIX_EPOCH;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;
use crate::parser::{BlockKind, is_valid_block_id, parse_doc};
use crate::path::{mtime_ms, normalize_nfc, reject_symlink};
use crate::resolver::{LinkKind, LinkStatus, block_snapshot, indexable_text, resolve_target};
use crate::search::{
    SearchHit, is_short_query, like_literal_pattern, like_pattern, relevance_score, text_snippet,
};
use crate::vault::DocMeta;
use crate::view::{self, Layout};

/// 一个文档的解析结果（v0.11.10）。
///
/// **纯函数产出**——读文件 + blake3 + UTF-8 解码 + BOM/CRLF 归一 + `parse_doc` +
/// `properties::parse`，全程无 `&mut self`、无 DB 访问。`ParsedDoc`（`parser.rs:96-108`）
/// 与 `Frontmatter`（`properties.rs:99-103`）都是全 owned、无生命周期、`Send + Sync`
/// 的类型（`parse_doc` 内部的 comrak arena 在返回前已 drop），所以本结构可 rayon 并行。
pub struct ParsedInput {
    pub rel_path: String,
    pub title: String,
    pub size: usize,
    pub mtime: i64,
    pub created: i64,
    pub hash: String,
    /// 读不到 / 非 UTF-8 时的降级：写 error 行，不阻断同批其余文档。
    pub read_error: Option<String>,
    /// 解析产物；`read_error` 非空时为 `None`。
    pub parsed: Option<crate::parser::ParsedDoc>,
    pub fm: Option<crate::properties::Frontmatter>,
}

/// 从磁盘读 + 哈希 + 解析（v0.11.10 纯函数，可并行）。
pub fn parse_one(root: &Path, rel_path: &str) -> ParsedInput {
    let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    let title = crate::path::normalize_nfc(name.strip_suffix(".md").unwrap_or(name));
    let path = root.join(rel_path);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            return ParsedInput {
                rel_path: rel_path.to_string(),
                title,
                size: 0,
                mtime: 0,
                created: 0,
                hash: String::new(),
                read_error: Some(format!("无法读取：{e}")),
                parsed: None,
                fm: None,
            };
        }
    };
    let size = bytes.len();
    let (mtime, created) = std::fs::metadata(&path)
        .map(|m| {
            let modified = mtime_ms(&m);
            let created = m
                .created()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(modified);
            (modified, created)
        })
        .unwrap_or((0, 0));
    let hash = blake3::hash(&bytes).to_hex().to_string();
    parse_bytes(rel_path, title, bytes, size, mtime, created, hash)
}

/// 从调用方已有的字节解析（v0.11.10；`index_file_with` 用，省掉一次读与一次哈希）。
pub fn parse_bytes(
    rel_path: &str,
    title: String,
    bytes: Vec<u8>,
    size: usize,
    mtime: i64,
    created: i64,
    hash: String,
) -> ParsedInput {
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => {
            return ParsedInput {
                rel_path: rel_path.to_string(),
                title,
                size,
                mtime,
                created,
                hash,
                read_error: Some("文档不是 UTF-8 编码".to_string()),
                parsed: None,
                fm: None,
            };
        }
    };
    // 块偏移必须与编辑器缓冲同坐标系（read_doc 同口径：去 BOM、CRLF→LF）
    let stripped = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
    let normalized = stripped.replace("\r\n", "\n");
    let parsed = parse_doc(&normalized);
    // frontmatter 未闭合：整篇按正文处理并标错（spec §2.5）；
    // 硬解析失败（非 UTF-8）才清空 blocks（S3 §4.4 M0 策略）。
    // 属性（S1）：严格子集解析；坏 YAML 属性置空并在索引标错，不阻断正文索引。
    let fm = crate::properties::parse(&normalized, parsed.body_offset);
    ParsedInput {
        rel_path: rel_path.to_string(),
        title,
        size,
        mtime,
        created,
        hash,
        read_error: None,
        parsed: Some(parsed),
        fm: Some(fm),
    }
}

/// 批内版错误行 upsert（v0.11.10）。
///
/// 与 `Indexer::upsert_error` 同语义，差别是**不自己开事务**、且把 `refresh_candidate`
/// 与 `resolve_link_ids` 的输入收进批级累加器（hazard ① / ②，见 `index_parsed_batch`）。
#[allow(clippy::too_many_arguments)]
fn upsert_error_in_tx(
    tx: &Connection,
    rel_path: &str,
    title: &str,
    size: usize,
    mtime: i64,
    hash: &str,
    message: &str,
    now: i64,
    batch_affected_ids: &mut HashSet<String>,
    batch_affected_link_ids: &mut HashSet<i64>,
    changed: &mut HashSet<String>,
) -> Result<(), CoreError> {
    tx.execute(
        "INSERT INTO documents (path, path_nfc, title, size, mtime_ms, created_ms, has_frontmatter, hash, indexed_at_ms, parse_status, parse_error)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'error', ?10)
         ON CONFLICT(path) DO UPDATE SET
           path_nfc = excluded.path_nfc,
           title = excluded.title, size = excluded.size, mtime_ms = excluded.mtime_ms,
           created_ms = excluded.created_ms, has_frontmatter = excluded.has_frontmatter,
           hash = excluded.hash, indexed_at_ms = excluded.indexed_at_ms,
           parse_status = 'error', parse_error = excluded.parse_error",
        params![
            rel_path,
            normalize_nfc(rel_path),
            title,
            size as i64,
            mtime,
            mtime,
            0,
            hash,
            now,
            message
        ],
    )
    .map_err(|e| CoreError::Internal(e.to_string()))?;
    let doc_id: i64 = tx
        .query_row(
            "SELECT id FROM documents WHERE path = ?1",
            params![rel_path],
            |r| r.get(0),
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let old_ids = document_candidate_ids(tx, doc_id)?;
    let nfc = normalize_nfc(rel_path);
    changed.extend(source_docs_targeting(tx, &nfc)?);
    changed.insert(rel_path.to_string());
    if let Ok(mut stmt) =
        tx.prepare_cached("SELECT DISTINCT target_doc FROM links WHERE source_doc = ?1")
        && let Ok(rows) = stmt.query_map(params![rel_path], |r| r.get::<_, Option<String>>(0))
    {
        for target in rows.flatten().flatten() {
            changed.insert(target);
        }
    }
    tx.execute("DELETE FROM links WHERE source_doc = ?1", params![rel_path])
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    tx.execute(
        "DELETE FROM search_fts WHERE rowid IN (SELECT id FROM blocks WHERE doc_id = ?1)",
        params![doc_id],
    )
    .map_err(|e| CoreError::Internal(e.to_string()))?;
    tx.execute("DELETE FROM blocks WHERE doc_id = ?1", params![doc_id])
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    tx.execute("DELETE FROM properties WHERE doc_id = ?1", params![doc_id])
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let old_note_ref_nfcs = Indexer::note_ref_target_nfcs(tx, doc_id);
    tx.execute(
        "DELETE FROM note_ref_links WHERE doc_id = ?1",
        params![doc_id],
    )
    .map_err(|e| CoreError::Internal(e.to_string()))?;

    changed.extend(Indexer::note_ref_source_paths(tx, &nfc));
    for target_nfc in &old_note_ref_nfcs {
        changed.extend(Indexer::doc_paths_by_nfc(tx, target_nfc));
    }

    // hazard ① / ②：推迟到批末
    batch_affected_ids.extend(old_ids.iter().cloned());
    batch_affected_link_ids.extend(link_ids_for_target_doc(tx, &nfc)?);
    for id in &old_ids {
        batch_affected_link_ids.extend(link_ids_for_block(tx, id)?);
    }
    Ok(())
}

/// v6（M2 S2）：documents 增 `created_ms` / `has_frontmatter`，供视图行集与
/// `created/modified` 虚字段；索引可丢弃，版本不符删库重建。
/// （v5 = M1b S4 块级 FTS5 trigram 表。）
/// v8（M3 S1 自检）：新增派生表 `note_ref_links`（NFC 归一化的 note_ref 目标），
/// 让反链/改链候选从「全库物化 properties + 逐行 JSON 解析」变成按目标点查。
pub const SCHEMA_VERSION: &str = "8";

/// 对账时内容 hash 校验的时间预算。预算内逐篇校验，耗尽后停止并置 `verify_partial`
/// ——既堵住「保留 mtime 的同长度改写」导致的索引永久偏离，又不让 20k/500MB vault
/// 的打开时间失控（v0.4.1）。
const VERIFY_BUDGET: Option<std::time::Duration> = Some(std::time::Duration::from_millis(200));

/// 一个事务写多少个文档（v0.11.10）。
///
/// 20k 文件 = 2 万次 commit（每次一个 WAL commit + 一次 fsync）→ 100 次。批太大则单个
/// 事务持锁过久（本版 index 锁在重建期间全程持有，批大小不影响读路径的阻塞时长，因为
/// 读本来就要等重建结束），批太小则 commit 数降不下来。200 是「20k → 100 次 commit」
/// 与「单批内存峰值（200 篇 ParsedInput）」的折中。
pub(crate) const BATCH_FILES: usize = 200;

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
    /// 本次对账中做了内容 hash 校验的文档数（v0.4.1）。
    pub verified_docs: usize,
    /// hash 校验因时间预算耗尽而未覆盖全部文档（v0.4.1）。
    pub verify_partial: bool,
}

/// 只读块查询结果（S0 §4.2 / §5）。`block_id` 只返回 effective ID；
/// 重复或非法候选在索引里已降级为 NULL。
/// 链接补全候选（S2）。`markdown` 不在此处生成：由 `link.insert` 统一格式化。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LinkCandidate {
    pub doc: String,
    pub title: String,
    pub block_id: Option<String>,
    pub snapshot: String,
    pub kind: LinkKind,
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

/// 大纲条目（S4 §4.1）。`text` 已去掉 ATX 前缀/Setext 下划线/行尾 ID；
/// `start_utf16` 是标题块起点，供编辑器定位。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OutlineItem {
    pub level: u8,
    pub text: String,
    pub block_id: Option<String>,
    pub address: String,
    pub start_utf16: usize,
}

/// 只读链接查询结果（S1 §5）。`source_block` 是来源块地址，
/// `source_text` 供 S3 反链面板做上下文摘录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LinkRecord {
    pub source_doc: String,
    pub source_block: String,
    pub source_text: String,
    pub target_doc: Option<String>,
    pub target_block: Option<String>,
    pub kind: LinkKind,
    pub raw: String,
    pub snapshot: String,
    pub status: LinkStatus,
}

#[derive(Debug, Clone)]
pub struct IndexOutcome {
    pub rel_path: String,
    pub parse_error: Option<String>,
    /// 符号链接/越界等缓存不可索引路径；不写 documents 行
    pub skipped: Option<String>,
    /// 需要发 `links.changed` 的文档（来源或受影响目标）
    pub links_changed: Vec<String>,
}

pub struct Indexer {
    conn: Connection,
    /// rebuild / reconcile 进度
    done: usize,
    total: usize,
    /// 类型注册表缓存（`iris.yaml` mtime）：index_file 解析属性类型用；
    /// mtime 变化即重载（watcher 触碰后的下一次读取/索引生效）。
    registry_cache: Option<(i64, crate::properties::Registry)>,
    /// 索引代数：任何写操作自增，用于视图行集缓存失效（v0.4.1）。
    generation: u64,
    /// 全量行集缓存：`(代数, 是否含 backlinks)` → 行集。收窄查询不走缓存（本就便宜）。
    view_rows_cache: Option<ViewRowsCache>,
    /// 测试计数器（v0.12.10 / C40）：验证 watcher 走 `index_file_with` 不二次读，
    /// 以及 reconcile 不再跑全量链接 pass。仅 `cfg(test)` 存在。
    #[cfg(test)]
    pub(crate) index_file_calls: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    pub(crate) full_link_passes: std::sync::atomic::AtomicUsize,
}

/// 视图行集缓存项：键 =（索引代数, 是否含 backlinks），值 = 共享行集。
/// 视图行集缓存项：键 =（索引代数, 是否含 backlinks, 是否含日期虚字段, 是否全量列），
/// 值 = 共享行集。v0.11.8 的虚字段门控使后两项也影响行集形状，必须进键。
type ViewRowsCache = (
    (u64, Vec<(String, Vec<String>)>, bool, bool, bool),
    std::sync::Arc<Vec<view::RowIn>>,
);

impl Indexer {
    /// 索引内容变化后调用：自增代数并丢弃行集缓存。
    fn invalidate_view_rows(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.view_rows_cache = None;
    }
}

/// 索引中的属性行（`properties_get` 读取源）。
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyRow {
    pub key: String,
    pub type_: String,
    pub value_json: String,
    pub ordinal: i64,
    pub unsupported: bool,
}

/// 单文档属性查询结果。
#[derive(Debug, Clone, PartialEq)]
pub struct DocProperties {
    pub parse_error: Option<String>,
    pub rows: Vec<PropertyRow>,
}

/// 视图清单项（`views_list`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ViewListItem {
    pub path: String,
    pub name: String,
    pub layout: Layout,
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
        .prepare_cached(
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

fn doc_path_by_nfc(conn: &Connection, nfc: &str) -> Result<Option<String>, CoreError> {
    let row: Option<(String, i64)> = conn
        .query_row(
            "SELECT path, (SELECT COUNT(*) FROM documents WHERE path_nfc = ?1)
             FROM documents WHERE path_nfc = ?1 LIMIT 1",
            params![nfc],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    match row {
        Some((path, 1)) => Ok(Some(path)),
        Some(_) => {
            tracing::warn!(key = %nfc, "NFC 键命中多个文档，链接按悬空处理");
            Ok(None)
        }
        None => Ok(None),
    }
}

fn link_status_for(
    conn: &Connection,
    target_doc_nfc: &str,
    target_block: Option<&str>,
) -> Result<LinkStatus, CoreError> {
    let Some(target_doc) = doc_path_by_nfc(conn, target_doc_nfc)? else {
        return Ok(LinkStatus::Dangling);
    };
    let exists: i64 = match target_block {
        None => conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM documents WHERE path = ?1)",
                params![target_doc],
                |r| r.get(0),
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?,
        Some(id) => conn
            .query_row(
                "SELECT EXISTS(
                   SELECT 1 FROM blocks b JOIN documents d ON d.id = b.doc_id
                   WHERE d.path = ?1 AND b.block_id = ?2
                 )",
                params![target_doc, id],
                |r| r.get(0),
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?,
    };
    Ok(if exists != 0 {
        LinkStatus::Ok
    } else {
        LinkStatus::Dangling
    })
}

fn link_kind_str(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Doc => "doc",
        LinkKind::Block => "block",
        LinkKind::Embed => "embed",
        LinkKind::NoteRef => "note_ref",
    }
}

fn status_str(status: LinkStatus) -> &'static str {
    match status {
        LinkStatus::Ok => "ok",
        LinkStatus::Dangling => "dangling",
    }
}

fn parse_kind(value: &str) -> Result<LinkKind, CoreError> {
    match value {
        "doc" => Ok(LinkKind::Doc),
        "block" => Ok(LinkKind::Block),
        "embed" => Ok(LinkKind::Embed),
        "note_ref" => Ok(LinkKind::NoteRef),
        other => Err(CoreError::Internal(format!("未知链接类型：{other}"))),
    }
}

fn parse_status(value: &str) -> Result<LinkStatus, CoreError> {
    match value {
        "ok" => Ok(LinkStatus::Ok),
        "dangling" => Ok(LinkStatus::Dangling),
        other => Err(CoreError::Internal(format!("未知链接状态：{other}"))),
    }
}

/// `note_ref`（标量）/ `note_refs`（列表逐项）的入链目标，按 NFC 归一。
/// 非字符串值（数字/布尔/null/嵌套数组）不产生入链。
fn note_ref_targets(value: &serde_json::Value) -> Vec<String> {
    match value {
        serde_json::Value::String(s) => vec![normalize_nfc(s)],
        serde_json::Value::Array(items) => items
            .iter()
            .filter_map(|it| it.as_str())
            .map(normalize_nfc)
            .collect(),
        _ => Vec::new(),
    }
}

/// 重算单条链接的 target_doc（存在时用磁盘原路径）与 status。
fn resolve_link_row(conn: &Connection, link_id: i64) -> Result<Option<String>, CoreError> {
    let (target_doc_nfc, target_block): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT target_doc_nfc, target_block FROM links WHERE id = ?1",
            params![link_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let Some(nfc) = target_doc_nfc else {
        return Ok(None);
    };
    let raw = doc_path_by_nfc(conn, &nfc)?.unwrap_or_else(|| nfc.clone());
    let status = link_status_for(conn, &nfc, target_block.as_deref())?;
    conn.execute(
        "UPDATE links SET target_doc = ?1, status = ?2 WHERE id = ?3",
        params![raw, status_str(status), link_id],
    )
    .map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(Some(raw))
}

/// 解析一批链接行，返回受影响的目标文档（用于 links.changed）。
fn resolve_link_ids(
    conn: &Connection,
    ids: impl IntoIterator<Item = i64>,
) -> Result<Vec<String>, CoreError> {
    let mut targets: HashSet<String> = HashSet::new();
    for id in ids {
        if let Some(target) = resolve_link_row(conn, id)? {
            targets.insert(target);
        }
    }
    let mut out: Vec<String> = targets.into_iter().collect();
    out.sort();
    Ok(out)
}

fn link_ids_for_source(conn: &Connection, source_doc: &str) -> Result<Vec<i64>, CoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT id FROM links WHERE source_doc = ?1")
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![source_doc], |r| r.get::<_, i64>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

fn link_ids_for_target_doc(conn: &Connection, nfc: &str) -> Result<Vec<i64>, CoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT id FROM links WHERE target_doc_nfc = ?1")
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![nfc], |r| r.get::<_, i64>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

fn link_ids_for_block(conn: &Connection, block_id: &str) -> Result<Vec<i64>, CoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT id FROM links WHERE target_block = ?1")
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![block_id], |r| r.get::<_, i64>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

fn source_docs_targeting(conn: &Connection, nfc: &str) -> Result<Vec<String>, CoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT DISTINCT source_doc FROM links WHERE target_doc_nfc = ?1")
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![nfc], |r| r.get::<_, String>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

/// 写入解析出的链接；返回写入条数。无效/外部/附件链接跳过。
fn insert_links(
    conn: &Connection,
    source_doc: &str,
    links: &[crate::parser::BlockLink],
    block_ids: &[i64],
) -> Result<usize, CoreError> {
    let mut inserted = 0usize;
    for link in links {
        let Some(source_block) = block_ids.get(link.block_index).copied() else {
            continue;
        };
        let resolved = match resolve_target(source_doc, &link.target, link.embed) {
            Ok(Some(resolved)) => resolved,
            Ok(None) => continue,
            Err(_) => continue, // 路径逃逸/非法：不落 links 行，也不拖垮整篇索引
        };
        let target_doc = doc_path_by_nfc(conn, &resolved.target_doc_nfc)?
            .unwrap_or_else(|| resolved.target_doc_nfc.clone());
        let status = link_status_for(
            conn,
            &resolved.target_doc_nfc,
            resolved.target_block.as_deref(),
        )?;
        conn.execute(
            "INSERT INTO links (source_doc, source_block, target_doc, target_doc_nfc,
                                target_block, kind, raw, snapshot, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                source_doc,
                source_block,
                target_doc,
                resolved.target_doc_nfc,
                resolved.target_block,
                link_kind_str(resolved.kind),
                link.raw,
                link.text,
                status_str(status),
            ],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        inserted += 1;
    }
    Ok(inserted)
}

impl Indexer {
    /// 建 `.iris/`、开库、校验 schema、清理过期临时文件。损坏则删库重建。
    pub fn open(root: &Path) -> Result<Self, CoreError> {
        let iris_dir = root.join(".iris");
        if reject_symlink(&iris_dir).is_err() {
            return Err(CoreError::IndexUnavailable(
                ".iris 是符号链接，拒绝写入索引".into(),
            ));
        }
        std::fs::create_dir_all(&iris_dir).map_err(|e| {
            CoreError::IndexUnavailable(format!("无法创建 .iris（只读 vault？）：{e}"))
        })?;
        let db_path = iris_dir.join("index.sqlite3");
        for suffix in ["", "-wal", "-shm"] {
            let mut p = db_path.as_os_str().to_owned();
            p.push(suffix);
            if reject_symlink(std::path::Path::new(&p)).is_err() {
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
            registry_cache: None,
            generation: 0,
            view_rows_cache: None,
            #[cfg(test)]
            index_file_calls: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            full_link_passes: std::sync::atomic::AtomicUsize::new(0),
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
                registry_cache: None,
                generation: 0,
                view_rows_cache: None,
                #[cfg(test)]
                index_file_calls: std::sync::atomic::AtomicUsize::new(0),
                #[cfg(test)]
                full_link_passes: std::sync::atomic::AtomicUsize::new(0),
            };
            me.ensure_schema()
                .map_err(|e| CoreError::IndexUnavailable(format!("无法建立索引 schema：{e}")))?;
            return Ok(me);
        }
        Ok(me)
    }

    /// 打开索引库并设定 PRAGMA。
    ///
    /// v0.11.8：此前只设 `journal_mode` 与 `foreign_keys` 两项，其余全部落在 SQLite
    /// 默认值上，而默认值对这个工作负载是错的：
    ///
    /// | PRAGMA | 默认 | 为什么必须改 |
    /// |---|---|---|
    /// | `synchronous` | `FULL` | 每次 commit 一次 fsync（实测 52µs vs NORMAL 的 12µs）。20k 文件重建 = 2 万次 commit ≈ 1s 纯 fsync。WAL 下 NORMAL 只丢**断电窗口**内的事务、库仍一致，而索引按铁律 1 是可丢弃缓存——vault 真相走 `write.rs` 自己的 fsync，不经这里 |
    /// | `cache_size` | `-2000`（2MB） | 对 500MB vault 的 1.3GB 索引，每次全表扫描都重读磁盘 |
    /// | `mmap_size` | `0` | 同上；mmap 让扫描走页缓存而非 read 系统调用 |
    /// | `busy_timeout` | `0` | 争用时立即 `SQLITE_BUSY` 而非等待。本版不引入第二连接，但 watcher 线程与命令线程共享同一 `Arc<Mutex<Indexer>>`，未来若加只读连接，这项是前置 |
    ///
    /// 全部用 `.ok()`：PRAGMA 失败不应让索引不可用（沿用既有两项的处置）。
    fn connect(db_path: &Path) -> Result<Connection, CoreError> {
        let conn = Connection::open(db_path).map_err(|e| CoreError::Internal(e.to_string()))?;
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        conn.pragma_update(None, "foreign_keys", "ON").ok();
        // v0.11.8 新增四项（理由见上表）。
        conn.pragma_update(None, "synchronous", "NORMAL").ok();
        conn.pragma_update(None, "cache_size", -65_536i64).ok(); // 64MB
        conn.pragma_update(None, "mmap_size", 268_435_456i64).ok(); // 256MB
        conn.busy_timeout(std::time::Duration::from_millis(5_000))
            .ok();
        // v0.11.8：语句缓存容量。rusqlite 默认 16，而本文件有 40+ 条不同 SQL
        // （含按 500 一组分块的 `IN (...)` 变体）——默认容量下会互相驱逐，缓存形同虚设。
        conn.set_prepared_statement_cache_capacity(128);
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
            self.ensure_incremental_vacuum();
            return Ok(());
        }
        // schema 不匹配：清空重建（派生数据，不做迁移）
        let tx = self
            .conn
            .transaction()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS search_fts;
             DROP TABLE IF EXISTS note_ref_links;
             DROP TABLE IF EXISTS links;
             DROP TABLE IF EXISTS blocks;
             DROP TABLE IF EXISTS properties;
             DROP TABLE IF EXISTS documents;
             DROP TABLE IF EXISTS meta;",
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE documents (
               id            INTEGER PRIMARY KEY,
               path          TEXT NOT NULL UNIQUE,
               path_nfc      TEXT NOT NULL,
               title         TEXT NOT NULL,
               size          INTEGER NOT NULL,
               mtime_ms      INTEGER NOT NULL,
               created_ms    INTEGER NOT NULL DEFAULT 0,
               has_frontmatter INTEGER NOT NULL DEFAULT 0,
               hash          TEXT NOT NULL,
               indexed_at_ms INTEGER NOT NULL,
               parse_status  TEXT NOT NULL DEFAULT 'ok',
               parse_error   TEXT
             );
             CREATE INDEX idx_documents_path_nfc ON documents(path_nfc);
             CREATE INDEX idx_documents_view_rows ON documents(id)
               WHERE has_frontmatter = 1 AND parse_status = 'ok';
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
             -- 块 ID 稀疏：部分索引避免为无 ID 块存 NULL 条目（20k 体积门禁）。
             CREATE INDEX idx_blocks_block_id ON blocks(block_id) WHERE block_id IS NOT NULL;
             CREATE INDEX idx_blocks_id_candidate ON blocks(id_candidate) WHERE id_candidate IS NOT NULL;
             CREATE TABLE links (
               id            INTEGER PRIMARY KEY,
               source_doc    TEXT NOT NULL,
               source_block  INTEGER NOT NULL,
               target_doc    TEXT,
               target_doc_nfc TEXT,
               target_block  TEXT,
               kind          TEXT NOT NULL,
               raw           TEXT NOT NULL,
               snapshot      TEXT NOT NULL,
               status        TEXT NOT NULL
             );
             CREATE INDEX idx_links_source ON links(source_doc, source_block);
             CREATE INDEX idx_links_target ON links(target_doc_nfc, target_block);
             CREATE INDEX idx_links_target_block ON links(target_block);
             CREATE TABLE properties (
               id          INTEGER PRIMARY KEY,
               doc_id      INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
               key         TEXT NOT NULL,
               type        TEXT NOT NULL,
               value_json  TEXT NOT NULL,
               ordinal     INTEGER NOT NULL,
               unsupported INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX idx_properties_doc ON properties(doc_id, ordinal);
             CREATE INDEX idx_properties_key ON properties(key);
             -- frontmatter note_ref/note_refs 的派生入链（spec §2.4 / M3 S1）：
             -- 目标按 NFC 归一后单列存储，反链与改链候选走 idx_note_ref_links_target
             -- 点查，不再全表扫 properties 逐行解析 JSON。
             CREATE TABLE note_ref_links (
               id         INTEGER PRIMARY KEY,
               doc_id     INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
               ordinal    INTEGER NOT NULL,
               item       INTEGER NOT NULL,
               key        TEXT NOT NULL,
               target_nfc TEXT NOT NULL,
               display    TEXT NOT NULL
             );
             CREATE INDEX idx_note_ref_links_target ON note_ref_links(target_nfc);
             CREATE INDEX idx_note_ref_links_doc ON note_ref_links(doc_id);
             CREATE VIRTUAL TABLE search_fts USING fts5(
               text,
               content='blocks',
               content_rowid='id',
               tokenize='trigram',
               detail=none
             );",
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('schema_version', ?1)",
            params![SCHEMA_VERSION],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.commit()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        // 新库为空：此时设 auto_vacuum 立即生效（对非空库必须先 VACUUM，见方法注释）。
        self.ensure_incremental_vacuum();
        Ok(())
    }

    /// 确保库处于 `auto_vacuum = INCREMENTAL`，否则空闲页永远不归还。
    ///
    /// v0.11.8：全仓此前无任何 `VACUUM`——`rebuild` / `remove_file` 只 `DELETE` 行，
    /// `ensure_schema` 只在版本不匹配时 DROP 重建。于是保存路径删掉的旧块行留下的空闲页
    /// 从不归还：实测 `benches/m0` 连续保存同一篇 30k 文档约 30 次后
    /// `freelist_count = 53/968`，`.iris/` 合计 8.32MB 而主库活数据只有 3.75MB；
    /// vault 缩小后 `.iris/` 永久停在峰值体积。
    ///
    /// `PRAGMA incremental_vacuum` 只在 `auto_vacuum = INCREMENTAL` 时有效，而
    /// `auto_vacuum` 对**非空库**必须紧跟一次 `VACUUM` 才生效。所以本方法对既有库是
    /// 一次性全量重写（几秒），之后 `maybe_incremental_vacuum` 只归还空闲页。
    ///
    /// 尽力而为：任何失败都不影响开库（索引是可丢弃缓存）。
    fn ensure_incremental_vacuum(&self) {
        let current: i64 = self
            .conn
            .query_row("PRAGMA auto_vacuum", [], |r| r.get(0))
            .unwrap_or(0);
        if current == 2 {
            return; // 已是 INCREMENTAL
        }
        if self
            .conn
            .pragma_update(None, "auto_vacuum", "INCREMENTAL")
            .is_err()
        {
            return;
        }
        // 对非空库，auto_vacuum 的改动要 VACUUM 之后才落地；空库（刚建 schema）无需。
        let _ = self.conn.execute_batch("VACUUM");
    }

    /// 归还空闲页。
    ///
    /// 阈值取**绝对 64 页（256KB）**而非比例：实测全新建的 2k 真实形状索引 freelist 是
    /// 165/1859 = 8.9%，恰好低于最初设的 10% 比例阈值而没被归还——而 165 页是 676KB，
    /// 对 `.iris/` < 文本 ×3 的预算是实打实的量。`incremental_vacuum` 的成本与 freelist
    /// 成正比（搬页 + 截断），相对 `rebuild` / `reconcile` 的 O(vault) 工作量可忽略。
    ///
    /// **调用方必须先确认本次确实改过索引**（`generation` 变化）——`reconcile_with_budget`
    /// 在每次开库都跑，放任它在零变更时写索引会让只读路径脏 WAL。
    fn maybe_incremental_vacuum(&self) {
        let freelist: i64 = self
            .conn
            .query_row("PRAGMA freelist_count", [], |r| r.get(0))
            .unwrap_or(0);
        if freelist < 64 {
            return;
        }
        // 必须**逐行读完**结果：`PRAGMA incremental_vacuum` 每 step 一次释放一页，
        // `execute_batch` 只 step 到 Done 就返回，实测 212 页只回收 1 页。
        if let Ok(mut stmt) = self.conn.prepare_cached("PRAGMA incremental_vacuum")
            && let Ok(mut rows) = stmt.query([])
        {
            while rows.next().ok().flatten().is_some() {}
        }
    }

    /// 把 WAL 归零并截断（v0.11.10）。
    ///
    /// SQLite 的 WAL 文件**只增不减**：自动检查点把页搬回主库，但不截断文件，文件停在
    /// 历史高水位。v0.11.10 起 `rebuild` 改为 200 文件/事务的批量提交，单事务写入的页数
    /// 比 v0.11.8 的逐文件事务高一到两个数量级，于是 `index.sqlite3-wal` 停在约 89MB
    /// （实测 20k/500MB：关闭连接后主库 1,382,166,528B；重建结束时量 `.iris/` 合计
    /// 1,471,715,296B，差值即尚未截断的 WAL）。
    ///
    /// 后果有二：① `.iris/` 体积被 WAL 虚高——预算按「`.iris/` < 文本 ×3」量，量到的却是
    /// 主库 + WAL；② 进程若在检查点前被杀，这 89MB 会原样留在盘上。
    ///
    /// 全量重建后 WAL 里没有任何「尚未落主库」的增量值得保留，`TRUNCATE` 是纯收益。
    /// 尽力而为：失败不影响结果（索引按铁律 1 可重建）。
    fn checkpoint_truncate(&self) {
        let _ = self.conn.pragma_update(None, "wal_checkpoint", "TRUNCATE");
    }

    /// `resolve_read_target` 的三种失败处置（`index_file` / `index_file_with` 共用）。
    ///
    /// 返回 `Ok(Ok(path))` = 解析成功；`Ok(Err(outcome))` = 调用方应直接返回该 outcome。
    fn resolve_or_outcome(
        &mut self,
        root: &str,
        rel_path: &str,
    ) -> Result<Result<std::path::PathBuf, IndexOutcome>, CoreError> {
        match crate::path::resolve_read_target(root, rel_path) {
            Ok(Some(path)) => Ok(Ok(path)),
            Ok(None) => Ok(Err(IndexOutcome {
                rel_path: rel_path.to_string(),
                parse_error: None,
                skipped: Some("文件不存在".into()),
                links_changed: self.remove_file(rel_path)?,
            })),
            Err(CoreError::InvalidPath) => Ok(Err(IndexOutcome {
                rel_path: rel_path.to_string(),
                parse_error: None,
                skipped: Some("符号链接或路径越界，已跳过".into()),
                links_changed: self.remove_file(rel_path)?,
            })),
            Err(e) => {
                let msg = format!("无法解析路径：{e}");
                let links_changed = self.upsert_error(rel_path, rel_path, 0, 0, "", &msg)?;
                Ok(Err(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: Some(msg),
                    skipped: None,
                    links_changed,
                }))
            }
        }
    }

    /// 单文件事务：upsert document、删旧 blocks、插新 blocks。
    ///
    /// 从磁盘读 + 哈希后委托 `index_bytes`。**保存路径应改用 `index_file_with`**——它复用
    /// 调用方已有的字节与 hash，省掉一次整文件读与一次整文件 blake3。
    pub fn index_file(&mut self, root: &str, rel_path: &str) -> Result<IndexOutcome, CoreError> {
        #[cfg(test)]
        self.index_file_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.invalidate_view_rows();
        let path = match self.resolve_or_outcome(root, rel_path)? {
            Ok(path) => path,
            Err(outcome) => return Ok(outcome),
        };
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let links_changed = self.remove_file(rel_path)?;
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: None,
                    skipped: Some("文件不存在".into()),
                    links_changed,
                });
            }
            Err(e) => {
                let msg = format!("无法读取：{e}");
                let links_changed = self.upsert_error(rel_path, rel_path, 0, 0, "", &msg)?;
                return Ok(IndexOutcome {
                    rel_path: rel_path.to_string(),
                    parse_error: Some(msg),
                    skipped: None,
                    links_changed,
                });
            }
        };
        let size = bytes.len();
        let (mtime, created) = std::fs::metadata(&path)
            .map(|m| {
                let modified = mtime_ms(&m);
                let created = m
                    .created()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(modified);
                (modified, created)
            })
            .unwrap_or((0, 0));
        let hash = blake3::hash(&bytes).to_hex().to_string();
        let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
        let title = crate::path::normalize_nfc(name.strip_suffix(".md").unwrap_or(name));
        let input = parse_bytes(rel_path, title, bytes, size, mtime, created, hash);
        let mut outcomes = self.index_parsed_batch(root, &[input])?;
        outcomes
            .pop()
            .ok_or_else(|| CoreError::Internal("批量索引未返回结果".into()))
    }

    /// 复用调用方已有的字节与 hash 建索引（v0.11.8）。
    ///
    /// 保存路径此前是：`write.rs` 读+哈希（基线）→ 写 → `check_expected` 再读+再哈希
    /// → `index_file` **第三次读 + 第四次 blake3**。其中 `index_file` 这两次对同一份
    /// 字节是纯冗余：`write.rs` 的 `WriteResult` 已经握着 hash，调用方（`save_doc` 等）
    /// 手里握着内容。本入口让 `after_write` 把它们直接传进来。
    ///
    /// **仍做 `resolve_read_target`**——符号链接闸门不能省（它拒绝 vault 外路径与符号
    /// 链接）；也仍做一次 `metadata` 取 `created`（`created_ms` 是视图虚字段）。
    /// 省掉的是一次整文件读与一次整文件 blake3。
    pub fn index_file_with(
        &mut self,
        root: &str,
        rel_path: &str,
        bytes: Vec<u8>,
        hash: String,
        mtime: i64,
    ) -> Result<IndexOutcome, CoreError> {
        self.invalidate_view_rows();
        let path = match self.resolve_or_outcome(root, rel_path)? {
            Ok(path) => path,
            Err(outcome) => return Ok(outcome),
        };
        let size = bytes.len();
        let created = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.created().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(mtime);
        let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
        let title = crate::path::normalize_nfc(name.strip_suffix(".md").unwrap_or(name));
        let input = parse_bytes(rel_path, title, bytes, size, mtime, created, hash);
        let mut outcomes = self.index_parsed_batch(root, &[input])?;
        outcomes
            .pop()
            .ok_or_else(|| CoreError::Internal("批量索引未返回结果".into()))
    }

    /// 共享主体：UTF-8 解码 → 解析 → 单文件事务。
    #[allow(clippy::too_many_arguments)]
    /// 一个批次写**一个事务**（v0.11.10）。
    ///
    /// 此前每个文档一个事务（一个 WAL commit + 一次 fsync）；20k 重建 = 2 万次 commit。
    /// 现在按 `BATCH_FILES` 分批，20k → 100 次。
    ///
    /// ## 三个批量 hazard 与处置
    ///
    /// ① **`refresh_candidate` 是全局的**（`SELECT COUNT(*) FROM blocks WHERE id_candidate = ?1`
    ///    扫全表，再决定 `block_id` 取 `id_candidate` 还是 NULL）。同事务内后一个文档的插入
    ///    能翻转前一个文档**已刷新**的 ID。所以它**推迟到批末**，对批内全部受影响 ID 统一
    ///    跑一遍——那时所有插入都已落地，结果才是终态。
    ///
    /// ② **`insert_links` 按当前 DB 内容解析 target**（`doc_path_by_nfc` + `link_status_for`）。
    ///    批次内后插入的目标此刻判为悬空。由批末的 `resolve_all_links()`（`rebuild` 收尾）
    ///    与本函数批末的 `resolve_link_ids` 兜底——与现状（`rebuild` 本就在末尾全量校正）
    ///    同一机制。
    ///
    /// ③ **`old_*` 快照必须在本文件 DELETE 之前读**。每篇的 `old_ids` / `old_link_count` /
    ///    `old_targets` / `old_note_ref_nfcs` 都按 `doc_id` 或 `source_doc` 收窄，批内其它
    ///    文档的插入不污染它们，所以 per-doc 顺序在批内保持即可。
    fn index_parsed_batch(
        &mut self,
        root: &str,
        batch: &[ParsedInput],
    ) -> Result<Vec<IndexOutcome>, CoreError> {
        self.invalidate_view_rows();
        let registry = self.registry_for(root);
        let tx = self
            .conn
            .transaction()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        let mut outcomes: Vec<IndexOutcome> = Vec::with_capacity(batch.len());
        // 批级累加器：refresh_candidate（hazard ①）与 resolve_link_ids（hazard ②）推迟到批末。
        let mut batch_affected_ids: HashSet<String> = HashSet::new();
        let mut batch_affected_link_ids: HashSet<i64> = HashSet::new();
        let mut per_doc_changed: Vec<HashSet<String>> = Vec::with_capacity(batch.len());

        for input in batch {
            let rel_path = &input.rel_path;
            // 注意：**不**无条件插入 rel_path——原实现只在 `old_link_count > 0 ||
            // new_link_count > 0`（或 note_ref 目标变化）时才把它加进 links_changed。
            // 无条件插入会让「无链接文档」也进列表，从而把 `holder.md` 这类真实受影响
            // 文档挤进 ≥2 的合并阈值（note_ref_target_creation_emits_links_changed 抓到）。
            let mut changed: HashSet<String> = HashSet::new();

            // 读不到 / 非 UTF-8：写 error 行，不阻断同批其余文档。
            let Some((parsed, fm)) = input.parsed.as_ref().zip(input.fm.as_ref()) else {
                let msg = input
                    .read_error
                    .clone()
                    .unwrap_or_else(|| "文档无法解析".to_string());
                upsert_error_in_tx(
                    &tx,
                    rel_path,
                    &input.title,
                    input.size,
                    input.mtime,
                    &input.hash,
                    &msg,
                    now,
                    &mut batch_affected_ids,
                    &mut batch_affected_link_ids,
                    &mut changed,
                )?;
                outcomes.push(IndexOutcome {
                    rel_path: rel_path.clone(),
                    parse_error: Some(msg),
                    skipped: None,
                    links_changed: Vec::new(),
                });
                per_doc_changed.push(changed);
                continue;
            };

            let parse_error = parsed
                .frontmatter_error
                .clone()
                .or_else(|| fm.error.clone());
            let parse_status = if parse_error.is_some() { "error" } else { "ok" };

            tx.execute(
                "INSERT INTO documents (path, path_nfc, title, size, mtime_ms, created_ms, has_frontmatter, hash, indexed_at_ms, parse_status, parse_error)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(path) DO UPDATE SET
                   path_nfc = excluded.path_nfc,
                   title = excluded.title, size = excluded.size, mtime_ms = excluded.mtime_ms,
                   created_ms = excluded.created_ms, has_frontmatter = excluded.has_frontmatter,
                   hash = excluded.hash, indexed_at_ms = excluded.indexed_at_ms,
                   parse_status = excluded.parse_status, parse_error = excluded.parse_error",
                params![
                    rel_path,
                    normalize_nfc(rel_path),
                    input.title,
                    input.size as i64,
                    input.mtime,
                    input.created,
                    (parsed.body_offset > 0) as i64,
                    input.hash,
                    now,
                    parse_status,
                    parse_error
                ],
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
            let old_link_count: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM links WHERE source_doc = ?1",
                    params![rel_path],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            // 旧目标也必须在删除前收集：否则 A→T 删除后 T 收不到失效事件。
            let old_targets: HashSet<String> = {
                let mut stmt = tx
                    .prepare_cached(
                        "SELECT DISTINCT target_doc FROM links
                         WHERE source_doc = ?1 AND target_doc IS NOT NULL",
                    )
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                let rows = stmt
                    .query_map(params![rel_path], |r| r.get::<_, String>(0))
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                rows.collect::<Result<HashSet<_>, _>>()
                    .map_err(|e| CoreError::Internal(e.to_string()))?
            };
            tx.execute("DELETE FROM links WHERE source_doc = ?1", params![rel_path])
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            // FTS5 external-content 行必须在 blocks 删除前按 rowid 删除。
            tx.execute(
                "DELETE FROM search_fts WHERE rowid IN (SELECT id FROM blocks WHERE doc_id = ?1)",
                params![doc_id],
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
            tx.execute("DELETE FROM blocks WHERE doc_id = ?1", params![doc_id])
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            tx.execute("DELETE FROM properties WHERE doc_id = ?1", params![doc_id])
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            // note_ref 旧目标（改写前）：目标侧 backlinks 面板可能因本文件改链而变化
            let old_note_ref_nfcs = Self::note_ref_target_nfcs(&tx, doc_id);
            tx.execute(
                "DELETE FROM note_ref_links WHERE doc_id = ?1",
                params![doc_id],
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
            {
                // 属性行：type 按注册表解析（未知 → unknown）；unsupported 保留标记
                let note_type = fm
                    .entries
                    .iter()
                    .find(|e| e.key == "type")
                    .and_then(|e| match &e.value {
                        crate::properties::PropertyValue::Text(s) => Some(s.clone()),
                        _ => None,
                    });
                let mut ins_prop = tx
                    .prepare_cached(
                        "INSERT INTO properties (doc_id, key, type, value_json, ordinal, unsupported)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    )
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                let mut ins_note_ref = tx
                    .prepare_cached(
                        "INSERT INTO note_ref_links (doc_id, ordinal, item, key, target_nfc, display)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    )
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                for (ordinal, e) in fm.entries.iter().enumerate() {
                    let type_ =
                        crate::properties::resolve_type(&registry, note_type.as_deref(), &e.key);
                    let value = e.value.json();
                    let value_json = value.to_string();
                    ins_prop
                        .execute(params![
                            doc_id,
                            e.key,
                            type_,
                            value_json,
                            (ordinal + 1) as i64,
                            e.unsupported as i64
                        ])
                        .map_err(|e| CoreError::Internal(e.to_string()))?;
                    // frontmatter note_ref/note_refs 视为入链（spec §2.4 / M3 S1）：
                    // 目标 NFC 归一后落派生表，反链/改链候选按值点查。
                    if matches!(type_.as_str(), "note_ref" | "note_refs") && !e.unsupported {
                        let display = format!("{} = {}", e.key, value_json);
                        for (item, target_nfc) in note_ref_targets(&value).into_iter().enumerate() {
                            ins_note_ref
                                .execute(params![
                                    doc_id,
                                    (ordinal + 1) as i64,
                                    item as i64,
                                    e.key,
                                    target_nfc,
                                    display
                                ])
                                .map_err(|e| CoreError::Internal(e.to_string()))?;
                        }
                    }
                }
            }
            let mut new_ids = HashSet::new();
            let mut block_ids = Vec::with_capacity(parsed.blocks.len());
            let mut ins_block = tx
                .prepare_cached(
                    "INSERT INTO blocks (doc_id, heading_index, ordinal, kind, level, start_byte, end_byte, start_utf16, end_utf16, text,
                                         block_id, id_candidate, id_start_byte, id_end_byte, id_start_utf16, id_end_utf16)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                )
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let mut ins_fts = tx
                .prepare_cached("INSERT INTO search_fts (rowid, text) VALUES (?1, ?2)")
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            for b in &parsed.blocks {
                let candidate = b.block_id.as_ref().map(|i| i.id.clone());
                if let Some(id) = &candidate {
                    new_ids.insert(id.clone());
                }
                ins_block
                    .execute(params![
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
                    ])
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                let block_row_id = tx.last_insert_rowid();
                block_ids.push(block_row_id);
                // FTS external-content 必须与 content 列（原文）同源，否则删除/
                // 重建不一致；语法标记的假命中在查询层用 indexable_text 拦截。
                if !b.text.trim().is_empty() {
                    ins_fts
                        .execute(params![block_row_id, b.text])
                        .map_err(|e| CoreError::Internal(e.to_string()))?;
                }
            }
            drop(ins_block);
            drop(ins_fts);

            // hazard ①：受影响 ID 收进批级累加器，refresh_candidate 推迟到批末。
            batch_affected_ids.extend(old_ids.iter().cloned());
            batch_affected_ids.extend(new_ids.iter().cloned());

            let new_note_ref_nfcs = Self::note_ref_target_nfcs(&tx, doc_id);
            let new_link_count = insert_links(&tx, rel_path, &parsed.links, &block_ids)?;

            // hazard ②：受影响链接 ID 收进批级累加器，resolve_link_ids 推迟到批末。
            let doc_nfc = normalize_nfc(rel_path);
            batch_affected_link_ids.extend(link_ids_for_source(&tx, rel_path)?);
            batch_affected_link_ids.extend(link_ids_for_target_doc(&tx, &doc_nfc)?);
            // v0.12.10：old_ids 也必须收集——本文件改动可能让**别的**文档里重复候选
            // ID 变成 effective（`refresh_candidate` 在批末翻转），指向它的块引用需要
            // 在同批重解析；只收 new_ids 会漏掉这类链接（去掉全量 pass 后会留 dangling）。
            for id in old_ids.iter().chain(new_ids.iter()) {
                batch_affected_link_ids.extend(link_ids_for_block(&tx, id)?);
            }

            changed.extend(old_targets);
            if old_link_count > 0 || new_link_count > 0 {
                changed.insert(rel_path.clone());
            }
            // note_ref 不是 links 表行：来源侧出链状态与目标侧反链都要显式通知。
            changed.extend(Self::note_ref_source_paths(&tx, &doc_nfc));
            for nfc in old_note_ref_nfcs.iter().chain(new_note_ref_nfcs.iter()) {
                changed.extend(Self::doc_paths_by_nfc(&tx, nfc));
            }
            if !old_note_ref_nfcs.is_empty() || !new_note_ref_nfcs.is_empty() {
                changed.insert(rel_path.clone());
            }

            outcomes.push(IndexOutcome {
                rel_path: rel_path.clone(),
                parse_error,
                skipped: None,
                links_changed: Vec::new(),
            });
            per_doc_changed.push(changed);
        }

        // —— 批末：hazard ① 与 ② ——
        for id in &batch_affected_ids {
            refresh_candidate(&tx, id)?;
        }
        let mut batch_resolved: HashSet<String> = HashSet::new();
        for target in resolve_link_ids(&tx, batch_affected_link_ids)? {
            batch_resolved.insert(target);
        }

        tx.commit()
            .map_err(|e| CoreError::Internal(e.to_string()))?;

        // 分发：每个 outcome 的 links_changed = 自己的 per-doc 贡献 + 批级解析结果。
        // 单文档批次（`index_file` / `index_file_with`）下这与逐文件语义**完全一致**；
        // 多文档批次（`rebuild`）的 outcome 被调用方丢弃。
        for (outcome, mut changed) in outcomes.iter_mut().zip(per_doc_changed) {
            changed.extend(batch_resolved.iter().cloned());
            let mut v: Vec<String> = changed.into_iter().collect();
            v.sort();
            outcome.links_changed = v;
        }
        Ok(outcomes)
    }

    fn upsert_error(
        &mut self,
        rel_path: &str,
        title: &str,
        size: usize,
        mtime: i64,
        hash: &str,
        message: &str,
    ) -> Result<Vec<String>, CoreError> {
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let tx = self
            .conn
            .transaction()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute(
            "INSERT INTO documents (path, path_nfc, title, size, mtime_ms, created_ms, has_frontmatter, hash, indexed_at_ms, parse_status, parse_error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'error', ?10)
             ON CONFLICT(path) DO UPDATE SET
               path_nfc = excluded.path_nfc,
               title = excluded.title, size = excluded.size, mtime_ms = excluded.mtime_ms,
               created_ms = excluded.created_ms, has_frontmatter = excluded.has_frontmatter,
               hash = excluded.hash, indexed_at_ms = excluded.indexed_at_ms,
               parse_status = 'error', parse_error = excluded.parse_error",
            params![
                rel_path,
                normalize_nfc(rel_path),
                title,
                size as i64,
                mtime,
                mtime,
                0,
                hash,
                now,
                message
            ],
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
        let nfc = normalize_nfc(rel_path);
        let mut changed: HashSet<String> = source_docs_targeting(&tx, &nfc)?.into_iter().collect();
        changed.insert(rel_path.to_string());
        if let Ok(mut stmt) =
            tx.prepare_cached("SELECT DISTINCT target_doc FROM links WHERE source_doc = ?1")
            && let Ok(rows) = stmt.query_map(params![rel_path], |r| r.get::<_, Option<String>>(0))
        {
            for target in rows.flatten().flatten() {
                changed.insert(target);
            }
        }
        tx.execute("DELETE FROM links WHERE source_doc = ?1", params![rel_path])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute(
            "DELETE FROM search_fts WHERE rowid IN (SELECT id FROM blocks WHERE doc_id = ?1)",
            params![doc_id],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute("DELETE FROM blocks WHERE doc_id = ?1", params![doc_id])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute("DELETE FROM properties WHERE doc_id = ?1", params![doc_id])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        tx.execute(
            "DELETE FROM note_ref_links WHERE doc_id = ?1",
            params![doc_id],
        )
        .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut link_ids = HashSet::new();
        if let Ok(ids) = link_ids_for_target_doc(&tx, &nfc) {
            link_ids.extend(ids);
        }
        for id in &old_ids {
            refresh_candidate(&tx, id)?;
            if let Ok(ids) = link_ids_for_block(&tx, id) {
                link_ids.extend(ids);
            }
        }
        for target in resolve_link_ids(&tx, link_ids)? {
            changed.insert(target);
        }
        tx.commit()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out: Vec<String> = changed.into_iter().collect();
        out.sort();
        Ok(out)
    }

    /// 删除文件索引；返回需要发 `links.changed` 的文档。
    ///
    /// v0.11.8：整个删除包进一个事务。此前每条语句各自 autocommit（一个 WAL commit +
    /// 一次 fsync），实测 100 条入链的文档删除 ≈ 500 次 commit ≈ 26ms；`git checkout`
    /// 删掉 1000 个文件的目录走 `reconcile_with_budget` 的 stale 循环 ≈ 50 万次 commit
    /// ≈ **26s**。包事务后一次 commit。
    ///
    /// 同时把内部的 `let _ =` 吞错改为传播（签名 `Vec<String>` → `Result<Vec<String>, _>`）：
    /// 事务内某条语句失败时**整体回滚**，而不是像 autocommit 那样留下「删了 links 没删
    /// documents」的半截状态。调用点仍按原语义吞错（`index_file` 早退分支、
    /// `reconcile_with_budget` 的 stale 循环、watcher 的 `.unwrap_or_default()`），
    /// 所以对用户可见行为不变——变的只是失败时的索引一致性。
    pub fn remove_file(&mut self, rel_path: &str) -> Result<Vec<String>, CoreError> {
        self.invalidate_view_rows();
        let tx = self
            .conn
            .transaction()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let doc_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM documents WHERE path = ?1",
                params![rel_path],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let old_ids = match doc_id {
            Some(id) => document_candidate_ids(&tx, id)?,
            None => Vec::new(),
        };
        let nfc = normalize_nfc(rel_path);
        let mut changed: HashSet<String> = source_docs_targeting(&tx, &nfc)?.into_iter().collect();
        changed.insert(rel_path.to_string());
        // note_ref：指向本文件的来源（出链转悬空）+ 本文件曾指向的目标（反链减少）
        changed.extend(Self::note_ref_source_paths(&tx, &nfc));
        if let Some(id) = doc_id {
            for target_nfc in Self::note_ref_target_nfcs(&tx, id) {
                changed.extend(Self::doc_paths_by_nfc(&tx, &target_nfc));
            }
        }
        // 本文件作为来源的链接消失：它们的目标面板也要刷新。
        {
            let mut stmt = tx
                .prepare_cached("SELECT DISTINCT target_doc FROM links WHERE source_doc = ?1")
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map(params![rel_path], |r| r.get::<_, Option<String>>(0))
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            for target in rows.flatten().flatten() {
                changed.insert(target);
            }
        }

        tx.execute("DELETE FROM links WHERE source_doc = ?1", params![rel_path])
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        if let Some(id) = doc_id {
            tx.execute(
                "DELETE FROM search_fts WHERE rowid IN (SELECT id FROM blocks WHERE doc_id = ?1)",
                params![id],
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
            tx.execute("DELETE FROM note_ref_links WHERE doc_id = ?1", params![id])
                .map_err(|e| CoreError::Internal(e.to_string()))?;
        }
        tx.execute("DELETE FROM documents WHERE path = ?1", params![rel_path])
            .map_err(|e| CoreError::Internal(e.to_string()))?;

        // 本文件删掉后，其他文件里同 ID 的候选可能恢复为 effective；
        // 指向本文件/这些 ID 的链接状态随之重算。
        let mut link_ids = HashSet::new();
        link_ids.extend(link_ids_for_target_doc(&tx, &nfc)?);
        for id in &old_ids {
            refresh_candidate(&tx, id)?;
            link_ids.extend(link_ids_for_block(&tx, id)?);
        }
        for target in resolve_link_ids(&tx, link_ids)? {
            changed.insert(target);
        }
        let mut out: Vec<String> = changed.into_iter().collect();
        out.sort();
        tx.commit()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        Ok(out)
    }

    /// 测试用：读 `documents` 行的 `(size, hash)`，锁 CRLF 保存后的索引/磁盘一致性。
    #[cfg(test)]
    pub(crate) fn document_size_hash_for_test(&self, rel_path: &str) -> Option<(i64, String)> {
        self.conn
            .query_row(
                "SELECT size, hash FROM documents WHERE path = ?1",
                params![rel_path],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten()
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

    /// 文档大纲（S4 §4.1）：按文档顺序返回标题层级/文本/地址/起点。
    /// 与块同源，不做第二份解析；无标题返回空列表。
    pub fn outline(&self, rel_path: &str) -> Result<Vec<OutlineItem>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT b.level, b.text, b.block_id, b.heading_index, b.ordinal,
                        b.start_utf16
                 FROM blocks b JOIN documents d ON d.id = b.doc_id
                 WHERE d.path = ?1 AND b.kind = 'heading'
                 ORDER BY b.heading_index, b.ordinal",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![rel_path], |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            let (level, text, block_id, heading_index, ordinal, start_utf16) =
                row.map_err(|e| CoreError::Internal(e.to_string()))?;
            out.push(OutlineItem {
                level: level.unwrap_or(1).clamp(1, 6) as u8,
                text: crate::resolver::heading_display_text(&text),
                block_id,
                address: format_address(heading_index, ordinal),
                start_utf16: start_utf16.max(0) as usize,
            });
        }
        Ok(out)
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

    /// 按编辑器 UTF-16 偏移取光标所在块（S2 block.freeze/copyLink）。
    pub fn block_at(&self, rel_path: &str, offset: usize) -> Result<BlockRecord, CoreError> {
        let query = |inclusive_end: bool| {
            let end_op = if inclusive_end { "<=" } else { "<" };
            self.conn
                .query_row(
                    &format!(
                        "SELECT d.path, b.heading_index, b.ordinal, b.block_id, b.kind,
                                b.start_byte, b.end_byte, b.start_utf16, b.end_utf16, b.text
                         FROM blocks b JOIN documents d ON d.id = b.doc_id
                         WHERE d.path = ?1 AND b.start_utf16 <= ?2 AND ?2 {end_op} b.end_utf16
                         ORDER BY b.start_utf16 LIMIT 1"
                    ),
                    params![rel_path, offset as i64],
                    block_record_from_row,
                )
                .optional()
        };
        if let Some(record) = query(false)
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .or(query(true).map_err(|e| CoreError::Internal(e.to_string()))?)
        {
            return Ok(record);
        }
        // 光标在文末换行/块间空行时不属于任何块：回退到前一个块，
        // 让「冻结光标块」在空行上仍指向用户刚写完的段落。
        self.conn
            .query_row(
                "SELECT d.path, b.heading_index, b.ordinal, b.block_id, b.kind,
                        b.start_byte, b.end_byte, b.start_utf16, b.end_utf16, b.text
                 FROM blocks b JOIN documents d ON d.id = b.doc_id
                 WHERE d.path = ?1 AND b.start_utf16 <= ?2
                   AND (
                     ?2 <= b.end_utf16 + 1
                     OR EXISTS (
                       SELECT 1 FROM blocks n
                       WHERE n.doc_id = b.doc_id
                         AND n.start_utf16 > b.end_utf16
                         AND n.start_utf16 > ?2
                     )
                   )
                 ORDER BY b.start_utf16 DESC LIMIT 1",
                params![rel_path, offset as i64],
                block_record_from_row,
            )
            .optional()
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .ok_or(CoreError::NotFound)
    }

    /// 全文检索（M1b S4）：块级 FTS5 + 文档标题。返回结果按 score 降序。
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, CoreError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let limit = limit.clamp(1, 50);
        let short = is_short_query(query);
        let needle = query.to_ascii_lowercase();
        let mut hits: Vec<SearchHit> = Vec::new();
        let mut seen: HashSet<(String, Option<String>)> = HashSet::new();

        if short {
            let pattern = like_literal_pattern(query);
            let mut stmt = self
                .conn
                .prepare_cached(
                    "SELECT d.path, d.title, b.text, b.heading_index, b.ordinal
                     FROM blocks b JOIN documents d ON d.id = b.doc_id
                     WHERE b.text LIKE ?1 ESCAPE '\\'
                     ORDER BY d.path, b.start_utf16 LIMIT ?2",
                )
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map(params![pattern, limit as i64], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                })
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            for row in rows {
                let (path, title, text, heading, ordinal) =
                    row.map_err(|e| CoreError::Internal(e.to_string()))?;
                // SQL 扫的是原文（可能含 fence 等标记）；命中判定/片段/评分
                // 一律用剥离后的纯文本，语法标记不产生命中（spec §4.1）。
                let text = indexable_text(&text);
                if !text.to_ascii_lowercase().contains(&needle) {
                    continue;
                }
                let address = format_address(heading, ordinal);
                if !seen.insert((path.clone(), Some(address.clone()))) {
                    continue;
                }
                let (snippet, ranges) = text_snippet(&text, query);
                hits.push(SearchHit {
                    path,
                    title,
                    address: Some(address),
                    snippet,
                    ranges,
                    score: relevance_score(&text, &needle),
                    short_query: short,
                });
            }
        } else {
            // 宽泛词（如“中文段落”）可能命中数十万块；先取一个有限候选窗口，
            // 再在 Rust 中按命中密度排序，避免在 500MB/20k 规模上对全命中集排序。
            // trigram 表对含 ≥3 连续字面字符的 LIKE 模式走索引；LIKE 不转义
            // `%`/`_`（ESCAPE 会关闭索引优化），由 instr + Rust 复核精确字面。
            let pattern = like_pattern(query);
            let candidate_limit = limit.saturating_mul(4).max(limit);
            let mut stmt = self
                .conn
                .prepare_cached(
                    "SELECT d.path, d.title, b.heading_index, b.ordinal, b.text
                     FROM search_fts
                     JOIN blocks b ON b.id = search_fts.rowid
                     JOIN documents d ON d.id = b.doc_id
                     WHERE search_fts.text LIKE ?1
                       AND instr(lower(b.text), lower(?2)) > 0
                     LIMIT ?3",
                )
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map(params![pattern, query, candidate_limit as i64], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            for row in rows {
                let (path, title, heading, ordinal, text) =
                    row.map_err(|e| CoreError::Internal(e.to_string()))?;
                let address = format_address(heading, ordinal);
                if !seen.insert((path.clone(), Some(address.clone()))) {
                    continue;
                }
                // 候选来自 trigram 索引（原文，可含标记）；命中判定/片段
                // 用剥离文本拦截语法假命中（ASCII 折叠，与 SQL 同口径）。
                let text = indexable_text(&text);
                if !text.to_ascii_lowercase().contains(&needle) {
                    continue;
                }
                let (snippet, ranges) = text_snippet(&text, query);
                hits.push(SearchHit {
                    path,
                    title,
                    address: Some(address),
                    snippet,
                    ranges,
                    score: relevance_score(&text, &needle),
                    short_query: false,
                });
            }
        }

        // 标题命中不重复进 FTS：单独查询并给高权重；address 为 null。
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT path, title FROM documents
                 WHERE instr(lower(title), lower(?1)) > 0
                 ORDER BY title, path LIMIT ?2",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![query, limit as i64], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        for row in rows {
            let (path, title) = row.map_err(|e| CoreError::Internal(e.to_string()))?;
            if !seen.insert((path.clone(), None)) {
                continue;
            }
            let (snippet, ranges) = text_snippet(&title, query);
            hits.push(SearchHit {
                path,
                title,
                address: None,
                snippet,
                ranges,
                score: 1_000_000.0,
                short_query: short,
            });
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.path.cmp(&b.path))
                .then_with(|| a.address.cmp(&b.address))
        });
        hits.truncate(limit);
        Ok(hits)
    }

    pub fn doc_exists(&self, rel_path: &str) -> Result<bool, CoreError> {
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM documents WHERE path = ?1 OR path_nfc = ?2)",
                params![rel_path, normalize_nfc(rel_path)],
                |r| r.get(0),
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        Ok(exists != 0)
    }

    /// S5 改链候选：解析目标（NFC）等于给定路径的来源文档。
    pub fn source_docs_linking_to(&self, target_nfc: &str) -> Result<Vec<String>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT DISTINCT source_doc FROM links
                 WHERE target_doc_nfc = ?1 ORDER BY source_doc",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![target_nfc], |r| r.get::<_, String>(0))
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        // frontmatter note_ref/note_refs 视为入链（spec §2.4，M3 S1）
        for (path, _) in self.note_ref_sources(target_nfc)? {
            if !out.contains(&path) {
                out.push(path);
            }
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// frontmatter `note_ref`/`note_refs` 命中目标（NFC）的来源：(来源文档, 属性值展示文本)。
    ///
    /// 反链与改链候选共用（spec §2.4：note_ref 视为入链）。值按 NFC 比较；
    /// 指向 `target_nfc` 的 note_ref 来源文档路径（links.changed 补集用）。
    fn note_ref_source_paths(conn: &Connection, target_nfc: &str) -> Vec<String> {
        let mut stmt = match conn.prepare_cached(
            "SELECT DISTINCT d.path FROM note_ref_links n JOIN documents d ON d.id = n.doc_id
             WHERE n.target_nfc = ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![target_nfc], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.flatten().collect()
    }

    /// 某文档当前 note_ref 行的目标 NFC 集合（改写前/后各取一次求并集）。
    fn note_ref_target_nfcs(conn: &Connection, doc_id: i64) -> Vec<String> {
        let mut stmt = match conn
            .prepare_cached("SELECT DISTINCT target_nfc FROM note_ref_links WHERE doc_id = ?1")
        {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![doc_id], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.flatten().collect()
    }

    /// NFC 键命中的既有文档路径（note_ref 目标侧的 backlinks 面板刷新用）。
    fn doc_paths_by_nfc(conn: &Connection, nfc: &str) -> Vec<String> {
        let mut stmt = match conn.prepare_cached("SELECT path FROM documents WHERE path_nfc = ?1") {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![nfc], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.flatten().collect()
    }

    /// `note_refs` 列表任一元素命中即算。走 `idx_note_ref_links_target` 点查。
    pub fn note_ref_sources(&self, target_nfc: &str) -> Result<Vec<(String, String)>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT d.path, n.display
                 FROM note_ref_links n JOIN documents d ON d.id = n.doc_id
                 WHERE n.target_nfc = ?1
                 ORDER BY d.path, n.display",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![target_nfc], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| CoreError::Internal(e.to_string()))?);
        }
        out.dedup();
        Ok(out)
    }

    /// 全量 note_ref 入链：(目标 NFC, 来源文档, 属性值展示文本)。
    ///
    /// 只在视图查询引用 `backlinks` / `backlinks_count` 时调用。
    pub fn note_ref_links(&self) -> Result<Vec<(String, String, String)>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT n.target_nfc, d.path, n.display
                 FROM note_ref_links n JOIN documents d ON d.id = n.doc_id
                 ORDER BY n.target_nfc, d.path, n.display",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| CoreError::Internal(e.to_string()))?);
        }
        out.dedup();
        Ok(out)
    }

    /// 来源文档的 frontmatter note_ref/note_refs 出链：(目标 NFC, 属性值展示文本)。
    ///
    /// 按声明序（属性 ordinal、列表元素序号）返回并去重——同一目标重复声明只出一条。
    fn note_ref_outgoing(&self, source: &str) -> Result<Vec<(String, String)>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT n.target_nfc, n.display
                 FROM note_ref_links n JOIN documents d ON d.id = n.doc_id
                 WHERE d.path = ?1
                 ORDER BY n.ordinal, n.item",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![source], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out: Vec<(String, String)> = Vec::new();
        for row in rows {
            let entry = row.map_err(|e| CoreError::Internal(e.to_string()))?;
            if !out.contains(&entry) {
                out.push(entry);
            }
        }
        Ok(out)
    }

    /// 只有 raw 或 NFC 键唯一命中时才返回 raw path；重复 NFC 视为歧义。
    pub fn doc_path_unique(&self, rel_path: &str) -> Result<Option<String>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT path FROM documents
                 WHERE path = ?1 OR path_nfc = ?2
                 ORDER BY path LIMIT 2",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![rel_path, normalize_nfc(rel_path)], |r| {
                r.get::<_, String>(0)
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        Ok(if rows.len() == 1 {
            rows.into_iter().next()
        } else {
            None
        })
    }

    /// 类型注册表（带 `iris.yaml` mtime 缓存）。缺文件 = 空注册表。
    fn registry_for(&mut self, root: &str) -> crate::properties::Registry {
        let mtime = std::fs::metadata(Path::new(root).join("iris.yaml"))
            .map(|m| mtime_ms(&m))
            .unwrap_or(0);
        if let Some((cached_at, reg)) = &self.registry_cache
            && *cached_at == mtime
        {
            return reg.clone();
        }
        let reg = crate::properties::load_registry(Path::new(root));
        self.registry_cache = Some((mtime, reg.clone()));
        reg
    }

    /// 单文档属性行（`properties_get` 读取源）+ 解析错误。文档不存在 → `NOT_FOUND`。
    pub fn doc_properties(&self, rel_path: &str) -> Result<DocProperties, CoreError> {
        let path = self.doc_path_unique(rel_path)?.ok_or(CoreError::NotFound)?;
        let parse_error: Option<String> = self
            .conn
            .query_row(
                "SELECT parse_error FROM documents WHERE path = ?1",
                params![path],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .flatten();
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT key, type, value_json, ordinal, unsupported
                 FROM properties WHERE doc_id = (SELECT id FROM documents WHERE path = ?1)
                 ORDER BY ordinal",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![path], |r| {
                Ok(PropertyRow {
                    key: r.get(0)?,
                    type_: r.get(1)?,
                    value_json: r.get(2)?,
                    ordinal: r.get(3)?,
                    unsupported: r.get::<_, i64>(4)? != 0,
                })
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        Ok(DocProperties { parse_error, rows })
    }

    /// 视图清单（`views_list`）：`type: view` 笔记。
    pub fn views_list(&self) -> Result<Vec<ViewListItem>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT d.path, d.title, p.value_json
                 FROM documents d
                 JOIN properties p ON p.doc_id = d.id
                 WHERE p.key = 'type' AND p.value_json = '\"view\"'
                 ORDER BY d.path",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            let (path, title, _layout_json) =
                row.map_err(|e| CoreError::Internal(e.to_string()))?;
            // name/layout 从视图 frontmatter 读（views_list 只做清单；
            // 详细形状由 view_query 解析），此处 name 先回退文件名。
            let name = self
                .view_frontmatter_string(&path, "name")?
                .unwrap_or(title);
            let layout = match self.view_frontmatter_string(&path, "layout")?.as_deref() {
                Some("board") => Layout::Board,
                _ => Layout::Table,
            };
            out.push(ViewListItem { path, name, layout });
        }
        Ok(out)
    }

    /// `tag:` 过滤用（M2 S4）：path → `tags`（multi_select）成员列表。
    /// 值形态为 JSON 数组（字符串元素）；缺失/坏值为空列表。
    pub fn tags_by_path(
        &self,
    ) -> Result<std::collections::BTreeMap<String, Vec<String>>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT d.path, p.value_json
                 FROM documents d
                 JOIN properties p ON p.doc_id = d.id
                 WHERE p.key = 'tags'
                 ORDER BY d.path",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out = std::collections::BTreeMap::new();
        for row in rows {
            let (path, json) = row.map_err(|e| CoreError::Internal(e.to_string()))?;
            let tags: Vec<String> = serde_json::from_str::<serde_json::Value>(&json)
                .ok()
                .and_then(|v| v.as_array().cloned())
                .map(|arr| {
                    arr.into_iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            out.insert(path, tags);
        }
        Ok(out)
    }
    fn view_frontmatter_string(
        &self,
        rel_path: &str,
        key: &str,
    ) -> Result<Option<String>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT value_json FROM properties
                 WHERE doc_id = (SELECT id FROM documents WHERE path = ?1) AND key = ?2",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let val: Option<String> = stmt
            .query_row(params![rel_path, key], |r| r.get(0))
            .optional()
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .flatten();
        Ok(val.and_then(|json| {
            serde_json::from_str::<serde_json::Value>(&json)
                .ok()
                .and_then(|v| v.as_str().map(|s| s.to_string()))
        }))
    }

    /// 查询行装配（`view_query` 用）：带 frontmatter 的非 view 笔记 →
    /// `RowIn`（frontmatter 键 + 虚字段 title/path/created/modified/
    /// backlinks/backlinks_count）。
    /// 视图行集（全量装配；`view_rows_for` 的无收窄回退路径）。
    pub fn view_rows(&mut self) -> Result<std::sync::Arc<Vec<view::RowIn>>, CoreError> {
        self.view_rows_for(&view::RowNarrowing::default())
    }

    /// 按查询的必要条件收窄装配行集（v0.4.1 下推）。
    ///
    /// - 收窄只减少装配量，不改语义：`eval_query` 仍对候选集跑完整谓词。
    /// - `properties` 只按候选 doc_id 装载（不再全表），`links` 仅在查询引用
    ///   `backlinks` / `backlinks_count` 时装载。
    /// - 候选集按「文本值命中 ∪ 非文本值」保留：非文本值在求值时是 `Unknown`
    ///   （行保留并标错），收窄不得把它们丢掉。
    pub fn view_rows_for(
        &mut self,
        narrowing: &view::RowNarrowing,
    ) -> Result<std::sync::Arc<Vec<view::RowIn>>, CoreError> {
        // 先决定「有效收窄」：低选择性字段（覆盖过半行）收窄反而更慢，直接放弃。
        // 有效收窄为空时走全量路径并使用缓存。
        let total_docs: i64 = if narrowing.constraints.is_empty() {
            0
        } else {
            self.conn
                .query_row(
                    "SELECT COUNT(*) FROM documents
                     WHERE has_frontmatter = 1 AND parse_status = 'ok'",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0)
        };
        let effective: Vec<&(String, Vec<String>)> = narrowing
            .constraints
            .iter()
            .filter(|(field, _)| {
                if total_docs == 0 {
                    return true;
                }
                let key_count: i64 = self
                    .conn
                    .query_row(
                        "SELECT COUNT(*) FROM properties WHERE key = ?1",
                        params![field],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                key_count * 2 < total_docs
            })
            .collect();
        // v0.11.8：收窄查询也进缓存。
        //
        // 此前 `use_cache = effective.is_empty()` —— 收窄查询**从不缓存**，每次都重新
        // 物化（`documents` 全表 + `properties` 全表 + 按 500 一组的 `IN (...)` 分块查询，
        // 每块一次 `format!` + 一次 `prepare()`）。而 `effective` 是 `(constraints, DB 状态)`
        // 的纯函数、DB 状态由 `generation` 固定，所以 `(generation, effective, …)` 是完整键。
        let effective_key: Vec<(String, Vec<String>)> = effective
            .iter()
            .map(|(f, vs)| ((*f).clone(), vs.clone()))
            .collect();
        let cache_key = (
            self.generation,
            effective_key,
            narrowing.needs_backlinks,
            narrowing.needs_dates,
            narrowing.all_columns,
        );
        if let Some((key, cached)) = &self.view_rows_cache
            && *key == cache_key
        {
            // 命中：只克隆 Arc 引用，不深拷贝行集。
            return Ok(std::sync::Arc::clone(cached));
        }
        // 虚字段是否需要装配：显式引用，或 `columns` 缺省（全量投影）。
        let want_backlinks = narrowing.needs_backlinks || narrowing.all_columns;
        let want_dates = narrowing.needs_dates || narrowing.all_columns;
        let candidate_ids: Option<Vec<i64>> = if effective.is_empty() {
            None
        } else {
            let mut acc: Option<std::collections::BTreeSet<i64>> = None;
            for (field, values) in effective.iter() {
                let mut set = std::collections::BTreeSet::new();
                // 文本值命中：`value_json` 是 `"…"` 形态的 JSON 字符串。
                // 非文本值（数字/布尔/数组/非法 JSON）一律保留，交由求值标错。
                let (sql, params): (String, Vec<String>) = if values.is_empty() {
                    (
                        "SELECT doc_id FROM properties WHERE key = ?1".to_string(),
                        vec![(*field).clone()],
                    )
                } else {
                    let placeholders = values
                        .iter()
                        .enumerate()
                        .map(|(i, _)| format!("?{}", i + 2))
                        .collect::<Vec<_>>()
                        .join(", ");
                    (
                        format!(
                            "SELECT doc_id FROM properties WHERE key = ?1 \
                             AND (value_json IN ({placeholders}) OR value_json NOT LIKE '\"%')"
                        ),
                        std::iter::once((*field).clone())
                            .chain(
                                values
                                    .iter()
                                    .map(|v| serde_json::Value::String(v.clone()).to_string()),
                            )
                            .collect(),
                    )
                };
                let mut stmt = self
                    .conn
                    .prepare_cached(&sql)
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                let rows = stmt
                    .query_map(rusqlite::params_from_iter(params.iter()), |r| {
                        r.get::<_, i64>(0)
                    })
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                for id in rows {
                    set.insert(id.map_err(|e| CoreError::Internal(e.to_string()))?);
                }
                acc = Some(match acc {
                    Some(prev) => prev.intersection(&set).copied().collect(),
                    None => set,
                });
                if acc.as_ref().is_some_and(|s| s.is_empty()) {
                    return Ok(std::sync::Arc::new(Vec::new()));
                }
            }
            // 所有约束都因低选择性被跳过时 acc 为 None → 等价于无收窄（可命中缓存）。
            acc.map(|s| s.into_iter().collect())
        };

        // 文档行
        let docs: Vec<(i64, String, String, i64, i64)> = match &candidate_ids {
            None => {
                let mut stmt = self
                    .conn
                    .prepare_cached(
                        // parse_status = 'ok'：frontmatter 无法解析的笔记不进行集（spec v0.31）。
                        // 否则它的 properties 行为空、is_view 判定为 false，会成为每张视图的幽灵行。
                        "SELECT id, path, title, mtime_ms, created_ms FROM documents
                         WHERE has_frontmatter = 1 AND parse_status = 'ok' ORDER BY path",
                    )
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                let rows = stmt
                    .query_map([], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                    })
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                rows.collect::<Result<_, _>>()
                    .map_err(|e| CoreError::Internal(e.to_string()))?
            }
            Some(ids) => {
                let mut out: Vec<(i64, String, String, i64, i64)> = Vec::new();
                for chunk in ids.chunks(500) {
                    let placeholders = chunk
                        .iter()
                        .enumerate()
                        .map(|(i, _)| format!("?{}", i + 1))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let sql = format!(
                        "SELECT id, path, title, mtime_ms, created_ms FROM documents
                         WHERE has_frontmatter = 1 AND parse_status = 'ok' AND id IN ({placeholders})
                         ORDER BY path"
                    );
                    let mut stmt = self
                        .conn
                        .prepare_cached(&sql)
                        .map_err(|e| CoreError::Internal(e.to_string()))?;
                    let rows = stmt
                        .query_map(rusqlite::params_from_iter(chunk.iter()), |r| {
                            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                        })
                        .map_err(|e| CoreError::Internal(e.to_string()))?;
                    for row in rows {
                        out.push(row.map_err(|e| CoreError::Internal(e.to_string()))?);
                    }
                }
                out.sort_by(|a, b| a.1.cmp(&b.1));
                out
            }
        };
        if docs.is_empty() {
            return Ok(std::sync::Arc::new(Vec::new()));
        }

        // 属性行：只装载候选文档（不再全表）
        let mut props: std::collections::HashMap<i64, Vec<(String, serde_json::Value)>> =
            std::collections::HashMap::new();
        match &candidate_ids {
            None => {
                let mut stmt = self
                    .conn
                    .prepare_cached("SELECT doc_id, key, value_json FROM properties")
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                let rows = stmt
                    .query_map([], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                        ))
                    })
                    .map_err(|e| CoreError::Internal(e.to_string()))?;
                for row in rows {
                    let (doc_id, key, json) =
                        row.map_err(|e| CoreError::Internal(e.to_string()))?;
                    let value = serde_json::from_str::<serde_json::Value>(&json)
                        .unwrap_or(serde_json::Value::Null);
                    props.entry(doc_id).or_default().push((key, value));
                }
            }
            Some(ids) => {
                for chunk in ids.chunks(500) {
                    let placeholders = chunk
                        .iter()
                        .enumerate()
                        .map(|(i, _)| format!("?{}", i + 1))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let sql = format!(
                        "SELECT doc_id, key, value_json FROM properties
                         WHERE doc_id IN ({placeholders})"
                    );
                    let mut stmt = self
                        .conn
                        .prepare_cached(&sql)
                        .map_err(|e| CoreError::Internal(e.to_string()))?;
                    let rows = stmt
                        .query_map(rusqlite::params_from_iter(chunk.iter()), |r| {
                            Ok((
                                r.get::<_, i64>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, String>(2)?,
                            ))
                        })
                        .map_err(|e| CoreError::Internal(e.to_string()))?;
                    for row in rows {
                        let (doc_id, key, json) =
                            row.map_err(|e| CoreError::Internal(e.to_string()))?;
                        let value = serde_json::from_str::<serde_json::Value>(&json)
                            .unwrap_or(serde_json::Value::Null);
                        props.entry(doc_id).or_default().push((key, value));
                    }
                }
            }
        }

        // 反链来源（NFC 目标键 → 去重来源）；仅在查询引用 backlinks 时装载。
        let mut backlinks: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        if narrowing.needs_backlinks {
            let mut stmt = self
                .conn
                .prepare_cached(
                    "SELECT target_doc_nfc, source_doc FROM links WHERE target_doc_nfc IS NOT NULL",
                )
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            for row in rows {
                let (target, source) = row.map_err(|e| CoreError::Internal(e.to_string()))?;
                // backlinks 必须是 NFC 键（spec §2.6）：links.source_doc 存的是磁盘原形
                // （可能是 NFD），直接用会让 `backlinks contains "Café.md"`（NFC）对 NFD
                // 文件名失效（v0.4.1）。去重交给后面的 sort + dedup。
                backlinks
                    .entry(target)
                    .or_default()
                    .push(normalize_nfc(&source));
            }
            // frontmatter note_ref/note_refs 视为入链（spec §2.4 / M3 S1）
            for (target, source, _) in self.note_ref_links()? {
                backlinks
                    .entry(target)
                    .or_default()
                    .push(normalize_nfc(&source));
            }
        }

        let mut out = Vec::with_capacity(docs.len());
        for (id, path, title, mtime_ms, created_ms) in docs {
            // 取走而非克隆：此前每行深拷贝整个属性 Vec。
            let entries = props.remove(&id).unwrap_or_default();
            // 行集 = 带 frontmatter 的非 view 笔记（spec §2.6）
            let is_view = entries
                .iter()
                .any(|(k, v)| k == "type" && v.as_str() == Some("view"));
            if is_view {
                continue;
            }
            let mut fields: std::collections::BTreeMap<String, serde_json::Value> =
                std::collections::BTreeMap::new();
            for (k, v) in entries {
                fields.insert(k, v);
            }
            fields.insert("path".into(), serde_json::Value::String(path.clone()));
            // frontmatter `title` 优先（注册表可把 title 声明为普通 text 属性）；
            // 虚字段只补齐缺失，避免覆盖用户字段。
            fields
                .entry("title".into())
                .or_insert(serde_json::Value::String(title));
            // v0.11.8：日期与反链虚字段按 `narrowing` 门控。
            //
            // 此前每行无条件做：一次 NFC 归一（`normalize_nfc` = `s.nfc().collect()`，
            // 一次分配 + 一次全量 Unicode 归一）+ 一次必定落空的 HashMap 查找 + sort/dedup
            // + 两次 `localtime_r`（各一次 libc 调用 + 一次 `format!` 分配）+ 4 次
            // BTreeMap 插入。20k 行约 6 万次分配 + 4 万次 libc 调用，而 `needs_backlinks`
            // / `needs_dates` 在 `derive_row_narrowing` 里早就算出来了。
            //
            // `all_columns`（`columns` 缺省）是零行为变化的守卫：那时 `eval_query` 走
            // `row.fields.clone()` 全量投影、`result_columns` 取行字段并集，省掉虚字段会
            // 让结果少显示列。`columns` 显式给出时虚字段本就只按 `wanted` 投影，省掉不改输出。
            if want_dates {
                fields.insert(
                    "modified".into(),
                    serde_json::Value::String(view::epoch_ms_to_date(mtime_ms)),
                );
                fields.insert(
                    "created".into(),
                    serde_json::Value::String(view::epoch_ms_to_date(created_ms)),
                );
            }
            if want_backlinks {
                let nfc = normalize_nfc(&path);
                let mut bl = backlinks.get(&nfc).cloned().unwrap_or_default();
                bl.sort();
                bl.dedup();
                fields.insert("backlinks_count".into(), serde_json::Value::from(bl.len()));
                fields.insert(
                    "backlinks".into(),
                    serde_json::Value::Array(
                        bl.into_iter()
                            .map(serde_json::Value::String)
                            .collect::<Vec<_>>(),
                    ),
                );
            }
            out.push(view::RowIn { path, fields });
        }
        let out = std::sync::Arc::new(out);
        // v0.11.8：收窄与未收窄一律写回（键已含 effective，不再需要 use_cache 门）。
        self.view_rows_cache = Some((cache_key, std::sync::Arc::clone(&out)));
        Ok(out)
    }

    /// `[[` 补全候选：文档标题/路径与 effective 块文本子串匹配。
    pub fn link_candidates(
        &self,
        source_doc: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<LinkCandidate>, CoreError> {
        let limit = limit.clamp(1, 50) as i64;
        let mut out = Vec::new();
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT path, title FROM documents
                 WHERE path != ?1
                   AND (?2 = '' OR instr(lower(title), lower(?2)) > 0 OR instr(lower(path), lower(?2)) > 0)
                 ORDER BY title, path LIMIT ?3",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![source_doc, query, limit], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        for row in rows {
            let (doc, title) = row.map_err(|e| CoreError::Internal(e.to_string()))?;
            out.push(LinkCandidate {
                doc,
                snapshot: title.clone(),
                title,
                block_id: None,
                kind: LinkKind::Doc,
            });
        }

        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT d.path, d.title, b.block_id, b.text
                 FROM blocks b JOIN documents d ON d.id = b.doc_id
                 WHERE b.block_id IS NOT NULL AND (?1 = '' OR instr(lower(b.text), lower(?1)) > 0)
                 ORDER BY d.title, b.heading_index, b.ordinal LIMIT ?2",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![query, limit], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        for row in rows {
            let (doc, title, block_id, text) =
                row.map_err(|e| CoreError::Internal(e.to_string()))?;
            out.push(LinkCandidate {
                doc,
                title,
                block_id: Some(block_id),
                snapshot: block_snapshot(&text),
                kind: LinkKind::Block,
            });
        }
        Ok(out)
    }

    /// 来源文档的链接清单（S1 §5）。按来源块地址排序，末尾附 frontmatter
    /// `note_ref`/`note_refs` 出链（文档级、无块坐标，spec §2.4 / M3 S1）。
    pub fn links_for_source(&self, rel_path: &str) -> Result<Vec<LinkRecord>, CoreError> {
        let source = self
            .doc_path_for(rel_path)?
            .unwrap_or_else(|| rel_path.to_string());
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT l.source_doc, b.heading_index, b.ordinal, b.text,
                        l.target_doc, l.target_block, l.kind, l.raw, l.snapshot, l.status
                 FROM links l JOIN blocks b ON b.id = l.source_block
                 WHERE l.source_doc = ?1
                 ORDER BY b.heading_index, b.ordinal, l.id",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map(params![source], raw_link_row)
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(link_record_from_row(
                row.map_err(|e| CoreError::Internal(e.to_string()))?,
            )?);
        }
        // frontmatter note_ref/note_refs 出链：目标缺失按悬空口径（spec §2.4
        // 「值允许暂时缺失，缺失目标按悬空口径展示」），与正文链接同一判定。
        for (target_nfc, display) in self.note_ref_outgoing(&source)? {
            let target_doc =
                doc_path_by_nfc(&self.conn, &target_nfc)?.unwrap_or_else(|| target_nfc.clone());
            let status = link_status_for(&self.conn, &target_nfc, None)?;
            out.push(LinkRecord {
                source_doc: source.clone(),
                source_block: String::new(),
                source_text: display.clone(),
                target_doc: Some(target_doc),
                target_block: None,
                kind: LinkKind::NoteRef,
                raw: display.clone(),
                snapshot: display,
                status,
            });
        }
        Ok(out)
    }

    /// 反链查询：目标文档（或目标块）的全部来源记录，含悬空。
    pub fn backlinks_for(
        &self,
        rel_path: &str,
        block_id: Option<&str>,
    ) -> Result<Vec<LinkRecord>, CoreError> {
        if let Some(id) = block_id
            && !is_valid_block_id(id)
        {
            return Err(CoreError::InvalidParams);
        }
        let nfc = normalize_nfc(rel_path);
        let sql = if block_id.is_some() {
            "SELECT l.source_doc, b.heading_index, b.ordinal, b.text,
                    l.target_doc, l.target_block, l.kind, l.raw, l.snapshot, l.status
             FROM links l JOIN blocks b ON b.id = l.source_block
             WHERE l.target_doc_nfc = ?1 AND l.target_block = ?2
             ORDER BY l.source_doc, b.heading_index, b.ordinal, l.id"
        } else {
            "SELECT l.source_doc, b.heading_index, b.ordinal, b.text,
                    l.target_doc, l.target_block, l.kind, l.raw, l.snapshot, l.status
             FROM links l JOIN blocks b ON b.id = l.source_block
             WHERE l.target_doc_nfc = ?1
             ORDER BY l.source_doc, b.heading_index, b.ordinal, l.id"
        };
        let mut stmt = self
            .conn
            .prepare_cached(sql)
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = match block_id {
            Some(id) => stmt
                .query_map(params![nfc, id], raw_link_row)
                .map_err(|e| CoreError::Internal(e.to_string()))?,
            None => stmt
                .query_map(params![nfc], raw_link_row)
                .map_err(|e| CoreError::Internal(e.to_string()))?,
        };
        let mut out = Vec::new();
        for row in rows {
            out.push(link_record_from_row(
                row.map_err(|e| CoreError::Internal(e.to_string()))?,
            )?);
        }
        // frontmatter note_ref/note_refs 视为入链（spec §2.4 / M3 S1）：
        // 文档级来源、无块坐标（source_block 空串，宿主降级为打开文档）。
        if block_id.is_none() {
            let status = link_status_for(&self.conn, &nfc, None)?;
            for (source, display) in self.note_ref_sources(&nfc)? {
                out.push(LinkRecord {
                    source_doc: source,
                    source_block: String::new(),
                    source_text: display.clone(),
                    target_doc: Some(rel_path.to_string()),
                    target_block: None,
                    kind: LinkKind::NoteRef,
                    raw: display.clone(),
                    snapshot: display,
                    status,
                });
            }
        }
        Ok(out)
    }

    /// 来源路径解析：优先精确路径，其次 NFC（macOS NFD 文件名）。
    fn doc_path_for(&self, rel_path: &str) -> Result<Option<String>, CoreError> {
        if let Some(path) = self
            .conn
            .query_row(
                "SELECT path FROM documents WHERE path = ?1",
                params![rel_path],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| CoreError::Internal(e.to_string()))?
        {
            return Ok(Some(path));
        }
        doc_path_by_nfc(&self.conn, &normalize_nfc(rel_path))
    }

    /// 按批「并行 parse + 串行写」（v0.11.10）。批大小作为参数，测试用它验证
    /// 「批大小不影响结果」。
    ///
    /// **必须按批 parse，不能一次性 collect 全部**：20k 篇 500MB 源文本的 `ParsedInput`
    /// 全收进内存是数百 MB 常驻（`ParsedDoc` 拥有块文本与链接），实测让 20k 重建从
    /// 76s 退到 >600s。按批 parse 把内存峰值压到一批。
    fn write_batches(
        &mut self,
        root: &Path,
        docs: &[DocMeta],
        batch_files: usize,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<(), CoreError> {
        for chunk in docs.chunks(batch_files.max(1)) {
            let (done, total) = self.rebuild_apply_chunk(root, chunk)?;
            // v0.12.10：进度终点用 `self.total`（reconcile 的批阶段从「未变更篇数」起算、
            // 总数仍是全部文档）；rebuild 先设 self.total=docs.len()，行为不变。
            if done.is_multiple_of(50) || done == total {
                progress(done, total);
            }
        }
        Ok(())
    }

    /// 并行 parse 一批文档 + 单事务写入（v0.12.11 / B4 抽出）。
    ///
    /// 供 `rebuild_index_with` 在**每批之间释放 index 锁**：调用方锁内只做本批，锁外
    /// 发进度/让出；也供 `write_batches`（reconcile 批路径）复用。返回 `(done, total)`。
    pub fn rebuild_apply_chunk(
        &mut self,
        root: &Path,
        chunk: &[DocMeta],
    ) -> Result<(usize, usize), CoreError> {
        use rayon::prelude::*;
        let root_str = root.to_string_lossy().to_string();
        let inputs: Vec<ParsedInput> = chunk
            .par_iter()
            .map(|doc| parse_one(root, &doc.rel_path))
            .collect();
        self.index_parsed_batch(&root_str, &inputs)?;
        self.done = self.done.saturating_add(chunk.len());
        Ok((self.done, self.total))
    }

    /// 全量重建第一段：扫描 + 清表 + 设进度基数（v0.12.11 / B4）。返回文档清单，
    /// 后续由调用方逐批调用 `rebuild_apply_chunk` 并在批间释放 index 锁。
    pub fn rebuild_prepare(&mut self, root: &Path) -> Result<Vec<DocMeta>, CoreError> {
        let info = crate::vault::scan_vault(root)?;
        // 外部内容 FTS 索引不随 blocks 删除自动清空；先 delete-all，
        // 再由 index_file 按新 rowid 逐块写入，避免全量 replay 二次分词。
        //
        // v0.11.8：这 5 条清空语句包进一个事务——此前各自 autocommit（5 次 WAL commit
        // + 5 次 fsync），且「删了 documents 但 blocks 还在」的中间态对并发读者可见。
        // 现在要么全清要么全不清。
        {
            let tx = self
                .conn
                .transaction()
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            tx.execute_batch(
                "INSERT INTO search_fts(search_fts) VALUES('delete-all');
                 DELETE FROM links;
                 DELETE FROM note_ref_links;
                 DELETE FROM documents;
                 DELETE FROM blocks;",
            )
            .map_err(|e| CoreError::Internal(e.to_string()))?;
            tx.commit()
                .map_err(|e| CoreError::Internal(e.to_string()))?;
        }
        let total = info.docs.len();
        self.total = total;
        self.done = 0;
        Ok(info.docs)
    }

    /// 全量重建第三段：归还空闲页 + 截断 WAL + 返回 status（v0.12.11 / B4）。
    pub fn rebuild_finish(&mut self) -> Result<IndexStatus, CoreError> {
        self.invalidate_view_rows();
        // v0.11.8：全量重建后归还空闲页（阈值见 maybe_incremental_vacuum）。
        self.maybe_incremental_vacuum();
        // v0.11.10：批量提交让 WAL 停在历史高水位（实测 20k 约 89MB），重建后截断。
        self.checkpoint_truncate();
        Ok(self.status())
    }

    /// 全量重建：清空三表，扫描全部 `.md` 逐文件索引；每 50 个回调进度。
    ///
    /// v0.12.11 / B4：组合 `rebuild_prepare` + `write_batches` + `rebuild_finish`；
    /// IPC 长任务路径改在 `session::rebuild_index_with` 逐批拿锁，批间释放 index 锁。
    pub fn rebuild(
        &mut self,
        root: &Path,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<IndexStatus, CoreError> {
        let docs = self.rebuild_prepare(root)?;
        // v0.11.10：并行 parse（纯函数）+ 分批串行写；分批提交：20k 文件 = 2 万次 commit → 100 次。
        self.write_batches(root, &docs, BATCH_FILES, progress)?;
        self.rebuild_finish()
    }

    /// 前缀对账（v0.11.10）：只对账某个目录下的文档。
    ///
    /// 此前 watcher 把**任何目录事件**（`mkdir`、目录 rename、非 md 文件消失）都当成
    /// `reconcile_all`——全量 WalkDir + 每篇一条 SQL + 可能的全库链接重解析。一次
    /// `mkdir` 在 2k 下 0.5s、20k 下数十秒，且全程持 index 锁。前缀对账把它压到
    /// O(该目录)。
    ///
    /// 目录**不存在**时（rmdir / 被移走）退化为「删掉该前缀下的全部索引行」。
    ///
    /// 仍需全量对账的只有 `need_rescan`（监听队列溢出、事件丢失）——那时不能假设
    /// 「只有这几个目录变了」。
    pub fn reconcile_prefix(
        &mut self,
        root: &Path,
        prefix: &str,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<IndexStatus, CoreError> {
        let prefix = prefix.trim_matches('/');
        if prefix.is_empty() {
            // 前缀是 vault 根：等价于全量。
            return self.reconcile_all(root, progress);
        }
        let dir = root.join(prefix);
        // LIKE 模式里的 `%` / `_` / `\` 必须转义——目录名可以含这些字符。
        let escaped = prefix
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let like = format!("{escaped}/%");

        let mut docs: Vec<DocMeta> = Vec::new();
        if dir.is_dir() {
            for entry in walkdir::WalkDir::new(&dir)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if !entry.file_type().is_file() {
                    continue;
                }
                let Ok(rel) = entry.path().strip_prefix(root) else {
                    continue;
                };
                let Some(rel_str) = crate::path::rel_path_string(rel) else {
                    continue;
                };
                // AppleDouble / `.DS_Store` 伴生文件：与 scan_vault / list_files 同口径跳过，
                // 否则 `._x.md` 会以 parse_error 行漏进索引（v0.11.10 前缀对账遗漏此检查）。
                if crate::path::is_ignored_file_name(rel_str.rsplit('/').next().unwrap_or(&rel_str))
                {
                    continue;
                }
                if !crate::path::is_md(&rel_str) {
                    continue;
                }
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                docs.push(DocMeta {
                    rel_path: rel_str,
                    title: String::new(),
                    size: meta.len(),
                    mtime_ms: mtime_ms(&meta),
                });
            }
        }

        let total = docs.len();
        self.total = total;
        self.done = 0;
        let mut seen = std::collections::HashSet::new();
        for doc in docs.iter() {
            seen.insert(doc.rel_path.clone());
        }
        // v0.12.11 / B3 残余：目录前缀对账原逐篇 `index_file`（读+哈希+单篇事务）；
        // 改走与 rebuild/reconcile 相同的 `write_batches` 批路径（rayon parse +
        // BATCH_FILES 篇/事务），prefix 仍只处理该前缀，不扩大对账范围。
        if !docs.is_empty() {
            self.write_batches(root, &docs, BATCH_FILES, progress)?;
        }
        self.done = total;
        // 清理该前缀下已消失的文档行（rmdir / 文件被删）。
        let stale: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare_cached("SELECT path FROM documents WHERE path LIKE ?1 ESCAPE '\\'")
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map(params![like], |r| r.get::<_, String>(0))
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            rows.filter_map(|r| r.ok())
                .filter(|p| !seen.contains(p))
                .collect()
        };
        for p in stale {
            let _ = self.remove_file(&p);
        }
        if !docs.is_empty() {
            self.maybe_incremental_vacuum();
            if docs.len() >= BATCH_FILES {
                self.checkpoint_truncate();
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

    /// 打开时对账：新增/变更（size/mtime + 有预算的 hash 校验）重索引，消失的行删除。
    ///
    /// size+mtime 相同**不等于**内容相同：`rsync -t` / `cp -p` / `tar -x` 等保留时间戳的
    /// 工具改写同长度文件时，纯 size+mtime 判据会假阴性，索引永久偏离文件真相且无人知晓
    /// （v0.4.1）。因此对「size+mtime 命中」的行再做一次 blake3 校验，受时间预算约束
    /// （默认 200ms），预算耗尽后停止校验并把结果记入 `IndexStatus.verify_partial`；
    /// 全量校验走 `verify_hashes`（`index.verify` 命令 / nightly）。
    pub fn reconcile(
        &mut self,
        root: &Path,
        docs: &[DocMeta],
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<IndexStatus, CoreError> {
        self.reconcile_with_budget(root, docs, progress, VERIFY_BUDGET)
    }

    /// 带 hash 校验预算的对账（`budget` 为 `None` 时不校验）。
    pub fn reconcile_with_budget(
        &mut self,
        root: &Path,
        docs: &[DocMeta],
        progress: &mut dyn FnMut(usize, usize),
        budget: Option<std::time::Duration>,
    ) -> Result<IndexStatus, CoreError> {
        let total = docs.len();
        self.total = total;
        self.done = 0;
        let started = std::time::Instant::now();
        let mut verify_partial = false;
        let mut verified = 0usize;

        // v0.11.8：把「每篇文档一条 SELECT」的 N+1 换成一次全表读取 + 内存比对。
        // 此前 20k 文档 = 20k 条查询（每条 ~6µs ≈ 120ms），而全表扫 20k 行只需 1.2ms——
        // 约 100 倍余量。`index_file` 在循环里写库，但每篇只查自己的 path（唯一），
        // 循环前的快照对它无影响；`remove_file` 在循环之后跑，也不干扰。
        let existing: std::collections::HashMap<String, (i64, i64, String)> = {
            let mut stmt = self
                .conn
                .prepare_cached("SELECT path, size, mtime_ms, hash FROM documents")
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let mut map = std::collections::HashMap::new();
            for row in rows {
                let (path, size, mtime, hash) =
                    row.map_err(|e| CoreError::Internal(e.to_string()))?;
                map.insert(path, (size, mtime, hash));
            }
            map
        };

        let mut seen = std::collections::HashSet::new();
        // v0.12.10 / B3：检测与应用分两段。
        //
        // 第一段只读：对比 `existing`（size/mtime 快判 + 预算内 hash 校验），把需要
        // 重索引的文档收集到 `changed_docs`，不写库。第二段把 changed 集合交给与
        // rebuild 相同的 `write_batches`（rayon 并行 parse + BATCH_FILES 篇/事务）。
        // 空库首开时全部 changed → 与 rebuild 同一条批路径（20k 由 2 万次单篇事务
        // 降为约 100 次）；大增量对账走同一路径。
        let generation_before = self.generation;
        let mut changed_docs: Vec<DocMeta> = Vec::new();
        for (i, doc) in docs.iter().enumerate() {
            seen.insert(doc.rel_path.clone());
            let changed = match existing.get(&doc.rel_path) {
                None => true,
                Some((size, mtime, hash)) => {
                    if *size != doc.size as i64 || *mtime != doc.mtime_ms {
                        true
                    } else {
                        // size+mtime 命中：做内容校验，捕捉保留时间戳的外部改写。
                        // `budget = None` 表示不限时（`verify_hashes` / `index.verify`）。
                        let within_budget = match budget {
                            None => true,
                            Some(b) => started.elapsed() < b,
                        };
                        if !within_budget {
                            verify_partial = true;
                            false
                        } else {
                            verified += 1;
                            match std::fs::read(root.join(&doc.rel_path)) {
                                Ok(bytes) => blake3::hash(&bytes).to_hex().to_string() != *hash,
                                // 读不到内容：保守按「已变更」重索引。
                                Err(_) => true,
                            }
                        }
                    }
                }
            };
            if changed {
                changed_docs.push(doc.clone());
            } else {
                // 未变更文档已判定完成：进度只按「已完成的未变更文档数」推进；变更
                // 文档留到批阶段完成时再累计，保持单调且不会先跳满再回退。
                self.done = i + 1 - changed_docs.len();
                if self.done.is_multiple_of(50) || self.done == total {
                    progress(self.done, total);
                }
            }
        }

        if !changed_docs.is_empty() {
            self.done = total - changed_docs.len();
            self.write_batches(root, &changed_docs, BATCH_FILES, progress)?;
        }

        // 清理消失的文档行（逐篇事务；与旧顺序一致：changed 批之后）。
        let stale_paths: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare_cached("SELECT path FROM documents")
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| CoreError::Internal(e.to_string()))?;
            rows.filter_map(|r| r.ok())
                .filter(|p| !seen.contains(p))
                .collect()
        };
        let stale_count = stale_paths.len();
        for p in stale_paths {
            let _ = self.remove_file(&p);
        }
        self.done = total;

        // v0.12.10 / B3：不再在 reconcile 末尾跑 `resolve_all_links()`（O(全库 links)
        // × 4–5 条 SQL/条）。`index_parsed_batch` 的批末 `resolve_link_ids` 已覆盖
        // source / target-doc / new_ids+old_ids 的块链接；`remove_file` 覆盖删除；
        // 跨文档重建由 `cross_batch_links_resolve_without_full_pass` 锁定。等价性见
        // `reconcile_incremental_matches_rebuild` / `reconcile_empty_index_matches_rebuild`。
        let changed_any = self.generation != generation_before;
        if changed_any {
            // 只在确实改过索引时归还空闲页——零变更的开库不该写索引（脏 WAL）。
            self.maybe_incremental_vacuum();
            // 批量首开/大增量会产生高水位 WAL；与 rebuild 一样截断（零变更/小增量不付）。
            if changed_docs.len() >= BATCH_FILES || stale_count >= BATCH_FILES {
                self.checkpoint_truncate();
            }
        }
        let mut status = self.status();
        status.verified_docs = verified;
        status.verify_partial = verify_partial;
        Ok(status)
    }

    /// 全量 hash 校验：不受预算限制，逐篇读内容比对 `documents.hash`，
    /// 不一致即重索引。供 `index.verify` 命令与 nightly 使用。
    pub fn verify_hashes(
        &mut self,
        root: &Path,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<IndexStatus, CoreError> {
        let docs = crate::vault::scan_vault(root)?.docs;
        self.reconcile_with_budget(root, &docs, progress, None)
    }

    /// 全库链接终态校正（v0.12.10 起仅测试使用的对拍工具；生产路径已改成增量解析）。
    #[cfg(test)]
    fn resolve_all_links(&self) -> Result<(), CoreError> {
        self.full_link_passes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut stmt = self
            .conn
            .prepare_cached("SELECT id FROM links")
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let ids = stmt
            .query_map([], |r| r.get::<_, i64>(0))
            .map_err(|e| CoreError::Internal(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        resolve_link_ids(&self.conn, ids)?;
        Ok(())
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
            verified_docs: 0,
            verify_partial: false,
        }
    }

    /// 视图/树/⌘P 的文档清单（查询 = 真相）。
    pub fn doc_list(&self) -> Result<Vec<DocMeta>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT path, title, size, mtime_ms FROM documents ORDER BY path")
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
            .prepare_cached("SELECT path, COALESCE(parse_error, '') FROM documents WHERE parse_status = 'error' ORDER BY path")
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Internal(e.to_string()))
    }
}

fn format_address(heading_index: i64, ordinal: i64) -> String {
    format!("#{heading_index}/¶{ordinal}")
}

fn block_record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BlockRecord> {
    let heading_index: i64 = row.get(1)?;
    let ordinal: i64 = row.get(2)?;
    Ok(BlockRecord {
        doc: row.get(0)?,
        address: format_address(heading_index, ordinal),
        block_id: row.get(3)?,
        kind: row.get(4)?,
        start_byte: row.get::<_, i64>(5)? as usize,
        end_byte: row.get::<_, i64>(6)? as usize,
        start_utf16: row.get::<_, i64>(7)? as usize,
        end_utf16: row.get::<_, i64>(8)? as usize,
        text: row.get(9)?,
    })
}

type LinkRow = (
    String,
    i64,
    i64,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    String,
    String,
);

fn raw_link_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LinkRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
    ))
}

fn link_record_from_row(row: LinkRow) -> Result<LinkRecord, CoreError> {
    let (
        source_doc,
        heading_index,
        ordinal,
        source_text,
        target_doc,
        target_block,
        kind,
        raw,
        snapshot,
        status,
    ) = row;
    Ok(LinkRecord {
        source_doc,
        source_block: format_address(heading_index, ordinal),
        source_text,
        target_doc,
        target_block,
        kind: parse_kind(&kind)?,
        raw,
        snapshot,
        status: parse_status(&status)?,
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
            .prepare_cached("SELECT path, heading_index, ordinal, kind FROM blocks JOIN documents ON documents.id = blocks.doc_id ORDER BY path, heading_index, ordinal")
            .unwrap();
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap();
        rows.map(|r| r.unwrap()).collect()
    }

    /// `reconcile_prefix` 也必须跳过 AppleDouble / `.DS_Store`（v0.12.6 口径收口）。
    ///
    /// 此前 WalkDir 过滤只查 `is_md` 不查 `is_ignored_file_name`，`._x.md` 会以
    /// parse_error 行漏进 documents 表——与 scan_vault / list_files / is_watched 的
    /// 「一律跳过」口径相悖。
    #[test]
    fn reconcile_prefix_skips_appledouble_and_ds_store() {
        let v = TempVault::new();
        v.write("sub/a.md", "# a");
        // AppleDouble 文件头（magic 0x00051607），非 UTF-8
        v.write_bytes("sub/._x.md", b"\x00\x05\x16\x07");
        v.write("sub/.DS_Store", "x");
        v.write("sub/.dot-file.md", "# hidden");

        let mut idx = Indexer::open(&v.root).unwrap();
        idx.reconcile_prefix(&v.root, "sub", &mut |_, _| {})
            .unwrap();

        let mut stmt = idx
            .conn
            .prepare_cached("SELECT path FROM documents ORDER BY path")
            .unwrap();
        let paths: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(paths, vec!["sub/.dot-file.md", "sub/a.md"]);
        // v0.12.11 / B3 残余：prefix 必须走 write_batches 批路径，不得退回逐篇 index_file。
        assert_eq!(
            idx.index_file_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            0,
            "reconcile_prefix 仍逐篇 index_file"
        );
        assert_eq!(idx.done, idx.total);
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
            .prepare_cached(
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
    #[ignore]
    fn link_candidates_2k_perf_budget() {
        let v = TempVault::new();
        for i in 0..2000 {
            let id = format!("{:05}", i % 60466176);
            // 统一 5 位 base36；i < 2000 的十进制补零仍是合法 [a-z0-9]。
            v.write(
                &format!("doc-{i}.md"),
                &format!("# 文档 {i}\n\n关键段落 {i} ^{id}\n"),
            );
        }
        let mut idx = Indexer::open(&v.root).unwrap();
        let started = std::time::Instant::now();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        eprintln!("2k rebuild: {:?}", started.elapsed());

        let started = std::time::Instant::now();
        for _ in 0..20 {
            let found = idx.link_candidates("doc-0.md", "关键", 20).unwrap();
            assert!(!found.is_empty());
        }
        let avg = started.elapsed() / 20;
        eprintln!("link_candidates 2k avg: {avg:?}");
        assert!(
            avg < std::time::Duration::from_millis(50),
            "超出 50ms 预算: {avg:?}"
        );
    }

    #[test]
    fn links_changed_includes_removed_old_targets() {
        let v = TempVault::new();
        v.write("a.md", "[B](b.md) [C](c.md)\n");
        v.write("b.md", "# B\n");
        v.write("c.md", "# C\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        // 删除指向 c.md 的链接：c.md 必须收到失效事件。
        v.write("a.md", "[B](b.md)\n");
        let outcome = idx.index_file(&v.root.to_string_lossy(), "a.md").unwrap();
        assert!(outcome.links_changed.contains(&"a.md".to_string()));
        assert!(outcome.links_changed.contains(&"b.md".to_string()));
        assert!(
            outcome.links_changed.contains(&"c.md".to_string()),
            "被移除链接的旧目标漏报: {:?}",
            outcome.links_changed
        );

        // 再删除 b.md 链接：b.md 仍必须收到失效事件。
        v.write("a.md", "没有链接\n");
        let outcome = idx.index_file(&v.root.to_string_lossy(), "a.md").unwrap();
        assert!(outcome.links_changed.contains(&"b.md".to_string()));
        assert!(outcome.links_changed.contains(&"a.md".to_string()));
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

    type LinkTuple = (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        LinkKind,
        LinkStatus,
    );

    fn link_set(index: &Indexer, doc: &str) -> Vec<LinkTuple> {
        index
            .links_for_source(doc)
            .unwrap()
            .into_iter()
            .map(|l| {
                (
                    l.source_block,
                    l.raw,
                    l.snapshot,
                    l.target_doc,
                    l.target_block,
                    l.kind,
                    l.status,
                )
            })
            .collect()
    }

    #[test]
    fn indexes_five_link_kinds_and_queries_both_directions() {
        let v = TempVault::new();
        v.write(
            "a.md",
            "# A ^a0a0a\n\n见 [文档](b.md)。\n\n见 [块](b.md#^b0b0b)。\n\n见 [同文](#^a0a0a)。\n\n[嵌入](b.md){.embed}\n\n[块嵌入](b.md#^b0b0b){.embed}\n",
        );
        v.write("b.md", "# B ^b0b0b\n\n正文 B\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        let links = link_set(&idx, "a.md");
        assert_eq!(links.len(), 5, "五类链接全部入库");
        let kinds: Vec<_> = links.iter().map(|l| l.5).collect();
        assert_eq!(
            kinds,
            vec![
                LinkKind::Doc,
                LinkKind::Block,
                LinkKind::Block,
                LinkKind::Embed,
                LinkKind::Embed
            ]
        );
        assert_eq!(
            links[2].3.as_deref(),
            Some("a.md"),
            "同文档引用 target_doc 为源文档"
        );
        assert_eq!(links[2].4.as_deref(), Some("a0a0a"));
        assert!(
            links.iter().all(|l| l.6 == LinkStatus::Ok),
            "目标存在时应为 ok"
        );
        assert_eq!(links[0].2, "文档", "snapshot 保存链接文字");
        assert_eq!(links[3].4, None, "文档嵌入没有 target_block");
        assert_eq!(links[4].4.as_deref(), Some("b0b0b"));

        let backlinks = idx.backlinks_for("b.md", None).unwrap();
        assert_eq!(backlinks.len(), 4, "b.md 的文档链接 + 块引用 + 两个嵌入");
        assert!(backlinks.iter().all(|l| l.source_doc == "a.md"));
        assert!(backlinks.iter().all(|l| l.status == LinkStatus::Ok));

        let block_backlinks = idx.backlinks_for("b.md", Some("b0b0b")).unwrap();
        assert_eq!(block_backlinks.len(), 2, "块级反链只含块引用与块嵌入");
        assert!(
            block_backlinks
                .iter()
                .all(|l| l.target_block.as_deref() == Some("b0b0b"))
        );

        let same_doc = idx.backlinks_for("a.md", Some("a0a0a")).unwrap();
        assert_eq!(same_doc.len(), 1);
        assert_eq!(same_doc[0].source_doc, "a.md");
    }

    #[test]
    fn link_status_reacts_to_target_doc_block_changes() {
        let v = TempVault::new();
        v.write("a.md", "见 [文档](b.md) 与 [块](b.md#^b0b0b)。\n");
        v.write("b.md", "# B ^b0b0b\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert!(
            idx.links_for_source("a.md")
                .unwrap()
                .iter()
                .all(|l| l.status == LinkStatus::Ok)
        );

        // 目标块 ID 被外部删除：块引用悬空，文档链接仍 ok
        v.write("b.md", "# B\n");
        idx.index_file(&v.root.to_string_lossy(), "b.md").unwrap();
        let links = idx.links_for_source("a.md").unwrap();
        assert_eq!(links[0].status, LinkStatus::Ok);
        assert_eq!(links[1].status, LinkStatus::Dangling);
        assert_eq!(links[0].snapshot, "文档", "目标编辑不得刷新历史快照");
        assert_eq!(links[1].snapshot, "块");
        assert_eq!(
            idx.backlinks_for("b.md", Some("b0b0b")).unwrap()[0].status,
            LinkStatus::Dangling
        );

        // 目标文件删除：文档链接也悬空，反链记录仍保留
        let _ = idx.remove_file("b.md");
        let links = idx.links_for_source("a.md").unwrap();
        assert!(links.iter().all(|l| l.status == LinkStatus::Dangling));
        assert_eq!(idx.backlinks_for("b.md", None).unwrap().len(), 2);
    }

    #[test]
    fn backlinks_stay_identical_after_rebuild() {
        let v = TempVault::new();
        v.write(
            "a.md",
            "# A\n\n见 [文档快照](b.md) 与 [块快照](b.md#^b0b0b)。\n",
        );
        v.write("b.md", "# B ^b0b0b\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let before = idx.backlinks_for("b.md", None).unwrap();
        assert_eq!(before.len(), 2);

        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let after = idx.backlinks_for("b.md", None).unwrap();
        assert_eq!(after, before, "重建索引后反链必须一致");
        assert_eq!(after[0].snapshot, "文档快照");
        assert_eq!(after[1].snapshot, "块快照");
    }

    #[test]
    fn external_and_attachment_links_are_ignored_and_bad_link_isolated() {
        let v = TempVault::new();
        v.write(
            "a.md",
            "[外链](https://example.com/x.md)\n\n[图](img.png)\n\n[逃逸](../../x.md)\n\n[有效](b.md)\n",
        );
        v.write("b.md", "# B\n");
        v.write("c.md", "# C\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let links = idx.links_for_source("a.md").unwrap();
        assert_eq!(links.len(), 1, "外部/附件/逃逸链接不落库");
        assert_eq!(links[0].target_doc.as_deref(), Some("b.md"));
        assert_eq!(idx.status().docs, 3, "坏链接不影响其他文件索引");
    }

    #[test]
    fn nfc_link_finds_nfd_target_file() {
        let v = TempVault::new();
        v.write("e\u{0301}.md", "# NFD\n");
        v.write("a.md", "见 [NFC](\u{e9}.md)。\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let links = idx.links_for_source("a.md").unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].status, LinkStatus::Ok, "NFC 链接应命中 NFD 文件");
        assert_eq!(
            links[0].target_doc.as_deref(),
            Some("e\u{0301}.md"),
            "target_doc 使用磁盘原路径"
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_target_link_is_dangling_not_followed() {
        let v = TempVault::new();
        let outside = TempVault::new();
        outside.write("secret.md", "# secret ^z9z9z\n");
        std::os::unix::fs::symlink(outside.root.join("secret.md"), v.root.join("link.md")).unwrap();
        v.write("a.md", "见 [危险](link.md#^z9z9z)。\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let links = idx.links_for_source("a.md").unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].status, LinkStatus::Dangling, "symlink 不得被跟随");
        assert!(!idx.contains("link.md"), "symlink 目标不进入文档索引");
    }

    #[test]
    fn external_rename_leaves_old_link_dangling() {
        let v = TempVault::new();
        v.write("a.md", "见 [块](b.md#^b0b0b)。\n");
        v.write("b.md", "# B ^b0b0b\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(
            idx.links_for_source("a.md").unwrap()[0].status,
            LinkStatus::Ok
        );

        // 外部改名：不猜旧名，旧链接悬空；新路径成为独立文档
        fs::rename(v.root.join("b.md"), v.root.join("c.md")).unwrap();
        let _ = idx.remove_file("b.md");
        idx.index_file(&v.root.to_string_lossy(), "c.md").unwrap();
        let links = idx.links_for_source("a.md").unwrap();
        assert_eq!(links[0].status, LinkStatus::Dangling);
        assert_eq!(links[0].target_doc.as_deref(), Some("b.md"));
        assert!(idx.contains("c.md"));
    }

    #[test]
    fn rebuild_links_are_stable_and_do_not_touch_files() {
        let v = TempVault::new();
        v.write("a.md", "见 [文档](b.md) 与 [块](b.md#^b0b0b)。\n");
        v.write("b.md", "# B ^b0b0b\n");
        let before: Vec<u8> = fs::read(v.root.join("a.md")).unwrap();
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let first = idx.links_for_source("a.md").unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let second = idx.links_for_source("a.md").unwrap();
        assert_eq!(first, second, "两次 rebuild 链接行集一致");
        assert_eq!(fs::read(v.root.join("a.md")).unwrap(), before);
    }

    #[test]
    fn empty_queries_return_empty_and_invalid_block_id_is_rejected() {
        let v = TempVault::new();
        v.write("a.md", "# A\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert!(idx.links_for_source("a.md").unwrap().is_empty());
        assert!(idx.backlinks_for("a.md", None).unwrap().is_empty());
        assert_eq!(
            idx.backlinks_for("a.md", Some("BAD")).unwrap_err().code(),
            "INVALID_PARAMS"
        );
    }

    #[test]
    fn block_at_resolves_cursor_offsets() {
        let v = TempVault::new();
        v.write("a.md", "# A ^a0a0a\n\n段落 ^b0b0b\n\n尾段\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let heading = idx.block_get("a.md", 1, 1).unwrap();
        let para = idx.block_get("a.md", 1, 2).unwrap();
        let tail = idx.block_get("a.md", 1, 3).unwrap();

        assert_eq!(idx.block_at("a.md", 0).unwrap().address, heading.address);
        assert_eq!(
            idx.block_at("a.md", heading.end_utf16).unwrap().address,
            heading.address
        );
        assert_eq!(
            idx.block_at("a.md", para.start_utf16).unwrap().address,
            para.address
        );
        assert_eq!(
            idx.block_at("a.md", para.end_utf16).unwrap().address,
            para.address
        );
        assert_eq!(
            idx.block_at("a.md", tail.start_utf16).unwrap().address,
            tail.address
        );
        let doc_len = "# A ^a0a0a\n\n段落 ^b0b0b\n\n尾段\n".encode_utf16().count();
        assert_eq!(
            idx.block_at("a.md", doc_len).unwrap().address,
            tail.address,
            "文末换行处回退到最后一个块"
        );
        assert_eq!(idx.block_at("a.md", 9999).unwrap_err().code(), "NOT_FOUND");
        assert_eq!(idx.block_at("nope.md", 0).unwrap_err().code(), "NOT_FOUND");
    }

    #[test]
    fn outline_lists_headings_with_levels_and_addresses() {
        let v = TempVault::new();
        v.write(
            "a.md",
            "# 一 ^a0a0a\n\n正文\n\n## 1.1\n\n### 1.1.1\n\n标题 ^h3h3h\n=====\n\n尾段\n",
        );
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let items = idx.outline("a.md").unwrap();
        let texts: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, vec!["一", "1.1", "1.1.1", "标题"]);
        assert_eq!(
            items.iter().map(|i| i.level).collect::<Vec<_>>(),
            vec![1, 2, 3, 1]
        );
        assert_eq!(
            items[0].block_id.as_deref(),
            Some("a0a0a"),
            "effective ID 进大纲"
        );
        assert_eq!(items[3].block_id.as_deref(), Some("h3h3h"));
        assert_eq!(items[0].address, "#1/¶1");
        assert_eq!(items[1].address, "#2/¶1");
        assert_eq!(
            items[3].address, "#4/¶1",
            "Setext 标题的 heading_index 递增"
        );
        // 显示文本不含 ATX 前缀、Setext 下划线与行尾 ID
        for item in &items {
            assert!(!item.text.contains('#'), "{:?}", item.text);
            assert!(!item.text.contains('^'), "{:?}", item.text);
        }
        assert!(idx.outline("nope.md").unwrap().is_empty());
    }

    #[test]
    fn outline_offsets_are_exact_in_30k_doc() {
        let v = TempVault::new();
        let mut src = String::new();
        for i in 0..60 {
            src.push_str(&format!("## 章节 {i}\n\n"));
            for j in 0..10 {
                src.push_str(&format!("段落 {i}-{j}，{}。\n\n", "填充".repeat(30)));
            }
        }
        assert!(src.encode_utf16().count() > 30_000);
        v.write("big.md", &src);
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let items = idx.outline("big.md").unwrap();
        assert_eq!(items.len(), 60);
        let utf16_of = |byte_pos: usize| src[..byte_pos].encode_utf16().count();
        for (i, item) in items.iter().enumerate() {
            let needle = format!("## 章节 {i}");
            let byte_pos = src.find(&needle).expect("标题在源文中");
            assert_eq!(item.start_utf16, utf16_of(byte_pos), "第 {i} 个标题偏移");
            assert_eq!(item.text, format!("章节 {i}"));
            assert_eq!(item.level, 2);
        }
    }

    #[test]
    fn link_candidates_match_docs_and_effective_blocks() {
        let v = TempVault::new();
        v.write(
            "文献.md",
            "# 关键方法 ^b0b0b\n\n这是关键的摘录段落。 ^c0c0c\n",
        );
        v.write("note.md", "# 笔记 ^a0a0a\n\n自己的段落 ^d0d0d\n");
        v.write("other.md", "# 其他\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        let docs = idx.link_candidates("note.md", "文献", 10).unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].kind, LinkKind::Doc);
        assert_eq!(docs[0].doc, "文献.md");
        assert_eq!(docs[0].snapshot, "文献");
        assert_eq!(docs[0].block_id, None);

        let blocks = idx.link_candidates("note.md", "关键", 10).unwrap();
        assert!(
            blocks.iter().any(|c| c.kind == LinkKind::Block
                && c.block_id.as_deref() == Some("b0b0b")
                && c.snapshot.contains("关键方法")),
            "{blocks:?}"
        );
        assert!(
            blocks
                .iter()
                .any(|c| c.block_id.as_deref() == Some("c0c0c"))
        );

        let source_blocks = idx.link_candidates("note.md", "自己的段落", 10).unwrap();
        assert_eq!(source_blocks[0].doc, "note.md", "同文档块候选应保留");
        assert!(
            idx.link_candidates("note.md", "", 10)
                .unwrap()
                .iter()
                .all(|c| c.doc != "note.md" || c.kind == LinkKind::Block)
        );
        assert!(idx.doc_exists("文献.md").unwrap());
        assert!(!idx.doc_exists("missing.md").unwrap());
    }

    #[test]
    fn duplicate_nfc_key_is_ambiguous_not_first_row() {
        let v = TempVault::new();
        let idx = Indexer::open(&v.root).unwrap();
        for (path, nfc) in [("e\u{301}.md", "é.md"), ("é.md", "é.md")] {
            idx.conn
                .execute(
                    "INSERT INTO documents
                     (path, path_nfc, title, size, mtime_ms, hash, indexed_at_ms, parse_status, parse_error)
                     VALUES (?1, ?2, ?3, 1, 0, 'h', 0, 'ok', NULL)",
                    params![path, nfc, path],
                )
                .unwrap();
        }
        assert!(
            doc_path_by_nfc(&idx.conn, "é.md").unwrap().is_none(),
            "重复 NFC 键不得静默选择第一行"
        );
        assert!(idx.doc_path_unique("e\u{301}.md").unwrap().is_none());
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

        let _ = idx.remove_file("b.md");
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
        OutlineItem::export_all_to(&dir).unwrap();
        crate::resolver::AssetRef::export_all_to(&dir).unwrap();
        LinkRecord::export_all_to(&dir).unwrap();
        LinkCandidate::export_all_to(&dir).unwrap();
        crate::resolver::LinkKind::export_all_to(&dir).unwrap();
        crate::resolver::LinkStatus::export_all_to(&dir).unwrap();
        crate::search::SearchHit::export_all_to(&dir).unwrap();
        crate::search::SearchRange::export_all_to(&dir).unwrap();
        crate::rename::RenameResult::export_all_to(&dir).unwrap();
        crate::rename::RewriteResult::export_all_to(&dir).unwrap();
        ViewListItem::export_all_to(&dir).unwrap();
    }

    #[test]
    #[ignore]
    fn outline_30k_perf_budget() {
        let v = TempVault::new();
        let mut src = String::new();
        for i in 0..60 {
            src.push_str(&format!("## 章节 {i}\n\n"));
            for _ in 0..10 {
                src.push_str(&format!("段落，{}。\n\n", "填充".repeat(30)));
            }
        }
        assert!(src.encode_utf16().count() > 30_000);
        v.write("big.md", &src);
        let mut idx = Indexer::open(&v.root).unwrap();
        let started = std::time::Instant::now();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        eprintln!("30k rebuild: {:?}", started.elapsed());

        let started = std::time::Instant::now();
        for _ in 0..20 {
            let items = idx.outline("big.md").unwrap();
            assert_eq!(items.len(), 60);
        }
        let avg = started.elapsed() / 20;
        eprintln!("outline 30k avg: {avg:?}");
        assert!(
            avg < std::time::Duration::from_millis(50),
            "超出 50ms 查询预算: {avg:?}"
        );
    }

    #[test]
    #[ignore = "20k/500MB 规模测试运行数分钟；在夜间/发布门显式运行"]
    fn scale_20k_docs_500mb_budget() {
        // spec §4.1 规模硬门槛：vault 2 万篇 / 500MB。手动档：
        // cargo test -p iris-core --lib scale_20k -- --ignored --nocapture
        let v = TempVault::new();
        let paragraph = "中文段落 with emoji 😀 and **bold**，用于填充体积。\n\n";
        let repeats = (25 * 1024_usize).div_ceil(paragraph.len());
        let per_doc = paragraph.repeat(repeats); // ≈25KB/篇 → 全库 ≈500MB
        let t = std::time::Instant::now();
        for d in 0..100 {
            let dir = v.root.join(format!("d{:03}", d));
            std::fs::create_dir_all(&dir).unwrap();
            for i in 0..200 {
                // 每条带 8 个属性，覆盖 20k 属性读取/索引体积。
                let frontmatter = format!(
                    "---\ntype: source\ntitle: 文献 {d}-{i}\nauthors: [A, B]\nyear: 2020\nrating: 4\nstatus: 待读\ntags: [t1, t2]\n---\n"
                );
                let body = format!(
                    "{frontmatter}# 标题 {d}-{i}\n\n{}  ^{:05}\n",
                    per_doc,
                    d * 200 + i
                );
                std::fs::write(dir.join(format!("n{i:03}.md")), body).unwrap();
            }
        }
        eprintln!("gen_20k: {:?}", t.elapsed());

        let t = std::time::Instant::now();
        let info = crate::vault::scan_vault(&v.root).unwrap();
        eprintln!("scan_20k: {:?} ({} docs)", t.elapsed(), info.docs.len());
        assert_eq!(info.docs.len(), 20_000);

        let mut idx = Indexer::open(&v.root).unwrap();
        let t = std::time::Instant::now();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        eprintln!("index_20k: {:?}", t.elapsed());

        // 查询在规模下保持微秒/毫秒级。
        let t = std::time::Instant::now();
        for _ in 0..20 {
            assert!(!idx.outline("d000/n000.md").unwrap().is_empty());
        }
        let outline_avg = t.elapsed() / 20;
        let t = std::time::Instant::now();
        for _ in 0..20 {
            idx.links_for_source("d000/n000.md").unwrap();
        }
        let links_avg = t.elapsed() / 20;
        eprintln!("outline_20k avg: {outline_avg:?}; links_for_source_20k avg: {links_avg:?}");
        assert!(outline_avg < std::time::Duration::from_millis(50));
        assert!(links_avg < std::time::Duration::from_millis(50));

        let mut search_times = Vec::new();
        for _ in 0..20 {
            let started = std::time::Instant::now();
            let hits = idx.search("中文段落", 50).unwrap();
            assert!(!hits.is_empty());
            search_times.push(started.elapsed());
        }
        let t = std::time::Instant::now();
        for _ in 0..20 {
            let props = idx.doc_properties("d000/n000.md").unwrap();
            assert!(!props.rows.is_empty());
        }
        let props_avg = t.elapsed() / 20;
        eprintln!("properties_20k avg: {props_avg:?}");
        assert!(
            props_avg < std::time::Duration::from_millis(250),
            "20k 属性读取超防退化上界：{props_avg:?}"
        );

        search_times.sort();
        let search_p50 = search_times[(search_times.len() - 1) * 50 / 100];
        let search_p95 = search_times[(search_times.len() - 1) * 95 / 100];
        let mut mixed_times = Vec::new();
        for _ in 0..20 {
            let started = std::time::Instant::now();
            let hits = idx.search("中文段落 with", 50).unwrap();
            assert!(!hits.is_empty());
            mixed_times.push(started.elapsed());
        }
        mixed_times.sort();
        let mixed_p50 = mixed_times[(mixed_times.len() - 1) * 50 / 100];
        let mixed_p95 = mixed_times[(mixed_times.len() - 1) * 95 / 100];
        let short_started = std::time::Instant::now();
        assert!(!idx.search("中文", 50).unwrap().is_empty());
        eprintln!(
            "search_20k p50_long={search_p50:?} p95_long={search_p95:?}; \
             p50_mixed={mixed_p50:?} p95_mixed={mixed_p95:?}; short={:?}",
            short_started.elapsed()
        );
        assert!(
            search_p95 < std::time::Duration::from_millis(50),
            "20k FTS P95 超预算：{search_p95:?}"
        );
        assert!(
            mixed_p95 < std::time::Duration::from_millis(50),
            "20k 多段查询 P95 超预算：{mixed_p95:?}"
        );

        // 索引体积 < 文本 ×3。文本体积不含 `.iris` 派生数据。
        let mut text_bytes: u64 = 0;
        for e in walkdir::WalkDir::new(&v.root).into_iter().flatten() {
            if e.path().starts_with(v.root.join(".iris")) {
                continue;
            }
            if e.file_type().is_file() {
                text_bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
        assert!(
            text_bytes > 450 * 1024 * 1024 && text_bytes < 550 * 1024 * 1024,
            "20k 测试应生成约 500MB 文本，实际 {text_bytes}B"
        );
        let mut index_bytes: u64 = 0;
        for e in walkdir::WalkDir::new(v.root.join(".iris"))
            .into_iter()
            .flatten()
        {
            if e.file_type().is_file() {
                index_bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
        eprintln!(
            "index_size_20k: text={text_bytes}B index={index_bytes}B ratio={:.2}",
            index_bytes as f64 / text_bytes.max(1) as f64
        );
        assert!(
            index_bytes < text_bytes.saturating_mul(3),
            "索引体积超出文本 ×3：text={text_bytes}B index={index_bytes}B"
        );
    }

    /// 收窄查询的缓存一致性（v0.11.8）。
    ///
    /// `effective` 非空（高选择性字符串约束）时此前**从不缓存**（`use_cache = effective.is_empty()`），
    /// v0.11.8 起进缓存。本测试锁两件事：① 收窄结果正确；② 文档变更后缓存不返回陈旧行。
    ///
    /// 选择性判据是 `key_count * 2 < total_docs`，而 `key_count` 按**键**计数（`properties
    /// WHERE key = ?1`）而非按值——所以只有「部分文档才有的键」才收窄有效。`marker` 只在
    /// 4/20 篇上出现（4*2 < 20），`type` 在全部 20 篇上出现（40 < 20 为假，被放弃）。
    #[test]
    fn narrowed_view_rows_cache_is_coherent() {
        let v = TempVault::new();
        for i in 0..20 {
            let marker = if i < 4 { "\nmarker: yes" } else { "" };
            v.write(
                &format!("doc{i:02}.md"),
                &format!("---\ntype: source\ntitle: 文献 {i}{marker}\n---\n正文。\n"),
            );
        }
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        let narrowing = view::RowNarrowing {
            constraints: vec![
                ("type".to_string(), vec!["source".to_string()]),
                ("marker".to_string(), vec!["yes".to_string()]),
            ],
            needs_backlinks: false,
            needs_dates: false,
            all_columns: false,
        };

        let first = idx.view_rows_for(&narrowing).unwrap();
        let first_paths: Vec<String> = first.iter().map(|r| r.path.clone()).collect();
        assert_eq!(
            first_paths.len(),
            4,
            "marker=yes 应只有 4 篇：{first_paths:?}"
        );

        // 第二次：命中缓存（键含 effective），结果必须逐字一致。
        let second = idx.view_rows_for(&narrowing).unwrap();
        let second_paths: Vec<String> = second.iter().map(|r| r.path.clone()).collect();
        assert_eq!(first_paths, second_paths, "缓存命中必须返回同一行集");

        // 改掉一篇的 marker：generation 自增 → 缓存失效 → 行集变化（不是陈旧行）。
        v.write(
            "doc00.md",
            "---\ntype: source\ntitle: 文献 0\n---\n正文。\n",
        );
        idx.index_file(&v.root.to_string_lossy(), "doc00.md")
            .unwrap();
        let third = idx.view_rows_for(&narrowing).unwrap();
        let third_paths: Vec<String> = third.iter().map(|r| r.path.clone()).collect();
        assert_eq!(
            third_paths.len(),
            3,
            "去掉 marker 后应剩 3 篇：{third_paths:?}"
        );
        assert!(!third_paths.contains(&"doc00.md".to_string()));

        // 反向：给一篇加上 marker，缓存同样必须失效。
        v.write(
            "doc10.md",
            "---\ntype: source\ntitle: 文献 10\nmarker: yes\n---\n正文。\n",
        );
        idx.index_file(&v.root.to_string_lossy(), "doc10.md")
            .unwrap();
        let fourth = idx.view_rows_for(&narrowing).unwrap();
        let fourth_paths: Vec<String> = fourth.iter().map(|r| r.path.clone()).collect();
        assert_eq!(
            fourth_paths.len(),
            4,
            "加 marker 后应回到 4 篇：{fourth_paths:?}"
        );
        assert!(fourth_paths.contains(&"doc10.md".to_string()));

        // 另一组收窄条件不得命中上一组的缓存。
        let other = view::RowNarrowing {
            constraints: vec![("marker".to_string(), vec!["no".to_string()])],
            needs_backlinks: false,
            needs_dates: false,
            all_columns: false,
        };
        let fifth = idx.view_rows_for(&other).unwrap();
        assert!(
            fifth.is_empty(),
            "不同 effective 不得命中缓存：{:?}",
            fifth.iter().map(|r| &r.path).collect::<Vec<_>>()
        );
    }

    /// 批大小不影响结果（v0.11.10）。
    ///
    /// v0.11.10 把 `rebuild` 改成「rayon 并行 parse + 分批事务」，并把两件事推迟到批末：
    /// `refresh_candidate`（hazard ①，全局 `COUNT(*) WHERE id_candidate`——同事务内后一个
    /// 文档的插入能翻转前一个文档**已刷新**的 ID）与 `resolve_link_ids`（hazard ②，
    /// `insert_links` 按当前 DB 内容解析 target，批内后插入的目标此刻判为悬空）。
    ///
    /// 批大小 1（每文档一个事务，等价于旧的逐文件路径）与 200 必须产出**逐行相同**的索引。
    /// 语料刻意覆盖：块 ID 候选**跨文档重复**（触发 refresh_candidate 的两种分支）、
    /// 跨文档链接与块引用（触发 target 解析时序）、frontmatter note_ref/note_refs、
    /// 表格 / 公式 / 围栏（非段落块）。
    #[test]
    fn batch_size_does_not_change_result() {
        let v = batch_corpus();
        let info = crate::vault::scan_vault(&v.root).unwrap();

        let dump_for = |batch_files: usize| {
            let mut idx = Indexer::open(&v.root).unwrap();
            {
                let tx = idx.conn.transaction().unwrap();
                tx.execute_batch(
                    "INSERT INTO search_fts(search_fts) VALUES('delete-all');
                     DELETE FROM links; DELETE FROM note_ref_links;
                     DELETE FROM documents; DELETE FROM blocks;",
                )
                .unwrap();
                tx.commit().unwrap();
            }
            idx.write_batches(&v.root, &info.docs, batch_files, &mut |_, _| {})
                .unwrap();
            idx.resolve_all_links().unwrap();
            dump_all(&idx)
        };

        let one = dump_for(1);
        let many = dump_for(BATCH_FILES);
        for ((ta, ra), (tb, rb)) in one.iter().zip(many.iter()) {
            assert_eq!(ta, tb, "表名序列不一致");
            assert_eq!(
                ra.len(),
                rb.len(),
                "表 {ta} 行数不一致：批 1 = {} vs 批 {BATCH_FILES} = {}",
                ra.len(),
                rb.len()
            );
            for (i, (xa, xb)) in ra.iter().zip(rb.iter()).enumerate() {
                assert_eq!(xa, xb, "表 {ta} 第 {i} 行不一致（批大小改变了结果）");
            }
        }
    }

    /// 重建后 WAL 必须被截断（v0.11.10）。
    ///
    /// SQLite 的 WAL 文件只增不减：自动检查点把页搬回主库但不截断文件。`rebuild` 改成
    /// 200 文件/事务后，单事务写入的页数远高于逐文件事务，WAL 会停在历史高水位——实测
    /// 20k/500MB 约 89MB（主库 1.382GB vs 量到的 `.iris/` 合计 1.472GB）。`.iris/` 体积
    /// 预算按「< 文本 ×3」量，量到的却是主库 + WAL，且进程在检查点前被杀时 WAL 原样留盘。
    ///
    /// 语料取「刚好跨两个批次（200 + 余数）且单批写入量够大」的形状，使 WAL 高水位可观测；
    /// 断言重建结束（连接仍打开）时 WAL 已归零。去掉 `checkpoint_truncate` 本条必红。
    #[test]
    fn rebuild_truncates_wal() {
        let v = TempVault::new();
        // 单篇 ~24KB：200 篇一批 ≈ 5MB 文本 → 单事务写入的页数足够撑出可观测的 WAL。
        let paragraph = "中文段落 with emoji 😀 and **bold**，用于填充体积。\n\n";
        let body = paragraph.repeat(360);
        for i in 0..240 {
            v.write(
                &format!("doc{i:03}.md"),
                &format!("---\ntype: source\ntitle: 文献 {i}\n---\n# 标题 {i}\n\n{body}"),
            );
        }
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        let wal = v.root.join(".iris").join("index.sqlite3-wal");
        let wal_len = fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
        assert_eq!(
            wal_len, 0,
            "重建后 WAL 应被 TRUNCATE 归零，实际 {wal_len}B（`.iris/` 体积预算量的是主库 + WAL）"
        );

        // 主库本身必须仍然完整可用（截断 WAL 不得丢已落库的数据）。
        let status = idx.status();
        assert_eq!(status.docs, 240);
        assert!(status.blocks > 240);
    }

    /// 重建后的两条不变量（v0.11.10）——与实现无关的直接断言。
    ///
    /// ① 块 ID 生效规则：全库恰出现一次的候选 → `block_id = id_candidate`；出现 ≥2 次
    ///    → `block_id` 为 NULL。批量若把 `refresh_candidate` 放错时机，这条会破。
    /// ② 链接状态：target 指向库内已存在文档的链接必须是 `ok`，不能因「批内后插入」而
    ///    停在 `dangling`。批量若漏掉批末校正，这条会破。
    #[test]
    fn rebuild_satisfies_block_id_and_link_invariants() {
        let v = batch_corpus();
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();

        // ① 块 ID 生效规则
        let mut stmt = idx
            .conn
            .prepare(
                "SELECT id_candidate, COUNT(*) AS n,
                        SUM(CASE WHEN block_id IS NOT NULL THEN 1 ELSE 0 END) AS effective
                 FROM blocks WHERE id_candidate IS NOT NULL
                 GROUP BY id_candidate ORDER BY id_candidate",
            )
            .unwrap();
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(!rows.is_empty(), "语料应含块 ID 候选");
        let mut saw_unique = false;
        let mut saw_dup = false;
        for (cand, n, effective) in &rows {
            if *n == 1 {
                assert_eq!(*effective, 1, "唯一候选 {cand} 应生效（block_id 非空）");
                saw_unique = true;
            } else {
                assert_eq!(*effective, 0, "重复候选 {cand}（{n} 处）必须全部不生效");
                saw_dup = true;
            }
        }
        assert!(
            saw_unique && saw_dup,
            "语料应同时覆盖唯一与重复候选；实际：{:?}",
            rows
        );

        // ② 指向库内已存在文档的链接必须是 ok
        let bad: i64 = idx
            .conn
            .query_row(
                "SELECT COUNT(*) FROM links l
                 WHERE l.target_doc_nfc IS NOT NULL
                   AND EXISTS(SELECT 1 FROM documents d WHERE d.path_nfc = l.target_doc_nfc)
                   AND l.status != 'ok'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bad, 0, "指向库内已存在文档的链接必须为 ok（批末校正遗漏）");

        // 反向：指向不存在目标的链接必须是 dangling
        let wrong_ok: i64 = idx
            .conn
            .query_row(
                "SELECT COUNT(*) FROM links l
                 WHERE l.target_doc_nfc IS NOT NULL
                   AND NOT EXISTS(SELECT 1 FROM documents d WHERE d.path_nfc = l.target_doc_nfc)
                   AND l.status = 'ok'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(wrong_ok, 0, "指向不存在目标的链接必须为 dangling");
    }

    /// 跨批链接校正（v0.11.10）：`rebuild` 末尾的 `resolve_all_links()` 是否必要？
    ///
    /// `index_parsed_batch` 在批末跑 `resolve_link_ids`（覆盖批内的 hazard ②）。跨批的
    /// 情况由**后一批**的 `link_ids_for_target_doc` 兜住——它会收集「指向本批文档」的
    /// 链接，包括前一批写下的那些。若这条成立，`rebuild` 末尾 O(全库链接) 的
    /// `resolve_all_links()` 就是冗余的（20k/20 万条 ≈ 5.6s）。
    ///
    /// 本测试用**批大小 3**（12 篇跨 4 批）跑两条路径：不带末尾全量校正 vs 带。
    /// 两者都必须满足「指向库内已存在文档的链接为 ok」。
    #[test]
    fn cross_batch_links_resolve_without_full_pass() {
        let v = batch_corpus();
        let info = crate::vault::scan_vault(&v.root).unwrap();

        for with_full_pass in [false, true] {
            let mut idx = Indexer::open(&v.root).unwrap();
            {
                let tx = idx.conn.transaction().unwrap();
                tx.execute_batch(
                    "INSERT INTO search_fts(search_fts) VALUES('delete-all');
                     DELETE FROM links; DELETE FROM note_ref_links;
                     DELETE FROM documents; DELETE FROM blocks;",
                )
                .unwrap();
                tx.commit().unwrap();
            }
            idx.write_batches(&v.root, &info.docs, 3, &mut |_, _| {})
                .unwrap();
            if with_full_pass {
                idx.resolve_all_links().unwrap();
            }
            let bad: i64 = idx
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM links l
                     WHERE l.target_doc_nfc IS NOT NULL
                       AND EXISTS(SELECT 1 FROM documents d WHERE d.path_nfc = l.target_doc_nfc)
                       AND l.status != 'ok'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(
                bad, 0,
                "批大小 3（跨 4 批）下指向库内文档的链接必须为 ok；with_full_pass={with_full_pass}"
            );
        }
    }

    /// 对拍语料：块 ID 候选跨文档重复 + 跨文档链接/块引用 + note_ref + 非段落块。
    fn batch_corpus() -> TempVault {
        let v = TempVault::new();
        v.write(
            "iris.yaml",
            "dialect: 1\ntypes:\n  source:\n    properties:\n      title: { type: text }\n      status: { type: select, options: [待读, 在读, 已读] }\n      related: { type: note_ref }\n      refs: { type: note_refs }\n",
        );
        for i in 0..12 {
            let dup = if i % 3 == 0 {
                " ^dup01"
            } else if i % 3 == 1 {
                " ^dup02"
            } else {
                ""
            };
            // 块 ID 必须恰 5 位小写字母数字（parser.rs::valid_id_token）。
            let unique = format!(" ^u{i:04}");
            // **环形**链接：doc i → doc (i+1)%12。前向链接让「目标在更晚的批次」成为
            // 常态，hazard ② 才会真的触发——若全部后向（目标先入库），任何批末校正被删
            // 都测不出来（首版语料就是这个坑，变异测试没红才发现）。
            let next = (i + 1) % 12;
            let link = format!(
                "见 [下一篇](doc{next:02}.md) 与块 [下块](doc{next:02}.md#^u{next:04})。\n\n"
            );
            // note_ref 同样前向：related → 下一篇，refs → 下一篇与下下一篇。
            let n1 = (i + 1) % 12;
            let n2 = (i + 2) % 12;
            let related =
                format!("related: doc{n1:02}.md\nrefs: [\"doc{n1:02}.md\", \"doc{n2:02}.md\"]\n");
            // 唯一 ID 与重复候选都放在**段落**行尾——标题行尾的 `^id` 不产生候选
            // （实测：只有段落 / 列表项等文本块接受行尾 ID）。
            v.write(
                &format!("doc{i:02}.md"),
                &format!(
                    "---\ntype: source\ntitle: 文献 {i}\nstatus: {}\n{related}---\n\n# 标题 {i}\n\n正文段落 {i}。{unique}\n\n第二段 {i}。{dup}\n\n{link}| 列 | 值 |\n|---|---|\n| a | $O(n^2)$ |\n\n```rust\nlet x = 1;\n```\n\n行内公式 $\\sqrt{{d}}$。\n",
                    ["待读", "在读", "已读"][i % 3]
                ),
            );
        }
        v
    }

    /// 逐表 dump（按主键/自然序排序），供对拍。
    fn dump_all(idx: &Indexer) -> Vec<(String, Vec<String>)> {
        let queries = [
            (
                "documents",
                "SELECT path, path_nfc, title, size, mtime_ms, created_ms, has_frontmatter, hash, parse_status, COALESCE(parse_error,'') FROM documents ORDER BY path",
            ),
            (
                "blocks",
                "SELECT doc_id, heading_index, ordinal, kind, COALESCE(level,-1), start_byte, end_byte, start_utf16, end_utf16, text, COALESCE(block_id,''), COALESCE(id_candidate,'') FROM blocks ORDER BY doc_id, heading_index, ordinal",
            ),
            (
                "links",
                "SELECT source_doc, source_block, COALESCE(target_doc,''), COALESCE(target_doc_nfc,''), COALESCE(target_block,''), kind, raw, snapshot, status FROM links ORDER BY source_doc, source_block, raw",
            ),
            (
                "properties",
                "SELECT doc_id, key, type, value_json, ordinal, unsupported FROM properties ORDER BY doc_id, ordinal, key",
            ),
            (
                "note_ref_links",
                "SELECT doc_id, ordinal, item, key, target_nfc, display FROM note_ref_links ORDER BY doc_id, ordinal, item",
            ),
            (
                "search_fts",
                "SELECT b.doc_id, b.heading_index, b.ordinal, search_fts.text FROM search_fts JOIN blocks b ON b.id = search_fts.rowid ORDER BY b.doc_id, b.heading_index, b.ordinal",
            ),
        ];
        queries
            .iter()
            .map(|(name, sql)| {
                let mut stmt = idx.conn.prepare(sql).unwrap();
                let n = stmt.column_count();
                let rows = stmt
                    .query_map([], |r| {
                        (0..n)
                            .map(|i| r.get::<_, rusqlite::types::Value>(i))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .unwrap()
                    .map(|row| {
                        row.unwrap()
                            .into_iter()
                            .map(|v| match v {
                                rusqlite::types::Value::Null => "NULL".to_string(),
                                rusqlite::types::Value::Integer(i) => i.to_string(),
                                rusqlite::types::Value::Real(f) => f.to_string(),
                                rusqlite::types::Value::Text(s) => s,
                                rusqlite::types::Value::Blob(b) => format!("<blob {}>", b.len()),
                            })
                            .collect::<Vec<_>>()
                            .join("|")
                    })
                    .collect::<Vec<_>>();
                (name.to_string(), rows)
            })
            .collect()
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

    const NOTE_REF_REGISTRY: &str = "dialect: 1\ntypes:\n  source:\n    properties:\n      title: text\n      related: note_ref\n      refs: note_refs\n";

    /// 已有 v7 库（无 note_ref_links 表）必须按版本不符清空重建，而不是读取失败。
    #[test]
    fn old_schema_db_rebuilds_with_note_ref_table() {
        let v = TempVault::new();
        v.write("iris.yaml", NOTE_REF_REGISTRY);
        v.write("target.md", "# 目标\n");
        v.write(
            "holder.md",
            "---\ntype: source\nrelated: target.md\n---\n\n# 持有者\n",
        );
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(idx.note_ref_sources("target.md").unwrap().len(), 1);
        drop(idx);

        // 退化成 v7 形态：删掉派生表并把 schema_version 写回 7
        {
            let conn = Connection::open(v.root.join(".iris").join("index.sqlite3")).unwrap();
            conn.execute_batch("DROP TABLE note_ref_links;").unwrap();
            conn.execute(
                "UPDATE meta SET value = '7' WHERE key = 'schema_version'",
                [],
            )
            .unwrap();
        }

        let mut idx2 = Indexer::open(&v.root).unwrap();
        assert_eq!(idx2.status().docs, 0, "版本不符应清空重建而非读取失败");
        idx2.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(
            idx2.note_ref_sources("target.md").unwrap(),
            vec![(
                "holder.md".to_string(),
                "related = \"target.md\"".to_string()
            )]
        );
    }

    /// 派生表随 frontmatter 编辑增删，不留旧目标的僵尸行。
    #[test]
    fn note_ref_rows_follow_frontmatter_edits() {
        let v = TempVault::new();
        v.write("iris.yaml", NOTE_REF_REGISTRY);
        v.write("a.md", "# A\n");
        v.write("b.md", "# B\n");
        v.write(
            "holder.md",
            "---\ntype: source\nrelated: a.md\nrefs: [\"a.md\", \"b.md\"]\n---\n\n# 持有者\n",
        );
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        assert_eq!(
            idx.note_ref_sources("a.md").unwrap().len(),
            2,
            "标量 + 列表"
        );
        assert_eq!(idx.note_ref_sources("b.md").unwrap().len(), 1);

        v.write(
            "holder.md",
            "---\ntype: source\nrefs: [\"b.md\"]\n---\n\n# 持有者\n",
        );
        idx.index_file(&v.root.to_string_lossy(), "holder.md")
            .unwrap();
        assert!(
            idx.note_ref_sources("a.md").unwrap().is_empty(),
            "旧目标必须从派生表消失"
        );
        assert_eq!(idx.note_ref_sources("b.md").unwrap().len(), 1);

        // 删除来源文档同样清空
        let _ = idx.remove_file("holder.md");
        assert!(idx.note_ref_sources("b.md").unwrap().is_empty());
    }

    /// B3 对拍用**逻辑 dump**：把自增 `doc_id` / `source_block` 行号归一成 path 与
    /// block 地址。增量 reconcile 沿用旧 doc id（删除 docs 后不回填），而 fresh rebuild
    /// 会重新编号——两者逻辑内容相同、行号不同；不能直接用 `dump_all` 比。
    fn dump_logical(idx: &Indexer) -> Vec<(String, Vec<String>)> {
        let queries = [
            (
                "documents",
                "SELECT path, path_nfc, title, size, mtime_ms, created_ms, has_frontmatter, hash, parse_status, COALESCE(parse_error,'') FROM documents ORDER BY path",
            ),
            (
                "blocks",
                "SELECT d.path, b.heading_index, b.ordinal, b.kind, COALESCE(b.level,-1), b.start_byte, b.end_byte, b.start_utf16, b.end_utf16, b.text, COALESCE(b.block_id,''), COALESCE(b.id_candidate,'') FROM blocks b JOIN documents d ON d.id = b.doc_id ORDER BY d.path, b.heading_index, b.ordinal",
            ),
            (
                "links",
                "SELECT l.source_doc, COALESCE(b.heading_index,-1), COALESCE(b.ordinal,-1), COALESCE(l.target_doc,''), COALESCE(l.target_doc_nfc,''), COALESCE(l.target_block,''), l.kind, l.raw, l.snapshot, l.status FROM links l LEFT JOIN blocks b ON b.id = l.source_block ORDER BY l.source_doc, COALESCE(b.heading_index,-1), COALESCE(b.ordinal,-1), l.raw",
            ),
            (
                "properties",
                "SELECT d.path, p.key, p.type, p.value_json, p.ordinal, p.unsupported FROM properties p JOIN documents d ON d.id = p.doc_id ORDER BY d.path, p.ordinal, p.key",
            ),
            (
                "note_ref_links",
                "SELECT d.path, n.ordinal, n.item, n.key, n.target_nfc, n.display FROM note_ref_links n JOIN documents d ON d.id = n.doc_id ORDER BY d.path, n.ordinal, n.item",
            ),
            (
                "search_fts",
                "SELECT d.path, b.heading_index, b.ordinal, search_fts.text FROM search_fts JOIN blocks b ON b.id = search_fts.rowid JOIN documents d ON d.id = b.doc_id ORDER BY d.path, b.heading_index, b.ordinal",
            ),
        ];
        queries
            .iter()
            .map(|(name, sql)| {
                let mut stmt = idx.conn.prepare(sql).unwrap();
                let n = stmt.column_count();
                let rows = stmt
                    .query_map([], |r| {
                        (0..n)
                            .map(|i| r.get::<_, rusqlite::types::Value>(i))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .unwrap()
                    .map(|row| {
                        row.unwrap()
                            .into_iter()
                            .map(|v| match v {
                                rusqlite::types::Value::Null => "NULL".to_string(),
                                rusqlite::types::Value::Integer(i) => i.to_string(),
                                rusqlite::types::Value::Real(f) => f.to_string(),
                                rusqlite::types::Value::Text(s) => s,
                                rusqlite::types::Value::Blob(b) => format!("<blob {}>", b.len()),
                            })
                            .collect::<Vec<_>>()
                            .join("|")
                    })
                    .collect::<Vec<_>>();
                (name.to_string(), rows)
            })
            .collect()
    }

    // ── v0.12.10 / B3：reconcile 批路径、去全量链接 pass、incremental ≡ rebuild ──

    /// 空库首开：changed 集合走 `write_batches`（`index_file_calls == 0`），
    /// 表内容与 fresh `rebuild` 逐行一致。
    #[test]
    fn reconcile_empty_index_matches_rebuild() {
        use std::sync::atomic::Ordering;
        let v = batch_corpus();
        let info = crate::vault::scan_vault(&v.root).unwrap();
        let mut by_reconcile = Indexer::open(&v.root).unwrap();
        let st = by_reconcile
            .reconcile(&v.root, &info.docs, &mut |_, _| {})
            .unwrap();
        assert_eq!(st.docs, info.docs.len());
        assert_eq!(st.done, info.docs.len());
        assert_eq!(st.state, "ready");
        assert_eq!(
            by_reconcile.index_file_calls.load(Ordering::Relaxed),
            0,
            "空库首开必须走批路径（index_file 逐篇 = 旧串行路径）"
        );
        let reconciled = dump_logical(&by_reconcile);
        drop(by_reconcile);

        fs::remove_dir_all(v.root.join(".iris")).unwrap();
        let mut by_rebuild = Indexer::open(&v.root).unwrap();
        by_rebuild.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let rebuilt = dump_logical(&by_rebuild);
        assert_eq!(
            reconciled, rebuilt,
            "空库 reconcile 与 rebuild 必须逐行一致"
        );
    }

    /// 空库首开跨多个 BATCH_FILES 批次；进度事件单调且最终为 (total,total)；
    /// 结果仍与 rebuild 逐行一致（批末 hazard ①/② 在 reconcile 路径同样成立）。
    #[test]
    fn reconcile_empty_index_matches_rebuild_across_batches() {
        use std::sync::atomic::Ordering;
        let v = TempVault::new();
        let n = BATCH_FILES + 10;
        for i in 0..n {
            let next = (i + 1) % n;
            v.write(
                &format!("d{i:03}.md"),
                &format!(
                    "# D{i}\n\n见 [下一篇](d{next:03}.md) 与块 [下块](d{next:03}.md#^w{next:04})。 ^w{i:04}\n"
                ),
            );
        }
        let info = crate::vault::scan_vault(&v.root).unwrap();
        let mut by_reconcile = Indexer::open(&v.root).unwrap();
        let mut progress = Vec::new();
        let st = by_reconcile
            .reconcile(&v.root, &info.docs, &mut |done, total| {
                progress.push((done, total))
            })
            .unwrap();
        assert_eq!(st.docs, n);
        assert_eq!(st.done, n);
        assert!(!progress.is_empty(), "应发出进度事件");
        assert!(
            progress.windows(2).all(|w| w[0].0 <= w[1].0),
            "进度必须单调：{progress:?}"
        );
        assert_eq!(*progress.last().unwrap(), (n, n));
        assert_eq!(
            by_reconcile.index_file_calls.load(Ordering::Relaxed),
            0,
            "跨批 reconcile 也必须走批路径"
        );
        let reconciled = dump_logical(&by_reconcile);
        drop(by_reconcile);

        fs::remove_dir_all(v.root.join(".iris")).unwrap();
        let mut by_rebuild = Indexer::open(&v.root).unwrap();
        by_rebuild.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let rebuilt = dump_logical(&by_rebuild);
        assert_eq!(reconciled, rebuilt, "跨批空库 reconcile 应与 rebuild 一致");
    }

    /// 增量对账 ≡ rebuild：外部修改/新增/删除 + 重复块 ID 生效方翻转 + note_ref +
    /// 跨文档链接。特别锁定 `old_ids` 的块链接收集：移除 doc03/06/09 的 `^dup01` 后
    /// doc00 的 `^dup01` 才唯一生效，linker.md 指向它的块引用必须从 dangling 变 ok。
    #[test]
    fn reconcile_incremental_matches_rebuild() {
        use std::sync::atomic::Ordering;
        let v = batch_corpus();
        v.write("linker.md", "见 [重复块](doc00.md#^dup01)。\n");
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.rebuild(&v.root, &mut |_, _| {}).unwrap();
        // 初始：dup01 出现 4 次（doc00/03/06/09），非 effective → 链接 dangling。
        assert_eq!(
            idx.links_for_source("linker.md").unwrap()[0].status,
            crate::resolver::LinkStatus::Dangling,
            "初始 dup01 重复 4 次，块引用应为 dangling"
        );
        drop(idx);

        for i in [3usize, 6, 9] {
            let p = v.root.join(format!("doc{i:02}.md"));
            let text = fs::read_to_string(&p).unwrap();
            assert!(text.contains(" ^dup01"), "fixture 缺 dup01");
            v.write(&format!("doc{i:02}.md"), &text.replace(" ^dup01", ""));
        }
        // doc02 的唯一块 ID 改掉 → doc01 指向 doc02#^u0002 的块引用应转 dangling。
        let p2 = v.root.join("doc02.md");
        v.write(
            "doc02.md",
            &fs::read_to_string(&p2)
                .unwrap()
                .replace(" ^u0002", " ^u9999"),
        );
        // doc01 追加新链接（含 doc05 块引用）。
        let p1 = v.root.join("doc01.md");
        v.write(
            "doc01.md",
            &format!(
                "{}\n新增 [x](doc05.md) 与块 [y](doc05.md#^u0005)。\n",
                fs::read_to_string(&p1).unwrap()
            ),
        );
        // doc04 的 note_ref 改指向 doc00。
        let p4 = v.root.join("doc04.md");
        v.write(
            "doc04.md",
            &fs::read_to_string(&p4)
                .unwrap()
                .replace("related: doc05.md", "related: doc00.md"),
        );
        // 删除 doc11；新增 new.md。
        fs::remove_file(v.root.join("doc11.md")).unwrap();
        v.write(
            "new.md",
            "---\ntype: source\ntitle: 新\n---\n\n# 新\n\n回指 [doc00](doc00.md) 与 [linker](linker.md)。\n",
        );

        let info2 = crate::vault::scan_vault(&v.root).unwrap();
        let mut inc = Indexer::open(&v.root).unwrap();
        let st = inc.reconcile(&v.root, &info2.docs, &mut |_, _| {}).unwrap();
        assert_eq!(st.docs, info2.docs.len());
        assert_eq!(st.done, info2.docs.len());
        assert_eq!(
            inc.index_file_calls.load(Ordering::Relaxed),
            0,
            "有变更的 reconcile 也必须走批路径"
        );
        assert_eq!(
            inc.full_link_passes.load(Ordering::Relaxed),
            0,
            "reconcile 不得再跑全量链接 pass"
        );
        assert!(
            inc.has_effective_block_id("dup01").unwrap(),
            "doc00 的 dup01 应因其余重复被移除而生效"
        );
        assert_eq!(
            inc.links_for_source("linker.md").unwrap()[0].status,
            crate::resolver::LinkStatus::Ok,
            "重复块 ID 生效方翻转后，指向 doc00#^dup01 的块引用必须 ok（old_ids 块链接收集）"
        );
        let inc_dump = dump_logical(&inc);
        drop(inc);

        fs::remove_dir_all(v.root.join(".iris")).unwrap();
        let mut fresh = Indexer::open(&v.root).unwrap();
        fresh.rebuild(&v.root, &mut |_, _| {}).unwrap();
        let reb_dump = dump_logical(&fresh);
        assert_eq!(inc_dump, reb_dump, "增量 reconcile 必须与 rebuild 逐行一致");
    }

    /// 有变更的 reconcile 不跑 `resolve_all_links`（全库链接 pass）；计数器锁死。
    #[test]
    fn reconcile_does_not_run_full_link_pass() {
        use std::sync::atomic::Ordering;
        let v = batch_corpus();
        let info = crate::vault::scan_vault(&v.root).unwrap();
        let mut idx = Indexer::open(&v.root).unwrap();
        idx.reconcile(&v.root, &info.docs, &mut |_, _| {}).unwrap();
        assert_eq!(idx.full_link_passes.load(Ordering::Relaxed), 0);

        let p = v.root.join("doc00.md");
        v.write(
            "doc00.md",
            &format!("{}\n外部改。\n", fs::read_to_string(&p).unwrap()),
        );
        let info2 = crate::vault::scan_vault(&v.root).unwrap();
        idx.reconcile(&v.root, &info2.docs, &mut |_, _| {}).unwrap();
        assert_eq!(
            idx.full_link_passes.load(Ordering::Relaxed),
            0,
            "有变更的 reconcile 也不得跑全量链接 pass"
        );
    }
}
