//! IR 语义回归（v0.12.0 收口）：owner 归属、诊断、引用定义扫描、实体 known、嵌套引用式链接。
//!
//! 这些是 S3 影子对拍**测不到**的语义缺陷：影子对拍只校验坐标自洽与投影等价，
//! 不校验 `owner` 指向、诊断是否产出、引用定义是否被 comrak 交叉校验。

use iris_core::syntax::build::parse_document;
use iris_core::syntax::model::{ConstructPayload, Severity};
use iris_core::syntax::registry::ConstructId;

/// 本文件全部断言都需要语法模型：走带语法模型的解析入口。
fn parse_doc(src: &str) -> iris_core::parser::ParsedDoc {
    parse_document(src, true)
}

/// owner 必须指向**包含它**的容器构造，且不得自指（排序后重映射是 S3 漏掉的一环）。
fn assert_owner_invariants(src: &str) {
    let model = parse_doc(src).syntax.unwrap();
    for (i, c) in model.constructs.iter().enumerate() {
        let Some(owner) = c.owner else { continue };
        let owner = owner as usize;
        assert_ne!(owner, i, "构造不得自指：{c:?}");
        let p = model
            .constructs
            .get(owner)
            .unwrap_or_else(|| panic!("owner 越界：{c:?}"));
        assert!(
            p.start_byte <= c.start_byte && c.end_byte <= p.end_byte,
            "owner 必须包含子构造：子 {c:?} / 容器 {p:?}"
        );
    }
}

#[test]
fn owner_points_to_enclosing_container() {
    for src in [
        "> 引用里的 `code` 与 [链接](u)\n\n段落\n",
        "[![a](b)](c)\n",
        "![题注](img.png){#fig:id}\n",
        "> [!note] 标题\n> 正文\n",
        "- 列表\n\n  > 引用 `x`\n",
    ] {
        assert_owner_invariants(src);
    }
}

#[test]
fn unclosed_frontmatter_emits_diagnostic() {
    let doc = parse_doc("---\ntitle: x\n正文\n");
    assert!(doc.frontmatter_error.is_some());
    let d = doc
        .syntax
        .as_ref()
        .unwrap()
        .diagnostics
        .iter()
        .find(|d| d.code == "frontmatter")
        .expect("未闭合 frontmatter 必须产出诊断（旧实现该字段恒空）");
    assert_eq!(d.severity, Severity::Warning);
    assert!(d.end_utf16 > 0, "定界错误诊断应覆盖全文：{d:?}");
}

#[test]
fn reference_definition_rejects_paragraph_continuation() {
    // CommonMark：链接引用定义不能打断段落 → 该行是段落内容，不是定义。
    let doc = parse_doc("正文\n[foo]: /url\n");
    assert!(
        doc.syntax
            .as_ref()
            .unwrap()
            .constructs
            .iter()
            .all(|c| c.id != ConstructId::LinkReferenceDefinition),
        "段落续行不得登记为引用定义"
    );
    assert!(
        doc.syntax
            .as_ref()
            .unwrap()
            .diagnostics
            .iter()
            .any(|d| d.code == "refdef_ambiguous"),
        "歧义必须 fail-closed 并记诊断"
    );
}

#[test]
fn reference_definition_rejects_missing_destination() {
    let doc = parse_doc("[foo]:\n");
    assert!(
        doc.syntax
            .as_ref()
            .unwrap()
            .constructs
            .iter()
            .all(|c| c.id != ConstructId::LinkReferenceDefinition),
        "无目标的 `[foo]:` 被 comrak 判为段落，不得登记为定义"
    );
}

#[test]
fn reference_definition_spans_continuation_lines() {
    let src = "[foo]:\n/url\n\"title\"\n";
    let doc = parse_doc(src);
    let def = doc
        .syntax
        .as_ref()
        .unwrap()
        .constructs
        .iter()
        .find(|c| c.id == ConstructId::LinkReferenceDefinition)
        .expect("多行定义必须产出构造");
    assert_eq!(def.start_byte, 0);
    assert_eq!(
        &src[def.start_byte..def.end_byte],
        "[foo]:\n/url\n\"title\"",
        "span 必须覆盖整个定义（旧实现只取首行）"
    );
}

