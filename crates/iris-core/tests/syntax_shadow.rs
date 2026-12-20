//! 语法模型影子对拍（v0.12.0 S3）：新 IR 必须与既有块模型 / 方言识别结果逐项一致。
//!
//! 三条不变量：
//! 1. **坐标自洽**：span 在源范围内、按起点有序、UTF-16 与字节坐标互相吻合、无重复 span。
//! 2. **投影等价**：既有 `Block` / `DialectDoc` / `BlockLink` 的每一项，都能在 IR 中找到
//!    同一字节区间、同一载荷的构造（影子期不允许出现"新模型丢信息"）。
//! 3. **掩码完备**：代码 / 公式 / HTML 块与 frontmatter 都有对应掩码。

use std::collections::BTreeSet;
use std::path::PathBuf;

use iris_core::parser::{BlockKind, CrossrefKind, ParsedDoc};
use iris_core::syntax::SyntaxModel;
use iris_core::syntax::build::parse_document;
use iris_core::syntax::model::{
    ConstructPayload, CrossrefKind as IrCrossrefKind, IdPlacement, MaskKind,
};
use iris_core::syntax::registry::ConstructId;

/// 本文件全部断言都需要语法模型：走带语法模型的解析入口。
fn parse_doc(source: &str) -> ParsedDoc {
    parse_document(source, true)
}

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
}

fn corpus_docs() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(corpus_dir()).expect("tests/corpus") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("md") {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&path).unwrap();
            out.push((name, text));
        }
    }
    assert!(out.len() >= 10, "语料至少 10 篇");
    out
}

fn utf16_of(source: &str, byte: usize) -> usize {
    source[..byte.min(source.len())].encode_utf16().count()
}

fn assert_coordinates_are_consistent(source: &str, model: &SyntaxModel) {
    let mut seen = BTreeSet::new();
    for c in &model.constructs {
        assert!(c.start_byte <= c.end_byte, "span 反向：{c:?}");
        assert!(c.end_byte <= source.len(), "span 越界：{c:?}");
        assert_eq!(
            c.start_utf16,
            utf16_of(source, c.start_byte),
            "start_utf16 不符：{c:?}"
        );
        assert_eq!(
            c.end_utf16,
            utf16_of(source, c.end_byte),
            "end_utf16 不符：{c:?}"
        );
        assert!(
            seen.insert((c.id, c.start_byte, c.end_byte)),
            "重复构造 span：{:?}",
            (c.id, c.start_byte, c.end_byte)
        );
    }
    for pair in model.constructs.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        assert!(
            (a.start_byte, a.end_byte) <= (b.start_byte, b.end_byte),
            "构造未按起点排序：{:?} → {:?}",
            (a.id, a.start_byte),
            (b.id, b.start_byte)
        );
    }
    for m in &model.masks {
        assert!(m.start_byte <= m.end_byte && m.end_byte <= source.len());
        assert_eq!(m.start_utf16, utf16_of(source, m.start_byte));
        assert_eq!(m.end_utf16, utf16_of(source, m.end_byte));
    }
    for pair in model.masks.windows(2) {
        assert!(pair[0].start_byte <= pair[1].start_byte, "掩码未排序");
    }
}

fn first_span(model: &SyntaxModel, id: ConstructId) -> Option<(usize, usize)> {
    model
        .constructs
        .iter()
        .find(|c| c.id == id)
        .map(|c| (c.start_byte, c.end_byte))
}

