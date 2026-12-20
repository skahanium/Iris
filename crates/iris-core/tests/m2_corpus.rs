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

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use iris_core::parser::parse_doc;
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
        let parsed = parse_doc_frontmatter(&text, &parse_doc(&text));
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

/// 执行对拍：`parse_view_note` 的结构化输出必须与 `expected.json` 一致
/// （补 v0.29 自检缺口——此前只做文本包含检查，契约未执行）。
#[test]
fn view_expected_parse_executes() {
    let dir = fixtures_dir();
    let expected = read_json(&dir.join("expected.json"));
    for view in expected["views"].as_array().unwrap() {
        let file = view["file"].as_str().unwrap();
        let text = fs::read_to_string(dir.join(file))
            .unwrap_or_else(|e| panic!("{file}：读不到视图笔记：{e}"));
        let (spec, errors, _warnings) = iris_core::view::parse_view_note(&text);
        if view["error"].as_bool().unwrap() {
            assert!(!errors.is_empty(), "{file}：应有结构化错误");
            let kind = view["error_kind"].as_str().unwrap();
            match kind {
                "query_syntax" => {
                    assert!(
                        errors
                            .iter()
                            .any(|e| e.contains("行") || e.contains("谓词")),
                        "{file}：query_syntax 错误应带定位：{errors:?}"
                    );
                }
                "missing_iris" => {
                    assert!(
                        errors.iter().any(|e| e.contains("缺少 iris")),
                        "{file}：{errors:?}"
                    );
                }
                other => panic!("{file}：未知 error_kind {other}"),
            }
            continue;
        }
        assert!(errors.is_empty(), "{file}：好语法不应报错：{errors:?}");
        assert_eq!(spec.name.as_deref(), view["name"].as_str(), "{file}：name");
        assert_eq!(
            spec.layout,
            if view["layout"] == "board" {
                iris_core::view::Layout::Board
            } else {
                iris_core::view::Layout::Table
            },
            "{file}：layout"
        );
        assert_eq!(
            spec.folder.as_deref(),
            view["folder"].as_str(),
            "{file}：folder"
        );
        assert_eq!(
            spec.query.group.as_deref(),
            view["group"].as_str(),
            "{file}：group"
        );
        if let Some(cols) = view["columns"].as_array() {
            let expect: Vec<String> = cols
                .iter()
                .map(|c| c.as_str().unwrap().to_string())
                .collect();
            assert_eq!(
                spec.query.columns.as_deref(),
                Some(expect.as_slice()),
                "{file}：columns"
            );
        }
        if let Some(sort_src) = view["sort"].as_str() {
            let expect: Vec<(String, bool)> = sort_src
                .split(',')
                .map(|p| {
                    let p = p.trim();
                    if let Some(f) = p.strip_suffix(" desc") {
                        (f.trim().to_string(), true)
                    } else if let Some(f) = p.strip_suffix(" asc") {
                        (f.trim().to_string(), false)
                    } else {
                        (p.to_string(), false)
                    }
                })
                .collect();
            assert_eq!(spec.query.sort, expect, "{file}：sort");
        }
        // where 必须能解析成谓词（结构化执行，非文本包含）
        assert!(spec.query.pred.is_some(), "{file}：where 应解析为谓词");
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
    // 十个代表性查询（DoD）必须在；允许附加补强向量（如 q11 CJK 字段）。
    assert!(cases.len() >= 10, "金样应含至少十个代表性查询");
    for dod in [
        "q1-type-filter",
        "q2-rating-filter",
        "q3-status-filter",
        "q4-multi-sort",
        "q5-compound-filter",
        "q6-status-board",
        "q7-backlinks-contains",
        "q8-tags-contains",
        "q9-status-in",
        "q10-backlinks-count-sort",
    ] {
        assert!(
            cases.iter().any(|c| c["name"] == dod),
            "金样缺 DoD 查询 {dod}"
        );
    }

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

/// 金样自洽：期望行满足 where 谓词、非期望行至少一条不满足、行序符合 sort。
///
/// 这不是 S2/S4 的实现（那要做完整 DSL），而是防「人手算错期望行」的
/// 金样体检——用既有 properties 解析器读语料值，按金样自身的查询语句核对。
#[test]
fn query_golden_self_consistency() {
    let dir = fixtures_dir();
    let golden = read_json(&corpus_dir().join("m2-queries.json"));
    // 行集 = 带 frontmatter 的非 view 笔记（spec §2.6；纯正文笔记不入行集）
    let mut notes: Vec<(String, BTreeMap<String, serde_json::Value>)> = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".md") {
            continue;
        }
        let text = fs::read_to_string(entry.path()).unwrap();
        if parse_doc(&text).body_offset == 0 {
            continue;
        }
        let fm = parse_doc_frontmatter(&text, &parse_doc(&text));
        if fm.entries.iter().any(|e| {
            e.key == "type"
                && matches!(&e.value, iris_core::properties::PropertyValue::Text(t) if t == "view")
        }) {
            continue;
        }
        let mut fields = BTreeMap::new();
        for e in &fm.entries {
            fields.insert(e.key.clone(), e.value.json());
        }
        fields.insert("path".into(), serde_json::Value::String(name.clone()));
        notes.push((name, fields));
    }

    // 反链图：扫 `](target.md)`（语料为平铺 vault）
    let mut backlinks: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, _) in notes.iter() {
        let text = fs::read_to_string(dir.join(name)).unwrap();
        for chunk in text.split("](").skip(1) {
            let target = chunk.split(')').next().unwrap_or("");
            let target = target.split('#').next().unwrap_or("");
            if target.ends_with(".md") && target != name {
                backlinks
                    .entry(target.to_string())
                    .or_default()
                    .push(name.clone());
            }
        }
    }

    for case in golden["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let iris = case["iris"].as_str().unwrap();
        let where_src = iris
            .lines()
            .find_map(|l| l.strip_prefix("where: "))
            .unwrap_or("");
        let sort_src = iris.lines().find_map(|l| l.strip_prefix("sort: "));
        let conjuncts = split_conjuncts(where_src);

        // 1) 期望行全部满足 where
        let rows: Vec<String> = match case["expect_rows"].as_array() {
            Some(rows) => rows
                .iter()
                .map(|r| r.as_str().unwrap().to_string())
                .collect(),
            None => case["expect_groups"]
                .as_object()
                .unwrap()
                .values()
                .flat_map(|v| {
                    v.as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r.as_str().unwrap().to_string())
                })
                .collect(),
        };
        for row in &rows {
            let fields = &notes.iter().find(|(n, _)| n == row).unwrap().1;
            let env = row_env(fields, &backlinks, row);
            for c in &conjuncts {
                assert!(
                    eval_conjunct(c, &env),
                    "{name}：期望行 {row} 不满足 `{c}`（{env:?}）"
                );
            }
        }
        // 2) 非期望行至少一条谓词不满足（仅对有 expect_rows 的过滤查询）
        if case.get("expect_rows").is_some() {
            for (n, fields) in notes.iter() {
                if rows.contains(n) {
                    continue;
                }
                let env = row_env(fields, &backlinks, n);
                assert!(
                    !conjuncts.iter().all(|c| eval_conjunct(c, &env)),
                    "{name}：{n} 满足全部谓词却不在期望行（{env:?}）"
                );
            }
        }
        // 3) 行序符合 sort（无 sort = path 升序）
        if let Some(rows) = case["expect_rows"].as_array() {
            let expected: Vec<String> = rows
                .iter()
                .map(|r| r.as_str().unwrap().to_string())
                .collect();
            let mut sorted = expected.clone();
            match sort_src {
                None => sorted.sort(),
                Some(spec) => {
                    let keys = parse_sort(spec);
                    sorted.sort_by(|a, b| {
                        let ea = row_env(
                            &notes.iter().find(|(n, _)| n == a).unwrap().1,
                            &backlinks,
                            a,
                        );
                        let eb = row_env(
                            &notes.iter().find(|(n, _)| n == b).unwrap().1,
                            &backlinks,
                            b,
                        );
                        for (field, desc) in &keys {
                            let va = ea.get(field).cloned().unwrap_or(serde_json::Value::Null);
                            let vb = eb.get(field).cloned().unwrap_or(serde_json::Value::Null);
                            let ord = cmp_sort_value(&va, &vb);
                            // 缺失值已在 cmp_sort_value 里固定在尾部，不再随 desc 翻转
                            let ord = if *desc && !(va.is_null() || vb.is_null()) {
                                ord.reverse()
                            } else {
                                ord
                            };
                            if ord != std::cmp::Ordering::Equal {
                                return ord;
                            }
                        }
                        a.cmp(b) // 全并列按 path 升序
                    });
                }
            }
            assert_eq!(expected, sorted, "{name}：期望行序不符 sort");
        }
    }
}

