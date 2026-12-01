//! Markdown → 块树（S3 §4.2）。
//!
//! - frontmatter 自管（spec §2.5 定界）：首行 `---` 到下一个 `---` 或 `...`；
//!   无闭合时整篇按正文处理并报 `frontmatter_error`。
//! - comrak 解析（GFM 扩展）；偏移换算为「含 frontmatter 的原文」字节坐标与 UTF-16 坐标。
//! - 瞬时地址 = `#<heading_index>/¶<ordinal>`：标题序号 1 起（标题前为 0），标题自身
//!   开启新段且 ordinal = 1。

use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, Options};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Heading,
    Paragraph,
    QuoteParagraph,
    ListItem,
    Code,
    Math,
    Table,
    Html,
    Footnote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockIdSpan {
    /// 5 位小写 base36，不含 `^`
    pub id: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub heading_index: u32,
    pub ordinal: u32,
    pub kind: BlockKind,
    pub level: Option<u8>,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
    pub text: String,
    /// 冻结 ID；不改变 text/区间不变量。无效或重复由索引层降级。
    pub block_id: Option<BlockIdSpan>,
}

/// 块内的一条 Markdown 链接（spec §2.4）。`target` 为磁盘原样目标，
/// 路径解析与 target_doc/target_block 拆分由 resolver 负责。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockLink {
    /// 所属块在 `ParsedDoc.blocks` 中的下标
    pub block_index: usize,
    /// 链接目标原样（不含外层 `<>`）
    pub target: String,
    /// 链接显示文本（纯文本，不含 Markdown 标记）
    pub text: String,
    /// 源文件中的原始切片 `[text](target)`
    pub raw: String,
    /// destination 中 path 段的绝对字节区间（不含 fragment；同文档 `#^id` 为空区间）。
    /// 引用式链接/自动链接无此信息，为 None。
    pub path_start_byte: Option<usize>,
    pub path_end_byte: Option<usize>,
    /// 独占段落的单一链接
    pub embed: bool,
}

/// 图片/附件目标（S4 §4.4 + S5 move rebase）：保留 raw、目标与 path span。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetLink {
    pub raw: String,
    pub target: String,
    pub path_start_byte: Option<usize>,
    pub path_end_byte: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RawLink {
    target: String,
    text: String,
    raw: String,
    start_byte: usize,
    path_start_byte: Option<usize>,
    path_end_byte: Option<usize>,
    /// 图片节点（`![alt](x.png)`）：不进 links 表，供附件缺失判定（S5 rebase）。
    is_image: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedDoc {
    /// frontmatter 之后的字节偏移（无 frontmatter 时为 0）
    pub body_offset: usize,
    /// frontmatter 未闭合等标错（spec §2.5：整篇按正文处理并在索引标错）
    pub frontmatter_error: Option<String>,
    pub blocks: Vec<Block>,
    pub links: Vec<BlockLink>,
    /// 图片/附件目标（Image 节点与非 `.md` 链接）：URL 与存在性由调用方裁决。
    pub assets: Vec<AssetLink>,
}

/// 解析整篇文档（source 为磁盘文本，含 frontmatter；已去 BOM/归一行为 LF）。
pub fn parse_doc(source: &str) -> ParsedDoc {
    let (body_offset, frontmatter_error) = split_frontmatter(source);
    let body = &source[body_offset.min(source.len())..];
    // sourcepos 相对正文切片；行首表按切片构建，偏移统一 + body_offset 得原文坐标
    let line_starts = line_start_table(body);

    let mut blocks = Vec::new();
    let mut ctx = Ctx {
        source,
        line_starts: &line_starts,
        body_offset,
        heading_index: 0,
        ordinal: 0,
        in_quote: 0,
        utf16_cursor_byte: 0,
        utf16_cursor_count: 0,
        blocks: &mut blocks,
    };

    let arena = Arena::new();
    let options = comrak_options();
    let root = comrak::parse_document(&arena, body, &options);
    ctx.walk_children(root);
    attach_block_ids(source, &mut blocks);
    let raw_links = collect_links(root, source, &line_starts, body_offset);
    let mut doc_links = Vec::new();
    let mut assets = Vec::new();
    for raw in raw_links {
        let path = raw.target.split('#').next().unwrap_or("").to_string();
        if raw.is_image || !crate::path::is_md(&path) {
            assets.push(AssetLink {
                raw: raw.raw.clone(),
                target: raw.target.clone(),
                path_start_byte: raw.path_start_byte,
                path_end_byte: raw.path_end_byte,
            });
        }
        if !raw.is_image {
            doc_links.push(raw);
        }
    }
    let links = attach_links(&blocks, doc_links);

    ParsedDoc {
        body_offset,
        frontmatter_error,
        blocks,
        links,
        assets,
    }
}

/// 独立遍历 AST 收集 Link 节点：块遍历只下钻块级节点，链接在段落/标题等
/// inline 内容里，必须单独扫一遍。
fn collect_links<'n>(
    node: &'n AstNode<'n>,
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
) -> Vec<RawLink> {
    let mut out = Vec::new();
    collect_links_into(node, source, line_starts, body_offset, &mut out);
    out
}

fn collect_links_into<'n>(
    node: &'n AstNode<'n>,
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
    out: &mut Vec<RawLink>,
) {
    for child in node.children() {
        let value = child.data.borrow().value.clone();
        let link_ref = match &value {
            NodeValue::Link(link) => Some((link, false)),
            NodeValue::Image(link) => Some((link, true)),
            _ => None,
        };
        if let Some((link, is_image)) = link_ref {
            let pos = child.data.borrow().sourcepos;
            let start = to_byte_at(
                source,
                line_starts,
                body_offset,
                pos.start.line,
                pos.start.column,
            );
            let end = (to_byte_at(
                source,
                line_starts,
                body_offset,
                pos.end.line,
                pos.end.column,
            ) + 1)
                .min(source.len());
            let raw = &source[start..end];
            let path_span = inline_path_span(raw, start);
            out.push(RawLink {
                target: link.url.clone(),
                text: child.collect_text().trim().to_string(),
                raw: raw.to_string(),
                start_byte: start,
                path_start_byte: path_span.map(|s| s.0),
                path_end_byte: path_span.map(|s| s.1),
                is_image,
            });
        }
        collect_links_into(child, source, line_starts, body_offset, out);
    }
}

