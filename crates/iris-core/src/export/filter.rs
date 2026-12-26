//! M3 S2 导出过滤器（spec §2.7/§2.8，ADR-0016）。
//!
//! 两阶段（v0.32「编号同源」原则：一切显示编号取 S1 解析层计数）：
//! 1. **编译期** `expand_embeds`：递归展开嵌入（跨文档可，环防护），悬空占位。
//! 2. **渲染期** `filter_markdown`：对编译稿重解析（全局计数）后按 span 改写——
//!    块 ID 锚点/剥离、同文档链接改 `#id`、跨文档块引用/文档链接降级括注、
//!    交叉引用（docx=REF 域 + 自设书签；typst=内链 + label）、题注编号写入、
//!    脚注重复引用归并（同号、页底不重复）、图片预物化、callout → fenced div、
//!    mermaid → SVG 资源图、HTML 合并表自转换。
//!
//! 编号（「图 N」「表 N」「N.N」）直接写入产物文本，编辑器/导出/解析层
//! 共享同一计数结果；锚点用 label（typst）/自设书签（docx）承载，不依赖
//! pandoc 的哈希书签。悬空引用按 §3.4：目标名 + 「目标已删除」，不生成死链。
//!
//! **边界（spec §2.9 / 铁律 2）**：一切按文档内容读盘的路径都走
//! `path::resolve_existing_nfc`（不跟随符号链接、不得越出 vault）；图片目标
//! 先物化到导出临时目录再以 bare 名引用，因此 Pandoc 永远看不到 vault 路径、
//! 也永远不会去下载远程图片（`--resource-path` 只指向临时目录）。
//! 无法解析的图片（远程 / 越界 / 缺失）降级为可见占位 `〔图片未导出：target〕`。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::error::CoreError;
use crate::parser::{
    BlockKind, CrossrefKind, TableDialect, heading_plain_text, is_valid_block_id, parse_doc,
};
use crate::path::{is_md, normalize_nfc, resolve_existing_nfc};
use crate::properties::PropertyValue;
use crate::resolver::decode_destination_path;
use crate::syntax::model::{AutolinkKind, ConstructPayload};
use crate::syntax::registry::ConstructId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTarget {
    Docx,
    Typst,
}

/// mermaid 预渲染资源（key = 围栏源码的内容哈希 `mm-<fnv1a64>`；value = `<svg>` 文本）。
///
/// key 用内容哈希而非块地址：块地址是位置型瞬时地址，嵌入展开会改变它，
/// 而外壳（`export_assets_get`）与过滤器必须对同一批围栏算出同一组 key。
#[derive(Debug, Clone)]
pub struct ExportAsset {
    pub key: String,
    pub svg: String,
}

/// 渲染期上下文。
pub struct FilterCtx<'a> {
    pub root: &'a Path,
    pub target: ExportTarget,
    pub assets: &'a [ExportAsset],
    /// 物化资源（图片 / mermaid SVG）落盘目录（导出临时目录，非 vault）
    pub resource_dir: &'a Path,
    /// 是否在产物中写章节编号（v0.8.0，spec v0.45 §2.8）。
    ///
    /// 缺省 `false`（偏好默认关）。只作用于**章**编号线：关闭时不写标题编号、
    /// `[@sec:id]` 写目标标题文字（与 `{-}` 目标同一分支）；图/表题注编号不受影响。
    pub numbering: bool,
}

fn apply_replacements(
    text: &str,
    mut repls: Vec<(usize, usize, String)>,
) -> Result<String, CoreError> {
    repls.sort_by_key(|(s, _, _)| *s);
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for (start, end, replacement) in repls {
        if start < cursor {
            return Err(CoreError::ExportFailed(format!(
                "过滤器替换区间重叠：{start}..{end}"
            )));
        }
        out.push_str(&text[cursor..start]);
        out.push_str(&replacement);
        cursor = end.max(start);
    }
    out.push_str(&text[cursor.min(text.len())..]);
    Ok(out)
}

/// 在 `text`（对应原文 `[base, base+len)`）内应用一组替换：用于「容器区域内先
/// 应用子替换、再整体包壳」（callout 内含交叉引用/图片/脚注等）。
fn apply_replacements_in(
    region: &str,
    base: usize,
    repls: &[(usize, usize, String)],
) -> Result<String, CoreError> {
    let shifted: Vec<(usize, usize, String)> = repls
        .iter()
        .filter(|(s, e, _)| *s >= base && *e <= base + region.len())
        .map(|(s, e, t)| (s - base, e - base, t.clone()))
        .collect();
    apply_replacements(region, shifted)
}

/// `line` 上若是以非 1 开始的有序列表标记（CommonMark 规定它不能打断段落），
/// 返回分隔符 `.` / `)` 的字节下标；已允许打断段落的 `1.` / `1)` 返回 None。
///
/// 跳过引用前缀（`> ` 链）与前导 ≤3 空格，覆盖 `> 2. 二` / 列表项续行等容器形态。
fn ordered_marker_delim(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    let mut i = 0usize;
    loop {
        let mut j = i;
        let mut spaces = 0usize;
        while j < b.len() && b[j] == b' ' && spaces < 3 {
            j += 1;
            spaces += 1;
        }
        if j < b.len() && b[j] == b'>' {
            j += 1;
            if j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                j += 1;
            }
            i = j;
            continue;
        }
        i = j;
        break;
    }
    let digits = i;
    while i < b.len() && b[i].is_ascii_digit() && i - digits < 9 {
        i += 1;
    }
    if i == digits || i >= b.len() || (b[i] != b'.' && b[i] != b')') {
        return None;
    }
    if i + 1 >= b.len() || (b[i + 1] != b' ' && b[i + 1] != b'\t') {
        return None;
    }
    let value: u64 = line[digits..i].parse().ok()?;
    (value != 1).then_some(i)
}

/// 按 IR 的 `paragraph` 构造，把段落续行里的非 1 有序列表标记转义，避免 Pandoc 的
/// `+lists_without_preceding_blankline` 把它拆成列表（spec §2.8，如 `段落\n2. 二`）。
fn escape_paragraph_list_interruptions(
    text: &str,
    syntax: &crate::syntax::model::SyntaxModel,
    repls: &mut Vec<(usize, usize, String)>,
) {
    for c in syntax
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Paragraph)
    {
        let mut line_start = match text[c.start_byte..c.end_byte].find('\n') {
            Some(rel) => c.start_byte + rel + 1,
            None => continue,
        };
        while line_start < c.end_byte {
            let line_end = text[line_start..c.end_byte]
                .find('\n')
                .map(|rel| line_start + rel)
                .unwrap_or(c.end_byte);
            let line = &text[line_start..line_end];
            if let Some(delim) = ordered_marker_delim(line) {
                let at = line_start + delim;
                if !overlaps_any_repl(repls, at, at + 1) {
                    repls.push((at, at + 1, format!("\\{}", &text[at..at + 1])));
                }
            }
            if line_end >= c.end_byte {
                break;
            }
            line_start = line_end + 1;
        }
    }
}

/// 把一条裸自动链接 span 重写为显式内联链接（与 (11a) 同一替换形态）。
fn autolink_replacement(raw: &str, url: &str) -> String {
    let display = raw
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]");
    let dest = percent_encode_dest(url);
    format!("[{display}](<{dest}>)")
}

/// 对 `text`（原文坐标 `base..base+text.len()`）内的裸自动链接做重写；用于表题注这类
/// 被整块替换、会跳过 (11a) 的区间（reader 不再自带 bare autolink）。
fn rewrite_autolinks_in_range(
    text: &str,
    base: usize,
    syntax: &crate::syntax::model::SyntaxModel,
) -> String {
    let end = base + text.len();
    let mut repls: Vec<(usize, usize, String)> = Vec::new();
    for c in &syntax.constructs {
        if c.id != ConstructId::Autolink || c.start_byte < base || c.end_byte > end {
            continue;
        }
        let ConstructPayload::Autolink { url, kind } = &c.payload else {
            continue;
        };
        if *kind != AutolinkKind::Bare {
            continue;
        }
        let from = c.start_byte - base;
        let to = c.end_byte - base;
        repls.push((from, to, autolink_replacement(&text[from..to], url)));
    }
    apply_replacements(text, repls).unwrap_or_else(|_| text.to_string())
}

/// FNV-1a 64：mermaid key 与物化文件名的稳定哈希（无外部依赖）。
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// 读取 vault 内文本（spec §2.9：不跟随符号链接、不得越出 vault；仅 `.md`）。
/// 绝对路径、`..` 逃逸、符号链接、非 `.md` 一律视为不可读（返回 None）。
fn read_vault_text(root: &Path, rel: &str) -> Option<String> {
    let decoded = decode_destination_path(rel);
    if !is_md(&decoded) {
        return None;
    }
    read_vault_bytes(root, &decoded).and_then(|b| String::from_utf8(b).ok())
}

/// 读取 vault 内二进制（图片物化用）；路径口径同上。
fn read_vault_bytes(root: &Path, rel: &str) -> Option<Vec<u8>> {
    let root_str = root.to_str()?;
    let abs = resolve_existing_nfc(root_str, rel).ok()??;
    std::fs::read(abs).ok()
}

/// 取 mermaid 围栏的**裸源码**（剥掉开栏 ` ```mermaid ` 与闭合围栏）。
/// 外壳与过滤器共用：外壳把裸源码交给 mermaid，过滤器按裸源码算 key。
fn mermaid_body(block_text: &str) -> Option<String> {
    let first_nl = block_text.find('\n')?;
    let open = block_text[..first_nl].trim_start();
    let ch = if open.starts_with("```") {
        '`'
    } else if open.starts_with("~~~") {
        '~'
    } else {
        return None;
    };
    let open_len = open.chars().take_while(|c| *c == ch).count();
    if open_len < 3
        || !open[open_len..]
            .trim_start()
            .to_lowercase()
            .starts_with("mermaid")
    {
        return None;
    }
    let rest = &block_text[first_nl + 1..];
    let trimmed = rest.trim_end_matches(['\n', '\r']);
    // 闭合围栏：同字符、长度不短于开栏、且其后无内容（与 CommonMark / comrak 同口径，
    // 也与编辑器 longform.ts 的围栏判定一致）。
    match trimmed.rfind('\n') {
        Some(i) => {
            let close = trimmed[i + 1..].trim();
            let close_len = close.chars().take_while(|c| *c == ch).count();
            if close_len >= open_len && close[close_len..].trim().is_empty() {
                Some(trimmed[..i].trim().to_string())
            } else {
                Some(trimmed.trim().to_string())
            }
        }
        None => Some(trimmed.trim().to_string()),
    }
}