#[test]
fn reference_definition_inside_blockquote_is_registered() {
    let src = "> [foo]: /url\n";
    let doc = parse_doc(src);
    let def = doc
        .syntax
        .as_ref()
        .unwrap()
        .constructs
        .iter()
        .find(|c| c.id == ConstructId::LinkReferenceDefinition)
        .expect("引用块内的定义必须产出（旧实现漏判）");
    assert_eq!(&src[def.start_byte..def.end_byte], "[foo]: /url");
}

#[test]
fn entity_known_flag_distinguishes_unknown_named_entities() {
    let doc = parse_doc("&amp; 与 &foo; 与 &#35;\n");
    let entities: Vec<(String, bool)> = doc
        .syntax
        .as_ref()
        .unwrap()
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Entity)
        .map(|c| match &c.payload {
            ConstructPayload::Entity { raw, known } => (raw.clone(), *known),
            other => panic!("载荷错误：{other:?}"),
        })
        .collect();
    assert_eq!(
        entities,
        vec![
            ("&amp;".to_string(), true),
            ("&foo;".to_string(), false),
            ("&#35;".to_string(), true),
        ],
        "未知命名实体必须 known=false（spec §2.7.1：保持字面）"
    );
}

#[test]
fn single_tilde_is_literal_while_double_tilde_is_strikethrough() {
    let src = "~x~ 与 ~~y~~\n";
    let model = parse_doc(src).syntax.unwrap();
    let strikes: Vec<_> = model
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Strikethrough)
        .collect();
    assert_eq!(strikes.len(), 1, "单波浪线不得成为删除线：{strikes:?}");
    assert_eq!(&src[strikes[0].start_byte..strikes[0].end_byte], "~~y~~");
}

#[test]
fn autolink_ir_uses_unified_cjk_boundaries_and_is_never_embed() {
    let src = "见 https://example.com，后面\n";
    let doc = parse_doc(src);
    let model = doc.syntax.unwrap();
    let autos: Vec<_> = model
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Autolink)
        .collect();
    assert_eq!(autos.len(), 1);
    assert_eq!(
        &src[autos[0].start_byte..autos[0].end_byte],
        "https://example.com"
    );
    match &autos[0].payload {
        ConstructPayload::Autolink { url, .. } => {
            assert_eq!(url, "https://example.com", "不得把 `，后面` 吞进 URL");
        }
        other => panic!("载荷错误：{other:?}"),
    }
    assert!(
        model.constructs.iter().all(|c| c.id != ConstructId::Embed),
        "独占段落的自动链接不得判为 embed"
    );

    let doc = parse_doc("https://example.com\n");
    let model = doc.syntax.unwrap();
    assert!(
        model
            .constructs
            .iter()
            .any(|c| c.id == ConstructId::Autolink)
    );
    assert!(model.constructs.iter().all(|c| c.id != ConstructId::Embed));

    let doc = parse_doc("[真链接](doc.md)\n");
    let model = doc.syntax.unwrap();
    assert!(model.constructs.iter().any(|c| c.id == ConstructId::Embed));
}

#[test]
fn block_id_placement_inline_and_trailer_are_distinguished() {
    use iris_core::syntax::model::IdPlacement;
    let src = "段落 ^abcde\n\n# 标题 ^fghij\n\n```\nx\n```\n^klmno\n";
    let model = parse_doc(src).syntax.unwrap();
    let placements: Vec<_> = model
        .constructs
        .iter()
        .filter_map(|c| match &c.payload {
            ConstructPayload::BlockId { placement, .. } => Some(*placement),
            _ => None,
        })
        .collect();
    assert_eq!(
        placements,
        vec![
            IdPlacement::Inline,
            IdPlacement::Inline,
            IdPlacement::Trailer
        ]
    );
}

#[test]
fn quote_table_alignment_strips_quote_prefix_from_delimiter() {
    let src = "> | a | b |\n> |---|---|\n> | 1 | 2 |\n";
    let model = parse_doc(src).syntax.unwrap();
    let table = model
        .constructs
        .iter()
        .find(|c| c.id == ConstructId::Table)
        .expect("引用内表格必须产出 table 构造");
    match &table.payload {
        ConstructPayload::Table { align } => {
            assert_eq!(align.len(), 2, "引用前缀不得被当作第 3 列：{align:?}");
        }
        other => panic!("载荷错误：{other:?}"),
    }
}