fn to_byte_at(
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
    line: usize,
    column: usize,
) -> usize {
    if line == 0 {
        return body_offset;
    }
    let start = line_starts.get(line - 1).copied().unwrap_or(source.len());
    (start + column.saturating_sub(1) + body_offset).min(source.len())
}

/// 定位行内链接 destination 的 path 段（不含 fragment），返回绝对字节区间。
///
/// 只处理 `[text](dest)` / `![alt](dest)`（含 `<...>` 与平衡括号）；
/// 引用式/自动链接返回 None。字节扫描只找 ASCII 分隔符，UTF-8 续字节不会误命中。
fn inline_path_span(raw: &str, abs_start: usize) -> Option<(usize, usize)> {
    let b = raw.as_bytes();
    let mut i = 0usize;
    if b.first() == Some(&b'!') {
        i = 1;
    }
    if b.get(i) != Some(&b'[') {
        return None;
    }
    i += 1;
    let mut depth = 1i32;
    while i < b.len() {
        match b[i] {
            b'\\' => i = (i + 2).min(b.len()),
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    break;
                }
            }
            _ => i += 1,
        }
    }
    if depth != 0 || b.get(i) != Some(&b'(') {
        return None;
    }
    i += 1;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let (dest_start, dest_end) = if b.get(i) == Some(&b'<') {
        i += 1;
        let start = i;
        while i < b.len() && b[i] != b'>' {
            i = if b[i] == b'\\' {
                (i + 2).min(b.len())
            } else {
                i + 1
            };
        }
        if i >= b.len() {
            return None;
        }
        (start, i)
    } else {
        let start = i;
        let mut parens = 0i32;
        while i < b.len() {
            match b[i] {
                b'\\' => i = (i + 2).min(b.len()),
                b'(' => {
                    parens += 1;
                    i += 1;
                }
                b')' => {
                    if parens == 0 {
                        break;
                    }
                    parens -= 1;
                    i += 1;
                }
                c if c.is_ascii_whitespace() && parens == 0 => break,
                _ => i += 1,
            }
        }
        (start, i)
    };
    if dest_end < dest_start {
        return None;
    }
    let mut path_end = dest_end;
    let mut j = dest_start;
    while j < dest_end {
        match b[j] {
            b'\\' => j = (j + 2).min(b.len()),
            b'#' => {
                path_end = j;
                break;
            }
            _ => j += 1,
        }
    }
    Some((abs_start + dest_start, abs_start + path_end))
}

/// 把链接节点归到块，并识别“独占段落的单一链接”为嵌入（spec §2.4）。
fn attach_links(blocks: &[Block], raw_links: Vec<RawLink>) -> Vec<BlockLink> {
    let mut by_block: Vec<Vec<RawLink>> = (0..blocks.len()).map(|_| Vec::new()).collect();
    for raw in raw_links {
        let Some(index) = blocks
            .iter()
            .position(|b| raw.start_byte >= b.start_byte && raw.start_byte < b.end_byte)
        else {
            continue;
        };
        by_block[index].push(raw);
    }

    let mut links = Vec::new();
    for (index, mut block_links) in by_block.into_iter().enumerate() {
        let block = &blocks[index];
        block_links.sort_by_key(|l| l.start_byte);
        let standalone = block.kind == BlockKind::Paragraph && block_links.len() == 1;
        let embed = standalone && {
            let raw = &block_links[0].raw;
            // ID 是徽记，不参与“独占段落链接”判断；否则显式/隐式嵌入
            // 只要带冻结 ID 就会退化成普通链接。
            let trimmed = match &block.block_id {
                Some(span) if span.start_byte >= block.start_byte => {
                    let rel = span.start_byte - block.start_byte;
                    block.text[..rel].trim()
                }
                _ => block.text.trim(),
            };
            let embed_suffix = |rest: &str| {
                let rest = rest.trim();
                rest == "{.embed}"
                    || (rest.starts_with('{')
                        && rest.ends_with('}')
                        && rest[1..rest.len() - 1].trim() == ".embed")
            };
            trimmed == raw || trimmed.strip_prefix(raw).is_some_and(embed_suffix)
        };
        for raw in block_links {
            links.push(BlockLink {
                block_index: index,
                target: raw.target,
                text: raw.text,
                raw: raw.raw,
                path_start_byte: raw.path_start_byte,
                path_end_byte: raw.path_end_byte,
                embed,
            });
        }
    }
    links
}

fn is_text_block(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Heading | BlockKind::Paragraph | BlockKind::QuoteParagraph | BlockKind::ListItem
    )
}

/// 非文本块尾部独立一行 `^id`：从块源切片中剥离，挂到前一块。
/// 只接受行首无缩进的 canonical trailer，避免把代码/脚注内容误当 trailer。
struct TrailerLine {
    content_len: usize,
    id_start: usize,
    id_end: usize,
    id: String,
}

fn split_trailer_line(text: &str) -> Option<TrailerLine> {
    let end = text.trim_end_matches(['\n', '\r']).len();
    let line_start = text[..end].rfind('\n').map(|i| i + 1)?;
    let line = &text[line_start..end];
    if line.starts_with([' ', '\t']) || !line.starts_with('^') {
        return None;
    }
    let token = line.trim_end_matches([' ', '\t']);
    let id = valid_id_token(token)?.to_string();
    let content = text[..line_start].trim_end_matches(['\n', '\r', ' ', '\t']);
    if content.trim().is_empty() {
        return None;
    }
    Some(TrailerLine {
        content_len: content.len(),
        id_start: line_start,
        id_end: line_start + token.len(),
        id,
    })
}