/// mermaid 资源 key：裸源码的 FNV-1a 64（16 位十六进制）；同源码第 n 次出现带 `-n`。
fn mermaid_key(body: &str, occurrence: usize) -> String {
    let h = fnv1a64(body.as_bytes());
    if occurrence <= 1 {
        format!("mm-{h:016x}")
    } else {
        format!("mm-{h:016x}-{occurrence}")
    }
}

/// 只读 IPC 数据源：mermaid 围栏清单（key=内容哈希，source=**裸源码**，不含围栏）。
pub fn mermaid_sources(text: &str) -> Vec<(String, String)> {
    mermaid_sources_of(&parse_doc(text))
}

/// 同 `mermaid_sources`，但吃已解析的结果（调用方已有时避免重复 `parse_doc`）。
pub fn mermaid_sources_of(parsed: &crate::parser::ParsedDoc) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for b in &parsed.blocks {
        if b.kind != BlockKind::Code {
            continue;
        }
        let Some(body) = mermaid_body(&b.text) else {
            continue;
        };
        let n = seen.entry(body.clone()).or_insert(0);
        *n += 1;
        out.push((mermaid_key(&body, *n), body));
    }
    out
}

/// 与过滤器同口径的清单：先展开嵌入（跨文档嵌入的 mermaid 也要预渲染）。
pub fn mermaid_sources_in(
    root: &Path,
    doc_path: &str,
    text: &str,
) -> Result<Vec<(String, String)>, CoreError> {
    let (compiled, pre) = expand_embeds_parsed(root, doc_path, text)?;
    Ok(match &pre {
        Some(parsed) => mermaid_sources_of(parsed),
        None => mermaid_sources(&compiled),
    })
}

/// ASCII 大小写不敏感的子串查找；返回**原串**字节偏移（不改变字节长度，
/// 因此可安全用于切原串——`to_lowercase()` 对 `İ`/`ẞ` 等字符会改变字节长度）。
fn find_ci(haystack: &str, needle_lower: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    (0..=h.len() - n.len()).find(|&i| {
        h[i..i + n.len()]
            .iter()
            .zip(n)
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
    })
}

fn find_ci_last(haystack: &str, needle_lower: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    (0..=h.len() - n.len()).rev().find(|&i| {
        h[i..i + n.len()]
            .iter()
            .zip(n)
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
    })
}

/// 解析 HTML 属性值（支持 `name="v"` / `name='v'` / `name=v`；要求属性名前是空白，
/// 避免 `data-colspan="2"` 误匹配 `colspan`）。
fn attr_usize(tag: &str, name: &str) -> Option<usize> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0usize;
    while let Some(i) = lower[from..].find(name) {
        let abs = from + i;
        let before_ok = abs == 0 || lower.as_bytes()[abs - 1].is_ascii_whitespace();
        let after = lower[abs + name.len()..].trim_start();
        if before_ok && after.starts_with('=') {
            let v = after[1..].trim_start();
            let val = if let Some(r) = v.strip_prefix('"') {
                r.split('"').next()?
            } else if let Some(r) = v.strip_prefix('\'') {
                r.split('\'').next()?
            } else {
                v.split(|c: char| c.is_ascii_whitespace() || c == '>')
                    .next()
                    .unwrap_or("")
            };
            return val.trim().parse::<usize>().ok();
        }
        from = abs + name.len();
    }
    None
}

/// 去 HTML 标签（属性值内的 `>` 不算标签结束）。
fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        if inside {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == '>' => inside = false,
                None => {}
            }
        } else if c == '<' {
            inside = true;
            quote = None;
        } else {
            out.push(c);
        }
    }
    out
}

/// HTML 实体解码（spec §2.7 v0.38；v0.11.22 用完整命名实体表）。
///
/// `entities` 是 MIT 的静态数据 crate（comrak 已把它作为 build-dependency 锁定在
/// 1.0.1）；这里用 `OnceLock<HashMap>` 查表，避免每个单元格线性扫 2k 项。
/// 数字实体拒绝 0（NUL）、孤立代理项与越界码点；未知命名实体按 HTML 语义保留字面。
fn entity_map() -> &'static std::collections::HashMap<&'static str, &'static str> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static str>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        entities::ENTITIES
            .iter()
            .map(|e| (e.entity, e.characters))
            .collect()
    })
}

fn decode_entities(s: &str) -> Result<String, CoreError> {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(semi) = s[i..].find(';').map(|k| i + k)
        {
            let name = &s[i + 1..semi];
            let token = &s[i..=semi];
            if let Some(chars) = entity_map().get(token) {
                out.push_str(chars);
                i = semi + 1;
                continue;
            }
            let numeric = name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()));
            if let Some(code) = numeric {
                if code == 0 || (0xd800..=0xdfff).contains(&code) || code > 0x10ffff {
                    return Err(CoreError::ExportFailed(format!(
                        "HTML 表格实体越界：{token}"
                    )));
                }
                let Some(c) = char::from_u32(code) else {
                    return Err(CoreError::ExportFailed(format!(
                        "HTML 表格实体越界：{token}"
                    )));
                };
                out.push(c);
                i = semi + 1;
                continue;
            }
        }
        let ch_len = s[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        out.push_str(&s[i..i + ch_len]);
        i += ch_len;
    }
    Ok(out)
}

/// Typst 标记转义（内容块内 `#`/`*`/`_`/`` ` ``/`$`/`<`/`@`/`[`/`]`/`~`/`\` 均有语义）。
fn escape_typst(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for (idx, line) in s.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let first = line.chars().next();
        if matches!(first, Some('-') | Some('+') | Some('=') | Some('/')) {
            out.push('\\');
        }
        for c in line.chars() {
            match c {
                '\\' | '#' | '*' | '_' | '`' | '$' | '<' | '>' | '@' | '[' | ']' | '~' => {
                    out.push('\\');
                    out.push(c);
                }
                _ => out.push(c),
            }
        }
    }
    out
}

/// XML 文本转义（docx 单元格）。
fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// 由图片 path span 反推 `![alt](target)` 的整体 span（标准图片语法）。
fn image_raw_span(text: &str, path_start: usize, path_end: usize) -> Option<(usize, usize)> {
    let head = text[..path_start].rfind("](")?;
    let start = text[..head].rfind("![")?;
    let tail = text[path_end..].find(')')?;
    Some((start, path_end + tail + 1))
}

// ==================== 编译期：嵌入展开 ====================

/// 递归展开嵌入（spec §2.7：解析目标并展开，跨文档可）。
/// 悬空嵌入占位 `〔缺失嵌入：path〕`（§3.4）；环路与超深按占位处理。
pub fn expand_embeds(root: &Path, doc_path: &str, text: &str) -> Result<String, CoreError> {
    expand_embeds_parsed(root, doc_path, text).map(|(compiled, _)| compiled)
}

/// 同 `expand_embeds`，但**无嵌入时**附带顶层已解析的 `ParsedDoc`。
///
/// 顶层 `expand_embeds_inner` 本来就要 `parse_doc(text)` 一次；没有嵌入链接时替换集为空，
/// `apply_replacements` 返回的编译稿与原文逐字节相同，那份解析结果对下游
/// （`filter_markdown` / `mermaid_sources`）完全可用——省掉同一份文本的第二次整篇解析。
/// 有嵌入时编译稿与原文不同，返回 `None`，调用方自行重新解析（正确性优先）。
pub fn expand_embeds_parsed(
    root: &Path,
    doc_path: &str,
    text: &str,
) -> Result<(String, Option<crate::parser::ParsedDoc>), CoreError> {
    let mut visited: BTreeSet<String> = BTreeSet::new();
    visited.insert(normalize_nfc(doc_path));
    expand_embeds_inner(root, text, &mut visited, 0)
}

fn expand_embeds_inner(
    root: &Path,
    text: &str,
    visited: &mut BTreeSet<String>,
    depth: usize,
) -> Result<(String, Option<crate::parser::ParsedDoc>), CoreError> {
    const MAX_DEPTH: usize = 4;
    let parsed = crate::syntax::build::parse_document(text, true);
    let mut repls = Vec::new();
    for link in &parsed.links {
        if !link.embed {
            continue;
        }
        let path = link.target.split('#').next().unwrap_or("").to_string();
        let frag = link
            .target
            .split_once('#')
            .map(|(_, f)| f.to_string())
            .unwrap_or_default();
        let block = parsed
            .blocks
            .get(link.block_index)
            .ok_or_else(|| CoreError::ExportFailed("嵌入块定位失败".into()))?;
        let (start, end) = (block.start_byte, block.end_byte);
        if depth >= MAX_DEPTH {
            repls.push((start, end, format!("〔嵌入过深：{path}〕")));
            continue;
        }
        let decoded = decode_destination_path(&path);
        let nfc = normalize_nfc(&decoded);
        if visited.contains(&nfc) {
            repls.push((start, end, format!("〔循环嵌入：{path}〕")));
            continue;
        }
        // spec §2.9：读取不得越出 vault、不跟随符号链接；不可读一律占位。
        let Some(target_text) = read_vault_text(root, &path) else {
            repls.push((start, end, format!("〔缺失嵌入：{path}〕")));
            continue;
        };
        visited.insert(nfc.clone());
        let (sub, sub_pre) = expand_embeds_inner(root, &target_text, visited, depth + 1)?;
        visited.remove(&nfc);
        // 被嵌入文档自己的解析结果：深度 > 0 的 `expand_embeds_inner` 在无嵌入时已带回来，
        // 否则这里重新解析（`sub` 是展开后的文本，与原文可能不同）。
        let sub_owned;
        let sub_parsed = match &sub_pre {
            Some(p) => p,
            None => {
                sub_owned = parse_doc(&sub);
                &sub_owned
            }
        };
        // 块级嵌入（`note.md#^id`）只内联该块；整篇嵌入内联正文（去 frontmatter）。
        let body = match frag.strip_prefix('^').filter(|id| is_valid_block_id(id)) {
            Some(id) => sub_parsed
                .blocks
                .iter()
                .find(|b| b.block_id.as_ref().is_some_and(|s| s.id == id))
                .map(|b| sub[b.start_byte.min(sub.len())..b.end_byte.min(sub.len())].trim())
                .map(str::to_string),
            None => Some(
                sub[sub_parsed.body_offset.min(sub.len())..]
                    .trim()
                    .to_string(),
            ),
        };
        match body {
            Some(body) if !body.is_empty() => repls.push((start, end, body)),
            _ => repls.push((start, end, format!("〔缺失嵌入：{path}〕"))),
        }
    }
    if repls.is_empty() {
        // 无嵌入：编译稿与原文逐字节相同（`apply_replacements` 对空集返回 `text[0..]`），
        // 本层已解析的结果直接交出去——顶层给 `filter_markdown` / `mermaid_sources`，
        // 递归层给调用方的 `sub_parsed`（被嵌入文档同样省掉一次重复解析）。
        return Ok((text.to_string(), Some(parsed)));
    }
    Ok((apply_replacements(text, repls)?, None))
}