type RowEnv = BTreeMap<String, serde_json::Value>;

fn row_env(
    fields: &BTreeMap<String, serde_json::Value>,
    backlinks: &BTreeMap<String, Vec<String>>,
    path: &str,
) -> RowEnv {
    let mut env = fields.clone();
    let bl: Vec<serde_json::Value> = backlinks
        .get(path)
        .map(|v: &Vec<String>| {
            let mut v = v.clone();
            v.sort();
            v.into_iter()
                .map(|s: String| serde_json::Value::String(s))
                .collect::<Vec<serde_json::Value>>()
        })
        .unwrap_or_default();
    env.insert("backlinks_count".into(), serde_json::Value::from(bl.len()));
    env.insert("backlinks".into(), serde_json::Value::Array(bl));
    env
}

fn split_conjuncts(where_src: &str) -> Vec<String> {
    // 自洽校验的迷你求值器只支持 and 链；or/not/括号须升级后再入金样
    for kw in [" or ", " not ", "(", ")"] {
        assert!(
            !where_src.contains(kw),
            "金样自洽校验未支持 `{kw}`，请升级 eval_conjunct：{where_src}"
        );
    }
    where_src
        .split(" and ")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_sort(spec: &str) -> Vec<(String, bool)> {
    spec.split(',')
        .map(|part| {
            let p = part.trim();
            let (f, desc) = if let Some(f) = p.strip_suffix(" desc") {
                (f.trim(), true)
            } else if let Some(f) = p.strip_suffix(" asc") {
                (f.trim(), false)
            } else {
                (p, false)
            };
            (f.to_string(), desc)
        })
        .collect()
}

/// 排序仿真用的比较：**缺失值（null）恒在尾部**，不随 asc/desc 翻转（spec v0.31）。
/// 与实现 `eval_query` 的排序口径一致；本迷你求值器是金样体检，语义必须同口径。
fn cmp_sort_value(a: &serde_json::Value, b: &serde_json::Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.is_null(), b.is_null()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => cmp_value(a, b),
    }
}

