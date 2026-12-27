//! 轻量 TS 扫描器（Rust 版，取代 scripts/lib/ts-scan.mjs）。
//!
//! 不依赖 TypeScript 编译器：先剥离注释与字符串（保留行号），再用正则识别 import /
//! export / 动态 import / require，以及 gfmParser / parser 构造 / 语法树调用。
//! 语义与旧 ts-scan.mjs 对齐的部分：注释与字符串文本不参与判定，行号准确。

use regex::Regex;

#[derive(Debug, Clone)]
pub struct ImportRec {
    pub line: usize,
    pub spec: String,
    pub resolved: String,
    pub type_only: bool,
}

#[derive(Debug, Clone)]
pub struct ParseCall {
    pub line: usize,
    pub call: String,
}

#[derive(Debug, Clone)]
pub struct GfmRef {
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct TreeAccess {
    pub line: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub imports: Vec<ImportRec>,
    pub unknown_dynamic: Vec<(usize, String)>,
    pub parse_calls: Vec<ParseCall>,
    pub gfm_refs: Vec<GfmRef>,
    pub lezer_parser_calls: Vec<ParseCall>,
    pub parser_exports: Vec<(usize, String)>,
    /// R7：直接访问解析树属性 `.tree`（含可选链与下标）的行号。
    pub tree_access: Vec<TreeAccess>,
}

/// 把注释替换为空格、字符串内容替换为空格（保留换行与引号位置）。
pub fn strip_ts(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(b.len());
    let n = b.len();
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        // 行注释
        if c == '/' && i + 1 < n && b[i + 1] == '/' {
            while i < n && b[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        // 块注释
        if c == '/' && i + 1 < n && b[i + 1] == '*' {
            out.push(' ');
            out.push(' ');
            i += 2;
            while i < n {
                if i + 1 < n && b[i] == '*' && b[i + 1] == '/' {
                    out.push(' ');
                    out.push(' ');
                    i += 2;
                    break;
                }
                out.push(if b[i] == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        // 模板字符串
        if c == '`' {
            out.push('"');
            i += 1;
            let mut depth = 0i32;
            while i < n {
                if b[i] == '\\' {
                    out.push(' ');
                    if i + 1 < n {
                        out.push(if b[i + 1] == '\n' { '\n' } else { ' ' });
                    }
                    i += 2;
                    continue;
                }
                if b[i] == '$' && i + 1 < n && b[i + 1] == '{' {
                    depth += 1;
                    out.push('{');
                    out.push('{');
                    i += 2;
                    continue;
                }
                if depth > 0 {
                    if b[i] == '}' {
                        depth -= 1;
                    }
                    out.push(b[i]);
                    i += 1;
                    continue;
                }
                if b[i] == '`' {
                    out.push('"');
                    i += 1;
                    break;
                }
                out.push(if b[i] == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        if c == '"' || c == '\'' {
            let q = c;
            out.push(q);
            i += 1;
            while i < n {
                if b[i] == '\\' {
                    out.push(' ');
                    out.push(' ');
                    i += 2;
                    continue;
                }
                if b[i] == q {
                    out.push(q);
                    i += 1;
                    break;
                }
                out.push(if b[i] == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out.into_iter().collect()
}

fn line_no(masked: &str, off: usize) -> usize {
    masked[..off.min(masked.len())]
        .bytes()
        .filter(|b| *b == b'\n')
        .count()
        + 1
}

fn resolve_rel(rel: &str, spec: &str) -> String {
    // normalize posix path: rel is like "shell/x.ts"
    let dir = match rel.rfind('/') {
        Some(i) => &rel[..i],
        None => "",
    };
    let mut segs: Vec<&str> = if dir.is_empty() {
        vec![]
    } else {
        dir.split('/').collect()
    };
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            p => segs.push(p),
        }
    }
    segs.join("/")
}

pub fn scan_file(rel: &str, original: &str) -> ScanResult {
    let masked = strip_ts(original);
    let mut res = ScanResult::default();

    // 收集字符串字面量起止位置（masked 中引号还在）
    let mut string_spans: Vec<(usize, usize)> = Vec::new(); // (start_quote_offset, end_quote_offset_exclusive)
    let b: Vec<char> = masked.chars().collect();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == '"' || b[i] == '\'' {
            let start = i;
            let q = b[i];
            i += 1;
            while i < b.len() {
                if b[i] == '\\' {
                    i += 2;
                    continue;
                }
                if b[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            string_spans.push((start, i));
            continue;
        }
        i += 1;
    }
    let char_off_to_byte = |off: usize| -> usize {
        // char index -> byte index in original; optimized by counting once per call
        original
            .char_indices()
            .nth(off)
            .map(|(bi, _)| bi)
            .unwrap_or(original.len())
    };
    let string_value = |start_char: usize| -> String {
        let bs = char_off_to_byte(start_char);
        let orig_chars: Vec<char> = original.chars().collect();
        // start char is quote; find matching close from span
        let mut j = start_char + 1;
        let q = orig_chars[start_char];
        let mut val = String::new();
        while j < orig_chars.len() {
            if orig_chars[j] == '\\' {
                j += 1;
                if j < orig_chars.len() {
                    val.push(orig_chars[j]);
                }
                j += 1;
                continue;
            }
            if orig_chars[j] == q {
                break;
            }
            val.push(orig_chars[j]);
            j += 1;
        }
        let _ = bs;
        val
    };

    // 找 import / export ... from "spec"：在 masked 中找 from 后的引号
    let from_re = Regex::new(r#"\bfrom\s*(?:"|')"#).unwrap();
    let parser_word = Regex::new(r"\bparser\b").unwrap();
    for m in from_re.find_iter(&masked) {
        // 找到该引号位置对应的 string_span
        let qpos = m.end() - 1;
        let span = string_spans.iter().find(|(s, _)| *s == qpos);
        let Some((s, _)) = span else { continue };
        let spec = string_value(*s);
        let line_start = masked[..m.start()].rfind('\n').map(|x| x + 1).unwrap_or(0);
        let stmt_prefix: String = masked[line_start..m.start()].chars().collect();
        let is_type = stmt_prefix.contains("import type") || stmt_prefix.contains("export type");
        // 排除动态 import 里的 from（不存在）
        let _ = &stmt_prefix;
        let resolved = if spec.starts_with("..") || spec.starts_with('.') {
            resolve_rel(rel, &spec)
        } else {
            spec.clone()
        };
        let lezer_parser = spec.starts_with("@lezer/") && parser_word.is_match(&stmt_prefix);
        let imp_line = line_no(&masked, m.start());
        if lezer_parser {
            // masked 会抹掉字符串内容，故 @lezer/* 的 spec 只能从 ImportRec 取；
            // 「具名 parser」在 masked 的语句前缀里判定（代码部分未被抹）。
            res.lezer_parser_calls.push(ParseCall {
                line: imp_line,
                call: format!("import {{ parser }} from \"{spec}\""),
            });
        }
        res.imports.push(ImportRec {
            line: imp_line,
            spec,
            resolved,
            type_only: is_type,
        });
    }
    // side-effect import "x"
    let side_re = Regex::new(r#"\bimport\s*(?:"|')"#).unwrap();
    for m in side_re.find_iter(&masked) {
        let qpos = m.end() - 1;
        if let Some((s, _)) = string_spans.iter().find(|(st, _)| *st == qpos) {
            let spec = string_value(*s);
            let resolved = if spec.starts_with("..") || spec.starts_with('.') {
                resolve_rel(rel, &spec)
            } else {
                spec.clone()
            };
            res.imports.push(ImportRec {
                line: line_no(&masked, m.start()),
                spec,
                resolved,
                type_only: false,
            });
        }
    }
    // dynamic import(...)
    let dyn_re = Regex::new(r#"\bimport\s*\(\s*(?:"|')"#).unwrap();
    for m in dyn_re.find_iter(&masked) {
        let qpos = m.end() - 1;
        if let Some((s, _)) = string_spans.iter().find(|(st, _)| *st == qpos) {
            let spec = string_value(*s);
            let resolved = if spec.starts_with("..") || spec.starts_with('.') {
                resolve_rel(rel, &spec)
            } else {
                spec.clone()
            };
            res.imports.push(ImportRec {
                line: line_no(&masked, m.start()),
                spec,
                resolved,
                type_only: false,
            });
        }
    }
    // dynamic import(non-literal) -> unknown
    let dyn_any = Regex::new(r#"\bimport\s*\(\s*[^"')\s]"#).unwrap();
    for m in dyn_any.find_iter(&masked) {
        // skip if followed by quote (handled)
        res.unknown_dynamic.push((
            line_no(&masked, m.start()),
            "dynamic import(<non-literal>)".into(),
        ));
    }
    // require("x")
    let req_re = Regex::new(r#"\brequire\s*\(\s*(?:"|')"#).unwrap();
    for m in req_re.find_iter(&masked) {
        let qpos = m.end() - 1;
        if let Some((s, _)) = string_spans.iter().find(|(st, _)| *st == qpos) {
            let spec = string_value(*s);
            let resolved = if spec.starts_with("..") || spec.starts_with('.') {
                resolve_rel(rel, &spec)
            } else {
                spec.clone()
            };
            res.imports.push(ImportRec {
                line: line_no(&masked, m.start()),
                spec,
                resolved,
                type_only: false,
            });
        }
    }

    // gfmParser identifier refs (masked text excludes strings & comments)
    for m in Regex::new(r"\bgfmParser\b").unwrap().find_iter(&masked) {
        res.gfm_refs.push(GfmRef {
            line: line_no(&masked, m.start()),
        });
    }
    // parse calls: gfmParser.parse( / syntaxTree( / ensureSyntaxTree( / .parse(
    for m in Regex::new(r"\b(?:gfmParser|syntaxTree|ensureSyntaxTree)\s*(?:\.\s*parse)?\s*\(")
        .unwrap()
        .find_iter(&masked)
    {
        res.parse_calls.push(ParseCall {
            line: line_no(&masked, m.start()),
            call: m.as_str().trim().to_string(),
        });
    }
    // R7（v0.15.0 阶段 4）：直接访问解析树 `.tree`（含可选链 `?.tree`）。
    // masked 已剥离注释与字符串，不会误伤文档注释里写的 `.tree`。
    for m in Regex::new(r"\.\s*tree\b").unwrap().find_iter(&masked) {
        res.tree_access.push(TreeAccess {
            line: line_no(&masked, m.start()),
        });
    }
    // 下标访问 `obj["tree"]` / `obj['tree']`：字符串内容在 masked 中被抹空，改扫原文；
    // 行号按原文自己算（masked 的字节长度与原文不同）。
    for m in Regex::new(r#"\[\s*(?:"tree"|'tree')\s*\]"#)
        .unwrap()
        .find_iter(original)
    {
        let line = original[..m.start().min(original.len())]
            .bytes()
            .filter(|b| *b == b'\n')
            .count()
            + 1;
        res.tree_access.push(TreeAccess { line });
    }
    // parser construction: import { parser } from "@lezer/..."（见上方 from-import 收集，
    // masked 会抹掉 spec 字符串，故不能用 masked 直接匹配 @lezer/）/ parser.configure(
    for m in Regex::new(r"\.\s*configure\s*\(")
        .unwrap()
        .find_iter(&masked)
    {
        let line = line_no(&masked, m.start());
        res.lezer_parser_calls.push(ParseCall {
            line,
            call: "parser.configure".into(),
        });
    }
    res
}