/// 既有识别结果逐项投影到 IR。
fn assert_projection_matches(source: &str, doc: &ParsedDoc) {
    let model = doc.syntax.as_ref().unwrap();

    // frontmatter 掩码
    if doc.body_offset > 0 {
        assert!(
            model.masks.iter().any(|m| m.kind == MaskKind::Frontmatter
                && m.start_byte == 0
                && m.end_byte == doc.body_offset),
            "缺 frontmatter 掩码"
        );
        assert!(
            model
                .constructs
                .iter()
                .any(|c| c.id == ConstructId::Frontmatter && c.end_byte == doc.body_offset),
            "缺 frontmatter 构造"
        );
    }

    // 块 ID
    for block in &doc.blocks {
        let Some(span) = &block.block_id else {
            continue;
        };
        let found = model.constructs.iter().find(|c| {
            c.id == ConstructId::BlockId
                && c.start_byte == span.start_byte
                && c.end_byte == span.end_byte
        });
        let found = found.unwrap_or_else(|| panic!("块 ID 未投影：{}", span.id));
        match &found.payload {
            ConstructPayload::BlockId { value, placement } => {
                assert_eq!(value, &span.id);
                let expect = if source[span.start_byte..].starts_with('^') {
                    IdPlacement::Trailer
                } else {
                    IdPlacement::Inline
                };
                assert_eq!(*placement, expect);
            }
            other => panic!("块 ID 载荷错误：{other:?}"),
        }
    }

    // 块级掩码
    for block in &doc.blocks {
        let kind = match block.kind {
            BlockKind::Code => Some(MaskKind::Code),
            BlockKind::Math => Some(MaskKind::Math),
            BlockKind::Html => Some(MaskKind::Html),
            _ => None,
        };
        if let Some(kind) = kind {
            assert!(
                model.masks.iter().any(|m| m.kind == kind
                    && m.start_byte <= block.start_byte
                    && m.end_byte >= block.start_byte),
                "块 {} 缺 {:?} 掩码",
                block.start_byte,
                kind
            );
        }
    }

    // 方言：callout
    for c in &doc.dialect.callouts {
        let block = &doc.blocks[c.block_index];
        let found = model
            .constructs
            .iter()
            .find(|s| s.id == ConstructId::Callout && s.start_byte == block.start_byte);
        let found = found.unwrap_or_else(|| panic!("callout 未投影：{:?}", c.callout_type));
        match &found.payload {
            ConstructPayload::Callout { kind, known, .. } => {
                assert_eq!(kind, &c.callout_type);
                assert_eq!(*known, c.known);
            }
            other => panic!("callout 载荷错误：{other:?}"),
        }
    }

    // 方言：图题注
    for f in &doc.dialect.figures {
        let found = model
            .constructs
            .iter()
            .find(|s| {
                s.id == ConstructId::FigureCaption
                    && s.start_byte == f.start_byte
                    && s.end_byte == f.end_byte
            })
            .unwrap_or_else(|| panic!("图题注未投影：{}", f.fig_id));
        match &found.payload {
            ConstructPayload::FigureCaption {
                id,
                caption,
                number,
            } => {
                assert_eq!(id, &f.fig_id);
                assert_eq!(caption, &f.caption);
                assert_eq!(*number, f.number);
            }
            other => panic!("图题注载荷错误：{other:?}"),
        }
    }

    // 方言：表题注
    for t in &doc.dialect.tables {
        let block = &doc.blocks[t.caption_block_index];
        let found = model
            .constructs
            .iter()
            .find(|s| s.id == ConstructId::TableCaption && s.start_byte == block.start_byte);
        let found = found.unwrap_or_else(|| panic!("表题注未投影：{}", t.tbl_id));
        match &found.payload {
            ConstructPayload::TableCaption { id, caption, .. } => {
                assert_eq!(id, &t.tbl_id);
                assert_eq!(caption, &t.caption);
            }
            other => panic!("表题注载荷错误：{other:?}"),
        }
    }

    // 方言：交叉引用
    for r in &doc.dialect.crossrefs {
        let found = model
            .constructs
            .iter()
            .find(|s| {
                s.id == ConstructId::Crossref
                    && s.start_byte == r.start_byte
                    && s.end_byte == r.end_byte
            })
            .unwrap_or_else(|| panic!("交叉引用未投影：{}", r.target_id));
        match &found.payload {
            ConstructPayload::Crossref {
                kind,
                target,
                dangling,
                number,
            } => {
                let expect = match r.kind {
                    CrossrefKind::Fig => IrCrossrefKind::Fig,
                    CrossrefKind::Tbl => IrCrossrefKind::Tbl,
                    CrossrefKind::Sec => IrCrossrefKind::Sec,
                };
                assert_eq!(*kind, expect);
                assert_eq!(target, &r.target_id);
                assert_eq!(*dangling, r.dangling);
                assert_eq!(number, &r.number_label);
            }
            other => panic!("交叉引用载荷错误：{other:?}"),
        }
    }

    // 方言：脚注（定义 + 引用）
    for f in &doc.dialect.footnotes {
        if let Some(idx) = f.def_block_index {
            let block = &doc.blocks[idx];
            assert!(
                model
                    .constructs
                    .iter()
                    .any(|s| s.id == ConstructId::Footnote && s.start_byte == block.start_byte),
                "脚注定义未投影：{}",
                f.label
            );
        }
    }
    for r in &doc.dialect.footnote_refs {
        let found = model
            .constructs
            .iter()
            .find(|s| {
                s.id == ConstructId::Footnote
                    && s.start_byte == r.start_byte
                    && s.end_byte == r.end_byte
            })
            .unwrap_or_else(|| panic!("脚注引用未投影：{}", r.label));
        match &found.payload {
            ConstructPayload::Footnote { label, .. } => assert_eq!(label, &r.label),
            other => panic!("脚注引用载荷错误：{other:?}"),
        }
    }

    // 方言：章节属性
    for h in &doc.dialect.headings {
        let Some((start, end)) = h.attrs_span else {
            continue;
        };
        let found = model
            .constructs
            .iter()
            .find(|s| {
                s.id == ConstructId::HeadingAttr && s.start_byte == start && s.end_byte == end
            })
            .unwrap_or_else(|| panic!("章节属性未投影：{:?}", h.sec_id));
        match &found.payload {
            ConstructPayload::HeadingAttrs {
                sec_id,
                unnumbered,
                number,
            } => {
                assert_eq!(sec_id, &h.sec_id);
                assert_eq!(*unnumbered, h.unnumbered);
                assert_eq!(number, &h.number);
            }
            other => panic!("章节属性载荷错误：{other:?}"),
        }
    }

    // 链接：嵌入 / 块引用
    for link in &doc.links {
        if link.embed {
            assert!(
                model
                    .constructs
                    .iter()
                    .any(|s| s.id == ConstructId::Embed && s.start_byte == link.start_byte),
                "嵌入未投影：{}",
                link.target
            );
        }
        if link.target.contains("#^") {
            assert!(
                model
                    .constructs
                    .iter()
                    .any(|s| s.id == ConstructId::BlockRef && s.start_byte == link.start_byte),
                "块引用未投影：{}",
                link.target
            );
        }
    }
}

