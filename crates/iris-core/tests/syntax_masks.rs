//! 掩码单测（v0.12.0 S3）：code / math / html / comment / frontmatter 五类各覆盖
//! 容器内、嵌套与未闭合边界。掩码是呈现层与方言扫描共用的唯一口径（spec §2.7.2）。

use iris_core::syntax::build::parse_document;
use iris_core::syntax::model::{MaskKind, SyntaxModel};

/// 本文件全部断言都需要语法模型。
fn parse_doc(src: &str) -> iris_core::parser::ParsedDoc {
    parse_document(src, true)
}

fn masks(model: &SyntaxModel, kind: MaskKind) -> Vec<(usize, usize)> {
    model
        .masks
        .iter()
        .filter(|m| m.kind == kind)
        .map(|m| (m.start_byte, m.end_byte))
        .collect()
}

fn contains(source: &str, needle: &str, kind: MaskKind) -> bool {
    let start = source
        .find(needle)
        .unwrap_or_else(|| panic!("fixture 缺 {needle}"));
    masks(parse_doc(source).syntax.as_ref().unwrap(), kind)
        .iter()
        .any(|(a, b)| *a <= start && *b > start)
}

#[test]
fn code_masks_cover_fenced_indented_inline_and_containers() {
    let fenced = "```rust\nfn main() {}\n```\n";
    let indented = "    indented code\n";
    let inline = "行内 `code` 片段\n";
    let quoted = "> ```rust\n> in quote\n> ```\n\n- 列表里 `inline` 代码\n";
    let unclosed = "```rust\nfn main() {}\n";
    for (src, needle) in [
        (fenced, "fn main"),
        (indented, "indented code"),
        (inline, "`code`"),
        (quoted, "in quote"),
        (quoted, "`inline`"),
        (unclosed, "fn main"),
    ] {
        assert!(
            contains(src, needle, MaskKind::Code),
            "代码掩码缺：{needle}"
        );
    }
}

#[test]
fn math_masks_cover_inline_display_and_containers() {
    for (src, needle) in [
        ("行内 $x+y$ 公式\n", "$x+y$"),
        ("$$\na+b\n$$\n", "a+b"),
        ("> $$a$$\n", "$$a$$"),
        ("- 列表 $z$\n", "$z$"),
        ("$$\n未闭合\n", "未闭合"),
    ] {
        assert!(
            contains(src, needle, MaskKind::Math),
            "公式掩码缺：{needle}"
        );
    }
}

#[test]
fn html_masks_cover_block_inline_comment_and_containers() {
    for (src, needle, kind) in [
        ("<div>\nx\n</div>\n", "<div>", MaskKind::Html),
        ("行内 <span>x</span> 标签\n", "<span>", MaskKind::Html),
        ("<!-- 注释 -->\n", "<!-- 注释", MaskKind::Html),
        ("<!-- 注释 -->\n", "<!-- 注释", MaskKind::Comment),
        (
            "正文 <!-- inline --> 注释\n",
            "<!-- inline",
            MaskKind::Comment,
        ),
        (
            "> <div>\n> quoted html\n> </div>\n",
            "quoted html",
            MaskKind::Html,
        ),
    ] {
        assert!(contains(src, needle, kind), "掩码缺：{needle} / {kind:?}");
    }
}

#[test]
fn frontmatter_mask_exact_range_and_absent_without_frontmatter() {
    let src = "---\ntitle: x\n---\n正文\n";
    let doc = parse_doc(src);
    let fm = masks(doc.syntax.as_ref().unwrap(), MaskKind::Frontmatter);
    assert_eq!(fm, vec![(0, doc.body_offset)]);
    assert!(doc.body_offset > 0);

    let none = parse_doc("正文\n");
    assert!(masks(none.syntax.as_ref().unwrap(), MaskKind::Frontmatter).is_empty());

    // 未闭合 frontmatter：整篇按正文处理，不产生掩码。
    let unclosed = parse_doc("---\ntitle: x\n正文\n");
    assert!(masks(unclosed.syntax.as_ref().unwrap(), MaskKind::Frontmatter).is_empty());
    assert!(unclosed.frontmatter_error.is_some());
}

#[test]
fn masks_are_within_bounds_and_sorted() {
    for src in [
        "```rust\na\n```\n",
        "> ```rust\n> a\n> ```\n",
        "<div>x</div>\n",
        "---\na: 1\n---\n`x` $y$ <!-- z -->\n",
    ] {
        let model = parse_doc(src).syntax.unwrap();
        for m in &model.masks {
            assert!(m.start_byte <= m.end_byte);
            assert!(m.end_byte <= src.len());
            assert!(src.is_char_boundary(m.start_byte) && src.is_char_boundary(m.end_byte));
        }
        for pair in model.masks.windows(2) {
            assert!(pair[0].start_byte <= pair[1].start_byte, "掩码未按起点排序");
        }
    }
}

#[test]
fn syntax_model_serde_roundtrip() {
    let src = "---\ntitle: t\n---\n# H\n\n> [!note] t\n\n| a | b |\n|:-|-:|\n|1|2|\n";
    let model = parse_doc(src).syntax.unwrap();
    let json = serde_json::to_string(&model).unwrap();
    let back: SyntaxModel = serde_json::from_str(&json).unwrap();
    assert_eq!(model, back);
}