fn is_trailer_block(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Code
            | BlockKind::Math
            | BlockKind::Table
            | BlockKind::Html
            | BlockKind::Footnote
    )
}

/// 冻结 ID 的唯一合法形态：5 位小写 base36，不含 `^`（spec §2.3）。
pub fn is_valid_block_id(id: &str) -> bool {
    id.len() == 5
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn valid_id_token(token: &str) -> Option<&str> {
    let rest = token.strip_prefix('^')?;
    if rest.len() != 5
        || !rest
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return None;
    }
    Some(rest)
}

/// 行尾 ID：必须是最后 token，且 token 前有 ASCII 空格或制表符；不改变 text。
///
/// 与编辑器 `blockIds.ts` 的 `ID_RE` 同语义（AGENTS 规则 6）：换行等其它
/// Unicode 空白不算分隔符，否则 Rust 会接受 `foo\n^abc12` 而编辑器不会。
fn find_inline_id(text: &str) -> Option<(String, usize, usize)> {
    let end = text.trim_end_matches([' ', '\t', '\r', '\n']).len();
    if end == 0 {
        return None;
    }
    let token_start = text[..end].rfind([' ', '\t']).map(|i| i + 1)?;
    let line_start = text[..token_start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    if text[line_start..token_start].trim().is_empty() {
        // `  ^id` 这种独立 ID 行不是文本块的行尾 ID；留给 trailer 规则判定。
        return None;
    }
    let token = &text[token_start..end];
    let id = valid_id_token(token)?;
    // token 前必须有空格/制表符（rfind 已保证）；token 本身必须在末尾。
    Some((id.to_string(), token_start, end))
}

fn utf16_of(source: &str, byte: usize) -> usize {
    source[..byte.min(source.len())].encode_utf16().count()
}

/// Setext 标题的内容区末端（标题行/多行标题的最后一行，不含下划线行）。
/// 返回相对 `text` 的字节长度；非 setext 标题返回 None。
pub(crate) fn setext_content_end(text: &str) -> Option<usize> {
    let last_newline = text.rfind('\n')?;
    let underline = text[last_newline + 1..].trim();
    if underline.is_empty() || !underline.chars().all(|c| c == '=' || c == '-') {
        return None;
    }
    let content = text[..last_newline].trim_end_matches([' ', '\t']);
    if content.trim().is_empty() {
        return None;
    }
    Some(content.len())
}

fn attach_block_ids(source: &str, blocks: &mut Vec<Block>) {
    // 1) 文本块的行尾 ID。Setext 标题的 ID 在内容末行（下划线之前）。
    for b in blocks.iter_mut() {
        if !is_text_block(b.kind) {
            continue;
        }
        let id_target = if b.kind == BlockKind::Heading {
            setext_content_end(&b.text).map_or(b.text.as_str(), |end| &b.text[..end])
        } else {
            &b.text
        };
        if let Some((id, local_start, local_end)) = find_inline_id(id_target) {
            let start = b.start_byte + local_start;
            let end = b.start_byte + local_end;
            b.block_id = Some(BlockIdSpan {
                id,
                start_byte: start,
                end_byte: end,
                start_utf16: utf16_of(source, start),
                end_utf16: utf16_of(source, end),
            });
        }
    }

    // 2) 围栏代码/公式/表格/HTML/脚注：块后单独一行的 ID 作为 trailer，
    // 该行不是正文块，移除后重排 ordinal。允许与块之间隔空行：
    // 公式与 HTML 块会吞掉紧邻的下一行，freeze 写入的 canonical 形态是
    // `块\n\n^id\n`，因此这里必须跨空白匹配。
    //
    // 按源坐标找 trailer 而不是按 AST 顺序：comrak 会把脚注定义挪到文档末尾，
    // 脚注 trailer 段落在 AST 中先于脚注出现。
    let mut remove = vec![false; blocks.len()];
    for i in 0..blocks.len() {
        if !is_trailer_block(blocks[i].kind) || blocks[i].block_id.is_some() {
            continue;
        }
        let mut best: Option<(usize, usize)> = None; // (paragraph index, start_byte)
        for (j, candidate) in blocks.iter().enumerate() {
            if candidate.kind != BlockKind::Paragraph || candidate.start_byte < blocks[i].end_byte {
                continue;
            }
            let line_start = source[..candidate.start_byte.min(source.len())]
                .rfind('\n')
                .map(|i| i + 1)
                .unwrap_or(0);
            if candidate.start_byte != line_start {
                continue; // trailer 必须从行首开始，不接受缩进
            }
            let between = &source
                [blocks[i].end_byte.min(source.len())..candidate.start_byte.min(source.len())];
            if !between.chars().all(char::is_whitespace) {
                continue;
            }
            if !candidate.text.starts_with('^') || valid_id_token(candidate.text.trim()).is_none() {
                continue;
            }
            if best.is_none_or(|(_, start)| candidate.start_byte < start) {
                best = Some((j, candidate.start_byte));
            }
        }
        let Some((j, _)) = best else {
            continue;
        };
        let next = &blocks[j];
        let Some(id) = valid_id_token(next.text.trim()) else {
            continue;
        };
        let Some(local_start) = next.text.find('^') else {
            continue;
        };
        let start = next.start_byte + local_start;
        let end = start + 1 + id.len();
        blocks[i].block_id = Some(BlockIdSpan {
            id: id.to_string(),
            start_byte: start,
            end_byte: end,
            start_utf16: utf16_of(source, start),
            end_utf16: utf16_of(source, end),
        });
        remove[j] = true;
    }
    if remove.iter().any(|x| *x) {
        let mut idx = 0;
        blocks.retain(|_| {
            let keep = !remove[idx];
            idx += 1;
            keep
        });
        renumber_ordinals(blocks);
    }
}

fn renumber_ordinals(blocks: &mut [Block]) {
    let mut heading = u32::MAX;
    let mut ordinal = 0u32;
    for b in blocks.iter_mut() {
        if b.kind == BlockKind::Heading {
            heading = b.heading_index;
            ordinal = 1;
            b.ordinal = 1;
            continue;
        }
        if b.heading_index != heading {
            heading = b.heading_index;
            ordinal = 0;
        }
        ordinal += 1;
        b.ordinal = ordinal;
    }
}

fn comrak_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.superscript = true;
    options.extension.footnotes = true;
    options.render.sourcepos = true;
    options
}