// ==================== 渲染期 ====================

/// docx 侧 REF 域书签名（Word 名不含 `:`；字母开头）。
fn ref_bookmark(kind: &str, id: &str) -> String {
    let cleaned: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("rf_{kind}_{cleaned}")
}

fn raw_openxml(inner: &str) -> String {
    format!("`{inner}`{{=openxml}}")
}

fn bm_start(n: u32, name: &str) -> String {
    raw_openxml(&format!(
        "<w:bookmarkStart w:id=\"{n}\" w:name=\"{name}\"/>"
    ))
}

fn bm_end(n: u32) -> String {
    raw_openxml(&format!("<w:bookmarkEnd w:id=\"{n}\"/>"))
}

fn fld_ref(name: &str, cached: &str) -> String {
    raw_openxml(&format!(
        "<w:fldSimple w:instr=\" REF {name} \\h \">{cached}</w:fldSimple>"
    ))
}

/// 渲染期过滤：对编译稿做 span 改写，产出目标格式的 Pandoc Markdown。
pub fn filter_markdown(text: &str, ctx: &FilterCtx<'_>) -> Result<String, CoreError> {
    filter_markdown_with(text, ctx, None).map(|(out, _)| out)
}

/// 同 `filter_markdown`，但吃已解析的输入、返回产物的解析结果。
///
/// - `pre`：`expand_embeds_parsed` 在无嵌入时交回的顶层解析结果，省掉一次整篇 `parse_doc`；
/// - 返回的 `ParsedDoc` 是**产物**的解析结果——`verify_images_materialized` 的收尾校验
///   与 PDF 侧的 `collect_resources` 此前各自把同一份产物解析一遍。
fn filter_markdown_with(
    text: &str,
    ctx: &FilterCtx<'_>,
    pre: Option<&crate::parser::ParsedDoc>,
) -> Result<(String, crate::parser::ParsedDoc), CoreError> {
    let owned;
    let parsed = match pre {
        Some(p) => p,
        None => {
            owned = crate::syntax::build::parse_document(text, true);
            &owned
        }
    };
    let dialect = &parsed.dialect;
    let syntax = parsed.syntax.as_ref().expect("filter 需要语法模型");

    // 同文档块引用集合（`#^id` 形态）
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    for link in &parsed.links {
        let (path, frag) = link
            .target
            .split_once('#')
            .unwrap_or((link.target.as_str(), ""));
        if path.is_empty()
            && let Some(id) = frag.strip_prefix('^')
            && is_valid_block_id(id)
        {
            referenced.insert(id.to_string());
        }
    }

    let mut repls: Vec<(usize, usize, String)> = Vec::new();
    // docx 书签 id 从高位起，避开 Pandoc 自增的小整数 id；书签名去重（重复 id
    // 只让首个生效，与交叉引用「取首个」同口径）。
    let mut openxml_id: u32 = 1_000_000;
    let mut used_bookmarks: BTreeSet<String> = BTreeSet::new();

    // —— (0a) 标题块与文档元数据（frontmatter title/authors/date）——
    // v0.12.0 收口（ADR-0044 决定 3）：Iris 无法忠实表示 frontmatter 时**不进入
    // reader**——实测「顶层缩进行」这类形状 Iris 记为 `unsupported`（不是 `error`），
    // 而 Pandoc 的 YAML 解析直接报错、整篇导出失败。触发条件因此取「解析出错 **或**
    // 含 unsupported 条目」。剥离该区间，正文照常导出：Typst 标题块仍按源文本注入，
    // 只有 docx 的标题/作者元数据会退化。未闭合 frontmatter 的 `body_offset == 0`，
    // 整篇按正文处理，无需剥离。
    let fm = crate::properties::parse(text, parsed.body_offset);
    let fm_broken =
        parsed.body_offset > 0 && (fm.error.is_some() || fm.entries.iter().any(|e| e.unsupported));
    if fm_broken {
        repls.push((0, parsed.body_offset, String::new()));
    }
    if ctx.target == ExportTarget::Typst
        && let Some(meta) = frontmatter_title_meta(text, parsed.body_offset)
    {
        repls.push((
            parsed.body_offset,
            parsed.body_offset,
            typst_title_block(&meta),
        ));
    }
    if ctx.target == ExportTarget::Docx && !fm_broken {
        // Pandoc 只认 `author`：把 `authors` 键改名，让 docx 标题块与 PDF 对齐。
        if let Some(entry) = fm
            .entries
            .iter()
            .find(|e| e.key == "authors" && !e.unsupported)
            && !fm.entries.iter().any(|e| e.key == "author")
        {
            let key_end = entry.entry_span.0 + entry.key.len();
            if text[entry.entry_span.0..key_end] == *entry.key {
                repls.push((entry.entry_span.0, key_end, "author".to_string()));
            }
        }
    }

    // —— (0) 图片预物化：把 vault 内图片拷进导出临时目录并改写为 bare 名，
    //    使 Pandoc 永远看不到 vault 路径、也不会去下载远程图片（铁律 2 / §2.9）。
    let figure_spans: Vec<(usize, usize)> = dialect
        .figures
        .iter()
        .map(|f| (f.start_byte, f.end_byte))
        .collect();
    let materialized = materialize_images(ctx, parsed, text, &figure_spans, &mut repls)?;

    // —— (1) 块 ID：独立 trailer 行整行删；被引用块包锚点 ——
    for b in &parsed.blocks {
        let Some(id_span) = &b.block_id else {
            continue;
        };
        let ls = line_start_of(text, id_span.start_byte);
        let le = text[id_span.end_byte..]
            .find('\n')
            .map(|i| id_span.end_byte + i + 1)
            .unwrap_or(text.len());
        let standalone = text[ls..id_span.start_byte].trim().is_empty()
            && text[id_span.end_byte..le].trim().is_empty();
        if standalone {
            repls.push((ls, le, String::new()));
        } else {
            repls.push((id_span.start_byte, id_span.end_byte, String::new()));
        }
        if referenced.contains(&id_span.id) {
            repls.push((
                b.start_byte,
                b.start_byte,
                format!("::: {{#{}}}\n", id_span.id),
            ));
            repls.push((b.end_byte, b.end_byte, "\n:::".to_string()));
        }
    }

    // —— (2) 同文档 `#^id` 链接 → `#id` ——
    for link in &parsed.links {
        let (path, frag) = link
            .target
            .split_once('#')
            .unwrap_or((link.target.as_str(), ""));
        let Some(id) = frag.strip_prefix('^') else {
            continue;
        };
        if !path.is_empty() || !is_valid_block_id(id) {
            continue;
        }
        let new_raw = link.raw.replace(&link.target, &format!("#{id}"));
        repls.push((link.start_byte, link.end_byte, new_raw));
    }

    // —— (3) 跨文档 md 链接 → 降级括注（spec §2.7：快照 + 出处括注） ——
    for link in &parsed.links {
        let (path, frag) = link
            .target
            .split_once('#')
            .unwrap_or((link.target.as_str(), ""));
        if path.is_empty() || !is_md(path) || link.embed {
            continue;
        }
        let replacement = resolve_doc_link(ctx.root, &normalize_nfc(path), frag, &link.text)?;
        repls.push((link.start_byte, link.end_byte, replacement));
    }

    // —— (4) 交叉引用 ——
    for r in &dialect.crossrefs {
        let kind_str = match r.kind {
            CrossrefKind::Fig => "fig",
            CrossrefKind::Tbl => "tbl",
            CrossrefKind::Sec => "sec",
        };
        let replacement = if r.dangling {
            format!("{}（目标已删除）", r.target_id)
        } else if r.number_label.is_none()
            || (matches!(r.kind, CrossrefKind::Sec) && !ctx.numbering)
        {
            // `{-}` 目标（spec v0.33）或章编号关闭（v0.45）：渲染标题文字
            dialect
                .headings
                .iter()
                .find(|h| h.sec_id.as_deref() == Some(r.target_id.as_str()))
                .map(|h| heading_plain_text(&parsed.blocks[h.block_index].text))
                .unwrap_or_else(|| r.target_id.clone())
        } else {
            let display = match r.kind {
                CrossrefKind::Sec => format!("{} 节", r.number_label.as_deref().unwrap_or("")),
                _ => r.number_label.clone().unwrap_or_default(),
            };
            match ctx.target {
                ExportTarget::Typst => format!("[{display}](#{kind_str}:{})", r.target_id),
                ExportTarget::Docx => {
                    let bm = ref_bookmark(kind_str, &r.target_id);
                    match r.kind {
                        // 域缓存 = 号码本体；「 节」为域外字面量
                        CrossrefKind::Sec => format!(
                            "{} 节",
                            fld_ref(&bm, r.number_label.as_deref().unwrap_or(""))
                        ),
                        _ => fld_ref(&bm, &display),
                    }
                }
            }
        };
        repls.push((r.start_byte, r.end_byte, replacement));
    }

    // —— (5) 图题注：编号写入（图 span = 图片 + 尾随属性） ——
    // raw typst figure 里的图片不在 `ParsedDoc.assets` 中，收尾校验要单独覆盖。
    let mut raw_block_images: Vec<String> = Vec::new();
    for f in &dialect.figures {
        let asset = parsed.assets.iter().find(|a| {
            a.path_start_byte.is_some_and(|ps| ps >= f.start_byte)
                && a.path_end_byte.is_some_and(|pe| pe <= f.end_byte)
        });
        let mat = asset.and_then(|a| {
            let key = (a.path_start_byte?, a.path_end_byte?);
            materialized.get(&key)
        });
        let numbered = format!("{} · {}", f.number_label, f.caption);
        let replacement = match (mat.and_then(|m| m.name.as_deref()), ctx.target) {
            (Some(src), ExportTarget::Typst) => {
                // v0.12.0：reader 关闭 implicit_figures 后，独占图片不会再被 Pandoc
                // 自动包成 figure；图题注必须显式发 raw typst figure 并挂 label，
                // 否则 `[@fig:id]` 会引用不存在的 label（spec §2.7 图题注导出映射）。
                raw_block_images.push(src.to_string());
                let raw = format!(
                    "```{{=typst}}\n#figure(\n  image(\"{src}\", alt: \"{alt}\"),\n  caption: [{cap}],\n) <fig:{id}>\n\n```\n",
                    alt = escape_typst_string(&numbered),
                    cap = escape_typst(&numbered),
                    id = f.fig_id
                );
                // v0.12.0 收口：容器内（引用块 / 列表项）续行必须带容器前缀，否则 raw 块
                // 会被 Pandoc 打出容器 → 图片静默丢失 + 字面 `#figure(...)` 垃圾 + 死链。
                let container = container_prefix_of_line(text, f.start_byte);
                if container.is_empty() {
                    raw
                } else {
                    prefix_continuation_lines(&raw, container)
                }
            }
            (Some(src), ExportTarget::Docx) => {
                let (bs, be) =
                    next_bookmark(&mut openxml_id, &mut used_bookmarks, "fig", &f.fig_id);
                format!(
                    "![]({src})\n\n::: {{custom-style=\"ImageCaption\"}}\n{bs}{}{be} · {}\n:::",
                    f.number_label, f.caption
                )
            }
            (None, _) => {
                let target = mat.map(|m| m.target.as_str()).unwrap_or("?");
                format!("〔图片未导出：{target}〕\n\n{numbered}")
            }
        };
        repls.push((f.start_byte, f.end_byte, replacement));
    }

    // —— (6) 表题注：编号写入（caption 块 span） ——
    // HTML 合并表（升格形态）在 Typst 侧没有 Pandoc 表格可供挂 caption/label：
    // 题注必须由 (10) 直接包进 `#figure(..., kind: table)`，否则 `[@tbl:id]`
    // 会生成不存在的 label（S7 真实报告首验）。此处只删题注行，编号与 label
    // 交给 HTML 表转换。docx 侧仍用书签 + 题注段落（与 GFM 表同口径）。
    for t in &dialect.tables {
        let b = &parsed.blocks[t.caption_block_index];
        let html_table = parsed.blocks[t.table_block_index].kind == BlockKind::Html;
        // 题注整块替换会覆盖 (11a) 的裸链改写；先在题注原文区间内做一次同样的重写，
        // 否则 reader 关闭 autolink_bare_uris 后题注里的 URL 会退化成纯文本（golden 表 3）。
        let caption = text[b.start_byte..b.end_byte]
            .find(&t.caption)
            .map(|rel| rewrite_autolinks_in_range(&t.caption, b.start_byte + rel, syntax))
            .unwrap_or_else(|| t.caption.clone());
        let replacement = match ctx.target {
            ExportTarget::Typst if html_table => String::new(),
            ExportTarget::Typst => format!(
                "Table: {} · {} {{#tbl:{}}}",
                t.number_label, caption, t.tbl_id
            ),
            ExportTarget::Docx => {
                let (bs, be) =
                    next_bookmark(&mut openxml_id, &mut used_bookmarks, "tbl", &t.tbl_id);
                format!(
                    "::: {{custom-style=\"ImageCaption\"}}\n{bs}{}{be} · {}\n:::",
                    t.number_label, caption
                )
            }
        };
        repls.push((b.start_byte, b.end_byte, replacement));
    }

    // —— (7) 章节编号写入标题（v0.8.0：偏好关闭时整段跳过） ——
    for h in &dialect.headings {
        if !ctx.numbering {
            break;
        }
        let Some(number) = &h.number else {
            continue;
        };
        let b = &parsed.blocks[h.block_index];
        let content_start = heading_content_start(&text[b.start_byte..b.end_byte])
            .map(|off| b.start_byte + off)
            .unwrap_or(b.start_byte);
        let insertion = match ctx.target {
            ExportTarget::Typst => format!("{number} "),
            ExportTarget::Docx => match &h.sec_id {
                // 无 `{#sec:id}` 的标题不可被 `[@sec:id]` 引用：不写书签，
                // 否则每个无锚点标题都会产出同名书签 `rf_sec_h`（OOXML 要求唯一）。
                None => format!("{number} "),
                Some(id) => {
                    let (bs, be) = next_bookmark(&mut openxml_id, &mut used_bookmarks, "sec", id);
                    format!("{bs}{number}{be} ")
                }
            },
        };
        repls.push((content_start, content_start, insertion));
    }

    // —— (8) 脚注：重复引用改为同号标记（spec §2.7：重复引用同号、页底不重复） ——
    // 首次引用保留原样由 Pandoc 生成唯一脚注；后续引用只写同号上标标记，
    // 因此页底只有一条内容、编号与解析层一致。
    let mut seen_footnotes: BTreeSet<&str> = BTreeSet::new();
    for r in &dialect.footnote_refs {
        let Some(n) = r.number else {
            continue;
        };
        if seen_footnotes.insert(r.label.as_str()) {
            continue;
        }
        let marker = match ctx.target {
            ExportTarget::Typst => typst_footnote_marker(n),
            ExportTarget::Docx => docx_footnote_marker(n),
        };
        repls.push((r.start_byte, r.end_byte, marker));
    }

    // —— (9) mermaid 围栏 → SVG 资源图（key = 裸源码内容哈希，与外壳同口径） ——
    {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for b in &parsed.blocks {
            if b.kind != BlockKind::Code {
                continue;
            }
            let Some(body) = mermaid_body(&b.text) else {
                continue;
            };
            let n = seen.entry(body.clone()).or_insert(0);
            *n += 1;
            let key = mermaid_key(&body, *n);
            let asset = ctx.assets.iter().find(|a| a.key == key).ok_or_else(|| {
                CoreError::ExportFailed(format!(
                    "mermaid 资源缺失：{key}（先经 export_assets_get 渲染并随 assets 提交）"
                ))
            })?;
            if !asset.svg.trim_start().starts_with("<svg") {
                return Err(CoreError::ExportFailed(format!(
                    "mermaid 资源非法（非 <svg>）：{key}"
                )));
            }
            std::fs::create_dir_all(ctx.resource_dir).map_err(CoreError::Io)?;
            let file_name = format!("{key}.svg");
            std::fs::write(ctx.resource_dir.join(&file_name), &asset.svg).map_err(CoreError::Io)?;
            // 引用 bare 文件名：pandoc 经 --resource-path 找；typst 经 resources map 找
            repls.push((b.start_byte, b.end_byte, format!("![]({file_name})")));
        }
    }

    // —— (10) HTML 合并表：pandoc 会把裸 HTML 表拆行丢结构（实证）；
    //    按 spec §2.7「表格合并」映射自行转换——
    //    typst → `table.cell(colspan/rowspan)`；docx → OOXML gridSpan/vMerge（含纵向续格）。
    //    Typst 侧若有表题注，则包成 `#figure(..., kind: table)` 并挂 label
    //    （与 GFM 表的 Pandoc 产物同形），否则 `[@tbl:id]` 会引用不存在的 label。
    for (index, b) in parsed.blocks.iter().enumerate() {
        if b.kind != BlockKind::Html {
            continue;
        }
        let html = b.text.trim();
        if !html.to_lowercase().starts_with("<table") {
            continue;
        }
        let caption = dialect.tables.iter().find(|t| t.table_block_index == index);
        let replacement = convert_html_table(html, ctx.target, caption)?;
        repls.push((b.start_byte, b.end_byte, replacement));
    }

    // —— (11a) 全部裸自动链接 → 显式内联链接（spec §2.8，ADR-0067）——
    // reader 不启用 `autolink_bare_uris`：scheme URL、邮箱与 `www.` 都由过滤器按
    // 语法模型的 `autolink`（Bare）span 统一窄重写，边界只认 IR（与编辑器同口径）。
    // 已被整块替换（图题注 / 表题注 / HTML 表 / mermaid）覆盖的 span 跳过。
    for c in syntax
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Autolink)
    {
        let ConstructPayload::Autolink { url, kind } = &c.payload else {
            continue;
        };
        if *kind != AutolinkKind::Bare {
            continue;
        }
        let raw = &text[c.start_byte..c.end_byte];
        if covered_by_repl(&repls, c.start_byte, c.end_byte) {
            continue;
        }
        repls.push((c.start_byte, c.end_byte, autolink_replacement(raw, url)));
    }

    // —— (11b) 围栏 info string 归一化（spec §2.8 v0.50）——
    // 用语法模型的 CodeFenced span 定位开栏行；已被整块替换覆盖的区间跳过（否则区间
    // 重叠）。callout 内部的围栏由 (11) 的内部替换机制吸收本步产出的重写。
    for c in syntax
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::CodeFenced)
    {
        let start = line_start_of(text, c.start_byte);
        let end = text[start..]
            .find('\n')
            .map(|k| start + k)
            .unwrap_or(text.len());
        if covered_by_repl(&repls, start, end) {
            continue;
        }
        if let Some(replacement) = normalize_fence_info_line(&text[start..end]) {
            repls.push((start, end, replacement));
        }
    }

    // —— (11c) 有序列表打断段落：按 IR 的 paragraph 续行转义（spec §2.8）——
    // Pandoc reader 开启 +lists_without_preceding_blankline 后会把 `段落\n2. 二` 拆成
    // 列表，而 CommonMark / comrak 只在有序列表从 1 开始时允许打断段落。只对 IR 判为
    // 段落续行的行生效；真正的列表（IR list_ordered）不受影响。
    escape_paragraph_list_interruptions(text, syntax, &mut repls);

    // —— (11) callout：已知类型 → fenced div；未知类型保持引用块（退化） ——
    // 放最后处理：区域按整行扩张会吞掉内部的交叉引用/图片/脚注/块 ID/mermaid/
    // HTML 表等改写，因此先在区域内应用子替换，再整体包 fenced div（避免区间重叠
    // 导致整篇导出失败）。
    let mut i = 0;
    while i < parsed.blocks.len() {
        let Some(c) = dialect.callouts.iter().find(|c| c.block_index == i) else {
            i += 1;
            continue;
        };
        if !c.known {
            i += 1;
            continue;
        }
        let mut start = parsed.blocks[i].start_byte;
        let mut end = parsed.blocks[i].end_byte;
        let mut j = i + 1;
        while j < parsed.blocks.len()
            && parsed.blocks[j].kind == BlockKind::QuoteParagraph
            && parsed.blocks[j].start_byte <= end + 2
        {
            end = parsed.blocks[j].end_byte;
            j += 1;
        }
        start = line_start_of(text, start);
        end = text[end..]
            .find('\n')
            .map(|k| end + k)
            .unwrap_or(text.len());
        let inner: Vec<(usize, usize, String)> = repls
            .iter()
            .filter(|(s, e, _)| *s >= start && *e <= end)
            .cloned()
            .collect();
        let rewritten = apply_replacements_in(&text[start..end], start, &inner)?;
        repls.retain(|(s, e, _)| !(*s >= start && *e <= end));
        let mut body_lines: Vec<String> = Vec::new();
        for (idx, line) in rewritten.lines().enumerate() {
            let stripped = line
                .strip_prefix('>')
                .map(|s| s.trim_start())
                .unwrap_or(line);
            if idx == 0 {
                let rest = stripped
                    .strip_prefix("[!")
                    .and_then(|r| r.find(']').map(|k| r[k + 1..].trim().to_string()))
                    .unwrap_or_default();
                if !rest.is_empty() {
                    body_lines.push(format!("**{rest}**"));
                    body_lines.push(String::new());
                }
                continue;
            }
            // 围栏 info 归一化由 (11b) 按 IR span 统一处理并被本循环的 inner 吸收；
            // 这里不得再按「含三反引号」逐行扫描（会静默吃掉首词之后的文本）。
            body_lines.push(stripped.to_string());
        }
        let replacement = format!(
            "::: {{.callout .{}}}\n{}\n:::",
            c.callout_type,
            body_lines.join("\n").trim()
        );
        repls.push((start, end, replacement));
        i = j;
    }

    // —— (12) 剥离不进入产物的构造（spec §2.7.1 导出列）——
    // HTML 注释「不导出」；未被引用的链接引用定义「不得以字面行进入产物」。用 IR span
    // 定位（不扫原文）；与既有替换有任何重叠就跳过——那些区间会被整块重写或交给 reader
    // 消费，再叠加剥离只会让 `apply_replacements` 判定重叠而硬失败。
    let referenced_labels: BTreeSet<String> = syntax
        .constructs
        .iter()
        .filter_map(|c| match &c.payload {
            ConstructPayload::Reference { label, .. } => Some(normalize_ref_label(label)),
            _ => None,
        })
        .collect();
    for c in &syntax.constructs {
        let strip = match c.id {
            ConstructId::HtmlComment => true,
            ConstructId::LinkReferenceDefinition => match &c.payload {
                ConstructPayload::ReferenceDef { label } => {
                    !referenced_labels.contains(&normalize_ref_label(label))
                }
                _ => false,
            },
            _ => false,
        };
        if strip && !overlaps_any_repl(&repls, c.start_byte, c.end_byte) {
            repls.push((c.start_byte, c.end_byte, String::new()));
        }
    }

    let out = apply_replacements(text, repls)?;
    // —— (12) 收尾校验：产物里不得残留未物化的图片目标（Pandoc 只看临时目录）——
    // 产物只解析这一次：收尾校验与 PDF 侧 `collect_resources` 共用（后者此前自己再解析一遍）。
    let out_parsed = parse_doc(&out);
    verify_images_materialized(&out_parsed, ctx.resource_dir)?;
    // raw typst figure 里的图片不在 ParsedDoc.assets 中，单独校验（不扫全文，避免
    // 代码块里的 `image("…")` 文本误判）。
    for name in &raw_block_images {
        if !ctx.resource_dir.join(name).is_file() {
            return Err(CoreError::ExportFailed(format!(
                "raw 块图片目标未物化，导出中止：{name}"
            )));
        }
    }
    Ok((out, out_parsed))
}

