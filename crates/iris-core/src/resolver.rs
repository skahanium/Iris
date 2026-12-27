//! 链接目标解析（spec §2.4 / §2.9）。
//!
//! 只做纯字符串与路径语义：把 Markdown 链接目标拆成
//! `(target_doc_nfc, target_block, kind)`，不做索引查询、不判断目标是否存在。
//! 存在性/effective ID 由 index 层裁决。

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use unicode_segmentation::UnicodeSegmentation;

use crate::error::CoreError;
use crate::parser::is_valid_block_id;
use crate::path::{is_md, normalize_nfc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Doc,
    Block,
    Embed,
    /// frontmatter `note_ref`/`note_refs` 值的入链（spec §2.4，M3 S1）：
    /// 无来源块坐标（`LinkRecord.source_block` 为空串，宿主降级为打开文档）
    #[serde(rename = "note_ref")]
    NoteRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum LinkStatus {
    Ok,
    Dangling,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLink {
    /// 目标文档的 NFC vault 相对路径
    pub target_doc_nfc: String,
    /// 块引用目标；文档链接为 None
    pub target_block: Option<String>,
    pub kind: LinkKind,
}

/// 附件引用（S4 §4.4）：`raw` 为源文中的原始切片，`path` 为显示用路径
/// （非法/逃逸时保留原文形态）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssetRef {
    pub raw: String,
    pub path: String,
}

/// 解析附件目标（S4）：非 URL 的图片/附件链接目标。
/// - 外部 URL / 协议 / 空锚点 → `Ok(None)`（不占位）；
/// - 逃逸/绝对路径/反斜杠 → `Err(INVALID_PATH)`（非法，运行时不跳转，调用方占位提示）；
/// - 其余返回 vault 相对 NFC 路径，存在性由调用方判定。
pub fn resolve_asset_target(source_doc: &str, target: &str) -> Result<Option<String>, CoreError> {
    let target = target.trim();
    if target.is_empty() {
        return Ok(None);
    }
    let target = target
        .strip_prefix('<')
        .and_then(|t| t.strip_suffix('>'))
        .unwrap_or(target);
    if looks_like_windows_drive(target) {
        return Err(CoreError::InvalidPath);
    }
    if target.starts_with("//") || has_uri_scheme(target) {
        return Ok(None);
    }
    let path = target.split_once('#').map(|(p, _)| p).unwrap_or(target);
    if path.is_empty() {
        return Ok(None);
    }
    let path = decode_destination_path(path);
    if path.is_empty() {
        return Ok(None);
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(CoreError::InvalidPath);
    }
    resolve_relative_path(source_doc, &path).map(Some)
}

/// 解析一条链接目标。
///
/// - 外部 URL / 非 `.md` 附件 / 同文档非块引用 → `Ok(None)`（不是笔记链接）；
/// - 绝对路径、`..` 逃逸、反斜杠、Windows 盘符 → `Err(INVALID_PATH)`；
/// - 同文档块引用 `#^id` 的 target_doc 归一为源文档路径。
pub fn resolve_target(
    source_doc: &str,
    target: &str,
    is_embed: bool,
) -> Result<Option<ResolvedLink>, CoreError> {
    let target = target.trim();
    if target.is_empty() {
        return Ok(None);
    }
    // Markdown 允许 `<dest>` 包裹；comrak 通常已剥离，这里兜底。
    let target = target
        .strip_prefix('<')
        .and_then(|t| t.strip_suffix('>'))
        .unwrap_or(target);

    if looks_like_windows_drive(target) {
        return Err(CoreError::InvalidPath);
    }
    if target.starts_with("//") {
        return Ok(None); // 协议相对外部 URL
    }
    if target.starts_with('/') || target.starts_with('\\') {
        return Err(CoreError::InvalidPath);
    }
    if has_uri_scheme(target) {
        return Ok(None);
    }

    let (path, fragment) = match target.split_once('#') {
        Some((path, fragment)) => (path, fragment),
        None => (target, ""),
    };
    let block_id = fragment
        .strip_prefix('^')
        .filter(|id| is_valid_block_id(id))
        .map(|id| id.to_string());

    if path.is_empty() {
        // 同文档引用只认 `#^id`；`#heading` 不是笔记链接。
        let Some(id) = block_id else {
            return Ok(None);
        };
        return Ok(Some(ResolvedLink {
            target_doc_nfc: normalize_nfc(source_doc),
            target_block: Some(id),
            kind: if is_embed {
                LinkKind::Embed
            } else {
                LinkKind::Block
            },
        }));
    }

    let path = decode_destination_path(path);
    let target_doc_nfc = resolve_relative_path(source_doc, &path)?;
    if !is_md(&target_doc_nfc) {
        return Ok(None);
    }
    let kind = if is_embed {
        LinkKind::Embed
    } else if block_id.is_some() {
        LinkKind::Block
    } else {
        LinkKind::Doc
    };
    Ok(Some(ResolvedLink {
        target_doc_nfc,
        target_block: block_id,
        kind,
    }))
}

/// 按源文档目录解析相对路径；NFC 归一。拒绝逃出 vault 的 `..`。
fn resolve_relative_path(source_doc: &str, path: &str) -> Result<String, CoreError> {
    if path.contains('\\') || path.contains('\0') {
        return Err(CoreError::InvalidPath);
    }
    let mut parts: Vec<String> = source_doc.split('/').map(|s| s.to_string()).collect();
    parts.pop(); // 去掉源文件名，留下目录
    for comp in path.split('/') {
        if comp.is_empty() {
            return Err(CoreError::InvalidPath);
        }
        match comp {
            "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(CoreError::InvalidPath);
                }
            }
            _ => {
                if comp.contains(':') {
                    return Err(CoreError::InvalidPath);
                }
                parts.push(comp.to_string());
            }
        }
    }
    if parts.is_empty() {
        return Err(CoreError::InvalidPath);
    }
    Ok(normalize_nfc(&parts.join("/")))
}