#[test]
fn ir_is_consistent_on_shared_corpus() {
    for (name, source) in corpus_docs() {
        let doc = parse_doc(&source);
        assert_coordinates_are_consistent(&source, doc.syntax.as_ref().unwrap());
        assert_projection_matches(&source, &doc);
        // 确定性：同一输入两次解析结果一致。
        assert_eq!(
            doc.syntax,
            parse_doc(&source).syntax,
            "语料 {name} 的 IR 不确定"
        );
    }
}

#[test]
fn ir_emits_all_construct_families_on_fixture() {
    let source = "---\ntitle: t\n---\n# H1 {#sec:a}\n\n段落 *em* **strong** ~~del~~ `code` [t](doc.md) ![alt](img.png)\n\
裸链 https://x.y 尖 <https://z> 实体 &amp; 转义 \\* <!-- c --> <span>s</span>  \n\
第二行 看[text][ref] 与 ![alt2][imgref]\n\n<div>html block</div>\n\n> [!note] 标题\n> 引用\n\n\
- [ ] task\n- item\n\n1. one\n\n```rust info\ncode\n```\n\n~~~\ntilde\n~~~\n\n    indented code\n\n\
```mermaid\nflowchart LR\n```\n\n$$\nx+y\n$$\n\nTable: cap {#tbl:t}\n\n| a | b |\n|:-|-:|\n| 1 | 2 |\n\n\
![cap](img.png){#fig:f}\n\n[@fig:f] 与 [^n]\n\n[ref]: https://e.com\n[imgref]: img.png\n\n[^n]: def\n";
    let doc = parse_doc(source);
    assert_coordinates_are_consistent(source, doc.syntax.as_ref().unwrap());
    let ids: BTreeSet<ConstructId> = doc
        .syntax
        .as_ref()
        .unwrap()
        .constructs
        .iter()
        .map(|c| c.id)
        .collect();

    for id in [
        ConstructId::Frontmatter,
        ConstructId::HeadingAtx,
        ConstructId::Paragraph,
        ConstructId::Emphasis,
        ConstructId::Strikethrough,
        ConstructId::CodeInline,
        ConstructId::LinkInline,
        ConstructId::Image,
        ConstructId::Autolink,
        ConstructId::Entity,
        ConstructId::Escape,
        ConstructId::HtmlComment,
        ConstructId::HtmlInline,
        ConstructId::HardBreak,
        ConstructId::SoftBreak,
        ConstructId::Blockquote,
        ConstructId::Callout,
        ConstructId::TaskList,
        ConstructId::ListBullet,
        ConstructId::ListOrdered,
        ConstructId::CodeFenced,
        ConstructId::CodeIndented,
        ConstructId::Math,
        ConstructId::Table,
        ConstructId::TableCaption,
        ConstructId::FigureCaption,
        ConstructId::Crossref,
        ConstructId::Footnote,
        ConstructId::HeadingAttr,
        ConstructId::LinkReferenceDefinition,
        ConstructId::LinkReference,
    ] {
        assert!(ids.contains(&id), "fixture 未识别构造：{id:?}");
    }

    // 表格列对齐来自分隔行（左 / 右）。
    let table = doc
        .syntax
        .as_ref()
        .unwrap()
        .constructs
        .iter()
        .find(|c| c.id == ConstructId::Table)
        .expect("table");
    match &table.payload {
        ConstructPayload::Table { align } => {
            assert_eq!(
                align,
                &vec![
                    iris_core::syntax::model::Align::Left,
                    iris_core::syntax::model::Align::Right
                ]
            );
        }
        other => panic!("表格载荷错误：{other:?}"),
    }
}

