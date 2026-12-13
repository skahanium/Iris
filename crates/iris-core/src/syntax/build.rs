//! 内核侧语法模型构建：comrak AST + 方言识别结果 → `SyntaxModel`（spec §2.7.2）。
//!
//! 设计：
//! - 只复用**同一次** comrak 解析结果（不二次解析正文）；`blocks` / `dialect` / `links`
//!   由 `parser::parse_doc` 传入。
//! - 掩码（code / math / html / comment / frontmatter）在这里一次算出，供后续呈现层与
//!   方言扫描共用（消灭两套行内代码掩码，debt A47/A48）。
//! - 跨侧坐标统一 UTF-16 半开区间；字节区间供内核内部切片。
//! - 编号/计数不在这里重算：方言字段（`DialectDoc`）是单一来源，本模块只把它投影成 span。

use std::collections::HashSet;

use comrak::nodes::{AstNode, ListType, NodeValue, TableAlignment};

use crate::parser::{Block, BlockLink, CrossrefKind as ParserCrossrefKind, DialectDoc};
use crate::syntax::model::{
    Align, AutolinkKind, ConstructPayload, ConstructSpan, CrossrefKind, Diagnostic, FootnoteKind,
    IdPlacement, MaskKind, MaskRange, Severity, SyntaxModel,
};
use crate::syntax::registry::ConstructId;

/// 构建输入（全部借用，零拷贝）。
pub struct BuildInput<'a, 'n> {
    pub source: &'a str,
    pub body: &'a str,
    pub body_offset: usize,
    pub line_starts: &'a [usize],
    pub root: &'n AstNode<'n>,
    pub blocks: &'a [Block],
    pub links: &'a [BlockLink],
    pub dialect: &'a DialectDoc,
    pub frontmatter_error: Option<&'a str>,
}

/// 构建整篇文档的语法模型。
pub fn build(input: &BuildInput<'_, '_>) -> SyntaxModel {
    let mut b = Builder {
        input,
        constructs: Vec::new(),
        masks: Vec::new(),
        diagnostics: Vec::new(),
        embed_starts: input
            .links
            .iter()
            .filter(|l| l.embed)
            .map(|l| l.start_byte)
            .collect(),
        claimed: HashSet::new(),
    };

    if input.body_offset > 0 {
        b.masks.push(MaskRange {
            kind: MaskKind::Frontmatter,
            start_byte: 0,
            end_byte: input.body_offset,
            start_utf16: 0,
            end_utf16: 0,
        });
        b.constructs.push(ConstructSpan {
            id: ConstructId::Frontmatter,
            start_byte: 0,
            end_byte: input.body_offset,
            start_utf16: 0,
            end_utf16: 0,
            owner: None,
            payload: ConstructPayload::Frontmatter {
                body_offset: input.body_offset,
            },
        });
        if let Some(err) = input.frontmatter_error {
            b.diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "frontmatter".to_string(),
                message: err.to_string(),
                start_utf16: 0,
                end_utf16: 0,
            });
        }
    }

    // 方言已经认定的区间：AST 的通用链接/行内节点不再重复产出构造。
    for r in &input.dialect.crossrefs {
        b.claimed.insert((r.start_byte, r.end_byte));
    }
    for r in &input.dialect.footnote_refs {
        b.claimed.insert((r.start_byte, r.end_byte));
    }

    b.walk(input.root, None);

    // 引用式链接定义：comrak 解析后丢弃定义节点，这里按行补回（行首 `[label]:`）。
    b.push_reference_definitions();

    // 方言块级构造（callout / 题注 / 章节属性 / 脚注定义）。
    b.push_dialect_blocks();

    // 块 ID（parser 已做全库唯一性之外的语法判定）。
    for block in input.blocks {
        if let Some(span) = &block.block_id {
            let placement = if input.source[span.start_byte..].starts_with('^') {
                IdPlacement::Trailer
            } else {
                IdPlacement::Inline
            };
            b.constructs.push(ConstructSpan {
                id: ConstructId::BlockId,
                start_byte: span.start_byte,
                end_byte: span.end_byte,
                start_utf16: 0,
                end_utf16: 0,
                owner: None,
                payload: ConstructPayload::BlockId {
                    value: span.id.clone(),
                    placement,
                },
            });
        }
    }

    // 视图结构构造（§2.6）：存在时登记 `view_note` 与 `iris_query_block`。
    b.push_view_constructs();

    finish(input.source, b)
}

