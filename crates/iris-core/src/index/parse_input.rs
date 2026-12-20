//! index 的解析入口：`ParsedInput`、`parse_one`、`parse_bytes` 与错误行写入。

use super::*;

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
pub(super) fn upsert_error_in_tx(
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