/// spec §2.5：首行必须是 `---`，到下一个 `---` 或 `...` 结束。
fn split_frontmatter(source: &str) -> (usize, Option<String>) {
    let mut lines = source.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return (0, None);
    };
    if first.trim_end() != "---" {
        return (0, None);
    }
    let mut offset = first.len();
    for line in lines {
        let trimmed = line.trim_end();
        if trimmed == "---" || trimmed == "..." {
            return (offset + line.len(), None);
        }
        offset += line.len();
    }
    // 无闭合：整篇按正文处理并标错
    (0, Some("frontmatter 未闭合（缺结束定界符）".to_string()))
}

fn line_start_table(source: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (i, b) in source.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

struct Ctx<'a> {
    source: &'a str,
    line_starts: &'a [usize],
    body_offset: usize,
    heading_index: u32,
    ordinal: u32,
    in_quote: u32,
    utf16_cursor_byte: usize,
    utf16_cursor_count: usize,
    blocks: &'a mut Vec<Block>,
}

impl<'a> Ctx<'a> {
    fn to_byte(&self, line: usize, column: usize) -> usize {
        // comrak sourcepos 为 1 基行/列（列按字节）；正文坐标 + body_offset = 原文坐标
        to_byte_at(
            self.source,
            self.line_starts,
            self.body_offset,
            line,
            column,
        )
    }

    /// 块按文档顺序产出，用单调 cursor 累计 UTF-16 码元，整体 O(n)。
    fn utf16_at(&mut self, byte: usize) -> usize {
        let byte = byte.min(self.source.len());
        if byte >= self.utf16_cursor_byte {
            self.utf16_cursor_count += self.source[self.utf16_cursor_byte..byte]
                .encode_utf16()
                .count();
            self.utf16_cursor_byte = byte;
            self.utf16_cursor_count
        } else {
            // 列表分段/异常顺序时回退到直接计算，保证正确性。
            self.source[..byte].encode_utf16().count()
        }
    }

    fn push(&mut self, kind: BlockKind, level: Option<u8>, start: usize, end: usize) {
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        let start_utf16 = self.utf16_at(start);
        let end_utf16 = start_utf16 + self.source[start..end].encode_utf16().count();
        self.ordinal += 1;
        self.blocks.push(Block {
            heading_index: self.heading_index,
            ordinal: self.ordinal,
            kind,
            level,
            start_byte: start,
            end_byte: end,
            start_utf16,
            end_utf16,
            text: self.source[start..end].to_string(),
            block_id: None,
        });
    }

    /// 非文本块尾部独立 `^id` 直接挂在块上，并从块 text/end 中移除。
    fn push_non_text(&mut self, kind: BlockKind, start: usize, end: usize) {
        let text = &self.source[start..end];
        if let Some(trailer) = split_trailer_line(text) {
            let content_end = start + trailer.content_len;
            self.push(kind, None, start, content_end);
            let index = self.blocks.len() - 1;
            let id_start = start + trailer.id_start;
            let id_end = start + trailer.id_end;
            let start_utf16 = self.utf16_at(id_start);
            let end_utf16 = self.utf16_at(id_end);
            self.blocks[index].block_id = Some(BlockIdSpan {
                id: trailer.id,
                start_byte: id_start,
                end_byte: id_end,
                start_utf16,
                end_utf16,
            });
            return;
        }
        self.push(kind, None, start, end);
    }

    fn push_paragraph(&mut self, start: usize, end: usize) {
        let text = &self.source[start..end];
        let trailer = split_trailer_line(text);
        if let Some(trailer) = &trailer
            && is_math_block(&text[..trailer.content_len])
        {
            let content_end = start + trailer.content_len;
            self.push(BlockKind::Math, None, start, content_end);
            let index = self.blocks.len() - 1;
            let id_start = start + trailer.id_start;
            let id_end = start + trailer.id_end;
            let start_utf16 = self.utf16_at(id_start);
            let end_utf16 = self.utf16_at(id_end);
            self.blocks[index].block_id = Some(BlockIdSpan {
                id: trailer.id.clone(),
                start_byte: id_start,
                end_byte: id_end,
                start_utf16,
                end_utf16,
            });
            return;
        }
        let kind = if is_math_block(text) {
            BlockKind::Math
        } else if self.in_quote > 0 {
            BlockKind::QuoteParagraph
        } else {
            BlockKind::Paragraph
        };
        self.push(kind, None, start, end);
    }

    fn push_heading(&mut self, level: u8, start: usize, end: usize) {
        self.heading_index += 1;
        self.ordinal = 1;
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        let start_utf16 = self.utf16_at(start);
        let end_utf16 = start_utf16 + self.source[start..end].encode_utf16().count();
        self.blocks.push(Block {
            heading_index: self.heading_index,
            ordinal: 1,
            kind: BlockKind::Heading,
            level: Some(level),
            start_byte: start,
            end_byte: end,
            start_utf16,
            end_utf16,
            text: self.source[start..end].to_string(),
            block_id: None,
        });
    }

