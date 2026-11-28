//! S1 链接 golden：固定 vault fixture → 索引 → 与 expected.json 对比。
//!
//! 覆盖五类链接（文档/块/同文档/文档嵌入/块嵌入）与 b.md 的文档级反链。
//! fixture 是不可变输入；测试只读 fixture、在临时目录索引，不写 vault。

use std::fs;
use std::path::{Path, PathBuf};

use iris_core::index::Indexer;
use serde_json::Value;

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/links")
}

fn temp_dir() -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-links-golden-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn links_fixture_matches_golden() {
    let fixtures = fixture_dir();
    let root = temp_dir();
    for name in ["a.md", "b.md"] {
        fs::copy(fixtures.join(name), root.join(name)).unwrap();
    }
    let before: Vec<u8> = fs::read(root.join("a.md")).unwrap();

    let expected: Value =
        serde_json::from_str(&fs::read_to_string(fixtures.join("expected.json")).unwrap()).unwrap();
    let mut index = Indexer::open(&root).unwrap();
    index.rebuild(&root, &mut |_, _| {}).unwrap();

    let links = serde_json::to_value(index.links_for_source("a.md").unwrap()).unwrap();
    let backlinks = serde_json::to_value(index.backlinks_for("b.md", None).unwrap()).unwrap();
    assert_eq!(links, expected["links"], "a.md 链接 golden 不符");
    assert_eq!(backlinks, expected["backlinks"], "b.md 反链 golden 不符");
    assert_eq!(
        index.backlinks_for("b.md", Some("b0b0b")).unwrap().len(),
        2,
        "块级反链应为块引用 + 块嵌入"
    );
    assert_eq!(
        fs::read(root.join("a.md")).unwrap(),
        before,
        "索引/重建不得修改 fixture 文件"
    );
    let _ = fs::remove_dir_all(&root);
}
