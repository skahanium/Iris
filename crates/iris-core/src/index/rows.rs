//! index 的行映射辅助：`BlockRecord` / `LinkRecord` 的行构造器与地址格式化。

use super::*;

pub(super) fn format_address(heading_index: i64, ordinal: i64) -> String {
    format!("#{heading_index}/¶{ordinal}")
}

pub(super) fn block_record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BlockRecord> {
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

pub(super) type LinkRow = (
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

pub(super) fn raw_link_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LinkRow> {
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

pub(super) fn link_record_from_row(row: LinkRow) -> Result<LinkRecord, CoreError> {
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

pub(super) fn remove_db_files(db_path: &Path) {
    let _ = std::fs::remove_file(db_path);
    let mut wal = db_path.as_os_str().to_owned();
    wal.push("-wal");
    let _ = std::fs::remove_file(std::path::PathBuf::from(wal));
    let mut shm = db_path.as_os_str().to_owned();
    shm.push("-shm");
    let _ = std::fs::remove_file(std::path::PathBuf::from(shm));
}

pub(super) fn kind_str(kind: BlockKind) -> &'static str {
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