    fn walk_children<'n>(&mut self, node: &'n AstNode<'n>) {
        for child in node.children() {
            self.visit(child);
        }
    }

    fn visit<'n>(&mut self, node: &'n AstNode<'n>) {
        let pos = node.data.borrow().sourcepos;
        let start = self.to_byte(pos.start.line, pos.start.column);
        // comrak end 列为末字节（含）；换算为开区间
        let end_inclusive = self.to_byte(pos.end.line, pos.end.column);
        let end = (end_inclusive + 1).min(self.source.len());

        match &node.data.borrow().value {
            NodeValue::Document => self.walk_children(node),
            NodeValue::FrontMatter(_) => {}
            NodeValue::Heading(h) => {
                self.push_heading(h.level, start, end);
            }
            NodeValue::Paragraph => {
                self.push_paragraph(start, end);
            }
            NodeValue::CodeBlock(_) => self.push(BlockKind::Code, None, start, end),
            NodeValue::HtmlBlock(_) => self.push_non_text(BlockKind::Html, start, end),
            NodeValue::Table(_) => self.push_non_text(BlockKind::Table, start, end),
            NodeValue::FootnoteDefinition(_) => {
                self.push_non_text(BlockKind::Footnote, start, end);
            }
            NodeValue::BlockQuote => {
                self.in_quote += 1;
                self.walk_children(node);
                self.in_quote -= 1;
            }
            NodeValue::List(_) => self.walk_children(node),
            NodeValue::Item(_) => self.visit_item(node, start, end),
            NodeValue::ThematicBreak(_) => {}
            _ => {}
        }
    }

    /// 列表项按内容段成块：嵌套列表把父项切成若干段，各段与嵌套项都不重叠。
    /// 这样嵌套列表后的尾段不会丢失，同时保持“列表项不重复产出子段落”。
    fn visit_item<'n>(&mut self, node: &'n AstNode<'n>, start: usize, end: usize) {
        let mut cursor = start;
        for child in node.children() {
            let child_value = child.data.borrow().value.clone();
            if !matches!(child_value, NodeValue::List(_)) {
                continue;
            }
            let cpos = child.data.borrow().sourcepos;
            let child_start = self.to_byte(cpos.start.line, cpos.start.column);
            let child_end =
                (self.to_byte(cpos.end.line, cpos.end.column) + 1).min(self.source.len());
            self.push_item_segment(cursor, child_start.min(end));
            self.walk_children(child);
            cursor = child_end.max(cursor);
        }
        self.push_item_segment(cursor, end);
    }

    fn push_item_segment(&mut self, start: usize, end: usize) {
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        let slice = &self.source[start..end];
        let leading = slice.len() - slice.trim_start().len();
        let trailing = slice.len() - slice.trim_end().len();
        let start = start + leading;
        let end = end.saturating_sub(trailing);
        if start < end {
            self.push(BlockKind::ListItem, None, start, end);
        }
    }
}