/// 谓词求值用的比较：数字按数值；字符串按 UTF-8 字节序；其余按 JSON 字符串序；
/// null 最小（用于 `=` / `!=` / `>` / `in` 等谓词语义）。
fn cmp_value(a: &serde_json::Value, b: &serde_json::Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (serde_json::Value::Null, serde_json::Value::Null) => Ordering::Equal,
        (serde_json::Value::Null, _) => Ordering::Less,
        (_, serde_json::Value::Null) => Ordering::Greater,
        (serde_json::Value::Number(x), serde_json::Value::Number(y)) => x
            .as_f64()
            .partial_cmp(&y.as_f64())
            .unwrap_or(Ordering::Equal),
        (x, y) => {
            let sx = scalar_str(x);
            let sy = scalar_str(y);
            sx.cmp(&sy)
        }
    }
}

fn scalar_str(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

/// 单谓词求值：`field op literal` / `field in [...]` / `field contains "x"` / `field is_empty`。
fn eval_conjunct(c: &str, env: &RowEnv) -> bool {
    let c = c.trim();
    if let Some(field) = c.strip_suffix(" is_empty") {
        return is_empty(env.get(field.trim()));
    }
    if let Some(field) = c.strip_suffix(" is_not_empty") {
        return !is_empty(env.get(field.trim()));
    }
    if let Some(rest) = c.split_once(" contains ") {
        let (field, lit) = (rest.0.trim(), rest.1.trim());
        let want = unquote(lit);
        return match env.get(field) {
            Some(serde_json::Value::Array(items)) => items.iter().any(|i| scalar_str(i) == want),
            Some(serde_json::Value::String(s)) => s.contains(&want),
            _ => false,
        };
    }
    if let Some(rest) = c.split_once(" in ") {
        let (field, list) = (rest.0.trim(), rest.1.trim());
        let items = parse_list(list);
        let cur = env.get(field).cloned().unwrap_or(serde_json::Value::Null);
        return items
            .iter()
            .any(|i| cmp_value(&cur, i) == std::cmp::Ordering::Equal);
    }
    for op in [">=", "<=", "!=", "=", ">", "<"] {
        if let Some(rest) = c.split_once(&format!(" {op} ")) {
            let (field, lit) = (rest.0.trim(), rest.1.trim());
            let cur = env.get(field).cloned().unwrap_or(serde_json::Value::Null);
            let want = literal(lit);
            return match op {
                "=" => cmp_value(&cur, &want) == std::cmp::Ordering::Equal,
                "!=" => cmp_value(&cur, &want) != std::cmp::Ordering::Equal,
                ">" => cmp_value(&cur, &want) == std::cmp::Ordering::Greater,
                "<" => cmp_value(&cur, &want) == std::cmp::Ordering::Less,
                ">=" => matches!(
                    cmp_value(&cur, &want),
                    std::cmp::Ordering::Greater | std::cmp::Ordering::Equal
                ),
                _ => matches!(
                    cmp_value(&cur, &want),
                    std::cmp::Ordering::Less | std::cmp::Ordering::Equal
                ),
            };
        }
    }
    panic!("金样含未支持谓词形态：{c}")
}

fn is_empty(v: Option<&serde_json::Value>) -> bool {
    match v {
        None | Some(serde_json::Value::Null) => true,
        Some(serde_json::Value::String(s)) => s.is_empty(),
        Some(serde_json::Value::Array(a)) => a.is_empty(),
        _ => false,
    }
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn literal(s: &str) -> serde_json::Value {
    let t = s.trim();
    match t {
        "true" => serde_json::Value::Bool(true),
        "false" => serde_json::Value::Bool(false),
        "null" => serde_json::Value::Null,
        _ => {
            if let Ok(n) = t.parse::<f64>() {
                serde_json::Value::from(n)
            } else {
                serde_json::Value::String(unquote(t))
            }
        }
    }
}

fn parse_list(s: &str) -> Vec<serde_json::Value> {
    let inner = s
        .trim()
        .strip_prefix('[')
        .and_then(|x| x.strip_suffix(']'))
        .unwrap_or("");
    inner
        .split(',')
        .filter(|x| !x.trim().is_empty())
        .map(|x| literal(x.trim()))
        .collect()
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
