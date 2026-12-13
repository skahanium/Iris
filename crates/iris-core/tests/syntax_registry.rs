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

/// `export = Stripped` 的构造，其语料 `expect_filtered` 不得再出现该构造的磁盘标记
/// （spec §2.7.2 完备性；v0.12.0 收口新增——此前策略枚举零消费，声明与实现可以互相矛盾
/// 而全部门禁仍绿）。
#[test]
fn stripped_constructs_are_absent_from_filtered_output() {
    let corpus_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/syntax-constructs.json");
    let raw = std::fs::read_to_string(&corpus_path).expect("读 syntax-constructs.json");
    let corpus: serde_json::Value = serde_json::from_str(&raw).expect("语料 JSON 解析失败");
    let cases = corpus["cases"].as_array().expect("cases 数组");

    // 每个 Stripped 构造都必须在这里登记磁盘标记（新增 Stripped 构造时本表强制同步）。
    let markers: [(&str, &str); 3] = [
        ("block_id", "^"),
        ("html_comment", "<!--"),
        ("link_reference_definition", "]:"),
    ];

    for def in &registry::ALL {
        if def.export != registry::ExportPolicy::Stripped {
            continue;
        }
        let marker = markers
            .iter()
            .find(|(k, _)| *k == def.key)
            .map(|(_, m)| *m)
            .unwrap_or_else(|| panic!("Stripped 构造 {} 未登记磁盘标记（补 markers 表）", def.key));
        for case in cases {
            if case["construct"].as_str() != Some(def.key) {
                continue;
            }
            let filtered = case["expect_filtered"].as_str().unwrap_or("");
            assert!(
                !filtered.contains(marker),
                "构造 {} 登记为 Stripped，但语料 {} 的过滤产物仍含磁盘标记 {marker:?}：{filtered:?}",
                def.key,
                case["name"].as_str().unwrap_or("?")
            );
        }
    }
}

/// `writes = BlockRewrite` 必须配 fail-closed 测试（spec §2.7.2）；未登记的构造必须出现在
/// 待办清单里并带 debt 编号，不允许静默缺席。
/// 递归收集 `src/**/__tests__/*.test.ts` 的源码（TS 侧 fail-closed 证据查找面）。
fn collect_ts_test_sources(dir: &std::path::Path, out: &mut String) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_ts_test_sources(&path, out);
            continue;
        }
        let in_tests = path
            .components()
            .any(|c| c.as_os_str() == std::ffi::OsStr::new("__tests__"));
        let is_test_ts = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".test.ts"));
        if in_tests && is_test_ts {
            out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
        }
    }
}

#[test]
fn block_rewrite_constructs_declare_fail_closed_test() {
    // 尚未登记 fail-closed 测试的 BlockRewrite 构造（原因 + debt 编号）。
    const PENDING: [(&str, &str); 0] = [];

    let tests_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut rust_sources = String::new();
    for entry in std::fs::read_dir(&tests_dir).expect("crates/iris-core/tests") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            rust_sources.push_str(&std::fs::read_to_string(&path).unwrap());
        }
    }
    let mut ts_sources = String::new();
    collect_ts_test_sources(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src"),
        &mut ts_sources,
    );

    for def in &registry::ALL {
        if def.writes != registry::WritePolicy::BlockRewrite {
            continue;
        }
        let declared = registry::fail_closed_test(def.id);
        if declared.is_empty() {
            assert!(
                PENDING.iter().any(|(k, _)| *k == def.key),
                "BlockRewrite 构造 {} 未登记 fail-closed 测试，且不在 PENDING 清单里",
                def.key
            );
            continue;
        }
        if let Some(title) = declared.strip_prefix("ts:") {
            // 写回由宿主组件执行时，fail-closed 证据在 TS 侧（it("…") / test("…") 标题）。
            assert!(
                ts_sources.contains(&format!("it(\"{title}\""))
                    || ts_sources.contains(&format!("test(\"{title}\"")),
                "BlockRewrite 构造 {} 声明的 TS 侧 fail-closed 测试 {title:?} 在 src/**/__tests__/*.test.ts 中不存在",
                def.key
            );
        } else {
            assert!(
                rust_sources.contains(&format!("fn {declared}")),
                "BlockRewrite 构造 {} 声明的 fail-closed 测试 {declared} 在 crates/iris-core/tests 下不存在",
                def.key
            );
        }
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