fn looks_like_windows_drive(target: &str) -> bool {
    let bytes = target.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

fn has_uri_scheme(target: &str) -> bool {
    let Some((scheme, _)) = target.split_once(':') else {
        return false;
    };
    !scheme.is_empty()
        && scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// 从源文档到目标文档的相对链接路径（NFC、`/` 分隔）。
pub fn relative_link_path(source_doc: &str, target_doc: &str) -> String {
    let source_doc = normalize_nfc(source_doc);
    let target_doc = normalize_nfc(target_doc);
    let source_dir: Vec<&str> = source_doc.split('/').collect();
    let source_dir = &source_dir[..source_dir.len().saturating_sub(1)];
    let target: Vec<&str> = target_doc.split('/').collect();
    let common = source_dir
        .iter()
        .zip(target.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts: Vec<String> = Vec::new();
    for _ in common..source_dir.len() {
        parts.push("..".to_string());
    }
    for part in &target[common..] {
        parts.push((*part).to_string());
    }
    normalize_nfc(&parts.join("/"))
}

fn escape_link_text(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
}

fn link_destination(path: &str) -> String {
    let encoded = encode_destination_path(path);
    if encoded
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>'))
    {
        format!("<{}>", encoded.replace('<', "%3C").replace('>', "%3E"))
    } else {
        encoded
    }
}

/// Markdown destination 的 path 段只转义会改变解析语义的 `#` 与 `%`。
/// 其余字符交给 `<...>` 包裹或原样保留，避免把普通文件名过度编码。
pub(crate) fn encode_destination_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for ch in path.chars() {
        match ch {
            '#' => out.push_str("%23"),
            '%' => out.push_str("%25"),
            _ => out.push(ch),
        }
    }
    out
}

/// 只解码 `%23`/`%25`；不解码 `%2F` 等可能引入路径分隔符的序列。
pub(crate) fn decode_destination_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut chars = path.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let Some(a) = chars.next() else {
            out.push('%');
            break;
        };
        let Some(b) = chars.next() else {
            out.push('%');
            out.push(a);
            break;
        };
        match format!("{a}{b}").to_ascii_uppercase().as_str() {
            "23" => out.push('#'),
            "25" => out.push('%'),
            _ => {
                out.push('%');
                out.push(a);
                out.push(b);
            }
        }
    }
    out
}

