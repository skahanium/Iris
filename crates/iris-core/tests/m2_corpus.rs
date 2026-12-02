//! M2 S0 语料金样（AGENTS 规则 6：语料先于实现）。
//!
//! - `fixtures/views/`：视图笔记（好/坏语法）+ 目标笔记 vault；解析契约在
//!   `expected.json`（S2 金样执行对拍），此处做引用完整性与语法自洽。
//! - `tests/corpus/m2-queries.json`：十个代表性查询（S4 全量执行对拍），
//!   此处校验字段词表、期望行存在、分组键合法。
//! - `tests/corpus/m2-settings.json`：设置四项取值边界（S1 实现与测试共用）。
//!
//! S0 不写功能实现：查询执行对拍归 S2（最小集）/S4（全量）；此处保证
//! 语料自身可执行、无悬空引用。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use iris_core::properties::{load_registry, parse_doc_frontmatter};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views")
}

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// 从 iris 查询源提取字段名（剥掉字面量/数字/关键字后的标识符）。
fn query_fields(iris: &str) -> BTreeSet<String> {
    const KEYWORDS: [&str; 17] = [
        "where",
        "sort",
        "columns",
        "group",
        "limit",
        "and",
        "or",
        "not",
        "asc",
        "desc",
        "contains",
        "starts_with",
        "is_empty",
        "is_not_empty",
        "in",
        "true",
        "false",
    ];
    let mut out = BTreeSet::new();
    let mut rest = iris;
    // 剥字符串字面量
    while let Some(start) = rest.find('"') {
        let Some(end) = rest[start + 1..].find('"') else {
            break;
        };
        let (head, tail) = rest.split_at(start);
        out.extend(identifiers(head, &KEYWORDS));
        rest = &tail[end + 2..];
    }
    out.extend(identifiers(rest, &KEYWORDS));
    out
}

fn identifiers(text: &str, keywords: &[&str]) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|s| {
            !s.is_empty() && !s.chars().next().unwrap().is_ascii_digit() && !keywords.contains(s)
        })
        .map(|s| s.to_string())
        .collect()
}

#[test]
fn view_fixtures_parse_and_registry_covers_fields() {
    let dir = fixtures_dir();
    let registry = load_registry(&dir);
    assert!(!registry.malformed, "语料 iris.yaml 应可解析");
    for t in ["source", "note"] {
        assert!(registry.types.contains_key(t), "缺类型 {t}");
    }

    for entry in fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".md") {
            continue;
        }
        let text = fs::read_to_string(entry.path()).unwrap();
        let parsed = parse_doc_frontmatter(&text);
        assert!(
            parsed.error.is_none(),
            "{name}：frontmatter 应可解析（{:?}）",
            parsed.error
        );
        assert!(
            parsed.entries.iter().any(|e| e.key == "type"),
            "{name}：缺 type 键"
        );
    }
}

#[test]
fn view_expected_clauses_match_fixture_text() {
    let dir = fixtures_dir();
    let expected = read_json(&dir.join("expected.json"));
    for view in expected["views"].as_array().unwrap() {
        let file = view["file"].as_str().unwrap();
        let text = fs::read_to_string(dir.join(file))
            .unwrap_or_else(|e| panic!("{file}：读不到视图笔记：{e}"));
        if view["error"].as_bool().unwrap() {
            let kind = view["error_kind"].as_str().unwrap();
            match kind {
                "query_syntax" => {
                    assert!(text.contains("```iris"), "{file} 应含 iris 块");
                }
                "missing_iris" => {
                    assert!(!text.contains("```iris"), "{file} 不应含 iris 块");
                }
                other => panic!("{file}：未知 error_kind {other}"),
            }
            continue;
        }
        // 好语法：声明的子句文本必须原样出现在 iris 块中
        for key in ["where", "sort"] {
            if let Some(clause) = view[key].as_str() {
                assert!(
                    text.contains(clause),
                    "{file}：应含 `{key}` 子句 {clause}\\n{text}"
                );
            }
        }
        if let Some(group) = view["group"].as_str() {
            assert!(text.contains(group), "{file}：应含 group {group}");
        }
        let columns: Vec<&str> = view["columns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect();
        for c in &columns {
            assert!(text.contains(c), "{file}：columns 应含 {c}");
        }
        assert!(
            view["folder"].as_str().is_some(),
            "{file}：table/board 视图应声明 folder（行创建落点）"
        );
    }
}

#[test]
fn query_golden_referential_integrity() {
    let dir = fixtures_dir();
    let golden = read_json(&corpus_dir().join("m2-queries.json"));
    let reserved: BTreeSet<String> = golden["reserved_fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    let registry = load_registry(&dir);
    let allowed: BTreeSet<String> = reserved
        .iter()
        .cloned()
        .chain(
            registry
                .types
                .values()
                .flat_map(|t| t.properties.keys().cloned()),
        )
        .collect();
    let options: Vec<String> = registry.types["source"].properties["status"]
        .options
        .clone()
        .unwrap_or_default();

    let cases = golden["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10, "金样应含十个代表性查询");

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let iris = case["iris"].as_str().unwrap();
        for f in query_fields(iris) {
            assert!(
                allowed.contains(&f),
                "{name}：字段 {f} 不在保留字段/注册表词表（{allowed:?}）"
            );
        }
        match case["expect_rows"].as_array() {
            Some(rows) => {
                assert!(!rows.is_empty(), "{name}：expect_rows 不应为空");
                for r in rows {
                    let path = r.as_str().unwrap();
                    assert!(
                        dir.join(path).exists(),
                        "{name}：期望行 {path} 不在语料 vault"
                    );
                    let text = fs::read_to_string(dir.join(path)).unwrap();
                    assert!(
                        !text.contains("type: view"),
                        "{name}：期望行 {path} 不应是视图笔记"
                    );
                }
            }
            None => {
                let groups = case["expect_groups"]
                    .as_object()
                    .unwrap_or_else(|| panic!("{name}：缺 expect_rows/expect_groups"));
                for (key, rows) in groups {
                    assert!(
                        options.iter().any(|o| o == key),
                        "{name}：分组键 {key} 不在 status options"
                    );
                    for r in rows.as_array().unwrap() {
                        let path = r.as_str().unwrap();
                        assert!(
                            dir.join(path).exists(),
                            "{name}：分组 {key} 行 {path} 不在语料 vault"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn settings_bounds_are_well_formed() {
    let golden = read_json(&corpus_dir().join("m2-settings.json"));
    let theme = &golden["theme"];
    assert!(theme["values"].as_array().unwrap().len() >= 2);
    assert!(
        theme["values"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == &theme["default"])
    );

    for key in ["fontSize", "contentWidth"] {
        let b = &golden[key];
        let min = b["min"].as_f64().unwrap();
        let max = b["max"].as_f64().unwrap();
        let def = b["default"].as_f64().unwrap();
        assert!(min < max, "{key}：min 应小于 max");
        assert!(
            (min..=max).contains(&def),
            "{key}：default 应在 [min,max] 内"
        );
    }
    let about = &golden["about"];
    assert_eq!(about["readonly"], true);
    assert!(about["fields"].as_array().unwrap().len() >= 2);
}