struct Builder<'a, 'n> {
    input: &'a BuildInput<'a, 'n>,
    constructs: Vec<ConstructSpan>,
    masks: Vec<MaskRange>,
    diagnostics: Vec<Diagnostic>,
    embed_starts: HashSet<usize>,
    claimed: HashSet<(usize, usize)>,
}

impl<'a, 'n> Builder<'a, 'n> {
    fn span_of(&self, node: &'n AstNode<'n>) -> Option<(usize, usize)> {
        let pos = node.data.borrow().sourcepos;
        if pos.start.line == 0 {
            return None;
        }
        let start = crate::parser::to_byte_at(
            self.input.source,
            self.input.line_starts,
            self.input.body_offset,
            pos.start.line,
            pos.start.column,
        );
        let end = (crate::parser::to_byte_at(
            self.input.source,
            self.input.line_starts,
            self.input.body_offset,
            pos.end.line,
            pos.end.column,
        ) + 1)
            .min(self.input.source.len());
        (end > start).then_some((start, end))
    }

    fn push(
        &mut self,
        id: ConstructId,
        (start, end): (usize, usize),
        owner: Option<u32>,
        payload: ConstructPayload,
    ) -> u32 {
        let idx = self.constructs.len() as u32;
        self.constructs.push(ConstructSpan {
            id,
            start_byte: start,
            end_byte: end,
            start_utf16: 0,
            end_utf16: 0,
            owner,
            payload,
        });
        idx
    }

    fn mask(&mut self, kind: MaskKind, (start, end): (usize, usize)) {
        self.masks.push(MaskRange {
            kind,
            start_byte: start,
            end_byte: end,
            start_utf16: 0,
            end_utf16: 0,
        });
    }