/// 标准文档链接 `[text](relative/path.md)`。
pub fn format_doc_link(source_doc: &str, target_doc: &str, text: &str) -> String {
    let dest = link_destination(&relative_link_path(source_doc, target_doc));
    format!("[{}]({})", escape_link_text(text), dest)
}

/// 标准块引用：同文档 `[text](#^id)`，跨文档 `[text](doc.md#^id)`。
pub fn format_block_link(source_doc: &str, target_doc: &str, block_id: &str, text: &str) -> String {
    let text = escape_link_text(text);
    if normalize_nfc(source_doc) == normalize_nfc(target_doc) {
        format!("[{text}](#^{block_id})")
    } else {
        let dest = link_destination(&relative_link_path(source_doc, target_doc));
        format!("[{text}]({dest}#^{block_id})")
    }
}

/// 目标块的 40 标量快照：去掉行尾 ID 与块级 Markdown 标记，折叠空白。
pub fn block_snapshot(text: &str) -> String {
    block_snapshot_impl(text, true)
}

/// 全文索引/匹配用的纯文本（spec §4.1「Markdown 语法标记不入索引」）。
///
/// 剥离 fence/`$$` 行、ATX/列表/引用前缀与 Setext 下划线；保留行尾 `^id`
/// 徽记（块 ID 是用户会检索的内容标识）。与 `block_snapshot` 的差别：
/// 不截断、不去 ID。snippet/命中判定一律基于此文本，保证「搜到的即所见的
/// 内容」且 fence 等语法字面不产生假命中。
pub fn indexable_text(text: &str) -> String {
    let trimmed = text.trim();
    let lines: Vec<&str> = trimmed.lines().collect();
    let first = lines.first().map(|l| l.trim()).unwrap_or("");
    let last = lines.last().map(|l| l.trim()).unwrap_or("");
    let fence = first.starts_with("```") || first.starts_with("~~~");
    let math = first == "$$";
    let mut body: &[&str] = &lines;
    if lines.len() >= 2
        && ((fence && (last.starts_with("```") || last.starts_with("~~~")))
            || (math && last == "$$"))
    {
        body = &lines[1..lines.len() - 1];
    } else if body.len() >= 2 && is_setext_underline(body[body.len() - 1]) {
        body = &body[..body.len() - 1];
    }
    body.iter()
        .map(|line| strip_block_marker(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 冲突/非法 ID 的块：行尾 token 是普通正文，不剥离。
pub fn block_snapshot_keep_id(text: &str) -> String {
    block_snapshot_impl(text, false)
}

fn block_snapshot_impl(text: &str, strip_terminal_id: bool) -> String {
    let trimmed = text.trim();
    let end = trimmed.trim_end_matches([' ', '\t']).len();
    let without_id = if strip_terminal_id {
        match trimmed[..end].rfind([' ', '\t']) {
            Some(pos) => {
                let token = &trimmed[pos + 1..end];
                match token.strip_prefix('^') {
                    Some(id) if is_valid_block_id(id) => &trimmed[..pos],
                    _ => &trimmed[..end],
                }
            }
            None => &trimmed[..end],
        }
    } else {
        &trimmed[..end]
    };
    let lines: Vec<&str> = without_id.lines().collect();
    let first = lines.first().map(|l| l.trim()).unwrap_or("");
    let last = lines.last().map(|l| l.trim()).unwrap_or("");
    let fence = first.starts_with("```") || first.starts_with("~~~");
    let math = first == "$$";
    let mut body: &[&str] = &lines;
    if lines.len() >= 2
        && ((fence && (last.starts_with("```") || last.starts_with("~~~")))
            || (math && last == "$$"))
    {
        body = &lines[1..lines.len() - 1];
    } else if body.len() >= 2 && is_setext_underline(body[body.len() - 1]) {
        body = &body[..body.len() - 1];
    }
    let cleaned: Vec<&str> = body.iter().map(|line| strip_block_marker(line)).collect();
    let mut one_line = String::new();
    for line in cleaned {
        if line.is_empty() {
            continue;
        }
        if let (Some(prev), Some(next)) = (one_line.chars().next_back(), line.chars().next())
            && !(crate::search::is_cjk_char(prev) && crate::search::is_cjk_char(next))
        {
            one_line.push(' ');
        }
        one_line.push_str(line);
    }
    snapshot_prefix(&one_line, 40)
}

fn is_setext_underline(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && (t.chars().all(|c| c == '=') || t.chars().all(|c| c == '-'))
}

fn strip_block_marker(line: &str) -> &str {
    let trimmed = line.trim();
    if let Some(rest) = strip_atx_heading(trimmed) {
        return rest;
    }
    if let Some(rest) = strip_list_marker(trimmed) {
        return rest;
    }
    if let Some(rest) = trimmed.strip_prefix('>') {
        return rest.trim_start();
    }
    trimmed
}

fn strip_atx_heading(line: &str) -> Option<&str> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &line[hashes..];
    if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t') {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn strip_list_marker(line: &str) -> Option<&str> {
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return Some(rest.trim_start());
        }
    }
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = &line[digits..];
    rest.strip_prefix(". ")
        .or_else(|| rest.strip_prefix(") "))
        .map(|r| r.trim_start())
}