fn is_math_block(text: &str) -> bool {
    let t = text.trim();
    t.len() >= 4 && t.starts_with("$$") && t.ends_with("$$")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(doc: &ParsedDoc) -> Vec<&'static str> {
        doc.blocks
            .iter()
            .map(|b| match b.kind {
                BlockKind::Heading => "heading",
                BlockKind::Paragraph => "paragraph",
                BlockKind::QuoteParagraph => "quote_paragraph",
                BlockKind::ListItem => "list_item",
                BlockKind::Code => "code",
                BlockKind::Math => "math",
                BlockKind::Table => "table",
                BlockKind::Html => "html",
                BlockKind::Footnote => "footnote",
            })
            .collect()
    }

    #[test]
    fn frontmatter_skipped_and_body_indexed() {
        let src = "---\ntitle: x\n---\n# 标题\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(doc.body_offset, "---\ntitle: x\n---\n".len());
        assert!(doc.frontmatter_error.is_none());
        assert_eq!(kinds(&doc), vec!["heading", "paragraph"]);
        // 偏移以原文为坐标系
        let h = &doc.blocks[0];
        assert_eq!(&src[h.start_byte..h.end_byte], "# 标题");
    }

    #[test]
    fn unclosed_frontmatter_is_body_and_flagged() {
        let src = "---\ntitle: x\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(doc.body_offset, 0);
        assert!(doc.frontmatter_error.is_some());
    }

    #[test]
    fn heading_index_and_ordinal() {
        let src = "# A\np1\n\np2\n\n## B\np3\n";
        let doc = parse_doc(src);
        let addrs: Vec<(u32, u32)> = doc
            .blocks
            .iter()
            .map(|b| (b.heading_index, b.ordinal))
            .collect();
        assert_eq!(
            addrs,
            vec![(1, 1), (1, 2), (1, 3), (2, 1), (2, 2)],
            "标题前内容与段内序号"
        );
    }

    #[test]
    fn blocks_before_first_heading_use_zero() {
        let doc = parse_doc("前言\n\n# A\n");
        assert_eq!(doc.blocks[0].heading_index, 0);
        assert_eq!(doc.blocks[0].ordinal, 1);
    }

    #[test]
    fn quotes_split_per_paragraph() {
        let doc = parse_doc("> 第一段\n\n> 第二段\n");
        assert_eq!(kinds(&doc), vec!["quote_paragraph", "quote_paragraph"]);
    }

    #[test]
    fn list_items_cover_and_nested_own_blocks() {
        let src = "- 一\n  - 甲\n  - 乙\n- 二\n";
        let doc = parse_doc(src);
        assert_eq!(
            kinds(&doc),
            vec!["list_item", "list_item", "list_item", "list_item"]
        );
        // 区间互不重叠
        let mut ranges: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| (b.start_byte, b.end_byte))
            .collect();
        ranges.sort();
        for w in ranges.windows(2) {
            assert!(w[0].1 <= w[1].0, "区间重叠：{w:?}");
        }
    }

    #[test]
    fn nested_list_tail_paragraph_not_lost() {
        let src = "- a\n  - b\n\n  c\n";
        let doc = parse_doc(src);
        assert!(
            doc.blocks.iter().any(|b| b.text.contains('c')),
            "嵌套列表后的段落不应丢失：{:?}",
            doc.blocks.iter().map(|b| &b.text).collect::<Vec<_>>()
        );
        let mut ranges: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| (b.start_byte, b.end_byte))
            .collect();
        ranges.sort();
        for w in ranges.windows(2) {
            assert!(w[0].1 <= w[1].0, "区间重叠：{w:?}");
        }
        for b in &doc.blocks {
            assert_eq!(b.text, &src[b.start_byte..b.end_byte]);
            assert_eq!(b.start_utf16, src[..b.start_byte].encode_utf16().count());
            assert_eq!(b.end_utf16, src[..b.end_byte].encode_utf16().count());
        }
    }

    #[test]
    fn math_block_detection() {
        let doc = parse_doc("$$\nE=mc^2\n$$\n\n普通段落\n");
        assert_eq!(kinds(&doc), vec!["math", "paragraph"]);
    }

    #[test]
    fn code_table_footnote() {
        let src =
            "```rs\nfn main() {}\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n正文[^1]\n\n[^1]: 注\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["code", "table", "paragraph", "footnote"]);
    }

    #[test]
    fn text_matches_source_slice() {
        let src = "# 标题\n\n段落**加粗**\n";
        let doc = parse_doc(src);
        for b in &doc.blocks {
            assert_eq!(b.text, &src[b.start_byte..b.end_byte]);
            assert!(b.start_byte <= b.end_byte);
        }
    }

    #[test]
    fn inline_block_id_is_extracted_without_changing_text() {
        let src = "# 标题 ^h3k9m\n\n段落 ^abc12\n\n- 列表 ^x9y8z\n";
        let doc = parse_doc(src);
        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|i| i.id.as_str()))
            .collect();
        assert_eq!(ids, vec!["h3k9m", "abc12", "x9y8z"]);
        for b in &doc.blocks {
            assert_eq!(b.text, &src[b.start_byte..b.end_byte]);
        }
        let p = doc
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Paragraph)
            .unwrap();
        let span = p.block_id.as_ref().unwrap();
        assert_eq!(&src[span.start_byte..span.end_byte], "^abc12");
        assert_eq!(
            span.start_utf16,
            src[..span.start_byte].encode_utf16().count()
        );
    }

    #[test]
    fn invalid_or_unanchored_ids_are_plain_text() {
        let src = "# 标题^h3k9m\n\n段落 ^ABCDE\n\n段落 ^abc1\n";
        let doc = parse_doc(src);
        assert!(doc.blocks.iter().all(|b| b.block_id.is_none()));
    }

    #[test]
    fn non_text_block_trailer_id_is_attached_and_line_removed() {
        let src = "```rs\nfn main() {}\n```\n^c0de5\n\n下一段\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["code", "paragraph"]);
        let code = &doc.blocks[0];
        assert_eq!(code.block_id.as_ref().unwrap().id, "c0de5");
        assert_eq!(code.text, "```rs\nfn main() {}\n```");
        assert_eq!(doc.blocks[1].ordinal, 2);
        assert_eq!(doc.blocks[1].text, "下一段");
    }

    #[test]
    fn duplicate_or_invalid_trailer_is_not_attached() {
        let src = "```\nx\n```\n^bad-id\n\n正文\n";
        let doc = parse_doc(src);
        assert!(doc.blocks.iter().all(|b| b.block_id.is_none()));
        // trailer 不得缩进（避免把代码/脚注内容当 trailer）
        let doc = parse_doc("```\nx\n```\n  ^abc12\n\n正文\n");
        assert!(doc.blocks.iter().all(|b| b.block_id.is_none()));
    }

    #[test]
    fn utf16_offsets_match_cm_semantics() {
        // 中文 1 码元/字；emoji（星平面）2 码元；组合字符各占 1 码元
        let src = "中文😀段落\n";
        let doc = parse_doc(src);
        let p = &doc.blocks[0];
        assert_eq!(p.start_utf16, 0);
        // "中文😀段落" = 2 + 2 + 2 = 6 个 UTF-16 码元
        assert_eq!(p.end_utf16, 6);
        assert_eq!(p.end_byte, src.trim_end().len());
    }

    #[test]
    fn inline_id_offsets_survive_emoji_and_combining_marks() {
        let src = "标题 😀 e\u{0301} ^h3k9m\n";
        let doc = parse_doc(src);
        let block = &doc.blocks[0];
        let span = block.block_id.as_ref().expect("行尾 ID");
        assert_eq!(span.id, "h3k9m");
        assert_eq!(&src[span.start_byte..span.end_byte], "^h3k9m");
        assert_eq!(
            span.start_utf16,
            src[..span.start_byte].encode_utf16().count()
        );
        assert_eq!(span.end_utf16, src[..span.end_byte].encode_utf16().count());
    }

    #[test]
    fn quote_and_list_item_inline_ids_keep_source_offsets() {
        let src = "> 引用 😀 ^q1w2e\n\n- 列表项 ^l3k4j\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["quote_paragraph", "list_item"]);
        let quote = doc.blocks[0].block_id.as_ref().unwrap();
        let list = doc.blocks[1].block_id.as_ref().unwrap();
        assert_eq!(&src[quote.start_byte..quote.end_byte], "^q1w2e");
        assert_eq!(&src[list.start_byte..list.end_byte], "^l3k4j");
        for b in &doc.blocks {
            let span = b.block_id.as_ref().unwrap();
            assert_eq!(
                span.start_utf16,
                src[..span.start_byte].encode_utf16().count()
            );
            assert_eq!(span.end_utf16, src[..span.end_byte].encode_utf16().count());
        }
    }

    #[test]
    fn id_requires_space_or_tab_separator_not_newline() {
        // 软换行后的 `^id` 不是行尾 ID：与编辑器按行判断的口径一致
        let doc = parse_doc("第一行\n^abc12\n");
        assert!(doc.blocks[0].block_id.is_none());
        // 制表符与行尾空白是合法分隔
        let doc = parse_doc("正文\t^abc12  \n");
        assert_eq!(doc.blocks[0].block_id.as_ref().unwrap().id, "abc12");
    }

    #[test]
    fn html_entity_escaped_caret_is_plain_text() {
        let doc = parse_doc("正文 &#94;abc12\n");
        assert!(doc.blocks[0].block_id.is_none());
    }

    #[test]
    fn trailer_id_is_attached_across_all_non_text_kinds() {
        let src = "```\nx\n```\n^c0de5\n\n$$\nE=mc^2\n$$\n\n^m4th5\n\n| a |\n| - |\n| 1 |\n\n^t4b1e\n\n<div>x</div>\n\n^h7tm1\n\n正文[^1]\n\n[^1]: 注\n\n^f00t1\n";
        let doc = parse_doc(src);
        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|s| s.id.as_str()))
            .collect();
        assert_eq!(ids, vec!["c0de5", "m4th5", "t4b1e", "h7tm1", "f00t1"]);
        let kinds: Vec<_> = doc.blocks.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            vec![
                BlockKind::Code,
                BlockKind::Math,
                BlockKind::Table,
                BlockKind::Html,
                BlockKind::Paragraph,
                BlockKind::Footnote,
            ]
        );
    }

    #[test]
    fn non_text_trailer_without_blank_line_is_recognized() {
        let cases = [
            ("$$\nE=mc^2\n$$\n^m4th5\n", BlockKind::Math, "m4th5"),
            ("<div>x</div>\n^h7tm1\n", BlockKind::Html, "h7tm1"),
            (
                "正文[^1]\n\n[^1]: 注\n^f00t1\n",
                BlockKind::Footnote,
                "f00t1",
            ),
            ("| a |\n| - |\n| 1 |\n^t4b1e\n", BlockKind::Table, "t4b1e"),
        ];
        for (src, expected_kind, expected_id) in cases {
            let doc = parse_doc(src);
            let block = doc
                .blocks
                .iter()
                .find(|b| b.kind == expected_kind)
                .unwrap_or_else(|| panic!("{src:?} 未识别为 {expected_kind:?}: {:?}", doc.blocks));
            assert_eq!(
                block.block_id.as_ref().map(|id| id.id.as_str()),
                Some(expected_id),
                "{src:?} 的 trailer 未挂到 {}",
                expected_kind as u8
            );
            assert!(
                !block.text.contains(&format!("^{expected_id}")),
                "{src:?} 的 trailer 不应并入块 text"
            );
            assert!(
                !doc.blocks
                    .iter()
                    .any(|b| b.text.trim() == format!("^{expected_id}")),
                "{src:?} 的 trailer 不应作为独立正文块"
            );
        }
    }

    #[test]
    fn standalone_link_with_trailing_id_keeps_embed_semantics() {
        let src = "[隐式](sub/b.md) ^abc12\n\n[显式](sub/b.md){.embed} ^abc13\n\n[空白变体](sub/b.md){ .embed } ^abc14\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links.len(), 3);
        assert!(doc.links.iter().all(|link| link.embed), "{:?}", doc.links);
        assert_eq!(doc.links[0].block_index, 0, "链接应仍属于带 ID 的独占段落");
        assert_eq!(doc.blocks[0].block_id.as_ref().unwrap().id, "abc12");
        assert_eq!(doc.blocks[1].block_id.as_ref().unwrap().id, "abc13");
        assert_eq!(doc.blocks[2].block_id.as_ref().unwrap().id, "abc14");
    }

    #[test]
    fn trailer_removal_renumbers_ordinals_per_heading() {
        let src = "# A\n\n```\nx\n```\n^c0de5\n\n段落\n\n## B\n\n```\ny\n```\n^c0de6\n\n尾段\n";
        let doc = parse_doc(src);
        let addrs: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| (b.heading_index, b.ordinal, b.kind))
            .collect();
        assert_eq!(
            addrs,
            vec![
                (1, 1, BlockKind::Heading),
                (1, 2, BlockKind::Code),
                (1, 3, BlockKind::Paragraph),
                (2, 1, BlockKind::Heading),
                (2, 2, BlockKind::Code),
                (2, 3, BlockKind::Paragraph),
            ]
        );
        assert_eq!(doc.blocks[1].block_id.as_ref().unwrap().id, "c0de5");
        assert_eq!(doc.blocks[4].block_id.as_ref().unwrap().id, "c0de6");
    }

    #[test]
    fn trailer_only_attaches_when_isolated_between_blocks() {
        // trailer 行后还有正文：该段不是纯 trailer，不得吞掉正文
        let src = "```\nx\n```\n^c0de5 后文\n\n下一段\n";
        let doc = parse_doc(src);
        assert!(doc.blocks[0].block_id.is_none());
        assert!(doc.blocks[1].text.contains("后文"));
        // 文本块与代码块之间的独立 `^id` 行也不再作为正文块存在
        let src = "```\nx\n```\n^c0de5\n\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(doc.blocks.len(), 2);
        assert_eq!(doc.blocks[0].block_id.as_ref().unwrap().id, "c0de5");
        assert_eq!(doc.blocks[1].text, "正文");
        assert_eq!(doc.blocks[1].ordinal, 2);
    }

    #[test]
    fn setext_heading_id_is_on_content_line() {
        let src = "标题 ^h3k9m\n=====\n\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["heading", "paragraph"]);
        let heading = &doc.blocks[0];
        let span = heading.block_id.as_ref().expect("setext 标题 ID");
        assert_eq!(span.id, "h3k9m");
        assert_eq!(&src[span.start_byte..span.end_byte], "^h3k9m");
        assert_eq!(heading.text, "标题 ^h3k9m\n=====");
    }

    #[test]
    fn setext_heading_multiline_id_is_on_last_content_line() {
        let src = "第一行\n第二行 ^abc12\n=====\n";
        let doc = parse_doc(src);
        let heading = &doc.blocks[0];
        assert_eq!(heading.kind, BlockKind::Heading);
        let span = heading.block_id.as_ref().expect("多行 setext 标题 ID");
        assert_eq!(span.id, "abc12");
        assert_eq!(&src[span.start_byte..span.end_byte], "^abc12");
    }

    #[test]
    fn atx_heading_with_underline_like_body_is_not_setext() {
        let src = "# 标题\n---\n";
        let doc = parse_doc(src);
        assert_eq!(
            kinds(&doc),
            vec!["heading"],
            "--- 是分隔线，不是 heading 正文"
        );
        assert!(doc.blocks[0].block_id.is_none());
    }

    #[test]
    fn extracts_links_with_target_text_raw_and_block() {
        let src = "# A\n\n[文档](sub/b.md)\n\n前 [块引用](sub/b.md#^b1b1b) 后\n\n[同文](#^a1a1a)\n";
        let doc = parse_doc(src);
        let links = &doc.links;
        assert_eq!(links.len(), 3);
        assert_eq!(links[0].target, "sub/b.md");
        assert_eq!(links[0].text, "文档");
        assert_eq!(links[0].raw, "[文档](sub/b.md)");
        assert_eq!(doc.blocks[links[0].block_index].kind, BlockKind::Paragraph);
        assert_eq!(links[1].target, "sub/b.md#^b1b1b");
        assert_eq!(links[1].text, "块引用");
        assert!(!links[1].embed, "段内有其它文字，不是嵌入");
        assert_eq!(links[2].target, "#^a1a1a");
        assert_eq!(links[2].text, "同文");
        assert_eq!(links[2].raw, "[同文](#^a1a1a)");
    }

    #[test]
    fn standalone_paragraph_link_is_embed_and_suffix_is_allowed() {
        let src =
            "[隐式](sub/b.md)\n\n[显式](sub/b.md){.embed}\n\n[块嵌入](sub/b.md#^b1b1b){.embed}\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links.len(), 3);
        assert!(doc.links.iter().all(|l| l.embed), "独占段落应为嵌入");
        assert_eq!(doc.links[1].raw, "[显式](sub/b.md)");
    }

    #[test]
    fn links_in_code_are_not_extracted() {
        let src = "```\n[x](a.md)\n```\n\n前 `[y](b.md)` 后\n\n    [z](c.md)\n";
        let doc = parse_doc(src);
        assert!(doc.links.is_empty(), "代码围栏/行内代码/缩进代码不产生链接");
    }

    #[test]
    fn link_text_is_plain_text_and_images_use_alt() {
        let src = "[**粗体** 与 `代码`](a.md)\n\n[![图注](img.png)](b.md)\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links[0].text, "粗体 与 代码");
        assert_eq!(doc.links[1].text, "图注");
    }

    #[test]
    fn links_are_assigned_to_heading_list_and_quote_blocks() {
        let src = "# [标题内](a.md)\n\n- [列表内](b.md)\n\n> [引用内](c.md)\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links.len(), 3);
        let kinds: Vec<_> = doc
            .links
            .iter()
            .map(|l| doc.blocks[l.block_index].kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                BlockKind::Heading,
                BlockKind::ListItem,
                BlockKind::QuoteParagraph
            ]
        );
        for link in &doc.links {
            let block = &doc.blocks[link.block_index];
            assert!(
                block.text.contains(&link.raw),
                "raw 应落在所属块内：{link:?}"
            );
        }
    }

    #[test]
    fn link_destination_path_spans_cover_plain_angle_fragment_and_assets() {
        let src = "[普通](dir/a.md)\n\n[块](b.md#^abc12)\n\n[标题](c.md \"提示\")\n\n[角](<dir/with space.md>)\n\n[自](#^abc12)\n\n![图](assets/x.png)\n\n[引用][r]\n\n[r]: d.md\n";
        let doc = parse_doc(src);
        let spans: Vec<(&str, Option<&str>)> = doc
            .links
            .iter()
            .map(|l| {
                (
                    l.raw.as_str(),
                    l.path_start_byte
                        .zip(l.path_end_byte)
                        .map(|(s, e)| &src[s..e]),
                )
            })
            .collect();
        assert_eq!(spans[0].1, Some("dir/a.md"));
        assert_eq!(spans[1].1, Some("b.md"), "fragment 不属 path span");
        assert_eq!(spans[2].1, Some("c.md"), "title 不属 path span");
        assert_eq!(spans[3].1, Some("dir/with space.md"));
        assert_eq!(spans[4].1, Some(""), "同文档 #^id 的 path 为空");
        assert_eq!(spans[5].1, None, "引用式链接不提供 span");
        assert_eq!(
            doc.assets.len(),
            2,
            "同文档锚点也进 assets（missing_assets 过滤空路径）"
        );
        let asset = doc
            .assets
            .iter()
            .find(|a| a.target == "assets/x.png")
            .expect("图片 asset");
        assert_eq!(
            asset
                .path_start_byte
                .zip(asset.path_end_byte)
                .map(|(s, e)| &src[s..e]),
            Some("assets/x.png")
        );
    }

    #[test]
    fn duplicate_candidates_are_kept_by_parser_and_demoted_by_index() {
        // parser 只负责结构；全库唯一性由索引层裁决（见 index 测试）
        let doc = parse_doc("甲 ^abc12\n\n乙 ^abc12\n");
        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|s| s.id.as_str()))
            .collect();
        assert_eq!(ids, vec!["abc12", "abc12"]);
    }
}
