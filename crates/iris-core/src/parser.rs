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
}

#[derive(Debug, Clone)]
pub struct ParsedDoc {
    /// frontmatter 之后的字节偏移（无 frontmatter 时为 0）
    pub body_offset: usize,
    /// frontmatter 未闭合等标错（spec §2.5：整篇按正文处理并在索引标错）
    pub frontmatter_error: Option<String>,
    pub blocks: Vec<Block>,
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
        blocks: &mut blocks,
    };

    let arena = Arena::new();
    let options = comrak_options();
    let root = comrak::parse_document(&arena, body, &options);
    ctx.walk_children(root);

    ParsedDoc {
        body_offset,
        frontmatter_error,
        blocks,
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
    blocks: &'a mut Vec<Block>,
}

impl<'a> Ctx<'a> {
    fn to_byte(&self, line: usize, column: usize) -> usize {
        // comrak sourcepos 为 1 基行/列（列按字节）；正文坐标 + body_offset = 原文坐标
        if line == 0 {
            return self.body_offset;
        }
        let start = self
            .line_starts
            .get(line - 1)
            .copied()
            .unwrap_or(self.source.len());
        (start + column.saturating_sub(1) + self.body_offset).min(self.source.len())
    }

    fn utf16_at(&self, byte: usize) -> usize {
        self.source[..byte].encode_utf16().count()
    }

    fn push(&mut self, kind: BlockKind, level: Option<u8>, start: usize, end: usize) {
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        self.ordinal += 1;
        self.blocks.push(Block {
            heading_index: self.heading_index,
            ordinal: self.ordinal,
            kind,
            level,
            start_byte: start,
            end_byte: end,
            start_utf16: self.utf16_at(start),
            end_utf16: self.utf16_at(end),
            text: self.source[start..end].to_string(),
        });
    }

    fn push_heading(&mut self, level: u8, start: usize, end: usize) {
        self.heading_index += 1;
        self.ordinal = 1;
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        self.blocks.push(Block {
            heading_index: self.heading_index,
            ordinal: 1,
            kind: BlockKind::Heading,
            level: Some(level),
            start_byte: start,
            end_byte: end,
            start_utf16: self.utf16_at(start),
            end_utf16: self.utf16_at(end),
            text: self.source[start..end].to_string(),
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
                let text = &self.source[start..end];
                let kind = if is_math_block(text) {
                    BlockKind::Math
                } else if self.in_quote > 0 {
                    BlockKind::QuoteParagraph
                } else {
                    BlockKind::Paragraph
                };
                self.push(kind, None, start, end);
            }
            NodeValue::CodeBlock(_) => self.push(BlockKind::Code, None, start, end),
            NodeValue::HtmlBlock(_) => self.push(BlockKind::Html, None, start, end),
            NodeValue::Table(_) => self.push(BlockKind::Table, None, start, end),
            NodeValue::FootnoteDefinition(_) => self.push(BlockKind::Footnote, None, start, end),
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

    /// 列表项整体成块（覆盖自身内容）；嵌套列表的项各自成块（区间不重叠）。
    fn visit_item<'n>(&mut self, node: &'n AstNode<'n>, start: usize, end: usize) {
        // 块区间止于首个嵌套列表之前（嵌套项自有块）
        let mut item_end = end;
        for child in node.children() {
            let cpos = child.data.borrow().sourcepos;
            if matches!(child.data.borrow().value, NodeValue::List(_)) {
                item_end = self.to_byte(cpos.start.line, cpos.start.column);
                // 回退掉嵌套列表前的空白
                let slice = &self.source[start..item_end];
                item_end = start + slice.trim_end().len();
                break;
            }
        }
        self.push(BlockKind::ListItem, None, start, item_end.max(start));
        // 嵌套列表项各自成块
        for child in node.children() {
            if matches!(child.data.borrow().value, NodeValue::List(_)) {
                self.walk_children(child);
            }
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
}
