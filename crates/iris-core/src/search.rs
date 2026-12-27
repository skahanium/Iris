//! 全文检索的公共类型与查询辅助（M1b S4）。
//!
//! FTS 表维护在 `index.rs`；本模块只做与存储无关的查询准备/Snippet 归一化，
//! 保证 IPC 返回的 `ranges` 是相对 snippet 的 UTF-16 半开区间。
//!
//! 匹配口径（spec §4.1）：**ASCII 大小写不敏感**（与 SQLite `lower()`/`LIKE`
//! 同口径），Unicode 等价形不折叠；定位一律在字符序列上做，不按
//! `to_lowercase()` 的字节坐标切原文（长度可能变化），避免错位与越界 panic。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SearchHit {
    pub path: String,
    pub title: String,
    /// 块地址；标题命中为 null
    pub address: Option<String>,
    /// 纯文本片段（不含 FTS 标记）
    pub snippet: String,
    /// 相对 snippet 的 UTF-16 半开区间
    pub ranges: Vec<SearchRange>,
    pub score: f64,
    pub short_query: bool,
}

/// 1–2 个 Unicode 标量走 LIKE/instr 回退；≥3 走 FTS5 trigram。
pub fn is_short_query(query: &str) -> bool {
    query.chars().count() < 3
}

/// CJK 文字与全角标点：软换行归一时只在两侧都是 CJK 时删除空白（spec §4.2）。
pub(crate) fn is_cjk_char(c: char) -> bool {
    matches!(c as u32,
        0x2010..=0x2027
        | 0x2E80..=0x2FFF
        | 0x3000..=0x303F
        | 0x3040..=0x30FF
        | 0x3100..=0x312F
        | 0x31A0..=0x31BF
        | 0x31F0..=0x31FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xAC00..=0xD7AF
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFFEF
        | 0x20000..=0x323AF
    )
}

/// 检索文本归一化（spec §4.2「软换行归一」）：CJK 字符之间的空白（含软换行）折叠为
/// 空串，其余空白折叠为单空格；首尾空白去掉。入库的 `search_fts.text` 与查询都用同一
/// 规则，才能命中 `第一行中文\\n第二行中文` 的 `中文第二行` / `第一行中文 第二行中文`。
///
/// 原文 `blocks.text` 与 IR 坐标不变；只有检索索引 / 匹配 / snippet 用归一化文本。
pub fn normalize_search_text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            let start = i;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if start == 0 || i == chars.len() {
                continue;
            }
            let prev = chars[start - 1];
            let next = chars[i];
            if !(is_cjk_char(prev) && is_cjk_char(next)) {
                out.push(' ');
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// 构造 FTS5 trigram 索引可下推的 `LIKE` 模式：首尾加 `%`。
///
/// 用户输入中的 `%`/`_` 不转义：SQLite 的 `ESCAPE` 子句会关闭 trigram 的
/// LIKE 索引优化，无命中查询退化为全表扫描。这里让 LIKE 作为候选过滤
/// （可能把 `%`/`_` 当通配符），调用方再用 `instr`/Rust 精确复核字面查询。
pub fn like_pattern(query: &str) -> String {
    format!("%{query}%")
}

/// 短查询（1–2 标量）的 LIKE 模式：转义 `\` `%` `_`，配合 `ESCAPE '\'`。
/// 短查询无法利用 trigram 索引，转义不会影响性能，只保证字面语义。
pub fn like_literal_pattern(query: &str) -> String {
    let mut pattern = String::with_capacity(query.len() + 2);
    pattern.push('%');
    for ch in query.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}

/// 候选窗口内的相关度：精确命中次数 / 块字符数（命中密度）。
///
/// 不用 FTS5 `bm25()`：`detail=none` 下 bm25 每次查询扫描整张 docsize 表，
/// 20k/500MB 规模约 200ms，直接违反 §4 的 50ms 预算；这里只在有限候选内
/// 计算，标题命中仍由调用方置顶。
pub fn relevance_score(text: &str, needle_lower: &str) -> f64 {
    if needle_lower.is_empty() {
        return 0.0;
    }
    // needle_lower 应已是 ASCII 折叠形态（与 SQL lower() 同口径）
    let lower = text.to_ascii_lowercase();
    let occurrences = lower.matches(needle_lower).count() as f64;
    if occurrences == 0.0 {
        return 0.0;
    }
    let chars = text.chars().count().max(1) as f64;
    occurrences * 10_000.0 / chars
}

/// 字符级 ASCII 折叠匹配：返回所有非重叠命中的 `(char_start, char_len)`。
///
/// 不用 `to_lowercase()` 字节坐标切片（大小写映射可改变字节数，极端查询下
/// 会落在字符边界内）；逐字符折叠后在 `Vec<char>` 上比较，无字节边界问题。
pub fn find_matches(text: &str, query: &str) -> Vec<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let needle: Vec<char> = query.chars().map(|c| c.to_ascii_lowercase()).collect();
    if needle.is_empty() || needle.len() > chars.len() {
        return Vec::new();
    }
    let folded: Vec<char> = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + needle.len() <= folded.len() {
        if folded[i..i + needle.len()] == needle[..] {
            out.push((i, needle.len()));
            i += needle.len(); // 非重叠
        } else {
            i += 1;
        }
    }
    out
}

