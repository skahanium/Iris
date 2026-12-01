//! M1b S6 DoD（curated）：120 条属性文献的读取/搜索/改链规模验收。
//!
//! 语料是人工构造的 acceptance corpus，不是真实个人 dogfood；测试复制到临时
//! vault，绝不修改 `dogfood/m1b/`。

use std::fs;
use std::path::{Path, PathBuf};

use iris_core::resolver::LinkStatus;
use iris_core::session::Session;

fn temp_dir() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "iris-m1b-dod-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn copy_dir(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&dest).unwrap();
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

#[test]
fn curated_100_docs_properties_search_and_rename() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dogfood/m1b");
    assert!(corpus.join("iris.yaml").exists(), "缺少 dogfood/m1b");
    let root = temp_dir();
    copy_dir(&corpus, &root);

    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let docs = session.doc_list().unwrap();
    assert!(docs.len() >= 100, "DoD 语料不足 100 条：{}", docs.len());
    let lit_docs: Vec<_> = docs
        .iter()
        .filter(|d| d.rel_path.starts_with("文献/"))
        .collect();
    assert_eq!(lit_docs.len(), 120);

    let mut status_counts = std::collections::BTreeMap::new();
    for doc in &lit_docs {
        let snap = session.properties_get(&doc.rel_path).unwrap();
        assert!(
            snap.warnings.is_empty(),
            "{}: {:?}",
            doc.rel_path,
            snap.warnings
        );
        assert_eq!(snap.type_.as_deref(), Some("literature"));
        assert!(snap.properties.len() >= 9, "{}", doc.rel_path);
        let status = snap
            .properties
            .iter()
            .find(|p| p.key == "status")
            .and_then(|p| match &p.value {
                iris_core::properties::PropertyValue::Text(s) => Some(s.clone()),
                _ => None,
            })
            .expect("status");
        *status_counts.entry(status).or_insert(0usize) += 1;
    }
    assert_eq!(status_counts.len(), 3, "{status_counts:?}");

    let hits = session.search("注意力机制", 50).unwrap();
    assert_eq!(hits.len(), 50, "搜索应受 limit 约束");
    assert!(hits.iter().all(|h| h.path.starts_with("文献/")), "{hits:?}");
    assert!(!session.search("文献", 50).unwrap().is_empty());

    // 200 次改名会污染语料，这里只验证 20 次连续改链且文档数不漂移。
    let mut current = "文献/lit-001.md".to_string();
    for i in 1..=20 {
        let new_name = format!("lit-001-r{i}.md");
        let result = session.rename_doc(&current, &new_name).unwrap();
        assert!(!result.partial, "第 {i} 次改名部分失败：{result:?}");
        current = result.path;
        assert_eq!(session.doc_list().unwrap().len(), 121);
        let links = session.links_for_source("文献/lit-000.md").unwrap();
        assert!(
            links.iter().all(|l| l.status == LinkStatus::Ok),
            "第 {i} 次改名后有断链：{links:?}"
        );
        assert!(
            links
                .iter()
                .any(|l| l.target_doc.as_deref() == Some(current.as_str())),
            "第 {i} 次改名后入链未更新：{links:?}"
        );
    }
    assert!(root.join(&current).exists());
    assert!(
        session
            .properties_get("文献/lit-000.md")
            .unwrap()
            .properties
            .len()
            >= 9
    );
    eprintln!(
        "m1b-dod: docs=120 properties>=9 status={status_counts:?} search_limit=50 renames=20"
    );
    let _ = fs::remove_dir_all(root);
}