/// 该区间是否与既有替换**有任何重叠**（剥离类改写的安全守卫）。
fn overlaps_any_repl(repls: &[(usize, usize, String)], start: usize, end: usize) -> bool {
    repls.iter().any(|(s, e, _)| start < *e && *s < end)
}

/// 引用定义标签的匹配口径（CommonMark：大小写不敏感、内部空白折叠）。
fn normalize_ref_label(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// 该区间是否已被既有整块替换**完全**覆盖（覆盖守卫）。
///
/// 覆盖时跳过：整块替换（图题注 / 表题注 / HTML 表 / mermaid）会整体重写该区域，
/// 再叠加行内重写会让 `apply_replacements` 判定区间重叠而硬失败。
fn covered_by_repl(repls: &[(usize, usize, String)], start: usize, end: usize) -> bool {
    repls.iter().any(|(s, e, _)| start >= *s && end <= *e)
}

/// angle destination 的百分号转义：`<` `>` `"` 与空白会让 Pandoc 截断目标
/// （实测 `https://example.com/a>b` 产出 `<a href="…/a">` + 游离文本 `b>`）。
fn percent_encode_dest(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for ch in url.chars() {
        match ch {
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '"' => out.push_str("%22"),
            ' ' => out.push_str("%20"),
            '\t' => out.push_str("%09"),
            _ => out.push(ch),
        }
    }
    out
}

/// span 所在行的容器前缀（只含空白与 `>` 才算容器标记）。
fn container_prefix_of_line(text: &str, at: usize) -> &str {
    let line_start = line_start_of(text, at);
    let prefix = &text[line_start..at];
    if !prefix.is_empty() && prefix.chars().all(|c| c == '>' || c == ' ' || c == '\t') {
        prefix
    } else {
        ""
    }
}

/// 给多行替换块的**续行**补容器前缀（引用块 `> ` / 列表缩进）。
///
/// 首行前缀由 `apply_replacements` 天然保留（原文行首到 span 起点之间的文本不动）；
/// 续行必须自带前缀，否则 raw 块会被 Pandoc 打出容器，图片与 label 一起丢。
fn prefix_continuation_lines(block: &str, prefix: &str) -> String {
    let trailing_newline = block.ends_with('\n');
    let lines: Vec<&str> = block.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    let mut out = String::with_capacity(block.len() + prefix.len() * lines.len());
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
            if !(trailing_newline && i == last) {
                if line.is_empty() {
                    out.push_str(prefix.trim_end());
                } else {
                    out.push_str(prefix);
                }
            }
        }
        out.push_str(line);
    }
    out
}

