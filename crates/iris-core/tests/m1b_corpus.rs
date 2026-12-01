//! M1b S0 语料黄金对比（AGENTS 规则 6：语料先于实现）。
//!
//! 覆盖三类语料与一份共享归一化契约：
//! - `fixtures/frontmatter/`：定界（body_offset / frontmatter_error）以现有解析器断言；
//!   键序、value_text、值、类型、unsupported 为 S1 断言契约，此处做形状与自洽检查。
//! - `fixtures/rename/`：链接清单经 Indexer 与 golden 对比；rename_cases 为 S5 向量，
//!   此处做引用完整性（before 出现在源文件、路径存在）。
//! - `fixtures/search/`：查询向量、短查询口径与命中文件/匹配文本的引用完整性。
//! - `tests/corpus/m1b-properties.json`：八类值归一化与 canonical 写回形态（S1/S2 共享）。
//!
//! S0 不写功能实现：字节 span、FTS 结果行、改链执行的断言分别归 S1/S4/S5，
//! 其测试直接消费本语料。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use iris_core::index::Indexer;
use iris_core::parser::parse_doc;
use serde_json::{Value, json};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
}

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-m1b-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn lf(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .replace("\r\n", "\n")
}

const KNOWN_TYPES: [&str; 9] = [
    "text",
    "number",
    "date",
    "checkbox",
    "select",
    "multi_select",
    "note_ref",
    "note_refs",
    "unknown",
];

/// frontmatter 语料：S1 解析器落地后全量 golden 对拍（定界 + 键序/值/类型/警告）。
#[test]
fn frontmatter_corpus_matches_golden() {
    let dir = fixtures_dir().join("frontmatter");
    let expected = read_json(&dir.join("expected.json"));
    let cases = expected["cases"].as_array().expect("cases 数组");
    let registry = iris_core::properties::load_registry(&dir);

    assert!(!cases.is_empty(), "frontmatter 语料不能为空");
    for case in cases {
        let file = case["file"].as_str().unwrap();
        let raw = fs::read(dir.join(file)).unwrap();
        let text = lf(&raw);

        // 行尾形态与文件本体一致
        if case["line_ending"] == "crlf" {
            assert!(raw.windows(2).any(|w| w == b"\r\n"), "{file} 应为 CRLF");
        } else {
            assert!(!raw.windows(2).any(|w| w == b"\r\n"), "{file} 应为 LF");
        }

        let parsed = parse_doc(&text);
        assert_eq!(
            parsed.body_offset,
            case["delimit"]["body_offset"].as_u64().unwrap() as usize,
            "{file} body_offset 不符"
        );
        assert_eq!(
            parsed.frontmatter_error.is_some(),
            case["delimit"]["frontmatter_error"].as_bool().unwrap(),
            "{file} frontmatter_error 不符"
        );

        let fm = iris_core::properties::parse(&text, parsed.body_offset);
        let props = case["properties"].as_array().unwrap();
        let properties_error = case["properties_error"].as_bool().unwrap();

        if properties_error {
            assert!(fm.error.is_some(), "{file} 应报坏 YAML");
            assert!(fm.entries.is_empty(), "{file} 坏 YAML 时属性应置空");
            continue;
        }
        assert!(fm.error.is_none(), "{file} 不应报坏 YAML：{:?}", fm.error);
        assert_eq!(
            fm.entries.len(),
            props.len(),
            "{file} 条目数不符：{:?}",
            fm.entries
        );

        // 键序、value_text、值、unsupported、类型、值级警告 全量对拍
        let note_type = fm
            .entries
            .iter()
            .find(|e| e.key == "type")
            .and_then(|e| match &e.value {
                iris_core::properties::PropertyValue::Text(s) => Some(s.clone()),
                _ => None,
            });
        for (entry, want) in fm.entries.iter().zip(props.iter()) {
            let key = want["key"].as_str().unwrap();
            assert_eq!(entry.key, key, "{file} 键序不符");
            assert_eq!(
                entry.value_text,
                want["value_text"].as_str().unwrap(),
                "{file} {key} value_text 不符"
            );
            assert_eq!(
                entry.value.json(),
                want["value"],
                "{file} {key} 归一化值不符"
            );
            assert_eq!(
                entry.unsupported,
                want["unsupported"].as_bool().unwrap(),
                "{file} {key} unsupported 不符"
            );
            let type_ =
                iris_core::properties::resolve_type(&registry, note_type.as_deref(), &entry.key);
            assert_eq!(
                type_,
                want["type"].as_str().unwrap(),
                "{file} {key} 类型不符"
            );
            let got_warnings = iris_core::properties::value_warnings(
                &registry,
                note_type.as_deref(),
                &entry.key,
                &type_,
                &entry.value,
            );
            let want_warnings: Vec<String> = want["warnings"]
                .as_array()
                .map(|a| a.iter().map(|w| w.as_str().unwrap().to_string()).collect())
                .unwrap_or_default();
            assert_eq!(got_warnings, want_warnings, "{file} {key} 警告不符");
        }
    }

    // 类型注册表存在且覆盖八类 + rating；malformed 反例可判
    let registry_text = fs::read_to_string(dir.join("iris.yaml")).unwrap();
    for key in [
        "title",
        "year",
        "published",
        "read",
        "status",
        "tags",
        "advisor",
        "authors",
        "rating",
    ] {
        assert!(registry_text.contains(key), "iris.yaml 缺属性 {key}");
    }
    let malformed = iris_core::properties::parse_registry(
        &fs::read_to_string(dir.join("iris-malformed.yaml")).unwrap(),
    );
    assert!(malformed.malformed, "iris-malformed.yaml 应判 malformed");
}

