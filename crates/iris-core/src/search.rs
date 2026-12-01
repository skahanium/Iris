//! 全文检索的公共类型与查询辅助（M1b S4）。
//!
//! FTS 表维护在 `index.rs`；本模块只做与存储无关的查询准备/Snippet 归一化，
//! 保证 IPC 返回的 `ranges` 是相对 snippet 的 UTF-16 半开区间。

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
    let lower = text.to_lowercase();
    let occurrences = lower.matches(needle_lower).count() as f64;
    if occurrences == 0.0 {
        return 0.0;
    }
    let chars = text.chars().count().max(1) as f64;
    occurrences * 10_000.0 / chars
}

/// 短查询/标题命中的 snippet：窗口截取 + 原文大小写不敏感定位。
pub fn text_snippet(text: &str, query: &str) -> (String, Vec<SearchRange>) {
    if query.is_empty() {
        return (truncate_chars(text, 120), Vec::new());
    }
    let lower = text.to_lowercase();
    let wanted = query.to_lowercase();
    let Some(pos) = lower.find(&wanted) else {
        return (truncate_chars(text, 120), Vec::new());
    };
    // `pos` 在 lower 的字节坐标；ASCII/CJK 的 lower 长度一致，取原文字符窗口。
    let chars: Vec<char> = text.chars().collect();
    let match_start_char = text[..pos.min(text.len())].chars().count();
    let query_chars = query.chars().count();
    let start = match_start_char.saturating_sub(40);
    let end = (match_start_char + query_chars + 80).min(chars.len());
    let prefix = if start > 0 { "…" } else { "" };
    let suffix = if end < chars.len() { "…" } else { "" };
    let mut snippet = String::new();
    snippet.push_str(prefix);
    for ch in &chars[start..end] {
        snippet.push(*ch);
    }
    snippet.push_str(suffix);
    let prefix_utf16 = prefix.encode_utf16().count();
    let before_match: String = chars[start..match_start_char].iter().collect();
    let match_text: String = chars
        [match_start_char..(match_start_char + query_chars).min(chars.len())]
        .iter()
        .collect();
    let start_utf16 = prefix_utf16 + before_match.encode_utf16().count();
    let end_utf16 = start_utf16 + match_text.encode_utf16().count();
    (
        snippet,
        vec![SearchRange {
            start: start_utf16,
            end: end_utf16,
        }],
    )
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
    use super::{is_short_query, like_literal_pattern, like_pattern, text_snippet};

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
}