    fn walk(&mut self, node: &'n AstNode<'n>, owner: Option<u32>) {
        for child in node.children() {
            let span = self.span_of(child);
            let mut pushed: Option<u32> = None;

            {
                let data = child.data.borrow();
                match &data.value {
                    NodeValue::Document => {}
                    NodeValue::BlockQuote => {
                        if let Some(s) = span {
                            pushed = Some(self.push(
                                ConstructId::Blockquote,
                                s,
                                owner,
                                ConstructPayload::None,
                            ));
                        }
                    }
                    NodeValue::List(list) => {
                        if let Some(s) = span {
                            let id = match list.list_type {
                                ListType::Bullet => ConstructId::ListBullet,
                                ListType::Ordered => ConstructId::ListOrdered,
                            };
                            pushed = Some(self.push(id, s, owner, ConstructPayload::None));
                        }
                    }
                    NodeValue::TaskItem(_) => {
                        if let Some(s) = span {
                            pushed = Some(self.push(
                                ConstructId::TaskList,
                                s,
                                owner,
                                ConstructPayload::None,
                            ));
                        }
                    }
                    NodeValue::Paragraph => {
                        if let Some(s) = span {
                            pushed = Some(self.push(
                                ConstructId::Paragraph,
                                s,
                                owner,
                                ConstructPayload::None,
                            ));
                        }
                    }
                    NodeValue::Heading(h) => {
                        if let Some(s) = span {
                            let id = if h.setext {
                                ConstructId::HeadingSetext
                            } else {
                                ConstructId::HeadingAtx
                            };
                            pushed = Some(self.push(id, s, owner, ConstructPayload::None));
                        }
                    }
                    NodeValue::ThematicBreak(_) => {
                        if let Some(s) = span {
                            self.push(ConstructId::ThematicBreak, s, owner, ConstructPayload::None);
                        }
                    }
                    NodeValue::CodeBlock(cb) => {
                        if let Some(s) = span {
                            let info = cb.info.trim().to_string();
                            if info == "mermaid" {
                                self.push(
                                    ConstructId::Mermaid,
                                    s,
                                    owner,
                                    ConstructPayload::Mermaid,
                                );
                            } else {
                                let id = if cb.fenced {
                                    ConstructId::CodeFenced
                                } else {
                                    ConstructId::CodeIndented
                                };
                                self.push(id, s, owner, ConstructPayload::CodeFence { info });
                            }
                            self.mask(MaskKind::Code, s);
                        }
                    }
                    NodeValue::HtmlBlock(hb) => {
                        if let Some(s) = span {
                            let literal = hb.literal.trim_start();
                            let is_table = literal
                                .get(..6)
                                .is_some_and(|p| p.eq_ignore_ascii_case("<table"));
                            let is_comment = literal.starts_with("<!--");
                            let id = if is_table {
                                ConstructId::HtmlTable
                            } else if is_comment {
                                ConstructId::HtmlComment
                            } else {
                                ConstructId::HtmlBlock
                            };
                            self.push(
                                id,
                                s,
                                owner,
                                ConstructPayload::HtmlBlock {
                                    block_type: hb.block_type,
                                },
                            );
                            self.mask(MaskKind::Html, s);
                            if is_comment {
                                self.mask(MaskKind::Comment, s);
                            }
                        }
                    }
                    NodeValue::Table(t) => {
                        if let Some(s) = span {
                            let align = t
                                .alignments
                                .iter()
                                .map(|a| match a {
                                    TableAlignment::None => Align::None,
                                    TableAlignment::Left => Align::Left,
                                    TableAlignment::Center => Align::Center,
                                    TableAlignment::Right => Align::Right,
                                })
                                .collect();
                            pushed = Some(self.push(
                                ConstructId::Table,
                                s,
                                owner,
                                ConstructPayload::Table { align },
                            ));
                        }
                    }
                    NodeValue::MathBlock(mb) => {
                        if let Some(s) = span {
                            self.push(
                                ConstructId::Math,
                                s,
                                owner,
                                ConstructPayload::Math {
                                    display: true,
                                    closed: mb.closed,
                                },
                            );
                            self.mask(MaskKind::Math, s);
                        }
                    }
                    NodeValue::Math(m) => {
                        if let Some(s) = span {
                            self.push(
                                ConstructId::Math,
                                s,
                                owner,
                                ConstructPayload::Math {
                                    display: m.display_math,
                                    closed: true,
                                },
                            );
                            self.mask(MaskKind::Math, s);
                        }
                    }
                    NodeValue::Emph(_) | NodeValue::Strong(_) => {
                        if let Some(s) = span {
                            let strong = matches!(data.value, NodeValue::Strong(_));
                            pushed = Some(self.push(
                                ConstructId::Emphasis,
                                s,
                                owner,
                                ConstructPayload::Emphasis { strong },
                            ));
                        }
                    }
                    NodeValue::Strikethrough(_) => {
                        if let Some(s) = span {
                            pushed = Some(self.push(
                                ConstructId::Strikethrough,
                                s,
                                owner,
                                ConstructPayload::None,
                            ));
                        }
                    }
                    NodeValue::Code(_) => {
                        if let Some(s) = span {
                            self.push(ConstructId::CodeInline, s, owner, ConstructPayload::None);
                            self.mask(MaskKind::Code, s);
                        }
                    }
                    NodeValue::HtmlInline(raw) => {
                        if let Some(s) = span {
                            let comment = raw.trim_start().starts_with("<!--");
                            self.push(
                                if comment {
                                    ConstructId::HtmlComment
                                } else {
                                    ConstructId::HtmlInline
                                },
                                s,
                                owner,
                                ConstructPayload::HtmlInline,
                            );
                            self.mask(MaskKind::Html, s);
                            if comment {
                                self.mask(MaskKind::Comment, s);
                            }
                        }
                    }
                    NodeValue::Link(link) => {
                        if let Some(s) = span
                            && !self.claimed.contains(&s)
                        {
                            pushed = Some(self.push_link(s, owner, &link.url, child, false));
                        }
                    }
                    NodeValue::Image(link) => {
                        if let Some(s) = span
                            && !self.claimed.contains(&s)
                        {
                            pushed = Some(self.push_link(s, owner, &link.url, child, true));
                        }
                    }
                    NodeValue::LineBreak => {
                        if let Some(s) = span {
                            self.push(ConstructId::HardBreak, s, owner, ConstructPayload::None);
                        }
                    }
                    NodeValue::SoftBreak => {
                        if let Some(s) = span {
                            self.push(ConstructId::SoftBreak, s, owner, ConstructPayload::None);
                        }
                    }
                    NodeValue::Escaped => {
                        if let Some(s) = span {
                            self.push(
                                ConstructId::Escape,
                                s,
                                owner,
                                ConstructPayload::Escape {
                                    text: self.input.source[s.0..s.1].to_string(),
                                },
                            );
                        }
                    }
                    NodeValue::Text(_) => {
                        if let Some(s) = span {
                            self.push_entities(s);
                        }
                    }
                    // 脚注定义/引用由方言层统一产出（避免与 `DialectDoc` 双份）。
                    NodeValue::FootnoteDefinition(_) | NodeValue::FootnoteReference(_) => {}
                    _ => {}
                }
            }

            self.walk(child, pushed.or(owner));
        }
    }