#[test]
fn ir_registers_view_structures() {
    let source = "---\ntype: view\nname: v\nlayout: table\nfolder: library/\n---\n\n```iris\nwhere: a = 1\n```\n";
    let doc = parse_doc(source);
    assert_coordinates_are_consistent(source, doc.syntax.as_ref().unwrap());
    let ids: BTreeSet<ConstructId> = doc
        .syntax
        .as_ref()
        .unwrap()
        .constructs
        .iter()
        .map(|c| c.id)
        .collect();
    assert!(ids.contains(&ConstructId::ViewNote), "缺 view_note");
    assert!(
        ids.contains(&ConstructId::IrisQueryBlock),
        "缺 iris_query_block"
    );
    let iris = doc
        .syntax
        .as_ref()
        .unwrap()
        .first(ConstructId::IrisQueryBlock)
        .unwrap();
    assert_eq!(
        &source[iris.start_byte..iris.end_byte],
        "```iris\nwhere: a = 1\n```"
    );
    assert_eq!(
        first_span(doc.syntax.as_ref().unwrap(), ConstructId::Frontmatter),
        Some((0, doc.body_offset))
    );
}

#[test]
fn ir_contains_no_out_of_bounds_spans() {
    for (name, source) in corpus_docs() {
        let model = parse_doc(&source).syntax.unwrap();
        for c in &model.constructs {
            assert!(
                source.is_char_boundary(c.start_byte) && source.is_char_boundary(c.end_byte),
                "语料 {name} 的 span 落在非字符边界：{c:?}"
            );
        }
    }
}
