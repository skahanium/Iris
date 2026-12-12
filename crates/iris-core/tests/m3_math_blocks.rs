//! P7 公式块双侧语料：块区间与块 ID（ASCII 源）。

use std::fs;
use std::path::PathBuf;

use iris_core::parser::{BlockKind, parse_doc};

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn math_block_corpus_matches_kernel() {
    let raw = fs::read_to_string(repo_file("tests/corpus/m3-math-blocks.json")).unwrap();
    let corpus: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let cases = corpus["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 23, "语料缩水必须被拦");

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let src = case["source"].as_str().unwrap();
        let doc = parse_doc(src);
        let math: Vec<_> = doc
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == BlockKind::Math)
            .map(|(i, b)| {
                serde_json::json!({
                    "from": b.start_byte, "to": b.end_byte, "block_index": i,
                })
            })
            .collect::<Vec<_>>();
        // 期望里只比较 from/to；补 block_index 便于失败时定位。
        let got: Vec<_> = math
            .iter()
            .map(|v| serde_json::json!({"from": v["from"], "to": v["to"]}))
            .collect();
        let want: Vec<_> = case["expect"]["math_blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| serde_json::json!({"from": v["from"], "to": v["to"]}))
            .collect();
        assert_eq!(got, want, "{name}: Math 块区间不符");

        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|i| i.id.clone()))
            .collect();
        assert_eq!(
            serde_json::json!(ids),
            case["expect"]["block_ids"],
            "{name}: block ID 不符"
        );
    }
}