/// snippet：以首处命中为中心截取窗口，并标记窗口内的**全部**命中区间。
/// `ranges` 为相对 snippet 的 UTF-16 半开区间。
pub fn text_snippet(text: &str, query: &str) -> (String, Vec<SearchRange>) {
    if query.is_empty() {
        return (truncate_chars(text, 120), Vec::new());
    }
    let chars: Vec<char> = text.chars().collect();
    let matches = find_matches(text, query);
    let Some(&(first, first_len)) = matches.first() else {
        return (truncate_chars(text, 120), Vec::new());
    };
    let start = first.saturating_sub(40);
    let end = (first + first_len + 80).min(chars.len());
    let prefix = if start > 0 { "…" } else { "" };
    let suffix = if end < chars.len() { "…" } else { "" };
    let mut snippet = String::new();
    snippet.push_str(prefix);
    for ch in &chars[start..end] {
        snippet.push(*ch);
    }
    snippet.push_str(suffix);
    let prefix_utf16 = prefix.encode_utf16().count();
    // 窗口内每处命中一段；UTF-16 偏移按窗口内逐字符累计
    let mut ranges = Vec::new();
    for &(m_start, m_len) in &matches {
        if m_start < start || m_start + m_len > end {
            continue;
        }
        let before: String = chars[start..m_start].iter().collect();
        let hit: String = chars[m_start..m_start + m_len].iter().collect();
        let start_utf16 = prefix_utf16 + before.encode_utf16().count();
        ranges.push(SearchRange {
            start: start_utf16,
            end: start_utf16 + hit.encode_utf16().count(),
        });
    }
    (snippet, ranges)
}

fn truncate_chars(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{find_matches, is_short_query, like_literal_pattern, like_pattern, text_snippet};

    #[test]
    fn short_query_counts_unicode_scalars() {
        assert!(is_short_query("中"));
        assert!(is_short_query("中文"));
        assert!(!is_short_query("中文段"));
    }

    #[test]
    fn like_pattern_wraps_without_escaping_wildcards() {
        assert_eq!(like_pattern("中文段"), "%中文段%");
        assert_eq!(like_pattern("100%"), "%100%%");
        assert_eq!(like_pattern("a_b"), "%a_b%");
        assert_eq!(like_pattern("hello world"), "%hello world%");
    }

    #[test]
    fn short_like_pattern_escapes_wildcards() {
        assert_eq!(like_literal_pattern("中文"), "%中文%");
        assert_eq!(like_literal_pattern("%_"), "%\\%\\_%");
        assert_eq!(like_literal_pattern("a\\b"), "%a\\\\b%");
    }

    #[test]
    fn text_snippet_keeps_utf16_offsets() {
        let (snippet, ranges) = text_snippet("前前后后中文段落", "中文");
        assert!(snippet.contains("中文"));
        let units: Vec<u16> = snippet.encode_utf16().collect();
        let hit = String::from_utf16(&units[ranges[0].start..ranges[0].end]).unwrap();
        assert_eq!(hit, "中文");
    }

    /// 大小写映射改变字节数的字符（İ）不得造成越界/错位（原实现按
    /// `to_lowercase()` 字节坐标切原文）。
    #[test]
    fn text_snippet_survives_case_mapping_length_changes() {
        // İ（U+0130）小写展开为 i + U+0307：字节数变化
        let (snippet, ranges) = text_snippet("İstanbul", "tan");
        assert!(snippet.contains("tan"));
        let units: Vec<u16> = snippet.encode_utf16().collect();
        let hit = String::from_utf16(&units[ranges[0].start..ranges[0].end]).unwrap();
        assert_eq!(hit.to_ascii_lowercase(), "tan");
        // 组合符号查询不得 panic
        let _ = text_snippet("İstanbul", "\u{307}");
    }

    #[test]
    fn text_snippet_marks_all_hits_in_window() {
        let (snippet, ranges) = text_snippet("abc abc abc", "abc");
        assert_eq!(ranges.len(), 3, "{snippet:?} {ranges:?}");
        let units: Vec<u16> = snippet.encode_utf16().collect();
        for r in &ranges {
            assert_eq!(String::from_utf16(&units[r.start..r.end]).unwrap(), "abc");
        }
    }

    /// 匹配口径 = ASCII 大小写不敏感（与 SQL lower()/LIKE 一致），非 ASCII 等价形不折叠。
    #[test]
    fn matching_is_ascii_case_insensitive_only() {
        assert_eq!(find_matches("Hello World", "hello").len(), 1);
        assert_eq!(find_matches("CAFÉ", "café").len(), 0);
        assert_eq!(find_matches("café", "CAFÉ").len(), 0);
        assert_eq!(find_matches("İ", "i").len(), 0);
    }
}
