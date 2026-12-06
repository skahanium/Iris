//! S5 rename/move 的纯规划层：名称/目录校验与链接 destination 改写。
//!
//! 本模块不读写文件、不查询索引；文件操作与索引编排在 `write` / `session`。
//! 改链只替换 destination 的 path 段，保留显示文本、快照、fragment、标题与
//! `{.embed}` 等其余字节。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;
use crate::parser::parse_doc;
use crate::path::{is_md, normalize_nfc, validate_rel_path};
use crate::properties::{self, PropertyValue, Registry};
use crate::resolver::{
    encode_destination_path, relative_link_path, resolve_asset_target, resolve_target,
};

/// `doc.rename` / `doc.move` 的冻结返回形状。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RenameResult {
    /// 新路径（vault 相对）
    pub path: String,
    /// 文件已改名；改链有失败文件时为 true
    pub partial: bool,
    pub rewritten: Vec<String>,
    pub failed: Vec<String>,
}

/// `links.rewrite` 的返回/`PARTIAL_REWRITE` 载荷。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RewriteResult {
    pub rewritten: Vec<String>,
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RewriteMode {
    /// 指向旧路径的入链：old → new。
    Incoming,
    /// 被移动文档自身的全部相对出链：按新目录重定基。
    MoveOutgoing,
    /// 被重命名文档自身的路径自引用：old → new（出链其余不动）。
    RenameSelf,
}

/// 新文件名：单段、小写 `.md`、NFC、严格路径合法；`#`/`%` 允许（写链接时编码）。
pub fn validate_new_name(name: &str) -> Result<String, CoreError> {
    if name.is_empty()
        || name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err(CoreError::InvalidName);
    }
    let normalized = normalize_nfc(name);
    if !is_md(&normalized) {
        return Err(CoreError::InvalidName);
    }
    validate_rel_path(&normalized).map_err(|_| CoreError::InvalidName)?;
    Ok(normalized)
}

/// 新目录：空串表示 vault 根；不得绝对/逃逸/进入 dot 缓存目录。
pub fn validate_new_folder(folder: &str) -> Result<String, CoreError> {
    if folder.starts_with('/') || folder.starts_with('\\') || folder.contains('\0') {
        return Err(CoreError::InvalidPath);
    }
    let folder = folder.trim_end_matches('/');
    if folder.is_empty() {
        return Ok(String::new());
    }
    let normalized = normalize_nfc(folder);
    validate_rel_path(&normalized)?;
    for comp in normalized.split('/') {
        if comp.starts_with('.') || comp == "node_modules" {
            return Err(CoreError::InvalidPath);
        }
    }
    Ok(normalized)
}

/// 同一目录内仅大小写/归一化形式不同的路径（允许覆盖源自身，禁止产生双文件）。
pub(crate) fn is_same_identity(old_path: &str, new_path: &str) -> bool {
    let (old_dir, old_name) = split_path(old_path);
    let (new_dir, new_name) = split_path(new_path);
    normalize_nfc(old_dir) == normalize_nfc(new_dir)
        && normalize_nfc(old_name).to_lowercase() == normalize_nfc(new_name).to_lowercase()
}

pub(crate) fn split_path(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((dir, name)) => (dir, name),
        None => ("", path),
    }
}

