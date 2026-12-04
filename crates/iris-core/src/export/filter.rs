//! M3 S2 导出过滤器（spec §2.7/§2.8，ADR-0016）。
//!
//! 两阶段（v0.32「编号同源」原则：一切显示编号取 S1 解析层计数）：
//! 1. **编译期** `expand_embeds`：递归展开嵌入（跨文档可，环防护），悬空占位。
//! 2. **渲染期** `filter_markdown`：对编译稿重解析（全局计数）后按 span 改写——
//!    块 ID 锚点/剥离、同文档链接改 `#id`、跨文档块引用/文档链接降级括注、
//!    交叉引用（docx=REF 域 + 自设书签；typst=内链 + label）、题注编号写入、
//!    callout → fenced div、mermaid → SVG 资源图。
//!
//! 编号（「图 N」「表 N」「N.N」）直接写入产物文本，编辑器/导出/解析层
//! 共享同一计数结果；锚点用 label（typst）/自设书签（docx）承载，不依赖
//! pandoc 的哈希书签。悬空引用按 §3.4：目标名 + 「目标已删除」，不生成死链。

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::CoreError;
use crate::parser::{BlockKind, CrossrefKind, heading_plain_text, is_valid_block_id, parse_doc};
use crate::path::{is_md, normalize_nfc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTarget {
    Docx,
    Typst,
}

/// mermaid 预渲染资源（key = 块地址 `#<heading>/¶<ordinal>`；value = `<svg>` 文本）。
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
    /// mermaid SVG 落盘目录（导出临时目录，非 vault）
    pub resource_dir: &'a Path,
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

// ==================== 编译期：嵌入展开 ====================

/// 递归展开嵌入（spec §2.7：解析目标并展开，跨文档可）。
/// 悬空嵌入占位 `〔缺失嵌入：path〕`（§3.4）；环路与超深按占位处理。
pub fn expand_embeds(root: &Path, doc_path: &str, text: &str) -> Result<String, CoreError> {
    let mut visited: BTreeSet<String> = BTreeSet::new();
    visited.insert(normalize_nfc(doc_path));
    expand_embeds_inner(root, text, &mut visited, 0)
}

fn expand_embeds_inner(
    root: &Path,
    text: &str,
    visited: &mut BTreeSet<String>,
    depth: usize,
) -> Result<String, CoreError> {
    const MAX_DEPTH: usize = 4;
    let parsed = parse_doc(text);
    let mut repls = Vec::new();
    for link in &parsed.links {
        if !link.embed {
            continue;
        }
        let path = link.target.split('#').next().unwrap_or("").to_string();
        let block = parsed
            .blocks
            .get(link.block_index)
            .ok_or_else(|| CoreError::ExportFailed("嵌入块定位失败".into()))?;
        let (start, end) = (block.start_byte, block.end_byte);
        if depth >= MAX_DEPTH {
            repls.push((start, end, format!("〔嵌入过深：{path}〕")));
            continue;
        }
        let nfc = normalize_nfc(&path);
        if visited.contains(&nfc) {
            repls.push((start, end, format!("〔循环嵌入：{path}〕")));
            continue;
        }
        let abs = root.join(&path);
        let Ok(target_text) = std::fs::read_to_string(&abs) else {
            repls.push((start, end, format!("〔缺失嵌入：{path}〕")));
            continue;
        };
        visited.insert(nfc);
        let sub = expand_embeds_inner(root, &target_text, visited, depth + 1)?;
        visited.remove(&normalize_nfc(&path));
        let sub_parsed = parse_doc(&sub);
        let body = sub[sub_parsed.body_offset.min(sub.len())..]
            .trim()
            .to_string();
        repls.push((start, end, body));
    }
    apply_replacements(text, repls)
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

/// mermaid 围栏判定：代码块首行 ```mermaid / ~~~mermaid。
fn mermaid_fence(text: &str) -> bool {
    let first = text.lines().next().unwrap_or("").trim_start();
    (first.starts_with("```") || first.starts_with("~~~"))
        && first[3..]
            .trim_start()
            .to_lowercase()
            .starts_with("mermaid")
}

fn block_address(heading_index: u32, ordinal: u32) -> String {
    format!("#{heading_index}/¶{ordinal}")
}

/// 渲染期过滤：对编译稿做 span 改写，产出目标格式的 Pandoc Markdown。
pub fn filter_markdown(text: &str, ctx: &FilterCtx<'_>) -> Result<String, CoreError> {
    let parsed = parse_doc(text);
    let dialect = &parsed.dialect;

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
    let mut openxml_id: u32 = 100;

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
        } else if r.number_label.is_none() {
            // `{-}` 目标：渲染标题文字（spec v0.33）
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
    for f in &dialect.figures {
        let raw = &text[f.start_byte..f.end_byte];
        let src = image_src(raw)
            .ok_or_else(|| CoreError::ExportFailed(format!("图 span 无法解析：{raw}")))?;
        let numbered = format!("{} · {}", f.number_label, f.caption);
        let replacement = match ctx.target {
            ExportTarget::Typst => format!("![{numbered}]({src}){{#fig:{}}}", f.fig_id),
            ExportTarget::Docx => {
                openxml_id += 1;
                let name = ref_bookmark("fig", &f.fig_id);
                format!(
                    "![]({src})\n\n::: {{custom-style=\"ImageCaption\"}}\n{}{}{} · {}\n:::",
                    bm_start(openxml_id, &name),
                    f.number_label,
                    bm_end(openxml_id),
                    f.caption
                )
            }
        };
        repls.push((f.start_byte, f.end_byte, replacement));
    }

    // —— (6) 表题注：编号写入（caption 块 span） ——
    for t in &dialect.tables {
        let b = &parsed.blocks[t.caption_block_index];
        let replacement = match ctx.target {
            ExportTarget::Typst => format!(
                "Table: {} · {} {{#tbl:{}}}",
                t.number_label, t.caption, t.tbl_id
            ),
            ExportTarget::Docx => {
                openxml_id += 1;
                let name = ref_bookmark("tbl", &t.tbl_id);
                format!(
                    "::: {{custom-style=\"ImageCaption\"}}\n{}{}{} · {}\n:::",
                    bm_start(openxml_id, &name),
                    t.number_label,
                    bm_end(openxml_id),
                    t.caption
                )
            }
        };
        repls.push((b.start_byte, b.end_byte, replacement));
    }

    // —— (7) 章节编号写入标题 ——
    for h in &dialect.headings {
        let Some(number) = &h.number else {
            continue;
        };
        let b = &parsed.blocks[h.block_index];
        let content_start = heading_content_start(&text[b.start_byte..b.end_byte])
            .map(|off| b.start_byte + off)
            .unwrap_or(b.start_byte);
        let insertion = match ctx.target {
            ExportTarget::Typst => format!("{number} "),
            ExportTarget::Docx => {
                openxml_id += 1;
                let name = ref_bookmark("sec", h.sec_id.as_deref().unwrap_or("h"));
                format!(
                    "{}{}{} ",
                    bm_start(openxml_id, &name),
                    number,
                    bm_end(openxml_id)
                )
            }
        };
        repls.push((content_start, content_start, insertion));
    }

    // —— (8) callout：已知类型 → fenced div；未知类型保持引用块（退化） ——
    // QuoteParagraph 的 sourcepos 从内容列起（不含行首 `> `）；区域必须按整行
    // 扩张，否则替换后残留孤立 `> ` 前缀与漏出的围栏。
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
        let region = &text[start..end];
        let mut body_lines: Vec<String> = Vec::new();
        for (idx, line) in region.lines().enumerate() {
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

    // —— (9) mermaid 围栏 → SVG 资源图 ——
    for b in &parsed.blocks {
        if b.kind != BlockKind::Code || !mermaid_fence(&b.text) {
            continue;
        }
        let key = block_address(b.heading_index, b.ordinal);
        let asset = ctx
            .assets
            .iter()
            .find(|a| a.key == key)
            .ok_or_else(|| CoreError::ExportFailed(format!("mermaid 资源缺失：{key}")))?;
        if !asset.svg.trim_start().starts_with("<svg") {
            return Err(CoreError::ExportFailed(format!(
                "mermaid 资源非法（非 <svg>）：{key}"
            )));
        }
        std::fs::create_dir_all(ctx.resource_dir).map_err(CoreError::Io)?;
        let file_name = format!("mermaid-{}-{}.svg", b.heading_index, b.ordinal);
        let abs = ctx.resource_dir.join(&file_name);
        std::fs::write(&abs, &asset.svg).map_err(CoreError::Io)?;
        // 引用 bare 文件名：pandoc 经 --resource-path 找；typst 经 resources map 找
        repls.push((b.start_byte, b.end_byte, format!("![]({file_name})")));
    }

    // —— (10) HTML 合并表：pandoc 会把裸 HTML 表拆行丢结构（实证）；
    //    按 spec §2.7「表格合并」映射自行转换——
    //    typst → `table.cell(colspan/rowspan)`；docx → OOXML gridSpan/vMerge。
    for b in &parsed.blocks {
        if b.kind != BlockKind::Html {
            continue;
        }
        let html = b.text.trim();
        if !html.to_lowercase().starts_with("<table") {
            continue;
        }
        let replacement = convert_html_table(html, ctx.target)?;
        repls.push((b.start_byte, b.end_byte, replacement));
    }

    apply_replacements(text, repls)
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

/// 从 `![alt](src){…}` 切片中取 src。
fn image_src(raw: &str) -> Option<String> {
    let open = raw.find("](")?;
    let close = raw[open + 2..].find(')')?;
    Some(raw[open + 2..open + 2 + close].to_string())
}

/// 跨文档链接降级（spec §2.7）：快照 + 出处括注；悬空给「目标已删除」。
fn resolve_doc_link(
    root: &Path,
    path_nfc: &str,
    frag: &str,
    text: &str,
) -> Result<String, CoreError> {
    let abs = root.join(path_nfc);
    let Ok(target) = std::fs::read_to_string(&abs) else {
        return Ok(format!("{text}（目标已删除）"));
    };
    let parsed = parse_doc(&target);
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
        .map(|b| heading_plain_text(&b.text))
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
) -> Result<String, CoreError> {
    let compiled = expand_embeds(root, doc_path, text)?;
    let ctx = FilterCtx {
        root,
        target,
        assets,
        resource_dir,
    };
    filter_markdown(&compiled, &ctx)
}

/// 只读 IPC 数据源：mermaid 围栏清单（key=块地址，source=围栏源码）。
pub fn mermaid_sources(text: &str) -> Vec<(String, String)> {
    let parsed = parse_doc(text);
    let mut out = Vec::new();
    for b in &parsed.blocks {
        if b.kind == BlockKind::Code && mermaid_fence(&b.text) {
            out.push((block_address(b.heading_index, b.ordinal), b.text.clone()));
        }
    }
    out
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
fn parse_html_table(html: &str) -> Result<Vec<Vec<HCell>>, CoreError> {
    let lower = html.to_lowercase();
    let body_start = lower
        .find("<table")
        .and_then(|i| lower[i..].find('>').map(|j| i + j + 1))
        .unwrap_or(0);
    let body_end = lower.rfind("</table>").unwrap_or(html.len());
    let body = &html[body_start..body_end];
    let mut rows = Vec::new();
    let mut rest = body;
    while let Some(tr) = rest.to_lowercase().find("<tr") {
        let after = &rest[tr..];
        let Some(close) = after.to_lowercase().find("</tr>") else {
            break;
        };
        let row_html = &after[..close];
        let mut cells = Vec::new();
        let mut cr = row_html;
        loop {
            let lower = cr.to_lowercase();
            let Some(open) = lower.find("<td").or_else(|| lower.find("<th")) else {
                break;
            };
            let header = lower[open..].starts_with("<th");
            let Some(tag_end) = cr[open..].find('>') else {
                break;
            };
            let tag = &cr[open..open + tag_end + 1];
            let attr = |name: &str| -> usize {
                tag.to_lowercase()
                    .find(&format!("{name}=\""))
                    .and_then(|i| {
                        let s = &tag[i + name.len() + 2..];
                        s.find('"').map(|j| s[..j].parse().unwrap_or(1))
                    })
                    .unwrap_or(1)
            };
            let colspan = attr("colspan").max(1);
            let rowspan = attr("rowspan").max(1);
            let cell_start = open + tag_end + 1;
            let Some(cell_close) = cr[cell_start..]
                .to_lowercase()
                .find("</td")
                .or_else(|| cr[cell_start..].to_lowercase().find("</th"))
            else {
                break;
            };
            let raw_text = &cr[cell_start..cell_start + cell_close];
            let text = strip_tags(raw_text).trim().to_string();
            cells.push(HCell {
                text,
                colspan,
                rowspan,
                header,
            });
            let end = cr[cell_start + cell_close..]
                .find('>')
                .map(|j| cell_start + cell_close + j + 1)
                .unwrap_or(cr.len());
            cr = &cr[end..];
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        rest = &after[close + 5..];
    }
    if rows.is_empty() {
        return Err(CoreError::ExportFailed("HTML 表格无可解析行".into()));
    }
    Ok(rows)
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

fn convert_html_table(html: &str, target: ExportTarget) -> Result<String, CoreError> {
    let rows = parse_html_table(html)?;
    let columns = rows
        .iter()
        .map(|r| r.iter().map(|c| c.colspan).sum::<usize>())
        .max()
        .unwrap_or(1);
    match target {
        ExportTarget::Typst => {
            let mut out = String::from("```{=typst}\n#table(\n");
            out.push_str(&format!("  columns: {columns},\n"));
            for row in &rows {
                for cell in row {
                    let text = cell.text.replace('[', "\\[").replace(']', "\\]");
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
                        out.push_str(&format!("  {content},\n"));
                    } else {
                        out.push_str(&format!("  table.cell({attrs}){content},\n"));
                    }
                }
            }
            out.push_str(")\n```\n");
            Ok(out)
        }
        ExportTarget::Docx => {
            let mut out = String::from(
                "```{=openxml}\n<w:tbl><w:tblPr><w:tblStyle w:val=\"Table\"/><w:tblW w:type=\"auto\" w:w=\"0\"/></w:tblPr><w:tblGrid>",
            );
            for _ in 0..columns {
                out.push_str("<w:gridCol w:w=\"2000\"/>");
            }
            out.push_str("</w:tblGrid>");
            for row in &rows {
                out.push_str("<w:tr>");
                for cell in row {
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
                    let text = cell
                        .text
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    out.push_str(&format!("</w:rPr><w:t>{text}</w:t></w:r></w:p></w:tc>"));
                }
                out.push_str("</w:tr>");
            }
            out.push_str("</w:tbl>\n```\n");
            Ok(out)
        }
    }
}