/// 目标块前 `max_scalars` 个 Unicode 标量，不拆组合序列。
///
/// 若第 N 个标量落在组合序列中间，完整保留该字素簇（结果可能略超 N），
/// 以满足「不拆分组合序列」优先于精确截断。
pub fn snapshot_prefix(text: &str, max_scalars: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    for grapheme in text.trim().graphemes(true) {
        if count >= max_scalars {
            break;
        }
        out.push_str(grapheme);
        count += grapheme.chars().count();
    }
    out
}

/// 大纲显示文本（S4 §4.1）：去行尾 ID、Setext 下划线与 ATX `#` 前缀；
/// 不截断、不折叠行内空白（标题通常单行）。
pub fn heading_display_text(text: &str) -> String {
    let lines: Vec<&str> = text
        .trim_end_matches([' ', '\t', '\r', '\n'])
        .lines()
        .collect();
    let mut body: Vec<&str> = lines;
    if body.len() >= 2 && is_setext_underline(body[body.len() - 1]) {
        body.pop();
    }
    if let Some(last) = body.last_mut() {
        let t = last.trim_end_matches([' ', '\t']);
        *last = match t.rfind([' ', '\t']) {
            Some(pos) => match t[pos + 1..].strip_prefix('^') {
                Some(id) if is_valid_block_id(id) => &t[..pos],
                _ => t,
            },
            None => match t.strip_prefix('^') {
                Some(id) if is_valid_block_id(id) => "",
                _ => t,
            },
        };
    }
    let joined = body
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    strip_atx_heading(joined.trim())
        .unwrap_or(joined.trim())
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::{LinkKind, LinkStatus, resolve_target, snapshot_prefix};
    use crate::error::CoreError;

    fn kind(target: &str) -> Option<LinkKind> {
        resolve_target("dir/a.md", target, false)
            .unwrap()
            .map(|r| r.kind)
    }

    #[test]
    fn relative_paths_resolve_from_source_directory() {
        let r = resolve_target("dir/a.md", "b.md", false).unwrap().unwrap();
        assert_eq!(r.target_doc_nfc, "dir/b.md");
        assert_eq!(r.target_block, None);
        assert_eq!(r.kind, LinkKind::Doc);

        let r = resolve_target("dir/a.md", "../b.md", false)
            .unwrap()
            .unwrap();
        assert_eq!(r.target_doc_nfc, "b.md");

        let r = resolve_target("a.md", "./sub/../b.md", false)
            .unwrap()
            .unwrap();
        assert_eq!(r.target_doc_nfc, "b.md");
    }

    #[test]
    fn block_refs_and_same_doc_refs() {
        let r = resolve_target("dir/a.md", "b.md#^a1b2c", false)
            .unwrap()
            .unwrap();
        assert_eq!(r.target_doc_nfc, "dir/b.md");
        assert_eq!(r.target_block.as_deref(), Some("a1b2c"));
        assert_eq!(r.kind, LinkKind::Block);

        let r = resolve_target("dir/a.md", "#^a1b2c", false)
            .unwrap()
            .unwrap();
        assert_eq!(r.target_doc_nfc, "dir/a.md");
        assert_eq!(r.target_block.as_deref(), Some("a1b2c"));
        assert_eq!(r.kind, LinkKind::Block);

        // 非块引用的 fragment 当作文档链接
        let r = resolve_target("dir/a.md", "b.md#section", false)
            .unwrap()
            .unwrap();
        assert_eq!(r.target_block, None);
        assert_eq!(r.kind, LinkKind::Doc);
        assert_eq!(kind("#section"), None, "同文档标题锚点不是笔记链接");
    }

    #[test]
    fn embeds_keep_kind() {
        assert_eq!(
            resolve_target("a.md", "b.md", true).unwrap().unwrap().kind,
            LinkKind::Embed
        );
        let r = resolve_target("a.md", "b.md#^a1b2c", true)
            .unwrap()
            .unwrap();
        assert_eq!(r.kind, LinkKind::Embed);
        assert_eq!(r.target_block.as_deref(), Some("a1b2c"));
    }

    #[test]
    fn external_and_attachment_targets_are_ignored() {
        for target in [
            "https://example.com/x.md",
            "mailto:a@example.com",
            "//example.com/x.md",
            "img.png",
            "assets/x.pdf",
            "#",
            "",
        ] {
            assert_eq!(kind(target), None, "应忽略：{target}");
        }
    }

    #[test]
    fn absolute_and_escaping_paths_are_rejected() {
        for target in [
            "/abs.md",
            "\\abs.md",
            "C:/x.md",
            "C:\\x.md",
            "../../b.md",
            "a/../../../b.md",
            "a\\b.md",
            "a//b.md",
        ] {
            assert!(
                matches!(
                    resolve_target("dir/a.md", target, false),
                    Err(CoreError::InvalidPath)
                ),
                "应拒绝：{target}"
            );
        }
    }

    #[test]
    fn nfc_normalization_applies_to_target() {
        let r = resolve_target("dir/a.md", "e\u{0301}.md", false)
            .unwrap()
            .unwrap();
        assert_eq!(r.target_doc_nfc, "dir/\u{e9}.md");
    }

    #[test]
    fn snapshot_is_40_scalars_without_splitting_graphemes() {
        let ascii = "abcdefghijklmnopqrstuvwxyz0123456789ABCD";
        assert_eq!(snapshot_prefix(ascii, 40), ascii);
        assert_eq!(snapshot_prefix("  abc  ", 40), "abc");

        // 39 个 ASCII + 一个 2 标量组合字符：完整保留组合字符（41 标量）
        let combined = format!("{}e\u{0301}tail", "a".repeat(39));
        let snap = snapshot_prefix(&combined, 40);
        assert_eq!(snap.chars().count(), 41);
        assert!(snap.ends_with("e\u{0301}"));
        assert!(!snap.contains("tail"));
    }

    #[test]
    fn relative_link_paths_navigate_vault() {
        assert_eq!(super::relative_link_path("dir/a.md", "dir/b.md"), "b.md");
        assert_eq!(
            super::relative_link_path("dir/a.md", "dir/sub/b.md"),
            "sub/b.md"
        );
        assert_eq!(super::relative_link_path("a.md", "dir/b.md"), "dir/b.md");
        assert_eq!(
            super::relative_link_path("dir/sub/a.md", "b.md"),
            "../../b.md"
        );
    }

    #[test]
    fn formats_standard_doc_and_block_links() {
        assert_eq!(
            super::format_doc_link("dir/a.md", "dir/b.md", "文档 B"),
            "[文档 B](b.md)"
        );
        assert_eq!(
            super::format_block_link("dir/a.md", "dir/b.md", "a1b2c", "快照"),
            "[快照](b.md#^a1b2c)"
        );
        assert_eq!(
            super::format_block_link("dir/a.md", "dir/a.md", "a1b2c", "快照"),
            "[快照](#^a1b2c)"
        );
        assert_eq!(
            super::format_doc_link("a.md", "my note.md", "带 空格"),
            "[带 空格](<my note.md>)"
        );
        assert_eq!(
            super::format_doc_link("a.md", "b.md", "含 [括号] 文本"),
            "[含 \\[括号\\] 文本](b.md)"
        );
        assert_eq!(
            super::format_doc_link("a.md", "a<b>.md", "尖括号"),
            "[尖括号](<a%3Cb%3E.md>)"
        );
    }

    #[test]
    fn link_destinations_escape_hash_and_percent_roundtrip() {
        assert_eq!(
            super::format_doc_link("a.md", "C#.md", "井号"),
            "[井号](C%23.md)"
        );
        assert_eq!(
            super::format_doc_link("a.md", "a%b.md", "百分号"),
            "[百分号](a%25b.md)"
        );
        assert_eq!(
            super::format_block_link("a.md", "C#.md", "a1b2c", "快照"),
            "[快照](C%23.md#^a1b2c)"
        );

        let doc = super::resolve_target("a.md", "C%23.md", false)
            .unwrap()
            .unwrap();
        assert_eq!(doc.target_doc_nfc, "C#.md");
        assert_eq!(doc.target_block, None);
        let doc = super::resolve_target("a.md", "a%25b.md", false)
            .unwrap()
            .unwrap();
        assert_eq!(doc.target_doc_nfc, "a%b.md");
    }

    #[test]
    fn block_snapshot_strips_id_and_collapses_whitespace() {
        assert_eq!(super::block_snapshot("段落正文 ^a1b2c\n"), "段落正文");
        assert_eq!(
            super::block_snapshot("第一行\n第二行 ^a1b2c"),
            "第一行第二行"
        );
        assert_eq!(super::block_snapshot("中文\nenglish 词"), "中文 english 词");
        let long = format!("{} ^a1b2c", "a".repeat(80));
        assert_eq!(super::block_snapshot(&long), "a".repeat(40));
        assert_eq!(super::block_snapshot("代码\n块"), "代码块");
    }

    #[test]
    fn link_status_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&LinkStatus::Ok).unwrap(), "\"ok\"");
        assert_eq!(
            serde_json::to_string(&LinkStatus::Dangling).unwrap(),
            "\"dangling\""
        );
    }

    #[test]
    fn heading_display_text_strips_markers_id_and_underline() {
        use super::heading_display_text;
        assert_eq!(heading_display_text("## 1.1 结果\n"), "1.1 结果");
        assert_eq!(heading_display_text("###  ^a1b2c\n"), "");
        assert_eq!(heading_display_text("## 标题 ^a1b2c\n"), "标题");
        assert_eq!(heading_display_text("标题 ^h3h3h\n=====\n"), "标题");
        assert_eq!(
            heading_display_text("多行标题\n第二行\n------\n"),
            "多行标题 第二行"
        );
    }
}