/// 归一化一行围栏的 info string（spec §2.8 v0.50）：Pandoc markdown reader 不认
/// 含空白的 info string（整块会塌成行内 code），这里按 GFM 语义取首词为类名，
/// 保留围栏字符、长度与容器前缀。无需改动（空 info / 已属性化 / 单词 info）返回 None。
/// **只对语法模型判定为围栏开栏的行调用**（(11b)），不得对正文任意行扫描。
fn normalize_fence_info_line(line: &str) -> Option<String> {
    let mut found: Option<(usize, char)> = None;
    for (pat, ch) in [("```", '`'), ("~~~", '~')] {
        if let Some(i) = line.find(pat)
            && found.is_none_or(|(best, _)| i < best)
        {
            found = Some((i, ch));
        }
    }
    let (idx, fence_char) = found?;
    let run_len = line[idx..].chars().take_while(|c| *c == fence_char).count();
    let info = line[idx + run_len..].trim();
    if info.is_empty() || info.starts_with('{') || !info.contains(char::is_whitespace) {
        return None;
    }
    let class = info.split_whitespace().next().unwrap_or("");
    if class.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(line.len());
    out.push_str(&line[..idx]);
    out.extend(std::iter::repeat_n(fence_char, run_len));
    out.push_str("{.");
    out.push_str(class);
    out.push('}');
    Some(out)
}

/// 分配唯一书签：书签名重复时返回空串（重复 id 只让首个生效，与交叉引用
/// 「取首个」同口径）；id 从高位起避开 Pandoc 自增的小整数书签 id。
fn next_bookmark(
    openxml_id: &mut u32,
    used: &mut BTreeSet<String>,
    kind: &str,
    id: &str,
) -> (String, String) {
    let name = ref_bookmark(kind, id);
    if !used.insert(name.clone()) {
        return (String::new(), String::new());
    }
    *openxml_id += 1;
    (bm_start(*openxml_id, &name), bm_end(*openxml_id))
}

