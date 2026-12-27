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

use crate::parser::SyntaxCtx as BuildInput;
use crate::parser::{BlockKind, CrossrefKind as ParserCrossrefKind};
use crate::syntax::model::{
    Align, AutolinkKind, ConstructPayload, ConstructSpan, CrossrefKind, Diagnostic, FootnoteKind,
    IdPlacement, MaskKind, MaskRange, Severity, SyntaxModel,
};
use crate::syntax::registry::ConstructId;

/// 唯一编排入口：source → `ParsedDoc`（`want_syntax` 决定是否带语法模型）。
///
/// 编排顺序固定：parser（块 / 链接 / 方言）→ properties（frontmatter）→ syntax::build。
/// 本模块只消费 `SyntaxCtx.frontmatter`，不回调 `properties::parse`；properties 也不回调
/// `parse_doc`——无递归路径。
/// `want_syntax = false` 时等价于 `parser::parse_doc`：只解析块、链接、资产与方言。
pub fn parse_document(source: &str, want_syntax: bool) -> crate::parser::ParsedDoc {
    if want_syntax {
        crate::parser::parse_with_syntax(source, build)
    } else {
        crate::parser::parse_doc(source)
    }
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
                body_offset_utf16: input.source[..input.body_offset].encode_utf16().count(),
            },
        });
    }

    // 定界错误（未闭合 → body_offset == 0）也必须产出诊断：diagnostics 是 IR 的一部分
    // （spec §2.7.2），不能只在「有 frontmatter 区间」时产出（否则该字段恒空）。
    if let Some(err) = input.frontmatter_error {
        b.diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: "frontmatter".to_string(),
            message: err.to_string(),
            start_utf16: 0,
            end_utf16: 0,
        });
    }

    // 方言已经认定的区间：AST 的通用链接/行内节点不再重复产出构造。
    for r in &input.dialect.crossrefs {
        b.claimed.insert((r.start_byte, r.end_byte));
    }
    for r in &input.dialect.footnote_refs {
        b.claimed.insert((r.start_byte, r.end_byte));
    }

    b.walk(input.root, None);

    // comrak 的 `www.` 自动链接只允许前一个字节是 ASCII 空白或 `*_~([`；
    // 全角括号 / 中文之后它会漏识别，而 GFM / Lezer 识别。补扫遗漏的 `www.`。
    b.push_missed_www_autolinks();

    // 引用式链接定义：comrak 解析后丢弃定义节点，这里按行补回（行首 `[label]:`）。
    b.push_reference_definitions();

    // 方言块级构造（callout / 题注 / 章节属性 / 脚注定义）。
    b.push_dialect_blocks();

    // 块 ID（parser 已做全库唯一性之外的语法判定）。
    for block in input.blocks {
        if let Some(span) = &block.block_id {
            let placement = if span.is_trailer {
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

    /// 补扫 comrak 漏掉的 `www.` 自动链接（前面是中文 / 全角标点等非 ASCII 情形）。
    ///
    /// 只补「在段内、不在掩码 / 既有链接 / 代码 / 表格等不可自动链接构造中、且
    /// `bare_autolink_end` 能给出有效域名」的 `www.`；与 Lezer / 同一边界实现对齐。
    /// 这些补充 span 只进语法模型（导出过滤器消费它）；`ParsedDoc.links` 表保持
    /// comrak 的原生识别（自动链接本就不是持久链接 / 块引用的来源）。
    fn push_missed_www_autolinks(&mut self) {
        let source = self.input.source;
        let mut found: Vec<(usize, usize, u32)> = Vec::new();
        let mut search = 0usize;
        while let Some(rel) = source[search..].find("www.") {
            let start = search + rel;
            search = start + 1;
            if let Some(prev) = source[..start].chars().next_back()
                && (prev.is_ascii_alphanumeric() || prev == '_')
            {
                continue;
            }
            let Some(cut) = crate::parser::bare_autolink_end(&source[start..]) else {
                continue;
            };
            let end = start + cut;
            if self
                .masks
                .iter()
                .any(|m| m.start_byte <= start && start < m.end_byte)
            {
                continue;
            }
            const OPAQUE: &[ConstructId] = &[
                ConstructId::Autolink,
                ConstructId::LinkInline,
                ConstructId::LinkReference,
                ConstructId::Image,
                ConstructId::ImageReference,
                ConstructId::Embed,
                ConstructId::BlockRef,
                ConstructId::CodeInline,
                ConstructId::CodeFenced,
                ConstructId::CodeIndented,
                ConstructId::HtmlInline,
                ConstructId::HtmlBlock,
                ConstructId::HtmlComment,
                ConstructId::HtmlTable,
                ConstructId::Math,
            ];
            if self
                .constructs
                .iter()
                .any(|c| c.start_byte <= start && start < c.end_byte && OPAQUE.contains(&c.id))
            {
                continue;
            }
            if found.iter().any(|(s, e, _)| start >= *s && start < *e) {
                continue;
            }
            // 归属最近的包裹构造（段落 / 标题 / 表格 / 强调…；walk 先推外层再推内层，
            // 排序前下标最大即最内层），与编辑器 IR 的 owner 口径一致。
            let Some(owner) = self
                .constructs
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    !OPAQUE.contains(&c.id) && c.start_byte <= start && end <= c.end_byte
                })
                .max_by_key(|(idx, _)| *idx)
                .map(|(idx, _)| idx as u32)
            else {
                continue;
            };
            found.push((start, end, owner));
        }
        for (start, end, owner) in found {
            let url = format!("http://{}", &source[start..end]);
            self.push(
                ConstructId::Autolink,
                (start, end),
                Some(owner),
                ConstructPayload::Autolink {
                    url,
                    kind: AutolinkKind::Bare,
                },
            );
        }
    }

    fn walk(&mut self, node: &'n AstNode<'n>, owner: Option<u32>) {
        for child in node.children() {
            let span = self.span_of(child);
            let mut pushed: Option<u32> = None;
            let mut skip_children = false;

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
                            if info.to_lowercase().starts_with("mermaid") {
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
                            // spec §2.7.1：只认 `~~x~~`；comrak 的 strikethrough 扩展同时接受
                            // 单 `~`，按源切片首字符把它挡在 IR 之外（与 Lezer 同口径）。
                            if self.input.source[s.0..s.1].starts_with("~~") {
                                pushed = Some(self.push(
                                    ConstructId::Strikethrough,
                                    s,
                                    owner,
                                    ConstructPayload::None,
                                ));
                            }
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
                            let raw = &self.input.source[s.0..s.1];
                            let rest = &self.input.source[s.0..];
                            let looks_bare = crate::parser::is_bare_url_form(raw)
                                || crate::parser::is_invalid_bare_autolink(raw);
                            // comrak 的 span 可能少吃尾部（如末尾 `_` / `;`），合法性要按
                            // 原文整段重算，与 parser / Lezer 同口径。
                            let valid_bare = !looks_bare
                                || (crate::parser::is_bare_url_form(rest)
                                    && crate::parser::bare_autolink_end(rest).is_some());
                            if valid_bare {
                                let autolink = matches!(
                                    bracket_shape(raw),
                                    BracketShape::Angle | BracketShape::Bare
                                );
                                pushed = Some(self.push_link(s, owner, &link.url, child, false));
                                // 自动链接的 URL 子节点在 Lezer 侧不产出任何子构造
                                // （实体等齐省）；comrak 的 Text 子节点也不再下钻。
                                skip_children = autolink;
                            }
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

            if !skip_children {
                self.walk(child, pushed.or(owner));
            }
        }
    }

    /// 行内链接分类：自动链接 / 引用式 / 内联 / 块引用 / 嵌入。
    fn push_link(
        &mut self,
        mut span: (usize, usize),
        owner: Option<u32>,
        url: &str,
        node: &'n AstNode<'n>,
        image: bool,
    ) -> u32 {
        // comrak 裸自动链接会把中文标点 / 后续中文吃进 span 与 URL，也可能少吃尾部。
        // 按与编辑器相同的 GFM 边界从原文起点重算（与 parser::bare_autolink_end 共用）。
        let mut url_buf = url.to_string();
        if bracket_shape(&self.input.source[span.0..span.1]) == BracketShape::Bare {
            let full_raw = &self.input.source[span.0..span.1];
            if crate::parser::is_bare_url_form(full_raw) {
                let rest = &self.input.source[span.0..];
                if let Some(cut) = crate::parser::bare_autolink_end(rest) {
                    span.1 = span.0 + cut;
                    let raw = &rest[..cut];
                    url_buf = if raw.starts_with("www.") {
                        format!("http://{raw}")
                    } else {
                        raw.to_string()
                    };
                }
            }
        }
        let url = url_buf.as_str();
        let raw = self.input.source[span.0..span.1].to_string();
        // 链接文本 / 图片 alt 取括号内原文标签（含内部反引号 / 强调等标记），
        // 与编辑器 `extractLinkText` 同口径；无方括号的自动链接形态才退回纯文本。
        let text = match bracket_label_span(&raw) {
            Some((start, end)) => raw[start..end].trim().to_string(),
            None => node.collect_text().trim().to_string(),
        };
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
                let entity_raw = &raw[i..=semi];
                self.constructs.push(ConstructSpan {
                    id: ConstructId::Entity,
                    start_byte: start + i,
                    end_byte: start + semi + 1,
                    start_utf16: 0,
                    end_utf16: 0,
                    owner: None,
                    payload: ConstructPayload::Entity {
                        raw: entity_raw.to_string(),
                        known: entity_is_known(entity_raw),
                    },
                });
                i = semi + 1;
            } else {
                i += 1;
            }
        }
    }

    /// 引用式链接定义（comrak 解析后丢弃定义节点，这里按行补回）。
    ///
    /// v0.12.0 收口口径：
    /// - **容器感知**：剥掉 `>` 引用前缀与 ≤3 空格缩进后判「内容以 `[label]:` 开头」，
    ///   引用块 / 列表项内的定义同样产出（旧实现只看行首，引用块内漏判）；
    /// - **与 comrak 交叉校验**：候选行若落在文本块（Paragraph / QuoteParagraph）区间内，
    ///   说明 comrak 把它当段落内容（段落续行或非法定义）→ **不产出**构造并记
    ///   `refdef_ambiguous` 诊断（fail-closed）；
    /// - **续行**：destination 与 title 可各占后续行，遇空行终止，span 覆盖整个定义
    ///   （旧实现只取首行，多行定义被截断）；
    /// - **掩码**：跳过 code / math / html / comment（frontmatter 区间在 body_offset 之前）。
    fn push_reference_definitions(&mut self) {
        let source = self.input.source;
        // 局部快照：闭包不能持有 self 的借用（循环里要 push 构造与诊断）。
        let text_blocks: Vec<(usize, usize)> = self
            .input
            .blocks
            .iter()
            .filter(|b| matches!(b.kind, BlockKind::Paragraph | BlockKind::QuoteParagraph))
            .map(|b| (b.start_byte, b.end_byte))
            .collect();
        let masks: Vec<(usize, usize)> = self
            .masks
            .iter()
            .filter(|m| m.kind != MaskKind::Frontmatter)
            .map(|m| (m.start_byte, m.end_byte))
            .collect();
        let in_text_block = |at: usize| text_blocks.iter().any(|(s, e)| *s <= at && at < *e);
        let in_mask = |at: usize| masks.iter().any(|(s, e)| *s <= at && at < *e);

        let mut lines: Vec<(usize, &str)> = Vec::new();
        let mut offset = 0usize;
        for raw_line in source.split_inclusive('\n') {
            let stripped = raw_line.strip_suffix('\n').unwrap_or(raw_line);
            let line = stripped.strip_suffix('\r').unwrap_or(stripped);
            lines.push((offset, line));
            offset += raw_line.len();
        }

        let mut i = 0usize;
        while i < lines.len() {
            let (line_start, line) = lines[i];
            i += 1;
            if line_start < self.input.body_offset || in_mask(line_start) {
                continue;
            }
            let Some(content_start) = definition_content_start(line) else {
                continue;
            };
            let content = &line[content_start..];
            let Some(close) = content.find("]:") else {
                continue;
            };
            let label = &content[1..close];
            if label.is_empty() || label.contains(['[', ']']) {
                continue;
            }
            // spec §5 撞车裁定：`[^label]` 一律按脚注，**不是**链接引用定义。
            if label.starts_with('^') {
                continue;
            }
            let byte_start = line_start + content_start;
            if in_text_block(byte_start) {
                self.diagnostics.push(Diagnostic {
                    severity: Severity::Info,
                    code: "refdef_ambiguous".to_string(),
                    message: format!(
                        "`[{label}]:` 形态落在段落内，按段落内容处理（不登记为链接引用定义）"
                    ),
                    start_utf16: 0,
                    end_utf16: 0,
                });
                continue;
            }

            // 续行：destination 与 title 可各占后续行，遇空行、掩码或段落区间终止。
            let mut end_byte = line_start + line.len();
            let rest = content[close + 2..].trim();
            let is_title =
                |t: &str| t.starts_with('"') || t.starts_with('\'') || t.starts_with('(');
            let mut has_dest = !rest.is_empty();
            let has_title = has_dest && is_title(rest);
            if !has_dest {
                // destination 在下一行
                if let Some((next_start, next_line)) = lines.get(i) {
                    let t = next_line.trim();
                    if !t.is_empty() && !in_mask(*next_start) && !in_text_block(*next_start) {
                        end_byte = next_start + next_line.len();
                        i += 1;
                        has_dest = true;
                    }
                }
            }
            if has_dest && !has_title {
                // 下一行若是 title 形态则并入（CommonMark 允许 title 独占一行）
                if let Some((next_start, next_line)) = lines.get(i) {
                    let t = next_line.trim();
                    if is_title(t) && !in_mask(*next_start) && !in_text_block(*next_start) {
                        end_byte = next_start + next_line.len();
                        i += 1;
                    }
                }
            }

            self.constructs.push(ConstructSpan {
                id: ConstructId::LinkReferenceDefinition,
                start_byte: byte_start,
                end_byte,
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
        // frontmatter 由编排层（parser）解析后经 `SyntaxCtx` 传入；本模块不调用 properties。
        let fm = self.input.frontmatter;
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

/// 定义行的内容起点：剥掉引用前缀（`>` + 可选空格，可重复）与 ≤3 空格缩进；
/// 内容必须以 `[` 开头，否则返回 None（缩进 ≥4 是缩进代码块，列表标记行也不算）。
fn definition_content_start(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut indent = 0usize;
    loop {
        match bytes.get(i) {
            Some(b'>') => {
                i += 1;
                while bytes.get(i) == Some(&b' ') {
                    i += 1;
                }
                indent = 0;
            }
            Some(b' ') if indent < 3 => {
                i += 1;
                indent += 1;
            }
            _ => break,
        }
    }
    (bytes.get(i) == Some(&b'[')).then_some(i)
}

/// HTML5 命名实体表（带分号形态）。`entities` crate 已是既有依赖（v0.11.22 D4）。
fn known_named_entities() -> &'static std::collections::HashSet<&'static str> {
    static SET: std::sync::OnceLock<std::collections::HashSet<&'static str>> =
        std::sync::OnceLock::new();
    SET.get_or_init(|| {
        entities::ENTITIES
            .iter()
            .filter(|e| e.entity.ends_with(';'))
            .map(|e| e.entity)
            .collect()
    })
}

/// 实体引用是否为「已知实体」（spec §2.7.1：未知命名实体保持字面，不得按前缀部分解码）。
fn entity_is_known(raw: &str) -> bool {
    if raw.starts_with("&#") {
        // 数值实体：语法合法即按已知处理（非法码点由 comrak 解码为 U+FFFD，不影响字面口径）。
        return raw.ends_with(';');
    }
    known_named_entities().contains(raw)
}

/// 行内链接的括号形态。
#[derive(PartialEq, Eq)]
enum BracketShape {
    Inline,
    /// 引用式（full / collapsed / shortcut 统一）
    Ref(String),
    Angle,
    Bare,
}

/// 外层 `[...]` / `![...]` 标签的字节区间（不含两侧方括号）。
///
/// 括号配对时整体跳过反斜杠转义与行内代码段，嵌套的 `![...](...)` / `[...](...)`
/// 也按深度跳过：`[![a](b)][ref]` 不能在内层 `]` 截断，`[含 \`]\` 的标签](url)`
/// 与 `[\`代码]\`](x.md)` 的 `]` 在代码段内是字面量。
/// 与编辑器 `extractLinkText` 同一口径（原文标签）。
fn bracket_label_span(raw: &str) -> Option<(usize, usize)> {
    let start = if raw.starts_with("![") {
        2usize
    } else if raw.starts_with('[') {
        1usize
    } else {
        return None;
    };
    let bytes = raw.as_bytes();
    let mut i = start;
    let mut depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => i = crate::parser::skip_backtick_run(raw, i),
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((start, i));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

fn bracket_shape(raw: &str) -> BracketShape {
    if raw.starts_with('<') {
        return BracketShape::Angle;
    }
    let Some((start, close)) = bracket_label_span(raw) else {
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
    // `owner` 存的是 push 时的**排序前**下标；排序后必须重映射，否则指向错误构造
    // （实测自指 / 指向 callout）。按 (start, end, id) 排序后建 remap 再回填。
    let mut indexed: Vec<(usize, ConstructSpan)> = b.constructs.drain(..).enumerate().collect();
    indexed.sort_by(|(_, x), (_, y)| {
        (x.start_byte, x.end_byte, x.id.as_str()).cmp(&(y.start_byte, y.end_byte, y.id.as_str()))
    });
    let mut remap = vec![0u32; indexed.len()];
    for (new_idx, (orig_idx, _)) in indexed.iter().enumerate() {
        remap[*orig_idx] = new_idx as u32;
    }
    let mut constructs: Vec<ConstructSpan> = indexed.into_iter().map(|(_, c)| c).collect();
    for c in &mut constructs {
        if let Some(owner) = c.owner {
            c.owner = remap.get(owner as usize).copied();
        }
    }
    b.constructs = constructs;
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
        // frontmatter 区间诊断止于 body_offset；定界错误（未闭合，body_offset == 0）覆盖全文。
        let end_byte = if b.input.body_offset > 0 {
            b.input.body_offset
        } else {
            source.len()
        };
        d.end_utf16 = at(end_byte);
    }

    SyntaxModel {
        // dialect 1 冻结（spec §2.7）；未来多方言时由 `iris.yaml` 传入。
        dialect_version: 1,
        constructs: b.constructs,
        masks: b.masks,
        diagnostics: b.diagnostics,
    }
}