/// rename 语料：链接清单与 Indexer 对比；rename_cases 做引用完整性检查。
#[test]
fn rename_corpus_links_match_golden() {
    let fixtures = fixtures_dir().join("rename");
    let expected = read_json(&fixtures.join("expected.json"));

    let root = temp_dir("rename");
    copy_dir(&fixtures, &root);
    ensure_nfd_fixture_name(&root);
    let before = snapshot(&root);

    let mut index = Indexer::open(&root).unwrap();
    index.rebuild(&root, &mut |_, _| {}).unwrap();

    // golden 链接清单 → 归一化形状
    let mut want: BTreeMap<(String, String), Value> = BTreeMap::new();
    for link in expected["links"].as_array().unwrap() {
        let key = (
            link["source_doc"].as_str().unwrap().to_string(),
            link["source_block"].as_str().unwrap().to_string(),
        );
        want.insert(key, link.clone());
    }

    let mut got: BTreeMap<(String, String), Value> = BTreeMap::new();
    let docs = ["alpha.md", "beta.md", "notes/gamma.md"];
    for doc in docs {
        for record in index.links_for_source(doc).unwrap() {
            let key = (record.source_doc.clone(), record.source_block.clone());
            got.insert(
                key,
                json!({
                    "source_doc": record.source_doc,
                    "source_block": record.source_block,
                    "raw": record.raw,
                    "kind": record.kind,
                    "target_doc": record.target_doc,
                    "target_block": record.target_block,
                }),
            );
        }
    }
    assert_eq!(got, want, "rename 语料链接清单不符");

    // 索引不得修改语料文件
    assert_eq!(snapshot(&root), before, "索引/重建不得修改 fixture 文件");

    // rename_cases 引用完整性（S5 执行这些向量）
    for case in expected["rename_cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let old = case["oldPath"].as_str().unwrap();
        assert!(root.join(old).exists(), "{name}：oldPath {old} 不在语料中");
        for rewrite in case["rewrites"].as_array().cloned().unwrap_or_default() {
            let src = rewrite["source_doc"].as_str().unwrap();
            let content = fs::read_to_string(root.join(src)).unwrap();
            let before_raw = rewrite["before"].as_str().unwrap();
            assert!(
                content.contains(before_raw),
                "{name}：{src} 中找不到 before {before_raw}"
            );
            let after_raw = rewrite["after"].as_str().unwrap();
            assert_ne!(before_raw, after_raw, "{name}：before/after 不应相同");
        }
        for keep in case["unchanged"].as_array().cloned().unwrap_or_default() {
            let src = keep["source_doc"].as_str().unwrap();
            let content = fs::read_to_string(root.join(src)).unwrap();
            assert!(
                content.contains(keep["raw"].as_str().unwrap()),
                "{name}：unchanged 条目 {src} 缺 {raw}",
                raw = keep["raw"].as_str().unwrap()
            );
        }
    }

    let _ = fs::remove_dir_all(&root);
}

