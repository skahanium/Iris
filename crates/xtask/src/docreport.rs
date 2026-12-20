//! 文档治理报告（不阻断；`docs/writing.md` §4 的「报告」类判据）。
//!
//! 与 `doc-check` 的阻断判据 D1–D4 分开：这里只把趋势打出来，退出码恒为 0。
//!   - 句长：单句超过 80 字（writing.md 要求 40 字必须拆句，这里只报最长的）
//!   - 契约类的历史叙述词：此前 / v0.xx / 曾经 / 旧版 …
//!   - 「必须 / 不得」但没有反例的条款行
//!   - glossary 里定义但没被任何文档使用的术语
//!   - 跨篇重复的数值（同一数字出现在 ≥3 篇文档里）
//!   - 生命周期：阶段类（transient）文档清单、`review_when` 写成日期的文档
//!   - 文档内 `文件:行号` 引用：文件不存在 / 行号越界 / 路径写不全（只报，不阻断）
//!
//! 用法：cargo run -p xtask -- doc-report [--limit N]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

use crate::util;

const SENTENCE_LIMIT: usize = 80;

/// 「文件:行号」引用的目标扩展名（只认反引号内的引用，与 doc-check 的链接检查同口径）。
const LINE_REF_EXT: &str = "md|rs|ts|tsx|mjs|sh|json|yml|yaml|typ|css|toml";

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
    let mut transients: Vec<(String, String)> = Vec::new();
    let mut date_review: Vec<(String, String)> = Vec::new();
    let mut ref_problems: Vec<(String, usize, String)> = Vec::new();
    let mut self_refs: Vec<(String, usize, String)> = Vec::new();
    let history_re = Regex::new(r"此前|曾经|旧版|原写|早先|已删|不再存在").unwrap();
    let version_re = Regex::new(r"v0\.\d+(?:\.\d+)?").unwrap();
    let number_re = Regex::new(r"\d+(?:\.\d+)?\s*(?:px|ms|行|篇|项|个|张|MB|KB|%)").unwrap();
    let date_re = Regex::new(r"^[0-9]{4}[-/年][0-9]{1,2}").unwrap();
    let mut used_text = String::new();

    for p in &files {
        let rel = util::rel_posix(&root, p);
        let text = util::read(p);
        let kind = frontmatter_kind(&text);
        if kind.as_deref() == Some("transient") {
            transients.push((
                rel.clone(),
                frontmatter_field(&text, "review_when").unwrap_or_default(),
            ));
        }
        if let Some(rw) = frontmatter_field(&text, "review_when")
            && date_re.is_match(rw.trim())
        {
            date_review.push((rel.clone(), rw));
        }
        collect_line_refs(&root, p, &text, &mut ref_problems, &mut self_refs);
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

    println!();
    println!("-- 阶段类（transient）文档：{} 篇", transients.len());
    for (rel, rw) in transients.iter().take(limit) {
        println!("  {rel}（review_when：{rw}）");
    }
    if transients.is_empty() {
        println!("  当前无阶段类文档（阶段目录按维护规则 8 删除后应为空）");
    }

    println!();
    println!("-- review_when 写成日期：{} 篇", date_review.len());
    for (rel, rw) in date_review.iter().take(limit) {
        println!("  {rel}：{rw}（writing.md 要求写触发条件，不是日期）");
    }

    println!();
    println!("-- 文档内 `文件:行号` 引用问题：{} 处", ref_problems.len());
    for (rel, line, msg) in ref_problems.iter().take(limit) {
        println!("  {rel}:{line} {msg}");
    }
    if ref_problems.len() > limit {
        println!("  … 另有 {} 处", ref_problems.len() - limit);
    }

    println!();
    println!(
        "-- 指向 docs/ 自身的行号引用（易随文档编辑漂移，建议改小节锚点）：{} 处",
        self_refs.len()
    );
    for (rel, line, target) in self_refs.iter().take(limit) {
        println!("  {rel}:{line} → {target}");
    }
    if self_refs.len() > limit {
        println!("  … 另有 {} 处", self_refs.len() - limit);
    }
    println!("\n报告完（不阻断；阻断判据见 `xtask doc-check` D1–D4）");
    0
}

fn frontmatter_kind(text: &str) -> Option<String> {
    frontmatter_field(text, "kind")
}

/// 读 frontmatter 里某个字段的原始值（首行须是 `---`，到下一个 `---` 结束）。
fn frontmatter_field(text: &str, key: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let prefix = format!("{key}:");
    for line in lines {
        let l = line.trim_end();
        if l == "---" {
            break;
        }
        if let Some(v) = l.strip_prefix(prefix.as_str()) {
            return Some(v.trim().trim_matches('"').trim_matches('\'').to_string());
        }
    }
    None
}

