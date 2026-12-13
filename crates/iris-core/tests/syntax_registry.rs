//! 语法注册表完备性站（spec §2.7.2 / I10 / I12）。
//!
//! 断言三件事：
//! 1. **构造集合相等**：注册表 id 集合 = spec §2.7 / §2.7.1 两张构造表 id 集合 ∪ 2 个结构构造。
//! 2. **锚点真实**：每条 `spec_anchor` 都能在 `docs/spec.md` 中找到。
//! 3. **最低元数据完整**：每条至少一条语料、方言版本合法、id 字符串与 serde 序列化一致。

use std::collections::BTreeSet;
use std::path::PathBuf;

use iris_core::syntax::registry::{self, ConstructId};

fn spec_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec.md")
}

/// 从 spec 的两张构造表里抽取首列反引号 id。
fn spec_table_ids(spec: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut in_table = false;
    for line in spec.lines() {
        if line.starts_with("| id | 语法 |") || line.starts_with("| id | 构造 |") {
            in_table = true;
            continue;
        }
        if in_table {
            if !line.starts_with('|') {
                in_table = false;
                continue;
            }
            let first_cell = line.trim_start_matches('|').split('|').next().unwrap_or("");
            for token in first_cell.split(['`', ' ', '/']) {
                let token = token.trim();
                if !token.is_empty()
                    && token
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                {
                    out.insert(token.to_string());
                }
            }
        }
    }
    out
}

#[test]
fn registry_matches_spec_construct_tables() {
    let spec = std::fs::read_to_string(spec_path()).expect("读 docs/spec.md");
    let mut expected = spec_table_ids(&spec);

    // 结构构造登记在 §2.6（不在两张表内），以文本出现为前提。
    for structural in ["iris_query_block", "view_note"] {
        let needle = format!("`{structural}`");
        assert!(spec.contains(&needle), "spec 正文必须出现结构构造 {needle}");
        expected.insert(structural.to_string());
    }

    let actual: BTreeSet<String> = registry::ALL.iter().map(|d| d.key.to_string()).collect();
    assert_eq!(actual.len(), registry::ALL.len(), "注册表 id 不得重复");
    assert_eq!(actual, expected, "注册表 id 集合必须与 spec 构造表一致");
}

#[test]
fn registry_has_42_constructs_and_complete_metadata() {
    assert_eq!(registry::ALL.len(), 42, "40 个构造 + 2 个结构构造");
    let spec = std::fs::read_to_string(spec_path()).expect("读 docs/spec.md");
    for def in &registry::ALL {
        assert!(
            spec.contains(def.spec_anchor),
            "spec 中找不到锚点：{}（id {}）",
            def.spec_anchor,
            def.key
        );
        assert!(
            !def.corpus.is_empty(),
            "构造 {} 必须登记至少一条语料",
            def.key
        );
        assert!(def.dialect_from <= 1, "方言版本非法：{}", def.key);
        assert!(!def.name.is_empty(), "构造 {} 缺名字", def.key);
        assert!(!def.disk.is_empty(), "构造 {} 缺磁盘形态", def.key);
    }
}

#[test]
fn construct_id_serializes_to_registry_key() {
    for id in registry::all_ids() {
        let serde_key = serde_json::to_value(id).unwrap();
        assert_eq!(
            serde_key.as_str(),
            Some(id.as_str()),
            "serde 键与注册表键不一致"
        );
        assert_eq!(id.def().id, id);
        assert_eq!(registry::get(id).key, id.as_str());
    }
}

#[test]
fn every_registry_id_has_def_lookup() {
    for id in registry::all_ids() {
        let def = id.def();
        assert_eq!(def.id, id);
        let _: ConstructId = def.id;
    }
}