/// typst 侧重复脚注引用：同号上标（不新建脚注，页底不重复内容）。
fn typst_footnote_marker(n: u32) -> String {
    format!("`#text(size: 0.7em, baseline: -0.35em)[{n}]`{{=typst}}")
}

/// docx 侧重复脚注引用：与 Pandoc 脚注引用同一样式的同号上标。
fn docx_footnote_marker(n: u32) -> String {
    raw_openxml(&format!(
        "<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:t>{n}</w:t></w:r>"
    ))
}

/// frontmatter 的标题元数据（PDF 标题块与文档属性）。
struct TitleMeta {
    title: String,
    authors: Vec<String>,
    date: Option<String>,
}

fn frontmatter_title_meta(text: &str, body_offset: usize) -> Option<TitleMeta> {
    let fm = crate::properties::parse(text, body_offset);
    if fm.error.is_some() {
        return None;
    }
    let get = |k: &str| {
        fm.entries
            .iter()
            .find(|e| e.key == k && !e.unsupported)
            .map(|e| &e.value)
    };
    let title = match get("title") {
        Some(PropertyValue::Text(t)) if !t.trim().is_empty() => t.trim().to_string(),
        _ => return None,
    };
    let mut authors = Vec::new();
    for key in ["authors", "author"] {
        match get(key) {
            Some(PropertyValue::Text(t)) if !t.trim().is_empty() => {
                authors.push(t.trim().to_string())
            }
            Some(PropertyValue::List(items)) => authors.extend(
                items
                    .iter()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.trim().to_string()),
            ),
            _ => {}
        }
    }
    let date = match get("date") {
        Some(PropertyValue::Text(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => None,
    };
    Some(TitleMeta {
        title,
        authors,
        date,
    })
}

fn escape_typst_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `YYYY-MM-DD` → `datetime(...)`（`#set document(...)` 参数列表是 code 模式，
/// 不得带 `#`——v0.36 曾误发 `#datetime(...)`，带 date 的文档 PDF 编译必炸）；
/// 不可解析则不写 date 元数据（typst 的 `document.date` 只接受 datetime / auto /
/// none，字符串会报错）。
fn typst_datetime(s: &str) -> Option<String> {
    let mut it = s.split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u8 = it.next()?.parse().ok()?;
    let d: u8 = it.next()?.parse().ok()?;
    if it.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(format!("datetime(year: {y}, month: {m}, day: {d})"))
}

/// PDF 标题块 + 文档属性（与 docx 侧 Pandoc 的 Title 段对齐）。
fn typst_title_block(meta: &TitleMeta) -> String {
    let mut out = String::from("```{=typst}\n");
    out.push_str(&format!(
        "#set document(title: \"{}\"",
        escape_typst_string(&meta.title)
    ));
    if !meta.authors.is_empty() {
        let list = meta
            .authors
            .iter()
            .map(|a| format!("\"{}\"", escape_typst_string(a)))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(", author: ({list},)"));
    }
    if let Some(d) = meta.date.as_deref().and_then(typst_datetime) {
        out.push_str(&format!(", date: {d}"));
    }
    out.push_str(")\n");
    out.push_str("#block(breakable: false, width: 100%)[\n");
    out.push_str(&format!(
        "  #text(size: 20pt, weight: \"bold\")[{}]\n",
        escape_typst(&meta.title)
    ));
    let mut meta_line: Vec<String> = Vec::new();
    if !meta.authors.is_empty() {
        meta_line.push(meta.authors.join("、"));
    }
    if let Some(d) = &meta.date {
        meta_line.push(d.clone());
    }
    if !meta_line.is_empty() {
        out.push_str("  #v(0.4em)\n");
        out.push_str(&format!(
            "  #text(size: 11pt, fill: rgb(\"#555555\"))[{}]\n",
            escape_typst(&meta_line.join(" · "))
        ));
    }
    out.push_str("]\n#v(1.2em)\n```\n");
    out
}

/// 链接引用定义 `[label]: dest` 的 dest span（跳过代码块内的行）；引用式图片靠它改写。
fn link_def_dest_spans(
    text: &str,
    parsed: &crate::parser::ParsedDoc,
) -> Vec<(String, usize, usize)> {
    let code_spans: Vec<(usize, usize)> = parsed
        .blocks
        .iter()
        .filter(|b| b.kind == BlockKind::Code)
        .map(|b| (b.start_byte, b.end_byte))
        .collect();
    let mut out = Vec::new();
    let mut pos = 0usize;
    for line in text.split_inclusive('\n') {
        let line_start = pos;
        pos += line.len();
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if indent > 3 || !trimmed.starts_with('[') {
            continue;
        }
        let Some(close) = trimmed.find("]:") else {
            continue;
        };
        let rest = &trimmed[close + 2..];
        let lead = rest.len() - rest.trim_start().len();
        let dest_rel_start = close + 2 + lead;
        let token = rest.trim_start();
        let token_len = if token.starts_with('<') {
            token.find('>').map(|i| i + 1).unwrap_or(0)
        } else {
            token.split_whitespace().next().map_or(0, str::len)
        };
        if token_len == 0 {
            continue;
        }
        let abs_start = line_start + indent + dest_rel_start;
        let abs_end = abs_start + token_len;
        if code_spans
            .iter()
            .any(|(s, e)| abs_start >= *s && abs_start < *e)
        {
            continue;
        }
        out.push((text[abs_start..abs_end].to_string(), abs_start, abs_end));
    }
    out
}

/// 物化结果：bare 文件名（None = 无法解析，调用方写可见占位）与原始 target。
struct MaterializedAsset {
    name: Option<String>,
    target: String,
}

fn has_scheme(target: &str) -> bool {
    if target.starts_with("//") {
        return true;
    }
    match target.find(':') {
        Some(i) => i > 0 && !target[..i].contains('/'),
        None => false,
    }
}

/// 把 vault 内图片物化到导出临时目录；远程 / 越界 / 符号链接 / 缺失一律不读盘。
fn materialize_one(ctx: &FilterCtx, target: &str) -> Result<Option<String>, CoreError> {
    if target.is_empty() || has_scheme(target) {
        return Ok(None);
    }
    let decoded = decode_destination_path(target);
    let Some(bytes) = read_vault_bytes(ctx.root, &decoded) else {
        return Ok(None);
    };
    let ext = Path::new(&decoded)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "bin".to_string());
    let name = format!("asset-{:016x}.{ext}", fnv1a64(decoded.as_bytes()));
    std::fs::create_dir_all(ctx.resource_dir).map_err(CoreError::Io)?;
    std::fs::write(ctx.resource_dir.join(&name), &bytes).map_err(CoreError::Io)?;
    Ok(Some(name))
}

/// 物化全部图片资源：图题注 span 内的图片只登记（由图题注步骤整体重建），
/// 其余直接改写为目标 bare 名或可见占位。
fn materialize_images(
    ctx: &FilterCtx,
    parsed: &crate::parser::ParsedDoc,
    text: &str,
    figure_spans: &[(usize, usize)],
    repls: &mut Vec<(usize, usize, String)>,
) -> Result<BTreeMap<(usize, usize), MaterializedAsset>, CoreError> {
    let mut map = BTreeMap::new();
    let defs = link_def_dest_spans(text, parsed);
    for a in &parsed.assets {
        if !a.raw.trim_start().starts_with("![") {
            continue;
        }
        let target = a.target.split('#').next().unwrap_or("").to_string();
        let name = materialize_one(ctx, &target)?;
        let placeholder = format!("〔图片未导出：{target}〕");
        let replacement_for = |n: &Option<String>| match n {
            Some(n) => n.clone(),
            None => placeholder.clone(),
        };
        let (Some(ps), Some(pe)) = (a.path_start_byte, a.path_end_byte) else {
            // 引用式图片 `![alt][ref]`：改写链接引用定义的 dest（收尾校验兜底）
            for (dest, ds, de) in &defs {
                if dest.trim_matches(|c| c == '<' || c == '>') == a.target {
                    repls.push((*ds, *de, replacement_for(&name)));
                }
            }
            continue;
        };
        let in_figure = figure_spans.iter().any(|(s, e)| ps >= *s && pe <= *e);
        map.insert(
            (ps, pe),
            MaterializedAsset {
                name: name.clone(),
                target: target.clone(),
            },
        );
        if in_figure {
            continue;
        }
        match name {
            Some(n) => repls.push((ps, pe, n)),
            None => match image_raw_span(text, ps, pe) {
                Some((rs, re)) => repls.push((rs, re, placeholder)),
                None => repls.push((ps, pe, placeholder)),
            },
        }
    }
    Ok(map)
}

/// 收尾校验：产物中的图片目标必须是已物化的 bare 文件名（存在于临时目录）。
/// 引用式图片无法安全改写，显式失败而非放行。
///
/// 吃产物**已解析**的结果（`filter_markdown_with` 解析一次，PDF 侧 `collect_resources`
/// 复用同一份）——两者遍历的是同一个 `parsed.assets`。
fn verify_images_materialized(
    parsed: &crate::parser::ParsedDoc,
    resource_dir: &Path,
) -> Result<(), CoreError> {
    for a in &parsed.assets {
        if !a.raw.trim_start().starts_with("![") {
            continue;
        }
        let target = a.target.split('#').next().unwrap_or("");
        let bare = !target.is_empty() && !target.contains('/') && !target.contains(':');
        if !bare || !resource_dir.join(target).is_file() {
            let hint = if a.path_start_byte.is_none() {
                "（引用式图片需要单行 `[label]: dest` 定义）"
            } else {
                ""
            };
            return Err(CoreError::ExportFailed(format!(
                "图片目标未物化，导出中止：{target}{hint}"
            )));
        }
    }
    Ok(())
}

fn line_start_of(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0)
}

/// 标题内容起始偏移（剥 `#` 前缀与空白；Setext 为 0）。
fn heading_content_start(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.first() == Some(&b'#') {
        let mut i = 0;
        while i < bytes.len() && bytes[i] == b'#' {
            i += 1;
        }
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        return Some(i);
    }
    Some(0)
}