    /// 行内链接分类：自动链接 / 引用式 / 内联 / 块引用 / 嵌入。
    fn push_link(
        &mut self,
        span: (usize, usize),
        owner: Option<u32>,
        url: &str,
        node: &'n AstNode<'n>,
        image: bool,
    ) -> u32 {
        let raw = self.input.source[span.0..span.1].to_string();
        let text = node.collect_text().trim().to_string();
        let shape = bracket_shape(&raw);

        if image {
            return match shape {
                BracketShape::Inline => self.push(
                    ConstructId::Image,
                    span,
                    owner,
                    ConstructPayload::Image {
                        target: url.to_string(),
                        alt: text,
                    },
                ),
                BracketShape::Ref(label) => self.push(
                    ConstructId::ImageReference,
                    span,
                    owner,
                    ConstructPayload::Reference { label, image: true },
                ),
                BracketShape::Angle | BracketShape::Bare => self.push(
                    ConstructId::Image,
                    span,
                    owner,
                    ConstructPayload::Image {
                        target: url.to_string(),
                        alt: text,
                    },
                ),
            };
        }

        if self.embed_starts.contains(&span.0) {
            return self.push(
                ConstructId::Embed,
                span,
                owner,
                ConstructPayload::Embed {
                    target: url.to_string(),
                },
            );
        }
        if url.contains("#^") {
            return self.push(
                ConstructId::BlockRef,
                span,
                owner,
                ConstructPayload::BlockRef {
                    target: url.to_string(),
                },
            );
        }
        match shape {
            BracketShape::Inline => self.push(
                ConstructId::LinkInline,
                span,
                owner,
                ConstructPayload::Link {
                    target: url.to_string(),
                    text,
                },
            ),
            BracketShape::Angle => self.push(
                ConstructId::Autolink,
                span,
                owner,
                ConstructPayload::Autolink {
                    url: url.to_string(),
                    kind: AutolinkKind::Angle,
                },
            ),
            BracketShape::Bare => self.push(
                ConstructId::Autolink,
                span,
                owner,
                ConstructPayload::Autolink {
                    url: url.to_string(),
                    kind: AutolinkKind::Bare,
                },
            ),
            BracketShape::Ref(label) => self.push(
                ConstructId::LinkReference,
                span,
                owner,
                ConstructPayload::Reference {
                    label,
                    image: false,
                },
            ),
        }
    }

