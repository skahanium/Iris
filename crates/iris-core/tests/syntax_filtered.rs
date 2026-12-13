//! 逐构造导出断言（v0.12.0 S5；spec §2.7.2 / I12）。
//!
//! 每个登记构造在 `tests/corpus/syntax-constructs.json` 里都有一条 `expect_filtered`
//! （Typst 目标的过滤产物，确定性字符串）。它锁的是「构造 → 三形态之导出形态」这一层：
//! 语料里有源码却没有导出断言，等于三形态缺一（铁律 4）。
//!
//! 生成/更新：`IRIS_UPDATE_FILTERED=1 cargo test -p iris-core --test syntax_filtered`
//! 会把映射写到 `/tmp/iris-filtered.json`，再由脚本合并回语料（保持字段顺序）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iris_core::export::filter::{ExportAsset, ExportTarget, filter_document, mermaid_sources};
use serde::Deserialize;

const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

#[derive(Deserialize)]
struct Corpus {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    source: String,
    #[serde(default)]
    expect_filtered: Option<String>,
}

fn corpus_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/syntax-constructs.json")
}

fn load() -> Corpus {
    let raw = std::fs::read_to_string(corpus_path()).expect("读 syntax-constructs.json");
    serde_json::from_str(&raw).expect("解析 syntax-constructs.json")
}

fn fixture_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("iris-filtered-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("res")).unwrap();
    std::fs::write(dir.join("img.png"), TINY_PNG).unwrap();
    std::fs::write(dir.join("doc.md"), "# 目标\n\n嵌入内容。\n").unwrap();
    dir
}

fn filtered(typo_root: &Path, source: &str) -> String {
    // mermaid 资源通道：用真实 key + 假 SVG，保证过滤产物确定且不失败。
    let assets: Vec<ExportAsset> = mermaid_sources(source)
        .into_iter()
        .map(|(key, _src)| ExportAsset {
            key,
            svg: "<svg/>".to_string(),
        })
        .collect();
    filter_document(
        typo_root,
        "main.md",
        source,
        ExportTarget::Typst,
        &assets,
        &typo_root.join("res"),
        false,
    )
    .unwrap_or_else(|e| panic!("过滤失败：{e:?}，源码 {source:?}"))
}

#[test]
fn every_construct_case_has_matching_filtered_expectation() {
    let corpus = load();
    let root = fixture_root("check");
    let mut missing = Vec::new();
    for case in &corpus.cases {
        let Some(expected) = &case.expect_filtered else {
            missing.push(case.name.clone());
            continue;
        };
        let actual = filtered(&root, &case.source);
        assert_eq!(
            &actual, expected,
            "语料 {} 的导出过滤产物与 expect_filtered 不符（IRIS_UPDATE_FILTERED=1 重新生成后人工复核）",
            case.name
        );
    }
    assert!(
        missing.is_empty(),
        "以下语料缺 expect_filtered：{missing:?}"
    );
}

#[test]
fn dump_filtered_expectations_when_requested() {
    if std::env::var("IRIS_UPDATE_FILTERED").is_err() {
        return;
    }
    let corpus = load();
    let root = fixture_root("dump");
    let mut out = BTreeMap::new();
    for case in &corpus.cases {
        out.insert(case.name.clone(), filtered(&root, &case.source));
    }
    std::fs::write(
        "/tmp/iris-filtered.json",
        serde_json::to_string_pretty(&out).unwrap(),
    )
    .unwrap();
}
