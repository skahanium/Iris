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
