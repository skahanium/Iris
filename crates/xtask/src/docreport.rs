//! 文档治理报告（不阻断；`docs/writing.md` §4 的「报告」类判据）。
//!
//! 与 `doc-check` 的阻断判据 D1–D4 分开：这里只把趋势打出来，退出码恒为 0。
//!   - 句长：单句超过 80 字（writing.md 要求 40 字必须拆句，这里只报最长的）
//!   - 契约类的历史叙述词：此前 / v0.xx / 曾经 / 旧版 …
//!   - 「必须 / 不得」但没有反例的条款行
//!   - glossary 里定义但没被任何文档使用的术语
//!   - 跨篇重复的数值（同一数字出现在 ≥3 篇文档里）
//!
//! 用法：cargo run -p xtask -- doc-report [--limit N]

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;

use crate::util;

const SENTENCE_LIMIT: usize = 80;

pub fn run(args: &[String]) -> i32 {
    let root = util::root();
    let mut limit = 20usize;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--limit"
            && let Some(v) = args.get(i + 1)
        {
            limit = v.parse().unwrap_or(limit);
            i += 2;
            continue;
        }
        i += 1;
    }
    // 治理范围是 docs/**（AGENTS.md / README.md 由流程维护，不在文档治理的报告面内）。
    let mut files: Vec<std::path::PathBuf> = util::walk_ext(&root.join("docs"), &["md"], &[]);
    files.sort();

    let mut long_sentences: Vec<(String, usize, usize, String)> = Vec::new();
    let mut history: Vec<(String, usize, String)> = Vec::new();
    let mut no_example: Vec<(String, usize, String)> = Vec::new();
    let mut numbers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let history_re = Regex::new(r"此前|曾经|旧版|原写|早先|已删|不再存在").unwrap();
    let version_re = Regex::new(r"v0\.\d+(?:\.\d+)?").unwrap();
    let number_re = Regex::new(r"\d+(?:\.\d+)?\s*(?:px|ms|行|篇|项|个|张|MB|KB|%)").unwrap();
    let mut used_text = String::new();

    for p in &files {
        let rel = util::rel_posix(&root, p);
        let text = util::read(p);
        let kind = frontmatter_kind(&text);
        let mut in_fence = false;
        for (n, line) in text.lines().enumerate() {
            let lineno = n + 1;
            if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence {
                continue;
            }
            used_text.push_str(line);
            used_text.push('\n');
            if line.starts_with('|') || line.starts_with("---") {
                continue;
            }
            // 句长：按句号 / 问号 / 叹号切句，去掉 markdown 修饰后再数字符
            for seg in line.split(['。', '！', '？']) {
                let plain = strip_md(seg);
                let len = plain.chars().count();
                if len > SENTENCE_LIMIT {
                    long_sentences.push((
                        rel.clone(),
                        lineno,
                        len,
                        plain.chars().take(48).collect(),
                    ));
                }
            }
            if kind.as_deref() == Some("contract")
                && (history_re.is_match(line) || version_re.is_match(line))
            {
                history.push((rel.clone(), lineno, line.trim().chars().take(90).collect()));
            }
            if kind.as_deref() == Some("contract")
                && (line.contains("必须") || line.contains("不得"))
                && !line.contains("反例")
                && !line.contains("例：")
                && !line.contains("例如")
            {
                no_example.push((rel.clone(), lineno, line.trim().chars().take(80).collect()));
            }
            for m in number_re.find_iter(line) {
                let key = m.as_str().replace(' ', "");
                numbers.entry(key).or_default().insert(rel.clone());
            }
        }
    }

    println!("== 文档治理报告（不阻断）==");
    println!("扫描 {} 篇文档", files.len());

    println!(
        "\n-- 句长 > {SENTENCE_LIMIT} 字：{} 处",
        long_sentences.len()
    );
    for (rel, line, len, snippet) in long_sentences.iter().take(limit) {
        println!("  {rel}:{line} ({len} 字) {snippet}");
    }
    if long_sentences.len() > limit {
        println!(
            "  … 另有 {} 处（--limit 调整）",
            long_sentences.len() - limit
        );
    }

    println!("\n-- 契约类的历史叙述 / 行内版本注释：{} 处", history.len());
    for (rel, line, snippet) in history.iter().take(limit) {
        println!("  {rel}:{line} {snippet}");
    }
    if history.len() > limit {
        println!("  … 另有 {} 处", history.len() - limit);
    }

    println!("\n-- 「必须 / 不得」无同句反例：{} 行", no_example.len());
    for (rel, line, snippet) in no_example.iter().take(limit) {
        println!("  {rel}:{line} {snippet}");
    }
    if no_example.len() > limit {
        println!("  … 另有 {} 行", no_example.len() - limit);
    }

    // glossary 术语使用
    let glossary = util::read(&root.join("docs/glossary.md"));
    let mut unused: Vec<String> = Vec::new();
    for line in glossary.lines() {
        if !line.starts_with("| ") || line.starts_with("| 术语") || line.starts_with("|---") {
            continue;
        }
        let term = line
            .trim_start_matches('|')
            .split('|')
            .next()
            .unwrap_or("")
            .trim();
        let term = term.split(' ').next().unwrap_or(term).trim_matches('`');
        if term.is_empty() || term.len() < 2 {
            continue;
        }
        if !used_text.contains(term) {
            unused.push(term.to_string());
        }
    }
    println!(
        "\n-- glossary 里定义但正文未再出现的术语：{} 个",
        unused.len()
    );
    for t in unused.iter().take(limit) {
        println!("  {t}");
    }

    let mut repeated: Vec<(&String, &BTreeSet<String>)> =
        numbers.iter().filter(|(_, v)| v.len() >= 3).collect();
    repeated.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    println!("\n-- 跨篇重复数值（≥3 篇）：{} 个", repeated.len());
    for (num, docs) in repeated.iter().take(limit) {
        println!("  {num} → {} 篇", docs.len());
    }
    println!("\n报告完（不阻断；阻断判据见 `xtask doc-check` D1–D4）");
    0
}

fn frontmatter_kind(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    for line in lines {
        let l = line.trim_end();
        if l == "---" {
            break;
        }
        if let Some(v) = l.strip_prefix("kind:") {
            return Some(v.trim().trim_matches('"').trim_matches('\'').to_string());
        }
    }
    None
}

/// 去掉行内 markdown 修饰，只为数句子长度。
fn strip_md(s: &str) -> String {
    let mut out = String::new();
    let mut tick = false;
    for ch in s.chars() {
        if ch == '`' {
            tick = !tick;
            continue;
        }
        if !tick && matches!(ch, '*' | '_' | '[' | ']' | '(' | ')' | '#' | '>') {
            continue;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_is_read_from_frontmatter() {
        let text = "---\nkind: contract\nowner: x\nreview_when: y\n---\n\n# A\n";
        assert_eq!(frontmatter_kind(text).as_deref(), Some("contract"));
        assert_eq!(frontmatter_kind("# A\n").as_deref(), None);
    }

    #[test]
    fn strip_md_drops_markup() {
        assert_eq!(strip_md("**粗** 与 `code`"), "粗 与 code");
    }
}