    /// 在 Text 节点源切片内逐字节找 HTML 实体（`&name;` / `&#…;` / `&#x…;`）。
    fn push_entities(&mut self, (start, end): (usize, usize)) {
        let raw = &self.input.source[start..end];
        let bytes = raw.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != b'&' {
                i += 1;
                continue;
            }
            let Some(semi) = raw[i + 1..].find(';').map(|p| i + 1 + p) else {
                break;
            };
            let body = &raw[i + 1..semi];
            let valid = !body.is_empty()
                && body.len() <= 32
                && (body.bytes().all(|b| b.is_ascii_alphanumeric())
                    || (body.starts_with('#')
                        && (body[1..].bytes().all(|b| b.is_ascii_digit())
                            || (body[1..].starts_with(['x', 'X'])
                                && body[2..].bytes().all(|b| b.is_ascii_hexdigit())))));
            if valid {
                self.constructs.push(ConstructSpan {
                    id: ConstructId::Entity,
                    start_byte: start + i,
                    end_byte: start + semi + 1,
                    start_utf16: 0,
                    end_utf16: 0,
                    owner: None,
                    payload: ConstructPayload::Entity {
                        raw: raw[i..=semi].to_string(),
                    },
                });
                i = semi + 1;
            } else {
                i += 1;
            }
        }
    }

    /// 引用式链接定义（行首 `[label]:`，排除掩码区间）。
    fn push_reference_definitions(&mut self) {
        let source = self.input.source;
        let mut offset = 0usize;
        for raw_line in source.split_inclusive('\n') {
            let stripped = raw_line.strip_suffix('\n').unwrap_or(raw_line);
            let line = stripped.strip_suffix('\r').unwrap_or(stripped);
            let line_start = offset;
            offset += raw_line.len();
            if line_start < self.input.body_offset {
                continue;
            }
            if self.masks.iter().any(|m| {
                m.kind != MaskKind::Frontmatter
                    && line_start >= m.start_byte
                    && line_start < m.end_byte
            }) {
                continue;
            }
            let trimmed = line.trim_start();
            if line.len() - trimmed.len() > 3 || !trimmed.starts_with('[') {
                continue;
            }
            let Some(close) = trimmed.find("]:") else {
                continue;
            };
            let label = &trimmed[1..close];
            if label.is_empty() || label.contains(['[', ']']) {
                continue;
            }
            let byte_start = line_start + (line.len() - trimmed.len());
            self.constructs.push(ConstructSpan {
                id: ConstructId::LinkReferenceDefinition,
                start_byte: byte_start,
                end_byte: line_start + line.len(),
                start_utf16: 0,
                end_utf16: 0,
                owner: None,
                payload: ConstructPayload::ReferenceDef {
                    label: label.to_string(),
                },
            });
        }
    }

    /// 方言块级构造：callout / 图题注 / 表题注 / 章节属性 / 脚注定义。
    fn push_dialect_blocks(&mut self) {
        let d = self.input.dialect;
        let blocks = self.input.blocks;
        let span_of_block = |idx: usize| -> Option<(usize, usize)> {
            blocks.get(idx).map(|b| (b.start_byte, b.end_byte))
        };

        for c in &d.callouts {
            if let Some(s) = span_of_block(c.block_index) {
                self.push(
                    ConstructId::Callout,
                    s,
                    None,
                    ConstructPayload::Callout {
                        kind: c.callout_type.clone(),
                        title: c.title.clone(),
                        known: c.known,
                    },
                );
            }
        }
        for h in &d.headings {
            if let Some(s) = h.attrs_span {
                self.push(
                    ConstructId::HeadingAttr,
                    s,
                    None,
                    ConstructPayload::HeadingAttrs {
                        sec_id: h.sec_id.clone(),
                        unnumbered: h.unnumbered,
                        number: h.number.clone(),
                    },
                );
            }
        }
        for f in &d.figures {
            self.push(
                ConstructId::FigureCaption,
                (f.start_byte, f.end_byte),
                None,
                ConstructPayload::FigureCaption {
                    id: f.fig_id.clone(),
                    caption: f.caption.clone(),
                    number: f.number,
                },
            );
        }
        for t in &d.tables {
            if let Some(s) = span_of_block(t.caption_block_index) {
                self.push(
                    ConstructId::TableCaption,
                    s,
                    None,
                    ConstructPayload::TableCaption {
                        id: t.tbl_id.clone(),
                        caption: t.caption.clone(),
                        number: t.number,
                    },
                );
            }
        }
        for r in &d.crossrefs {
            let kind = match r.kind {
                ParserCrossrefKind::Fig => CrossrefKind::Fig,
                ParserCrossrefKind::Tbl => CrossrefKind::Tbl,
                ParserCrossrefKind::Sec => CrossrefKind::Sec,
            };
            self.push(
                ConstructId::Crossref,
                (r.start_byte, r.end_byte),
                None,
                ConstructPayload::Crossref {
                    kind,
                    target: r.target_id.clone(),
                    dangling: r.dangling,
                    number: r.number_label.clone(),
                },
            );
        }
        for f in &d.footnotes {
            if let Some(idx) = f.def_block_index
                && let Some(s) = span_of_block(idx)
            {
                self.push(
                    ConstructId::Footnote,
                    s,
                    None,
                    ConstructPayload::Footnote {
                        label: f.label.clone(),
                        kind: FootnoteKind::Definition,
                        number: f.number,
                    },
                );
            }
        }
        for r in &d.footnote_refs {
            self.push(
                ConstructId::Footnote,
                (r.start_byte, r.end_byte),
                None,
                ConstructPayload::Footnote {
                    label: r.label.clone(),
                    kind: FootnoteKind::Reference,
                    number: r.number,
                },
            );
        }
    }

    /// 视图结构构造：`view_note`（frontmatter `type: view`）与 `iris_query_block`。
    fn push_view_constructs(&mut self) {
        let source = self.input.source;
        // 注意：不能用 `properties::parse_doc_frontmatter`——它会回调 `parse_doc`（本函数正在
        // parse_doc 内部运行），递归爆栈。直接用底层 `parse(source, body_offset)`。
        let fm = crate::properties::parse(source, self.input.body_offset);
        let is_view = fm.entries.iter().any(|e| {
            e.key == "type"
                && matches!(
                    &e.value,
                    crate::properties::PropertyValue::Text(s) if s == "view"
                )
        });
        if is_view {
            self.constructs.push(ConstructSpan {
                id: ConstructId::ViewNote,
                start_byte: 0,
                end_byte: self.input.body_offset,
                start_utf16: 0,
                end_utf16: 0,
                owner: None,
                payload: ConstructPayload::ViewNote {
                    view_type: "view".to_string(),
                },
            });
        }
        let scan = crate::syntax::iris::scan(source);
        if let Some(block) = scan.block {
            self.constructs.push(ConstructSpan {
                id: ConstructId::IrisQueryBlock,
                start_byte: block.start_byte,
                end_byte: block.end_byte,
                start_utf16: 0,
                end_utf16: 0,
                owner: None,
                payload: ConstructPayload::IrisQuery { query: block.query },
            });
        }
    }
}

