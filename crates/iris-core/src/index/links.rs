//! index 的链接行读写辅助：候选刷新、解析、按源/目标/块查 id、`insert_links`。

use super::*;

/// 只重算受影响的候选 ID：全库唯一 → effective；否则降级为 NULL。
///
/// 不能对每次保存都 `UPDATE` 全表：2k 篇带 ID 的笔记会把重建从 ~300ms 拖到
/// 秒级（O(n²)）。单文件写入只会改变“该文件旧/新候选 ID”的唯一性。
pub(super) fn refresh_candidate(conn: &Connection, id: &str) -> Result<(), CoreError> {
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

pub(super) fn document_candidate_ids(
    conn: &Connection,
    doc_id: i64,
) -> Result<Vec<String>, CoreError> {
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

pub(super) fn doc_path_by_nfc(conn: &Connection, nfc: &str) -> Result<Option<String>, CoreError> {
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

pub(super) fn link_status_for(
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

pub(super) fn link_kind_str(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Doc => "doc",
        LinkKind::Block => "block",
        LinkKind::Embed => "embed",
        LinkKind::NoteRef => "note_ref",
    }
}

pub(super) fn status_str(status: LinkStatus) -> &'static str {
    match status {
        LinkStatus::Ok => "ok",
        LinkStatus::Dangling => "dangling",
    }
}

pub(super) fn parse_kind(value: &str) -> Result<LinkKind, CoreError> {
    match value {
        "doc" => Ok(LinkKind::Doc),
        "block" => Ok(LinkKind::Block),
        "embed" => Ok(LinkKind::Embed),
        "note_ref" => Ok(LinkKind::NoteRef),
        other => Err(CoreError::Internal(format!("未知链接类型：{other}"))),
    }
}

pub(super) fn parse_status(value: &str) -> Result<LinkStatus, CoreError> {
    match value {
        "ok" => Ok(LinkStatus::Ok),
        "dangling" => Ok(LinkStatus::Dangling),
        other => Err(CoreError::Internal(format!("未知链接状态：{other}"))),
    }
}

/// `note_ref`（标量）/ `note_refs`（列表逐项）的入链目标，按 NFC 归一。
/// 非字符串值（数字/布尔/null/嵌套数组）不产生入链。
pub(super) fn note_ref_targets(value: &serde_json::Value) -> Vec<String> {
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
pub(super) fn resolve_link_row(
    conn: &Connection,
    link_id: i64,
) -> Result<Option<String>, CoreError> {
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
pub(super) fn resolve_link_ids(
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

pub(super) fn link_ids_for_source(
    conn: &Connection,
    source_doc: &str,
) -> Result<Vec<i64>, CoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT id FROM links WHERE source_doc = ?1")
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![source_doc], |r| r.get::<_, i64>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

pub(super) fn link_ids_for_target_doc(conn: &Connection, nfc: &str) -> Result<Vec<i64>, CoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT id FROM links WHERE target_doc_nfc = ?1")
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![nfc], |r| r.get::<_, i64>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

pub(super) fn link_ids_for_block(conn: &Connection, block_id: &str) -> Result<Vec<i64>, CoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT id FROM links WHERE target_block = ?1")
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![block_id], |r| r.get::<_, i64>(0))
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| CoreError::Internal(e.to_string()))
}

pub(super) fn source_docs_targeting(
    conn: &Connection,
    nfc: &str,
) -> Result<Vec<String>, CoreError> {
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
pub(super) fn insert_links(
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