/// 按模式改写一篇文档的链接；无变化返回 None。
///
/// `registry` 提供类型注册表时，frontmatter `note_ref`/`note_refs` 值一并改写
/// （spec §2.4：视为入链）；无注册表只改正文链接。
pub(crate) fn rewrite_document(
    text: &str,
    source: &str,
    new_source: &str,
    old_path: &str,
    new_path: &str,
    mode: RewriteMode,
    registry: Option<&Registry>,
) -> Option<String> {
    let doc = parse_doc(text);
    let old_nfc = normalize_nfc(old_path);
    let new_nfc = normalize_nfc(new_path);
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();

    for link in &doc.links {
        let (Some(start), Some(end)) = (link.path_start_byte, link.path_end_byte) else {
            continue;
        };
        if start >= end || end > text.len() {
            continue; // 同文档 #^id / 空路径
        }
        let Ok(Some(resolved)) = resolve_target(source, &link.target, link.embed) else {
            continue;
        };
        let target = match mode {
            RewriteMode::Incoming => {
                if resolved.target_doc_nfc != old_nfc {
                    continue;
                }
                new_nfc.clone()
            }
            RewriteMode::RenameSelf => {
                if resolved.target_doc_nfc != old_nfc {
                    continue;
                }
                new_nfc.clone()
            }
            RewriteMode::MoveOutgoing => {
                if resolved.target_doc_nfc == old_nfc {
                    new_nfc.clone()
                } else {
                    resolved.target_doc_nfc
                }
            }
        };
        let relative = match mode {
            RewriteMode::Incoming => relative_link_path(source, &target),
            RewriteMode::RenameSelf | RewriteMode::MoveOutgoing => {
                relative_link_path(new_source, &target)
            }
        };
        replacements.push((start, end, replacement_text(text, start, end, &relative)));
    }

    // 图片/非 md 附件（含 `![x](a.md)`）：move 全部重定基；入链只改指向旧路径者。
    for asset in &doc.assets {
        let (Some(start), Some(end)) = (asset.path_start_byte, asset.path_end_byte) else {
            continue;
        };
        if start >= end || end > text.len() {
            continue;
        }
        let Ok(Some(path)) = resolve_asset_target(source, &asset.target) else {
            continue;
        };
        let target = match mode {
            RewriteMode::Incoming | RewriteMode::RenameSelf => {
                if normalize_nfc(&path) != old_nfc {
                    continue;
                }
                new_nfc.clone()
            }
            RewriteMode::MoveOutgoing => {
                if normalize_nfc(&path) == old_nfc {
                    new_nfc.clone()
                } else {
                    path
                }
            }
        };
        let relative = match mode {
            RewriteMode::Incoming => relative_link_path(source, &target),
            RewriteMode::RenameSelf | RewriteMode::MoveOutgoing => {
                relative_link_path(new_source, &target)
            }
        };
        replacements.push((start, end, replacement_text(text, start, end, &relative)));
    }

    // frontmatter note_ref/note_refs 视为入链（spec §2.4 / v0.32，M3 S1）：
    // 值是 vault 相对安全路径（NFC 比较）；Incoming/RenameSelf 改 old→new，
    // MoveOutgoing 不重定基（值不随源文档移动）。按注册表声明类型判定键；
    // 未知类型/未声明键不动（与「未知类型不写」同一口径）。
    if !matches!(mode, RewriteMode::MoveOutgoing)
        && let Some(registry) = registry
    {
        let fm = properties::parse(text, doc.body_offset);
        if fm.error.is_none() {
            let note_type =
                fm.entries
                    .iter()
                    .find(|e| e.key == "type")
                    .and_then(|e| match &e.value {
                        PropertyValue::Text(t) => Some(t.as_str()),
                        _ => None,
                    });
            for entry in &fm.entries {
                if entry.unsupported || entry.key == "type" {
                    continue;
                }
                let Some(def) = registry.prop_def(note_type, &entry.key) else {
                    continue;
                };
                // 命中的原始值（列表逐项），供 canonical 化失败时的定点替换使用
                let mut matched_raw: Vec<String> = Vec::new();
                let new_value = match def.type_.as_str() {
                    "note_ref" => match &entry.value {
                        PropertyValue::Text(p) if normalize_nfc(p) == old_nfc => {
                            matched_raw.push(p.clone());
                            Some(PropertyValue::Text(new_nfc.clone()))
                        }
                        _ => None,
                    },
                    "note_refs" => match &entry.value {
                        PropertyValue::List(items) => {
                            let mut changed = false;
                            let new_items: Vec<String> = items
                                .iter()
                                .map(|it| {
                                    if normalize_nfc(it) == old_nfc {
                                        changed = true;
                                        matched_raw.push(it.clone());
                                        new_nfc.clone()
                                    } else {
                                        it.clone()
                                    }
                                })
                                .collect();
                            if changed {
                                Some(PropertyValue::List(new_items))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let Some(value) = new_value else {
                    continue;
                };
                match properties::canonical_for_write(registry, note_type, &entry.key, &value) {
                    Ok((canonical, _)) => {
                        // value_span 含键后空白（properties §14）：替换形态与
                        // `apply_property` 一致（单空格分隔 + canonical）
                        replacements.push((
                            entry.value_span.0,
                            entry.value_span.1,
                            format!(" {canonical}"),
                        ));
                    }
                    Err(_) => {
                        // 列表里存在非法项（空串 / `.` / `..` / URL 等）时整列表 canonical
                        // 化会失败：退化为只替换命中的那一项原始字节，其余项与注释原样
                        // 保留——不得因为无关的非法项而静默漏改（spec §2.4）。
                        let span_text = &text[entry.value_span.0..entry.value_span.1];
                        let mut patched = span_text.to_string();
                        let mut any = false;
                        for raw in &matched_raw {
                            if let Some(next) = replace_token(&patched, raw, &new_nfc) {
                                patched = next;
                                any = true;
                            }
                        }
                        if any {
                            replacements.push((entry.value_span.0, entry.value_span.1, patched));
                        }
                    }
                }
            }
        }
    }

    apply_replacements(text, replacements)
}

fn is_path_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '/' | '.' | '-' | '_' | '%')
}

/// 在 `hay` 中把「作为完整路径项出现」的 `needle` 替换为 `with`（前后不得是路径
/// 字符，避免 `a/old.md` 误伤 `a/old.md.bak`）。无命中返回 None。
fn replace_token(hay: &str, needle: &str, with: &str) -> Option<String> {
    if needle.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(hay.len());
    let mut idx = 0usize;
    let mut changed = false;
    while let Some(pos) = hay[idx..].find(needle) {
        let abs = idx + pos;
        let before_ok = abs == 0 || !is_path_char(hay[..abs].chars().next_back().unwrap_or(' '));
        let after = abs + needle.len();
        let after_ok =
            after >= hay.len() || !is_path_char(hay[after..].chars().next().unwrap_or(' '));
        out.push_str(&hay[idx..abs]);
        if before_ok && after_ok {
            out.push_str(with);
            changed = true;
        } else {
            out.push_str(needle);
        }
        idx = after;
    }
    out.push_str(&hay[idx..]);
    changed.then_some(out)
}

/// frontmatter `note_ref`/`note_refs` 是否指向 `target_nfc`（改链候选磁盘扫描用，
/// 与 `rewrite_document` 同一注册表口径：只认声明类型，未知类型不算入链）。
pub(crate) fn frontmatter_references(text: &str, registry: &Registry, target_nfc: &str) -> bool {
    let doc = parse_doc(text);
    let fm = properties::parse(text, doc.body_offset);
    if fm.error.is_some() {
        return false;
    }
    let note_type = fm
        .entries
        .iter()
        .find(|e| e.key == "type")
        .and_then(|e| match &e.value {
            PropertyValue::Text(t) => Some(t.as_str()),
            _ => None,
        });
    fm.entries.iter().any(|entry| {
        if entry.unsupported || entry.key == "type" {
            return false;
        }
        let Some(def) = registry.prop_def(note_type, &entry.key) else {
            return false;
        };
        match def.type_.as_str() {
            "note_ref" => {
                matches!(&entry.value, PropertyValue::Text(p) if normalize_nfc(p) == target_nfc)
            }
            "note_refs" => match &entry.value {
                PropertyValue::List(items) => {
                    items.iter().any(|it| normalize_nfc(it) == target_nfc)
                }
                _ => false,
            },
            _ => false,
        }
    })
}

/// 生成 path 段替换文本：保留原有 `<...>` 包裹；新增空格/括号时补包裹。
fn replacement_text(text: &str, start: usize, end: usize, relative: &str) -> String {
    let bytes = text.as_bytes();
    let wrapped = start > 0 && bytes[start - 1] == b'<' && bytes.get(end) == Some(&b'>');
    let encoded = encode_destination_path(relative);
    if wrapped {
        return encoded.replace('<', "%3C").replace('>', "%3E");
    }
    if encoded
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>'))
    {
        format!("<{}>", encoded.replace('<', "%3C").replace('>', "%3E"))
    } else {
        encoded
    }
}

fn apply_replacements(text: &str, mut replacements: Vec<(usize, usize, String)>) -> Option<String> {
    if replacements.is_empty() {
        return None;
    }
    replacements.sort_by_key(|(start, end, _)| (*start, *end));
    let mut out = String::with_capacity(text.len());
    let mut pos = 0usize;
    for (start, end, replacement) in replacements {
        if start < pos || end > text.len() || start >= end {
            return None; // span 重叠/越界：宁可不动，交由调用方报告失败
        }
        out.push_str(&text[pos..start]);
        out.push_str(&replacement);
        pos = end;
    }
    out.push_str(&text[pos..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{
        RewriteMode, is_same_identity, rewrite_document, validate_new_folder, validate_new_name,
    };

    #[test]
    fn name_and_folder_validation() {
        assert_eq!(validate_new_name("beta.md").unwrap(), "beta.md");
        assert_eq!(validate_new_name("be#ta%.md").unwrap(), "be#ta%.md");
        assert_eq!(validate_new_name("cafe\u{301}.md").unwrap(), "café.md");
        assert!(validate_new_name("x.txt").is_err());
        assert!(validate_new_name("sub/x.md").is_err());
        assert!(validate_new_name(".hidden.md").is_err());
        assert_eq!(validate_new_folder("").unwrap(), "");
        assert_eq!(validate_new_folder("notes/").unwrap(), "notes");
        assert!(validate_new_folder("../outside").is_err());
        assert!(validate_new_folder("/abs").is_err());
        assert!(validate_new_folder(".iris").is_err());
    }

    #[test]
    fn same_identity_is_case_and_nfc_insensitive() {
        assert!(is_same_identity("beta.md", "BETA.md"));
        assert!(is_same_identity("cafe\u{301}.md", "café.md"));
        assert!(!is_same_identity("beta.md", "notes/BETA.md"));
        assert!(!is_same_identity("beta.md", "gamma.md"));
    }

    #[test]
    fn incoming_rewrite_preserves_text_fragment_embed_and_self_anchor() {
        let src = "[Beta](beta.md) [块](beta.md#^b1) [嵌](beta.md){.embed} [自](#^a1)\n";
        let out = rewrite_document(
            src,
            "alpha.md",
            "alpha.md",
            "beta.md",
            "beta2.md",
            RewriteMode::Incoming,
            None,
        )
        .unwrap();
        assert_eq!(
            out,
            "[Beta](beta2.md) [块](beta2.md#^b1) [嵌](beta2.md){.embed} [自](#^a1)\n"
        );
    }

    #[test]
    fn move_rebases_outgoing_links_and_assets() {
        let src = "[Alpha](../alpha.md)\n\n![图](assets/g.png)\n\n[自](#^a1)\n";
        let out = rewrite_document(
            src,
            "notes/gamma.md",
            "gamma.md",
            "notes/gamma.md",
            "gamma.md",
            RewriteMode::MoveOutgoing,
            None,
        )
        .unwrap();
        assert_eq!(
            out,
            "[Alpha](alpha.md)\n\n![图](notes/assets/g.png)\n\n[自](#^a1)\n"
        );
    }

    #[test]
    fn rewrite_encodes_hash_and_percent_and_keeps_angle_wrapper() {
        let src = "[W](notes/we%23ird%25name.md) [S](<old name.md>#^b1)\n";
        let out = rewrite_document(
            src,
            "alpha.md",
            "alpha.md",
            "notes/we#ird%name.md",
            "be#ta%.md",
            RewriteMode::Incoming,
            None,
        )
        .unwrap();
        assert_eq!(out, "[W](be%23ta%25.md) [S](<old name.md>#^b1)\n");
    }

    #[test]
    fn unaffected_links_return_none() {
        let src = "[Alpha](alpha.md)\n";
        assert!(
            rewrite_document(
                src,
                "notes/gamma.md",
                "notes/gamma.md",
                "beta.md",
                "beta2.md",
                RewriteMode::Incoming,
                None,
            )
            .is_none()
        );
    }
}