/// 章节显示名：引用块内的 Setext 标题块文本带 `> ` 前缀与 `===` 下划线行
/// （方言层不把这类标题计入 `dialect.headings`，但跨文档块引用的章节名走块扫描），
/// 这里逐行剥引用前缀并丢弃下划线行，避免把 `> ===` 带进产物。
fn section_display_name(block_text: &str) -> String {
    let mut lines: Vec<String> = block_text
        .lines()
        .map(|line| {
            let mut rest = line;
            while let Some(stripped) = rest.strip_prefix('>') {
                rest = stripped.trim_start();
            }
            rest.trim_end().to_string()
        })
        .collect();
    if lines.len() > 1
        && let Some(last) = lines.last()
        && !last.is_empty()
        && last.chars().all(|c| c == '=' || c == '-')
    {
        lines.pop();
    }
    heading_plain_text(&lines.join("\n"))
}

/// 跨文档链接降级（spec §2.7）：快照 + 出处括注；悬空给「目标已删除」。
/// 读取走 vault 边界（§2.9）：越界 / 符号链接 / 非 `.md` 一律按悬空处理，不读盘。
fn resolve_doc_link(
    root: &Path,
    path_nfc: &str,
    frag: &str,
    text: &str,
) -> Result<String, CoreError> {
    let Some(target) = read_vault_text(root, path_nfc) else {
        return Ok(format!("{text}（目标已删除）"));
    };
    let title = Path::new(path_nfc)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path_nfc.to_string());
    let Some(id) = frag.strip_prefix('^') else {
        return Ok(format!("{text}（见《{title}》）"));
    };
    if !is_valid_block_id(id) {
        return Ok(format!("{text}（见《{title}》）"));
    }
    // 目标文档只在**确实要定位块**时才解析：无 `#^id` fragment 的普通跨文档链接
    // （最常见形态）只需要「目标存在 + 标题」，此前在两条早退之前就整篇 `parse_doc`，
    // 解析结果在那两条分支里根本用不到。
    let parsed = parse_doc(&target);
    let Some(block) = parsed
        .blocks
        .iter()
        .find(|b| b.block_id.as_ref().is_some_and(|s| s.id == id))
    else {
        return Ok(format!("{text}（目标已删除）"));
    };
    let section = parsed
        .blocks
        .iter()
        .find(|b| b.kind == BlockKind::Heading && b.heading_index == block.heading_index)
        .map(|b| section_display_name(&b.text))
        .filter(|s| !s.is_empty());
    Ok(match section {
        Some(sec) => format!("{text}（见《{title}》§{sec}）"),
        None => format!("{text}（见《{title}》）"),
    })
}

/// 导出前的编译 + 过滤一气呵成。
pub fn filter_document(
    root: &Path,
    doc_path: &str,
    text: &str,
    target: ExportTarget,
    assets: &[ExportAsset],
    resource_dir: &Path,
    numbering: bool,
) -> Result<String, CoreError> {
    filter_document_with_parsed(
        root,
        doc_path,
        text,
        target,
        assets,
        resource_dir,
        numbering,
    )
    .map(|(out, _)| out)
}

/// 同 `filter_document`，但返回产物的解析结果（PDF 侧 `collect_resources` 复用）。
pub fn filter_document_with_parsed(
    root: &Path,
    doc_path: &str,
    text: &str,
    target: ExportTarget,
    assets: &[ExportAsset],
    resource_dir: &Path,
    numbering: bool,
) -> Result<(String, crate::parser::ParsedDoc), CoreError> {
    filter_document_with_pre(
        root,
        doc_path,
        text,
        target,
        assets,
        resource_dir,
        numbering,
        None,
    )
}

/// 同 `filter_document_with_parsed`，但接受调用方**已经做过的一次解析**
/// （`expand_embeds_parsed` 的产物：编译稿 + 无嵌入时的顶层 `ParsedDoc`）。
///
/// spec §2.8「单一解析」：会话级导出先做 mermaid 预检再导出，两处若各自
/// `expand_embeds_parsed` 就是同一份源文档解析两次；把结果传进来即可只解析一次。
#[allow(clippy::too_many_arguments)]
pub fn filter_document_with_pre(
    root: &Path,
    doc_path: &str,
    text: &str,
    target: ExportTarget,
    assets: &[ExportAsset],
    resource_dir: &Path,
    numbering: bool,
    pre: Option<(&str, Option<&crate::parser::ParsedDoc>)>,
) -> Result<(String, crate::parser::ParsedDoc), CoreError> {
    let owned;
    let (compiled, pre_parsed) = match pre {
        Some((compiled, parsed)) => (compiled, parsed),
        None => {
            owned = expand_embeds_parsed(root, doc_path, text)?;
            (owned.0.as_str(), owned.1.as_ref())
        }
    };
    let ctx = FilterCtx {
        root,
        target,
        assets,
        resource_dir,
        numbering,
    };
    filter_markdown_with(compiled, &ctx, pre_parsed)
}

// ==================== HTML 合并表转换（spec §2.7 表格合并） ====================

#[derive(Debug, Clone)]
struct HCell {
    text: String,
    colspan: usize,
    rowspan: usize,
    header: bool,
}

/// 解析最小 HTML table 子集：`<tr>` / `<td|th colspan rowspan>` / 纯文本单元格。
/// 查找一律走 `find_ci`（ASCII 大小写不敏感、字节偏移不变），避免 `to_lowercase()`
/// 改变字节长度后切错原串（`İ`/`ẞ` 等字符会 panic 或错位）。
fn parse_html_table(html: &str) -> Result<Vec<Vec<HCell>>, CoreError> {
    let body_start = find_ci(html, "<table")
        .and_then(|i| html[i..].find('>').map(|j| i + j + 1))
        .unwrap_or(0);
    let body_end = find_ci_last(html, "</table>").unwrap_or(html.len());
    if body_end < body_start {
        return Err(CoreError::ExportFailed("HTML 表格结构损坏".into()));
    }
    let body = &html[body_start..body_end];
    let mut rows = Vec::new();
    let mut rest = body;
    while let Some(tr) = find_ci(rest, "<tr") {
        let after = &rest[tr..];
        let Some(close) = find_ci(after, "</tr>") else {
            break;
        };
        let row_html = &after[..close];
        let mut cells = Vec::new();
        let mut cr = row_html;
        loop {
            let td = find_ci(cr, "<td");
            let th = find_ci(cr, "<th");
            let (open, header) = match (td, th) {
                (Some(a), Some(b)) => {
                    if a <= b {
                        (a, false)
                    } else {
                        (b, true)
                    }
                }
                (Some(a), None) => (a, false),
                (None, Some(b)) => (b, true),
                (None, None) => break,
            };
            let Some(tag_end) = cr[open..].find('>') else {
                // 有单元格标签但结构残缺 → 显式失败，不猜
                return Err(CoreError::ExportFailed("HTML 表格结构损坏".into()));
            };
            let tag = &cr[open..open + tag_end + 1];
            let colspan = attr_usize(tag, "colspan").unwrap_or(1).max(1);
            let rowspan = attr_usize(tag, "rowspan").unwrap_or(1).max(1);
            let cell_start = open + tag_end + 1;
            let tail = &cr[cell_start..];
            let cell_close = match (find_ci(tail, "</td"), find_ci(tail, "</th")) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => return Err(CoreError::ExportFailed("HTML 表格结构损坏".into())),
            };
            let raw_text = &cr[cell_start..cell_start + cell_close];
            let text = decode_entities(&strip_tags(raw_text))?.trim().to_string();
            cells.push(HCell {
                text,
                colspan,
                rowspan,
                header,
            });
            let end = cr[cell_start + cell_close..]
                .find('>')
                .map(|j| cell_start + cell_close + j + 1);
            let Some(end) = end else {
                return Err(CoreError::ExportFailed("HTML 表格结构损坏".into()));
            };
            cr = &cr[end..];
        }
        // 空 `<tr>` 行保留：全被上方 rowspan 覆盖的行没有自己的单元格，
        // 丢弃会让行数与合并结构错位（docx 续格行消失）
        rows.push(cells);
        rest = &after[(close + "</tr>".len()).min(after.len())..];
    }
    if rows.is_empty() {
        return Err(CoreError::ExportFailed("HTML 表格无可解析行".into()));
    }
    Ok(rows)
}

/// 网格单元：真实单元格，或被上方 rowspan 覆盖的续格（docx 侧必须补 `<w:vMerge/>`）。
enum GridCell<'a> {
    Cell(&'a HCell),
    Continue(usize),
}

/// 公开网格形态（M3 S5 表格语料对拍，铁律 6）：压缩行——真实格 cell（含
/// colspan/rowspan），被覆盖格 continue（整段一个条目，span=覆盖宽度）。
/// 与前端 `tableGrid.toGridShape` 同形，期望值存
/// `tests/corpus/m3-table-roundtrip.json`，Rust/TS 双侧共享。
pub fn html_table_grid(html: &str) -> Result<serde_json::Value, CoreError> {
    let rows = parse_html_table(html)?;
    let (columns, row_cells) = layout_grid(&rows);
    let out_rows: Vec<Vec<serde_json::Value>> = row_cells
        .iter()
        .map(|line| {
            line.iter()
                .map(|gc| match gc {
                    GridCell::Cell(c) => serde_json::json!({
                        "kind": "cell",
                        "text": c.text,
                        "colspan": c.colspan,
                        "rowspan": c.rowspan,
                        "header": c.header,
                        "span": 0,
                    }),
                    GridCell::Continue(span) => serde_json::json!({
                        "kind": "continue",
                        "text": "",
                        "colspan": 1,
                        "rowspan": 1,
                        "header": false,
                        "span": span,
                    }),
                })
                .collect()
        })
        .collect();
    Ok(serde_json::json!({ "columns": columns, "rows": out_rows }))
}

fn push_continuations(
    col: &mut usize,
    line: &mut Vec<GridCell<'_>>,
    covered: &[(usize, usize, bool)],
) {
    while *col < covered.len() && covered[*col].0 > 0 {
        let span = covered[*col].1;
        line.push(GridCell::Continue(span));
        *col += span;
    }
}

