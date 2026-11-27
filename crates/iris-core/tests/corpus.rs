//! 一致性语料（AGENTS 规则 6）：`tests/corpus/` 与期望 JSON 的黄金对比。
//!
//! M1 起编辑器侧共用同一语料。更新期望：`IRIS_UPDATE_CORPUS=1 cargo test -p iris-core --test corpus`。

use std::fs;
use std::path::PathBuf;

use iris_core::parser::{Block, BlockIdSpan, BlockKind, parse_doc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Expected {
    blocks: Vec<ExpectedBlock>,
}

#[derive(Serialize, Deserialize)]
struct ExpectedBlock {
    heading_index: u32,
    ordinal: u32,
    kind: String,
    level: Option<u8>,
    start_byte: usize,
    end_byte: usize,
    start_utf16: usize,
    end_utf16: usize,
    text: String,
    #[serde(default)]
    block_id: Option<BlockIdSpan>,
}

fn kind_str(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading => "heading",
        BlockKind::Paragraph => "paragraph",
        BlockKind::QuoteParagraph => "quote_paragraph",
        BlockKind::ListItem => "list_item",
        BlockKind::Code => "code",
        BlockKind::Math => "math",
        BlockKind::Table => "table",
        BlockKind::Html => "html",
        BlockKind::Footnote => "footnote",
    }
}

fn to_expected(blocks: &[Block]) -> Expected {
    Expected {
        blocks: blocks
            .iter()
            .map(|b| ExpectedBlock {
                heading_index: b.heading_index,
                ordinal: b.ordinal,
                kind: kind_str(b.kind).to_string(),
                level: b.level,
                start_byte: b.start_byte,
                end_byte: b.end_byte,
                start_utf16: b.start_utf16,
                end_utf16: b.end_utf16,
                text: b.text.clone(),
                block_id: b.block_id.clone(),
            })
            .collect(),
    }
}

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
}

#[test]
fn corpus_matches_expected_json() {
    let dir = corpus_dir();
    let update = std::env::var("IRIS_UPDATE_CORPUS").is_ok();
    let mut cases = 0;

    for entry in fs::read_dir(&dir).expect("tests/corpus 不存在") {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        cases += 1;
        let source = fs::read_to_string(&path).unwrap();
        let parsed = parse_doc(&source);
        let actual = to_expected(&parsed.blocks);
        let expected_path = path.with_extension("expected.json");

        if update {
            let json = serde_json::to_string_pretty(&actual).unwrap();
            fs::write(&expected_path, json).unwrap();
            continue;
        }

        let expected_json = fs::read_to_string(&expected_path).unwrap_or_else(|_| {
            panic!("缺少期望文件：{expected_path:?}（IRIS_UPDATE_CORPUS=1 生成）")
        });
        let expected: Expected = serde_json::from_str(&expected_json).unwrap();

        assert_eq!(
            actual.blocks.len(),
            expected.blocks.len(),
            "{} 块数量不符",
            path.display()
        );
        for (i, (a, e)) in actual.blocks.iter().zip(expected.blocks.iter()).enumerate() {
            assert_eq!(a.kind, e.kind, "{} 第 {i} 块 kind", path.display());
            assert_eq!(
                a.heading_index,
                e.heading_index,
                "{} 第 {i} 块 heading_index",
                path.display()
            );
            assert_eq!(a.ordinal, e.ordinal, "{} 第 {i} 块 ordinal", path.display());
            assert_eq!(a.level, e.level, "{} 第 {i} 块 level", path.display());
            assert_eq!(
                a.start_byte,
                e.start_byte,
                "{} 第 {i} 块 start_byte",
                path.display()
            );
            assert_eq!(
                a.end_byte,
                e.end_byte,
                "{} 第 {i} 块 end_byte",
                path.display()
            );
            assert_eq!(
                a.start_utf16,
                e.start_utf16,
                "{} 第 {i} 块 start_utf16",
                path.display()
            );
            assert_eq!(
                a.end_utf16,
                e.end_utf16,
                "{} 第 {i} 块 end_utf16",
                path.display()
            );
            assert_eq!(a.text, e.text, "{} 第 {i} 块 text", path.display());
            assert_eq!(
                a.block_id,
                e.block_id,
                "{} 第 {i} 块 block_id",
                path.display()
            );
        }
    }
    assert!(cases >= 2, "语料至少 2 个用例");
}