/// 行内链接的括号形态。
enum BracketShape {
    Inline,
    /// 引用式（full / collapsed / shortcut 统一）
    Ref(String),
    Angle,
    Bare,
}

fn bracket_shape(raw: &str) -> BracketShape {
    if raw.starts_with('<') {
        return BracketShape::Angle;
    }
    let start = if raw.starts_with("![") {
        2usize
    } else if raw.starts_with('[') {
        1usize
    } else {
        return BracketShape::Bare;
    };
    let bytes = raw.as_bytes();
    let mut i = start;
    let mut first_close = None;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b']' => {
                first_close = Some(i);
                break;
            }
            _ => i += 1,
        }
    }
    let Some(close) = first_close else {
        return BracketShape::Bare;
    };
    let label = raw[start..close].to_string();
    let rest = &raw[close + 1..];
    if rest.starts_with('(') {
        return BracketShape::Inline;
    }
    if let Some(inner) = rest.strip_prefix('[')
        && let Some(ref_label) = inner.strip_suffix(']')
    {
        if ref_label.is_empty() {
            return BracketShape::Ref(label);
        }
        return BracketShape::Ref(ref_label.to_string());
    }
    if label.is_empty() {
        return BracketShape::Bare;
    }
    // 缺省引用（shortcut）：`[label]`；若 label 看起来就是 URL 则视为裸自动链接。
    if label.starts_with("http://") || label.starts_with("https://") || label.starts_with("www.") {
        return BracketShape::Bare;
    }
    BracketShape::Ref(label)
}