#[test]
fn unreferenced_footnote_definition_produces_no_constructs() {
    let src = "[^1]: 脚注\n\n正文\n";
    let model = parse_doc(src).syntax.unwrap();
    assert!(
        model
            .constructs
            .iter()
            .all(|c| c.id != ConstructId::Footnote),
        "未引用脚注定义应按整体丢弃：{:?}",
        model.constructs
    );
    assert!(
        model
            .constructs
            .iter()
            .any(|c| c.id == ConstructId::Paragraph && &src[c.start_byte..c.end_byte] == "正文")
    );
    let referenced = "正文[^1]\n\n[^1]: 脚注\n";
    let model = parse_doc(referenced).syntax.unwrap();
    assert!(
        model
            .constructs
            .iter()
            .any(|c| c.id == ConstructId::Footnote)
    );
}

#[test]
fn dot_frontmatter_close_leaves_body_constructs_outside_frontmatter_mask() {
    let src = "---\ntitle: x\n...\n正文\n";
    let model = parse_doc(src).syntax.unwrap();
    let fm_end = model
        .constructs
        .iter()
        .find(|c| c.id == ConstructId::Frontmatter)
        .map(|c| c.end_byte)
        .expect("frontmatter 构造");
    assert!(fm_end > 0);
    assert!(
        model
            .constructs
            .iter()
            .filter(|c| c.id != ConstructId::Frontmatter)
            .all(|c| c.start_byte >= fm_end),
        "frontmatter 内不得泄漏段落 / 软换行构造：{:?}",
        model.constructs
    );
    assert!(
        model.constructs.iter().any(|c| {
            c.id == ConstructId::Paragraph && &src[c.start_byte..c.end_byte] == "正文"
        })
    );
}

#[test]
fn nested_image_reference_link_is_not_misclassified() {
    let src = "见 [![a](b)][ref] 处\n\n[ref]: /u\n";
    let doc = parse_doc(src);
    let outer = doc
        .syntax
        .as_ref()
        .unwrap()
        .constructs
        .iter()
        .find(|c| c.start_byte == "见 ".len())
        .expect("外层链接构造");
    assert_eq!(
        outer.id,
        ConstructId::LinkReference,
        "嵌套图片的引用式链接必须判为 link_reference（旧实现在内层 ] 处截断，误判为 link_inline）"
    );
}

#[test]
fn bare_autolink_domains_follow_gfm_and_lezer_rules() {
    let invalid = "www.a_b.com\n\nwww.foo_bar.com\n\nwww..com\n\nHTTPS://example.com\n\nwww.例子.com\n\nhttps://例子.com\n\nwww.example.com_\n";
    let model = parse_doc(invalid).syntax.unwrap();
    assert!(
        model
            .constructs
            .iter()
            .all(|c| c.id != ConstructId::Autolink),
        "非法域名 / 大写协议 / 末两段含 `_` 不得产出自动链接：{:?}",
        model.constructs
    );

    let valid =
        "http://a_b.example.com\n\nhttps://example.com:8080/x\n\nhttps://example.com/foo_bar\n";
    let model = parse_doc(valid).syntax.unwrap();
    let autos: Vec<_> = model
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Autolink)
        .collect();
    assert_eq!(autos.len(), 3, "{autos:?}");
}

#[test]
fn autolink_owner_and_url_entities_match_editor() {
    let src = "# 见www.example.com。后\n\n| 见www.example.com。 |\n|---|\n| x |\n\n**见www.example.com。后**\n";
    let model = parse_doc(src).syntax.unwrap();
    let autos: Vec<_> = model
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Autolink)
        .collect();
    assert_eq!(
        autos.len(),
        3,
        "标题 / 表格 / 强调内都要补出自动链接：{autos:?}"
    );
    let owners: Vec<_> = autos
        .iter()
        .map(|c| model.constructs[c.owner.unwrap() as usize].id)
        .collect();
    assert_eq!(
        owners,
        vec![
            ConstructId::HeadingAtx,
            ConstructId::Table,
            ConstructId::Emphasis
        ]
    );

    let src = "https://example.com/a&amp;x\n\nhttps://example.com/a&#xAB;\n";
    let model = parse_doc(src).syntax.unwrap();
    assert!(
        model.constructs.iter().all(|c| c.id != ConstructId::Entity),
        "自动链接 URL 内的 `&…;` 不得另产 entity 构造：{:?}",
        model.constructs
    );
    let spans: Vec<_> = model
        .constructs
        .iter()
        .filter(|c| c.id == ConstructId::Autolink)
        .map(|c| &src[c.start_utf16..c.end_utf16])
        .collect();
    assert_eq!(
        spans,
        vec!["https://example.com/a&amp;x", "https://example.com/a&#xAB;"]
    );
}