/// 扫文档里反引号内的 `文件:行号` 引用，登记问题与「指向 docs/ 自身」的引用。
///
/// 路径解析顺序：仓库根 → 本文档所在目录。写不全的裸文件名（如 `properties.rs:134`）会被
/// 报成「路径无法解析」——证据路径必须能被机械检出。
fn collect_line_refs(
    root: &Path,
    doc: &Path,
    text: &str,
    problems: &mut Vec<(String, usize, String)>,
    self_refs: &mut Vec<(String, usize, String)>,
) {
    let re = Regex::new(&format!(
        r"`([A-Za-z0-9_./-]+\.(?:{LINE_REF_EXT})):([0-9]+(?:-[0-9]+)?(?:,[0-9]+(?:-[0-9]+)?)*)`"
    ))
    .unwrap();
    let rel_doc = util::rel_posix(root, doc);
    let doc_dir = doc.parent().unwrap_or(root);
    for (n, line) in text.lines().enumerate() {
        // 显式说明「不存在 / 已删 / 按规则 8 删除」的条目本身就是关于缺失的记录，不算漂移。
        if line.contains("不存在") || line.contains("已删") || line.contains("规则 8 删除")
        {
            continue;
        }
        for c in re.captures_iter(line) {
            let path = &c[1];
            let spec = &c[2];
            let Some(max) = max_line_of(spec) else {
                continue;
            };
            let target = [root.join(path), doc_dir.join(path)]
                .into_iter()
                .find(|p| p.is_file());
            match target {
                None => problems.push((
                    rel_doc.clone(),
                    n + 1,
                    format!("`{path}:{spec}` 路径无法解析（写全仓库相对路径）"),
                )),
                Some(t) => {
                    let total = util::read(&t).lines().count();
                    if (max as usize) > total {
                        problems.push((
                            rel_doc.clone(),
                            n + 1,
                            format!("`{path}:{spec}` 行号越界（文件共 {total} 行）"),
                        ));
                    } else if path.starts_with("docs/") || path.ends_with(".md") {
                        self_refs.push((rel_doc.clone(), n + 1, format!("{path}:{spec}")));
                    }
                }
            }
        }
    }
}

/// `12-20,30-40` → 40；解析不出来返回 None。
fn max_line_of(spec: &str) -> Option<u32> {
    let mut max = 0u32;
    for part in spec.split(',') {
        let last = part.rsplit('-').next()?;
        max = max.max(last.parse().ok()?);
    }
    Some(max)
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
    fn frontmatter_fields_are_read() {
        use std::fmt::Write as _;
        let mut text = String::new();
        writeln!(text, "---").unwrap();
        writeln!(text, "kind: contract").unwrap();
        writeln!(text, "owner: x").unwrap();
        writeln!(text, "review_when: y").unwrap();
        writeln!(text, "---").unwrap();
        writeln!(text).unwrap();
        writeln!(text, "# A").unwrap();
        assert_eq!(frontmatter_kind(&text).as_deref(), Some("contract"));
        assert_eq!(frontmatter_field(&text, "owner").as_deref(), Some("x"));
        assert_eq!(
            frontmatter_field(&text, "review_when").as_deref(),
            Some("y")
        );
        assert_eq!(frontmatter_kind("# A").as_deref(), None);
    }

    #[test]
    fn max_line_of_takes_the_largest_end() {
        assert_eq!(max_line_of("12"), Some(12));
        assert_eq!(max_line_of("12-20"), Some(20));
        assert_eq!(max_line_of("108-109,193-204"), Some(204));
        assert_eq!(max_line_of("x"), None);
    }

    #[test]
    fn line_refs_report_unresolvable_and_out_of_range() {
        use std::fmt::Write as _;
        let root = std::env::temp_dir().join(format!("iris-docreport-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        let mut a = String::new();
        writeln!(a, "x").unwrap();
        writeln!(a, "y").unwrap();
        std::fs::write(root.join("docs/a.md"), &a).unwrap();
        let mut text = String::new();
        writeln!(
            text,
            "见 `docs/a.md:2` 与 `docs/a.md:9` 与 `properties.rs:1`。"
        )
        .unwrap();
        let doc = root.join("docs/b.md");
        std::fs::write(&doc, &text).unwrap();
        let mut problems = Vec::new();
        let mut self_refs = Vec::new();
        collect_line_refs(&root, &doc, &text, &mut problems, &mut self_refs);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems.iter().any(|p| p.2.contains("行号越界")));
        assert!(problems.iter().any(|p| p.2.contains("路径无法解析")));
        assert_eq!(self_refs.len(), 1, "{self_refs:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn strip_md_drops_markup() {
        assert_eq!(strip_md("**粗** 与 `code`"), "粗 与 code");
    }
}