/// 搜索语料：短查询口径与命中文件/匹配文本的引用完整性（结果行归 S4）。
#[test]
fn search_corpus_queries_are_consistent() {
    let dir = fixtures_dir().join("search");
    let expected = read_json(&dir.join("expected.json"));
    let cases = expected["cases"].as_array().unwrap();
    assert!(!cases.is_empty(), "search 语料不能为空");

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let query = case["query"].as_str().unwrap();
        let scalars = query.chars().count();
        assert_eq!(
            case["short_query"].as_bool().unwrap(),
            scalars < 3,
            "{name}：短查询口径应为 chars()<3（query={query}）"
        );

        let hit_kind = case["hit_kind"].as_str().unwrap_or("block");
        for hit in case["hits"].as_array().unwrap() {
            let path = hit["path"].as_str().unwrap();
            let text = fs::read_to_string(dir.join(path))
                .unwrap_or_else(|_| panic!("{name}：缺语料文件 {path}"));
            for m in hit["matches"].as_array().unwrap() {
                let needle = m.as_str().unwrap();
                if hit_kind == "title" {
                    let stem = Path::new(path).file_stem().unwrap().to_string_lossy();
                    assert!(stem.contains(needle), "{name}：标题 {stem} 不含 {needle}");
                } else {
                    assert!(text.contains(needle), "{name}：{path} 正文不含 {needle}");
                }
            }
        }
    }

    // 负例存在（围栏不入索引）
    assert!(
        cases
            .iter()
            .any(|c| c["hits"].as_array().unwrap().is_empty()),
        "search 语料应含零命中负例"
    );
}

/// 共享归一化契约（tests/corpus/m1b-properties.json）：S1 读取与 S2 写回共用。
#[test]
fn m1b_properties_normalization_contract_is_well_formed() {
    let expected = read_json(&corpus_dir().join("m1b-properties.json"));
    let cases = expected["cases"].as_array().unwrap();
    assert!(!cases.is_empty(), "归一化契约不能为空");

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let write = case["write"].as_str();
        match write {
            Some("reject") => {
                assert!(case["error"].is_string(), "{name}：reject 须给错误码");
                assert!(!case["value"].is_null(), "{name}：reject 应携带被拒值");
                assert!(
                    case.get("canonical").is_none(),
                    "{name}：reject 不应有 canonical"
                );
            }
            Some("delete-key") => {
                assert!(
                    case["value"].is_null(),
                    "{name}：delete-key 的 value 应为 null"
                );
            }
            None => {
                assert!(
                    case["canonical"].is_string(),
                    "{name}：接受用例须给 canonical"
                );
                assert!(
                    case["value_text"].is_string(),
                    "{name}：接受用例须给 value_text"
                );
                assert!(
                    !case["value"].is_null(),
                    "{name}：value 不应为 null（删除走 delete-key）"
                );
            }
            other => panic!("{name}：未知 write 形态 {other:?}"),
        }
        if let Some(declared) = case["declared"].as_str() {
            assert!(
                KNOWN_TYPES.contains(&declared),
                "{name}：未知 declared {declared}"
            );
        }
    }
}

/// git 的 `core.precomposeunicode` 会把 NFD 文件名归一为 NFC 入库，checkout 后
/// 磁盘形态不保证；macOS 文件系统又对归一名不敏感（`exists()` 分不出形态）。
/// 因此拷贝后显式重建 NFD 文件名（e + U+0301），保证 golden 的 `target_doc`
/// （目标存在时的磁盘原路径）在任何 checkout 上一致。
fn ensure_nfd_fixture_name(root: &Path) {
    const NFD: &str = "cafe\u{301}.md";
    const NFC: &str = "caf\u{e9}.md";
    const CONTENT: &str = "# Caf\u{e9} NFD\n\n正文一段。\n";
    for entry in fs::read_dir(root).unwrap() {
        let name = entry.unwrap().file_name();
        let text = name.to_string_lossy().into_owned();
        if text == NFD || text == NFC {
            fs::remove_file(root.join(&name)).unwrap();
        }
    }
    fs::write(root.join(NFD), CONTENT).unwrap();
    let on_disk = fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .find(|n| n.to_string_lossy() == NFD)
        .expect("café 语料文件未落盘");
    assert_eq!(
        on_disk.as_encoded_bytes(),
        NFD.as_bytes(),
        "café 语料文件名应为 NFD 形态（e + U+0301）"
    );
}

fn copy_dir(src: &Path, dst: &Path) {
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let ty = entry.file_type().unwrap();
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            // `.iris/` 是可丢弃缓存（I1），不属于 vault 真相，不进快照
            if name == ".iris" {
                continue;
            }
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                walk(&path, root, out);
            } else {
                let key = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                out.insert(key, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}
