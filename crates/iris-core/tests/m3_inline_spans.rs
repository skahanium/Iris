//! P1/P2/D2 双侧语料：交叉引用/脚注引用的源坐标与反斜杠奇偶。
//!
//! 源文本只用 ASCII，因此 Rust 的字节偏移与编辑器的 UTF-16 偏移可直接对拍。

use std::fs;
use std::path::PathBuf;

use iris_core::parser::parse_doc;

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn inline_span_corpus_matches_kernel() {
    let raw = fs::read_to_string(repo_file("tests/corpus/m3-inline-spans.json")).unwrap();
    let corpus: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let cases = corpus["cases"].as_array().unwrap();
    let expected = corpus["case_count"]
        .as_u64()
        .expect("语料必须声明 case_count");
    assert_eq!(cases.len() as u64, expected, "语料缩水必须被拦");

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let src = case["source"].as_str().unwrap();
        let doc = parse_doc(src);
        let expect = &case["expect"];

        let crossrefs: Vec<_> = doc
            .dialect
            .crossrefs
            .iter()
            .map(|r| {
                serde_json::json!({
                    "kind": match r.kind {
                        iris_core::parser::CrossrefKind::Fig => "fig",
                        iris_core::parser::CrossrefKind::Tbl => "tbl",
                        iris_core::parser::CrossrefKind::Sec => "sec",
                    },
                    "target_id": r.target_id,
                    "from": r.start_byte,
                    "to": r.end_byte,
                })
            })
            .collect();
        let footnote_refs: Vec<_> = doc
            .dialect
            .footnote_refs
            .iter()
            .map(|r| {
                serde_json::json!({
                    "label": r.label, "from": r.start_byte, "to": r.end_byte,
                })
            })
            .collect();

        assert_eq!(
            serde_json::json!({ "crossrefs": crossrefs, "footnote_refs": footnote_refs }),
            *expect,
            "{name}: 内核 span 不符"
        );
    }
}
