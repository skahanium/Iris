//! M1b S1 属性读取与类型注册表（E2）：索引 schema v4 属性行 + 只读查询。
//!
//! fixture 是不可变输入；测试只读 fixture、在临时目录索引，不写 vault。

use std::fs;
use std::path::PathBuf;

use iris_core::index::Indexer;
use iris_core::session::Session;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s1-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

const REGISTRY: &str = "dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      year: { type: number, label: 年份 }
      status: { type: select, label: 状态, options: [待读, 在读] }
      tags: { type: multi_select }
plugins:
  enabled: []
";

const DOC: &str =
    "---\ntype: source\ntitle: 样例\nyear: 2017\nstatus: 待读\ntags: [a, b]\n---\n正文。\n";

#[test]
fn schema_v4_property_rows_resolved_by_registry() {
    let root = temp_dir("rows");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(root.join("a.md"), DOC).unwrap();
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();

    let props = idx.doc_properties("a.md").unwrap();
    assert!(props.parse_error.is_none(), "{:?}", props.parse_error);
    let got: Vec<(String, String, String)> = props
        .rows
        .iter()
        .map(|r| (r.key.clone(), r.type_.clone(), r.value_json.clone()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("type".into(), "text".into(), "\"source\"".into()),
            ("title".into(), "text".into(), "\"样例\"".into()),
            ("year".into(), "number".into(), "2017".into()),
            ("status".into(), "select".into(), "\"待读\"".into()),
            ("tags".into(), "multi_select".into(), "[\"a\",\"b\"]".into()),
        ]
    );
    // ordinal 为文件序（1 起）
    assert_eq!(
        props.rows.iter().map(|r| r.ordinal).collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn unknown_type_and_unsupported_rows() {
    let root = temp_dir("unknown");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(
        root.join("a.md"),
        "---\ntype: diary\ntitle: &t x\nmine: 1\n---\n正文。\n",
    )
    .unwrap();
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    let props = idx.doc_properties("a.md").unwrap();
    // diary 不在注册表：全部键 unknown；`type` 固定 text；unsupported 保留
    let by_key: std::collections::BTreeMap<&str, &iris_core::index::PropertyRow> =
        props.rows.iter().map(|r| (r.key.as_str(), r)).collect();
    assert_eq!(by_key["type"].type_, "text");
    assert_eq!(by_key["title"].type_, "unknown");
    assert!(by_key["title"].unsupported);
    assert_eq!(by_key["title"].value_json, "null");
    assert_eq!(by_key["mine"].type_, "unknown");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn bad_yaml_props_empty_and_parse_error_keeps_body() {
    let root = temp_dir("badyaml");
    fs::write(root.join("a.md"), "---\nauthors: [a, b\n---\n正文还在。\n").unwrap();
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    let props = idx.doc_properties("a.md").unwrap();
    assert!(props.rows.is_empty(), "{:?}", props.rows);
    assert!(props.parse_error.is_some(), "坏 YAML 应在索引标错");
    // 正文块照常入库（spec §2.5：不阻断正文索引）
    let block = idx.block_get("a.md", 0, 1).unwrap();
    assert!(block.text.contains("正文还在"), "{:?}", block);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rebuild_twice_identical_rows_and_vault_untouched() {
    let root = temp_dir("rebuild");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(root.join("a.md"), DOC).unwrap();
    fs::write(root.join("b.md"), "---\nk: v\n---\n").unwrap();
    let before: Vec<Vec<u8>> = ["a.md", "b.md", "iris.yaml"]
        .iter()
        .map(|f| fs::read(root.join(f)).unwrap())
        .collect();

    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    let first = idx.doc_properties("a.md").unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    let second = idx.doc_properties("a.md").unwrap();
    assert_eq!(first.rows, second.rows, "两次重建属性行应一致");
    assert_eq!(idx.doc_properties("b.md").unwrap().rows.len(), 1);

    let after: Vec<Vec<u8>> = ["a.md", "b.md", "iris.yaml"]
        .iter()
        .map(|f| fs::read(root.join(f)).unwrap())
        .collect();
    assert_eq!(before, after, "重建不得修改 vault 文件");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn nfd_filename_properties_readable() {
    let root = temp_dir("nfd");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    // 文件名以 NFD 落盘（e + U+0301）；内容照常解析
    fs::write(root.join("cafe\u{301}.md"), DOC).unwrap();
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    // 两种写法都能命中（NFC 身份键解析）
    for name in ["cafe\u{301}.md", "caf\u{e9}.md"] {
        let props = idx.doc_properties(name);
        assert!(props.is_ok(), "{name}：{:?}", props.err());
        assert_eq!(props.unwrap().rows.len(), 5);
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn session_properties_get_snapshot_and_errors() {
    let root = temp_dir("session");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(
        root.join("a.md"),
        "---\ntype: source\ntitle: 样例\nyear: not-a-number\n---\n正文。\n",
    )
    .unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();

    let snap = session.properties_get("a.md").unwrap();
    assert_eq!(snap.doc, "a.md");
    assert_eq!(snap.type_, Some("source".into()));
    assert_eq!(snap.properties.len(), 3);
    // 读取时按当前注册表校验：year 值与声明类型不符
    assert!(
        snap.warnings
            .iter()
            .any(|w| w.contains("year") && w.contains("值与声明类型不符")),
        "{:?}",
        snap.warnings
    );
    // IPC JSON 字段名 `type`
    let v = serde_json::to_value(&snap).unwrap();
    assert_eq!(v["type"], "source");
    assert_eq!(v["properties"][0]["type"], "text"); // `type` 键固定 text
    assert_eq!(v["properties"][2]["type"], "number"); // year

    assert_eq!(
        session.properties_get("nope.md").unwrap_err().code(),
        "DOC_NOT_FOUND"
    );

    // types_get：正常快照
    let types = session.types_get().unwrap();
    assert_eq!(types.dialect, Some(1));
    assert!(types.types.contains_key("source"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn types_get_missing_and_malformed_registry() {
    // 缺失 iris.yaml：空注册表，不是错误
    let root = temp_dir("noreg");
    fs::write(root.join("a.md"), "---\nk: v\n---\n").unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let types = session.types_get().unwrap();
    assert!(types.types.is_empty());
    assert_eq!(types.dialect, None);
    let _ = fs::remove_dir_all(&root);

    // malformed：INVALID_REGISTRY，vault 照常打开
    let root = temp_dir("badreg");
    fs::write(
        root.join("iris.yaml"),
        "types:\n  s:\n    properties:\n      t: [未闭合\n",
    )
    .unwrap();
    fs::write(root.join("a.md"), "---\nk: v\n---\n").unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    assert_eq!(session.types_get().unwrap_err().code(), "INVALID_REGISTRY");
    // 属性读取仍可用（注册表降级为空 → 全部 unknown）
    let snap = session.properties_get("a.md").unwrap();
    assert_eq!(snap.properties[0].type_, "unknown");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn properties_get_loudly_when_index_unavailable() {
    let root = temp_dir("noidx");
    fs::write(root.join("a.md"), "---\nk: v\n---\n").unwrap();
    // `.iris` 是普通文件：索引无法建立，vault 仍以降级态打开
    fs::write(root.join(".iris"), b"not a directory").unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    assert_eq!(
        session.properties_get("a.md").unwrap_err().code(),
        "INDEX_UNAVAILABLE"
    );
    // types_get 不依赖索引
    assert!(session.types_get().is_ok());
    let _ = fs::remove_dir_all(&root);
}

/// 2k 笔记 vault 的单文档属性读取观测值（spec §4.2 目标线 16ms，不判缺陷）。
/// 只记录观测值；宽松上界防退化。索引体积按 ×3 预算断言（正文 512B/篇，
/// 与真实文档同量级；20k/500MB 规模门禁另在夜间 scale 测试）。
#[test]
fn perf_2k_single_doc_property_read() {
    let root = temp_dir("perf2k");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    let body = "正".repeat(512);
    for i in 0..2_000 {
        fs::write(
            root.join(format!("doc{i:04}.md")),
            format!(
                "---\ntype: source\ntitle: 文献 {i}\nyear: 20{:02}\nstatus: 待读\ntags: [t{i}]\n---\n{body} {i}。\n",
                i % 100
            ),
        )
        .unwrap();
    }
    let mut idx = Indexer::open(&root).unwrap();
    let started = std::time::Instant::now();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    eprintln!("s1-perf 2k rebuild: {:?}", started.elapsed());

    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    // 单文档属性读取 × 50 取 P50/P95 观测。
    let mut times = Vec::with_capacity(50);
    let mut count = 0u32;
    for i in 0..50 {
        let started = std::time::Instant::now();
        let snap = session.properties_get(&format!("doc{i:04}.md")).unwrap();
        times.push(started.elapsed());
        count += snap.properties.len() as u32;
    }
    times.sort();
    let p50 = times[(times.len() - 1) * 50 / 100];
    let p95 = times[(times.len() - 1) * 95 / 100];
    eprintln!(
        "s1-perf 单文档属性读取（2k vault）：p50={p50:?} p95={p95:?}（{} 属性行）",
        count / 50
    );
    // 目标线 16ms 不判缺陷；宽松上界 250ms 仅防退化
    assert!(p95 < std::time::Duration::from_millis(250), "{p95:?}");

    // 索引体积记录（含 properties 表）
    let db = root.join(".iris/index.sqlite3");
    let size = fs::metadata(&db).map(|m| m.len()).unwrap_or(0);
    let text: u64 = fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
        .filter_map(|e| fs::metadata(e.path()).ok())
        .map(|m| m.len())
        .sum();
    eprintln!(
        "s1-perf 索引体积：{size} 字节 / 文本 {text} 字节（×{:.2}）",
        size as f64 / text.max(1) as f64
    );
    assert!(size < text * 3, "索引体积超 文本 ×3：{size} vs {text}");
    let _ = fs::remove_dir_all(&root);
}

/// 注册表变更后读取按新注册表重校验（既有属性行不迁移，s1 §4.2）。
#[test]
fn registry_change_revalidates_on_read() {
    let root = temp_dir("reload");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(root.join("a.md"), DOC).unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let before = session.properties_get("a.md").unwrap();
    let title_before = before
        .properties
        .iter()
        .find(|p| p.key == "title")
        .map(|p| p.type_.clone())
        .unwrap();
    assert_eq!(title_before, "text");

    // 注册表把 title 改为 number 并加新键 year 之外的 rating
    fs::write(
        root.join("iris.yaml"),
        "dialect: 1\ntypes:\n  source:\n    properties:\n      title: number\n      year: number\n      status: { type: select, options: [待读] }\n      tags: multi_select\n",
    )
    .unwrap();
    let after = session.properties_get("a.md").unwrap();
    let title_after = after.properties.iter().find(|p| p.key == "title").unwrap();
    // 读取时按新注册表解析：title → number，旧值（字符串）触发不符警告
    assert_eq!(title_after.type_, "number");
    assert!(
        after
            .warnings
            .iter()
            .any(|w| w.contains("title") && w.contains("值与声明类型不符")),
        "{:?}",
        after.warnings
    );
    let _ = fs::remove_dir_all(&root);
}

/// 增量 index_file 与全量重建的属性行一致（s1 §4.3/验收）。
#[test]
fn incremental_index_matches_rebuild() {
    let root = temp_dir("incr");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(root.join("a.md"), DOC).unwrap();
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();

    // 单文件修改后增量入库
    fs::write(
        root.join("a.md"),
        "---\ntype: source\ntitle: 改过\nyear: 2020\nstatus: 在读\ntags: []\n---\n正文。\n",
    )
    .unwrap();
    idx.index_file(root.to_str().unwrap(), "a.md").unwrap();
    let incremental = idx.doc_properties("a.md").unwrap();

    // 全量重建对照
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    let rebuilt = idx.doc_properties("a.md").unwrap();
    assert_eq!(incremental.rows, rebuilt.rows, "增量与重建属性行应一致");
    assert_eq!(rebuilt.rows.len(), 5);
    assert_eq!(rebuilt.rows[1].value_json, "\"改过\"", "增量应更新到新值");
    let _ = fs::remove_dir_all(&root);
}