/// 按 rowspan 推演网格：返回总列数与每行的网格单元序列。
///
/// 覆盖计数：单元格 rowspan=R 在**本行之后**还要覆盖 R-1 行；本行新设的覆盖不在
/// 本行末递减（否则 rowspan=2 会少覆盖一行）。
fn layout_grid(rows: &[Vec<HCell>]) -> (usize, Vec<Vec<GridCell<'_>>>) {
    // (剩余行数, colspan, 本行新设)
    let mut covered: Vec<(usize, usize, bool)> = Vec::new();
    let mut out = Vec::with_capacity(rows.len());
    let mut columns = 0usize;
    for row in rows {
        let mut col = 0usize;
        let mut line: Vec<GridCell> = Vec::new();
        for cell in row {
            push_continuations(&mut col, &mut line, &covered);
            line.push(GridCell::Cell(cell));
            if cell.rowspan > 1 {
                let end = col + cell.colspan;
                if covered.len() < end {
                    covered.resize(end, (0, 1, false));
                }
                for (c, slot) in covered.iter_mut().enumerate().take(end).skip(col) {
                    *slot = (
                        cell.rowspan - 1,
                        if c == col { cell.colspan } else { 1 },
                        true,
                    );
                }
            }
            col += cell.colspan;
        }
        push_continuations(&mut col, &mut line, &covered);
        columns = columns.max(col);
        for slot in covered.iter_mut() {
            if slot.0 == 0 {
                continue;
            }
            if slot.2 {
                slot.2 = false;
            } else {
                slot.0 -= 1;
            }
        }
        out.push(line);
    }
    (columns.max(1), out)
}

/// 导出侧 HTML 表子集闸门（v0.11.22 / spec §2.7 v0.39）。
///
/// 与 `src/editor/tableGrid.ts::htmlSubsetViolation` 同口径：只允许
/// `<table>`/`<tr>`/`<td|th colspan rowspan>` + 纯文本单元格；`<caption>`、
/// `<colgroup>`、单元格内嵌标签、表/行属性、单元格其它属性一律显式失败，
/// 不静默剥掉。
fn html_table_subset_violation(html: &str) -> Option<String> {
    let bytes = html.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut j = start;
        let closing = bytes.get(j) == Some(&b'/');
        if closing {
            j += 1;
        }
        while bytes.get(j).is_some_and(|b| b.is_ascii_whitespace()) {
            j += 1;
        }
        let name_start = j;
        while bytes.get(j).is_some_and(|b| b.is_ascii_alphabetic()) {
            j += 1;
        }
        if j == name_start {
            i += 1;
            continue;
        }
        let name = html[name_start..j].to_ascii_lowercase();
        let Some(end) = html[j..].find('>').map(|k| j + k) else {
            i += 1;
            continue;
        };
        let rest = html[j..end].trim_matches(|c: char| c.is_ascii_whitespace());
        match name.as_str() {
            "table" | "tr" => {
                if !rest.is_empty() {
                    return Some(format!(
                        "<{name}> 带属性（{}）",
                        rest.chars().take(40).collect::<String>()
                    ));
                }
            }
            "td" | "th" => {
                if let Some(reason) = cell_attr_violation(rest) {
                    return Some(format!("<{name}> {reason}"));
                }
            }
            _ => return Some(format!("含子集外标签 <{name}>")),
        }
        i = end + 1;
    }
    None
}

/// `<td|th>` 属性 tokenizer（与 `src/editor/tableGrid.ts::cellAttrViolation` 同口径）：
/// 允许 `colspan = 2` 的空白；`colspan="1 2"` 与裸 `colspan` 都拒绝。
fn cell_attr_violation(rest: &str) -> Option<String> {
    let b = rest.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let name_start = i;
        while i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == b'-') {
            i += 1;
        }
        if i == name_start {
            return Some(format!(
                "带子集外属性 {}",
                rest[name_start..].chars().take(12).collect::<String>()
            ));
        }
        let name = &rest[name_start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b.get(i) != Some(&b'=') {
            return Some(format!("属性 {name} 缺值"));
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let value;
        if matches!(b.get(i), Some(b'"') | Some(b'\'')) {
            let quote = b[i];
            i += 1;
            let start = i;
            while i < b.len() && b[i] != quote {
                i += 1;
            }
            if i >= b.len() {
                return Some(format!("属性 {name} 引号未闭合"));
            }
            value = &rest[start..i];
            i += 1;
        } else {
            let start = i;
            while i < b.len() && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            value = &rest[start..i];
        }
        if !matches!(name.to_ascii_lowercase().as_str(), "colspan" | "rowspan") {
            return Some(format!("带子集外属性 {name}"));
        }
        if value.is_empty() || !value.bytes().all(|c| c.is_ascii_digit()) {
            return Some(format!("属性 {name} 值非法：{value}"));
        }
    }
    None
}

/// HTML 合并表 → 目标格式（spec §2.7「表格合并」：升格形态导出不得丢合并）。
///
/// Typst 侧如有表题注（`caption_block_index` 与 `table_block_index` 已在解析层
/// 配对），题注不能靠 Pandoc 的 `Table:` 语法挂在原始 HTML 表上——HTML 块会被
/// 换成裸 `#table(...)`，caption 行会变成孤立段落且 `[@tbl:id]` 指向不存在的
/// label。因此这里直接包 `#figure(..., kind: table)` 并挂 label，形态与 Pandoc
/// 对 GFM 表的产物一致（编号取解析层计数，见 spec §2.7 v0.34 口径）。
fn convert_html_table(
    html: &str,
    target: ExportTarget,
    caption: Option<&TableDialect>,
) -> Result<String, CoreError> {
    if let Some(reason) = html_table_subset_violation(html) {
        return Err(CoreError::ExportFailed(format!(
            "HTML 表格含导出不支持的构造（{reason}）：请精简为 tr/td/th + colspan/rowspan 后重试"
        )));
    }
    let rows = parse_html_table(html)?;
    let (grid, row_cells) = layout_grid(&rows);
    match target {
        ExportTarget::Typst => {
            let mut table = String::from("#table(\n");
            table.push_str(&format!("  columns: {grid},\n"));
            for row in &rows {
                for cell in row {
                    let text = escape_typst(&cell.text);
                    let content = if cell.header {
                        format!("[#strong[{text}]]")
                    } else {
                        format!("[{text}]")
                    };
                    let attrs = match (cell.colspan, cell.rowspan) {
                        (1, 1) => String::new(),
                        (c, 1) => format!("colspan: {c}"),
                        (1, r) => format!("rowspan: {r}"),
                        (c, r) => format!("colspan: {c}, rowspan: {r}"),
                    };
                    if attrs.is_empty() {
                        table.push_str(&format!("  {content},\n"));
                    } else {
                        table.push_str(&format!("  table.cell({attrs}){content},\n"));
                    }
                }
            }
            table.push_str(")\n");
            let Some(t) = caption else {
                return Ok(format!("```{{=typst}}\n{table}```\n"));
            };
            let cap = escape_typst(&format!("{} · {}", t.number_label, t.caption));
            Ok(format!(
                "```{{=typst}}\n#figure(\n  align(center)[{table}]\n  , caption: [{cap}]\n  , kind: table\n  )\n<tbl:{}>\n```\n",
                t.tbl_id
            ))
        }
        ExportTarget::Docx => {
            let mut out = String::from(
                "```{=openxml}\n<w:tbl><w:tblPr><w:tblStyle w:val=\"Table\"/><w:tblW w:type=\"auto\" w:w=\"0\"/></w:tblPr><w:tblGrid>",
            );
            for _ in 0..grid {
                out.push_str("<w:gridCol w:w=\"2000\"/>");
            }
            out.push_str("</w:tblGrid>");
            for line in &row_cells {
                out.push_str("<w:tr>");
                for gc in line {
                    match gc {
                        GridCell::Continue(span) => {
                            out.push_str("<w:tc><w:tcPr>");
                            if *span > 1 {
                                out.push_str(&format!("<w:gridSpan w:val=\"{span}\"/>"));
                            }
                            out.push_str("<w:vMerge/></w:tcPr><w:p/></w:tc>");
                        }
                        GridCell::Cell(cell) => {
                            out.push_str("<w:tc><w:tcPr>");
                            if cell.colspan > 1 {
                                out.push_str(&format!("<w:gridSpan w:val=\"{}\"/>", cell.colspan));
                            }
                            if cell.rowspan > 1 {
                                out.push_str("<w:vMerge w:val=\"restart\"/>");
                            }
                            out.push_str("</w:tcPr><w:p><w:r><w:rPr>");
                            if cell.header {
                                out.push_str("<w:b/>");
                            }
                            let text = escape_xml(&cell.text);
                            out.push_str(&format!(
                                "</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p></w:tc>"
                            ));
                        }
                    }
                }
                out.push_str("</w:tr>");
            }
            out.push_str("</w:tbl>\n```\n");
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_fence_info_line;

    #[test]
    fn fence_info_with_whitespace_becomes_class_attribute() {
        assert_eq!(
            normalize_fence_info_line("```rust title=\"demo\" linenos"),
            Some("```{.rust}".to_string())
        );
        // 容器前缀保留（引用块 / 列表缩进）
        assert_eq!(
            normalize_fence_info_line("> ```python linenums"),
            Some("> ```{.python}".to_string())
        );
        // 围栏字符与长度保持不变
        assert_eq!(
            normalize_fence_info_line("~~~~rust extra"),
            Some("~~~~{.rust}".to_string())
        );
    }

    #[test]
    fn fence_info_without_whitespace_or_already_attributed_is_unchanged() {
        assert_eq!(normalize_fence_info_line("```rust"), None);
        assert_eq!(normalize_fence_info_line("```"), None);
        assert_eq!(normalize_fence_info_line("```{.rust}"), None);
        assert_eq!(normalize_fence_info_line("普通文本"), None);
    }
}