/// 排序 + UTF-16 坐标填充 + 返回模型。
fn finish(source: &str, mut b: Builder<'_, '_>) -> SyntaxModel {
    b.constructs.sort_by(|x, y| {
        (x.start_byte, x.end_byte, x.id.as_str()).cmp(&(y.start_byte, y.end_byte, y.id.as_str()))
    });
    b.masks
        .sort_by(|x, y| (x.start_byte, x.end_byte).cmp(&(y.start_byte, y.end_byte)));

    // 收集全部边界，一次线性扫描得到 byte → UTF-16 映射。
    let mut points: Vec<usize> = Vec::with_capacity((b.constructs.len() + b.masks.len()) * 2);
    for c in &b.constructs {
        points.push(c.start_byte);
        points.push(c.end_byte);
    }
    for m in &b.masks {
        points.push(m.start_byte);
        points.push(m.end_byte);
    }
    points.sort_unstable();
    points.dedup();

    let mut table: Vec<(usize, usize)> = Vec::with_capacity(points.len());
    let mut byte_cursor = 0usize;
    let mut utf16_count = 0usize;
    for point in points {
        let point = point.min(source.len());
        if point > byte_cursor {
            utf16_count += source[byte_cursor..point].encode_utf16().count();
            byte_cursor = point;
        }
        table.push((point, utf16_count));
    }
    let at = |byte: usize| -> usize {
        let byte = byte.min(source.len());
        match table.binary_search_by_key(&byte, |(b, _)| *b) {
            Ok(i) => table[i].1,
            Err(i) => {
                if i == 0 {
                    0
                } else {
                    let (b0, u0) = table[i - 1];
                    u0 + source[b0..byte].encode_utf16().count()
                }
            }
        }
    };

    for c in &mut b.constructs {
        c.start_utf16 = at(c.start_byte);
        c.end_utf16 = at(c.end_byte);
    }
    for m in &mut b.masks {
        m.start_utf16 = at(m.start_byte);
        m.end_utf16 = at(m.end_byte);
    }
    for d in &mut b.diagnostics {
        d.start_utf16 = 0;
        d.end_utf16 = at(b.input.body_offset);
    }

    SyntaxModel {
        // dialect 1 冻结（spec §2.7）；未来多方言时由 `iris.yaml` 传入。
        dialect_version: 1,
        constructs: b.constructs,
        masks: b.masks,
        diagnostics: b.diagnostics,
    }
}
