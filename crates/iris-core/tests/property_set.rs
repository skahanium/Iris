//! M1b S2 `property.set` E2：单键写回、字节保留、冲突/非法值/失败注入。
//!
//! 临时 vault 内驱动 Session；断言磁盘字节与 hash，不写 fixture。

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use iris_core::commands;
use iris_core::session::Session;
use serde_json::json;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s2-{tag}-{}-{}",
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
      year: { type: number }
      published: { type: date }
      read: { type: checkbox }
      status: { type: select, options: [待读, 在读, 已读] }
      tags: { type: multi_select }
      advisor: { type: note_ref }
      authors: { type: note_refs }
      rating: { type: number }
plugins:
  enabled: []
";

/// 建 vault：注册表 + 文档；返回 (root, hash)。
fn open_with(tag: &str, doc: &str) -> (PathBuf, Session, String) {
    let root = temp_dir(tag);
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(root.join("a.md"), doc).unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let hash = session.vault().unwrap().read_doc("a.md").unwrap().hash;
    (root, session, hash)
}

fn set(
    session: &Session,
    key: &str,
    value: serde_json::Value,
    hash: &str,
) -> Result<(String, serde_json::Value), String> {
    let v = iris_core::properties::property_value_from_json(&value).unwrap();
    session
        .set_property("a.md", key, &v, hash)
        .map(|r| (r.hash, r.value.json()))
        .map_err(|e| e.code().to_string())
}

#[test]
fn eight_types_write_read_roundtrip() {
    let (root, session, hash) = open_with("round", "---\ntype: source\ntitle: 原\n---\n正文。\n");
    let mut hash = hash;
    let cases: Vec<(&str, serde_json::Value)> = vec![
        ("title", json!("新标题")),
        ("year", json!(2017)),
        ("published", json!("2017-05-01")),
        ("read", json!(true)),
        ("status", json!("在读")),
        ("tags", json!(["注意力", "架构"])),
        ("advisor", json!("mentor.md")),
        ("authors", json!(["a.md", "b.md"])),
        ("rating", json!(4.5)),
    ];
    for (key, value) in &cases {
        let (h, _echo) = set(&session, key, value.clone(), &hash).unwrap();
        hash = h;
    }
    let snap = session.properties_get("a.md").unwrap();
    for (key, value) in &cases {
        let p = snap.properties.iter().find(|p| &p.key == key).unwrap();
        assert_eq!(&p.value.json(), value, "{key} 写后读回不符");
    }
    // 全部写成功且索引同步
    let text = fs::read_to_string(root.join("a.md")).unwrap();
    for key in [
        "year",
        "published",
        "read",
        "status",
        "tags",
        "advisor",
        "authors",
    ] {
        assert!(text.contains(key), "{key} 应在文件中");
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn comments_order_and_unknown_keys_preserved() {
    let src = "---\n# 文献元数据\ntype: source        # 笔记类型\ntitle: 注意力\nmy_plugin_note: 保留我\nrating: 5\n---\n正文。\n";
    let (root, session, hash) = open_with("keep", src);
    let (h, _) = set(&session, "rating", json!(4), &hash).unwrap();
    let after = fs::read_to_string(root.join("a.md")).unwrap();
    assert_eq!(
        after,
        "---\n# 文献元数据\ntype: source        # 笔记类型\ntitle: 注意力\nmy_plugin_note: 保留我\nrating: 4\n---\n正文。\n"
    );
    assert_ne!(h, hash);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn null_deletes_key_and_empty_values_keep() {
    let src = "---\ntype: source\ntitle: x\nempty_str: \"\"\ntags: []\n---\n";
    let (root, session, hash) = open_with("nulls", src);
    // null 删除（已声明键）
    let (h, echo) = set(&session, "title", json!(null), &hash).unwrap();
    assert_eq!(echo, serde_json::Value::Null);
    let after = fs::read_to_string(root.join("a.md")).unwrap();
    assert!(!after.contains("title"), "{after}");
    // 删除未声明的现有键也可用（delete-key 契约）
    let (h, _) = set(&session, "empty_str", json!(null), &h).unwrap();
    assert!(
        !fs::read_to_string(root.join("a.md"))
            .unwrap()
            .contains("empty_str")
    );
    // 空串/空列表保留为键（已声明属性）
    let (h2, _) = set(&session, "title", json!(""), &h).unwrap();
    let (h3, _) = set(&session, "tags", json!([]), &h2).unwrap();
    let after = fs::read_to_string(root.join("a.md")).unwrap();
    assert!(after.contains("title"), "{after}");
    assert!(after.contains("tags"), "{after}");
    // 缺失键 + null = no-op（hash 不变）
    let (h4, _) = set(&session, "zzz", json!(null), &h3).unwrap();
    assert_eq!(h4, h3);
    // 非 null 写入未声明键 → INVALID_PROPERTY
    assert_eq!(
        set(&session, "mine", json!("x"), &h4).unwrap_err(),
        "INVALID_PROPERTY"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rejects_unsupported_bad_frontmatter_newline_and_types() {
    // unsupported 目标键
    let (root, session, hash) = open_with("unsup", "---\ntitle: &t x\n---\n");
    assert_eq!(
        set(&session, "title", json!("y"), &hash).unwrap_err(),
        "INVALID_FRONTMATTER"
    );
    let _ = fs::remove_dir_all(&root);
    // 坏 frontmatter
    let (root, session, hash) = open_with("bad", "---\nk: [a\n---\n");
    assert_eq!(
        set(&session, "k", json!("y"), &hash).unwrap_err(),
        "INVALID_FRONTMATTER"
    );
    let _ = fs::remove_dir_all(&root);
    // 未闭合
    let (root, session, hash) = open_with("unclosed", "---\nk: v\n");
    assert_eq!(
        set(&session, "k", json!("y"), &hash).unwrap_err(),
        "INVALID_FRONTMATTER"
    );
    let _ = fs::remove_dir_all(&root);
    // text 换行 / 未声明属性 / 非法值
    let (root, session, hash) = open_with("badvals", "---\ntype: source\ntitle: x\n---\n");
    assert_eq!(
        set(&session, "title", json!("a\nb"), &hash).unwrap_err(),
        "INVALID_PROPERTY"
    );
    assert_eq!(
        set(&session, "mine", json!("x"), &hash).unwrap_err(),
        "INVALID_PROPERTY"
    );
    assert_eq!(
        set(&session, "year", json!("abc"), &hash).unwrap_err(),
        "INVALID_PROPERTY"
    );
    assert_eq!(
        set(&session, "status", json!("已发布"), &hash).unwrap_err(),
        "INVALID_PROPERTY"
    );
    assert_eq!(
        set(&session, "advisor", json!("../evil.md"), &hash).unwrap_err(),
        "INVALID_PROPERTY"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dots_close_insert_and_create_block() {
    // `...` 闭合插入
    let (root, session, hash) = open_with("dots", "---\ntype: source\n...\n正文。\n");
    let (_h, _) = set(&session, "title", json!("x"), &hash).unwrap();
    let after = fs::read_to_string(root.join("a.md")).unwrap();
    assert_eq!(after, "---\ntype: source\ntitle: x\n...\n正文。\n");
    let _ = fs::remove_dir_all(&root);
    // 无 frontmatter 建块（类型引导入口）
    let (root, session, hash) = open_with("nofm", "正文。\n");
    let (_h, _) = set(&session, "type", json!("source"), &hash).unwrap();
    let after = fs::read_to_string(root.join("a.md")).unwrap();
    assert_eq!(after, "---\ntype: source\n---\n正文。\n");
    // type 引导后可继续写声明属性
    let hash = session.vault().unwrap().read_doc("a.md").unwrap().hash;
    let (h, _) = set(&session, "title", json!("y"), &hash).unwrap();
    assert!(
        fs::read_to_string(root.join("a.md"))
            .unwrap()
            .contains("title: y")
    );
    // 非注册表 type 名拒绝
    assert_eq!(
        set(&session, "type", json!("diary"), &h).unwrap_err(),
        "INVALID_PROPERTY"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn crlf_preserved_on_disk() {
    let root = temp_dir("crlf");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(
        root.join("a.md"),
        "---\r\ntype: source\r\nrating: 5\r\n---\r\n正文。\r\n",
    )
    .unwrap();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let hash = session.vault().unwrap().read_doc("a.md").unwrap().hash;
    let (h, _) = set(&session, "rating", json!(3), &hash).unwrap();
    let raw = fs::read(root.join("a.md")).unwrap();
    assert!(raw.windows(2).any(|w| w == b"\r\n"), "写回必须保留 CRLF");
    let text = String::from_utf8(raw).unwrap();
    assert_eq!(
        text,
        "---\r\ntype: source\r\nrating: 3\r\n---\r\n正文。\r\n"
    );
    assert_ne!(h, hash);
    // v0.12.10 / A68：CRLF 写回后索引 size/hash 必须与磁盘一致，verify 不应触发重索引。
    let verified = session.verify_index().unwrap();
    assert_eq!(
        verified.verified_docs, 1,
        "CRLF 保存后索引 size 应与磁盘一致"
    );
    assert!(!verified.verify_partial);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn write_conflict_on_external_change_and_stale_save() {
    let (root, session, hash) = open_with("conflict", "---\ntype: source\ntitle: x\n---\n正文。\n");
    // 外部修改 → 旧 hash 冲突
    fs::write(
        root.join("a.md"),
        "---\ntype: source\ntitle: 外部\n---\n正文。\n",
    )
    .unwrap();
    assert_eq!(
        set(&session, "title", json!("y"), &hash).unwrap_err(),
        "WRITE_CONFLICT"
    );
    // 自动保存回滚回归：属性写入后，旧缓冲 + 旧 hash 的保存不得静默覆盖
    let (root2, session2, hash2) =
        open_with("stale", "---\ntype: source\ntitle: 旧\n---\n正文。\n");
    let stale_text = session2.vault().unwrap().read_doc("a.md").unwrap().text;
    let (h2, _) = set(&session2, "title", json!("新"), &hash2).unwrap();
    // 用旧 hash 写回旧文本（模拟未重挂缓冲的自动保存）→ 冲突而非回滚
    let save = session2.save_doc(
        "a.md",
        &stale_text,
        &hash2,
        &iris_core::model::Actor::Editor,
    );
    assert_eq!(save.unwrap_err().code(), "WRITE_CONFLICT");
    // 磁盘保持属性写入结果
    assert!(
        fs::read_to_string(root2.join("a.md"))
            .unwrap()
            .contains("title: 新")
    );
    assert_ne!(h2, hash2);
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&root2);
}

// 只读目录拒绝写入：Windows 的目录只读属性不阻止写入，语义不成立，故只在 Unix 上跑。
#[cfg(unix)]
#[test]
fn readonly_dir_fails_and_keeps_original() {
    let (root, session, hash) = open_with("ro", "---\ntype: source\ntitle: x\n---\n");
    let before = fs::read(root.join("a.md")).unwrap();
    let mut perms = fs::metadata(&root).unwrap().permissions();
    perms.set_mode(0o555);
    fs::set_permissions(&root, perms).unwrap();
    let err = set(&session, "title", json!("y"), &hash).unwrap_err();
    let mut perms = fs::metadata(&root).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&root, perms).unwrap();
    assert!(err == "PERMISSION_DENIED" || err == "IO", "{err}");
    assert_eq!(
        fs::read(root.join("a.md")).unwrap(),
        before,
        "失败不得改文件"
    );
    // 写失败不留临时半文件（s2 §4.4）
    let mut names: Vec<String> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![".iris", "a.md", "iris.yaml"],
        "不得残留临时文件"
    );
    let _ = fs::remove_dir_all(&root);
}

// mode 位保留：Windows 无 Unix mode 语义（spec §2.9 只承诺权限位语义），故只在 Unix 上跑。
#[cfg(unix)]
#[test]
fn mode_preserved_and_mtime_advances() {
    let root = temp_dir("mode");
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(root.join("a.md"), "---\ntype: source\ntitle: x\n---\n").unwrap();
    let mut perms = fs::metadata(root.join("a.md")).unwrap().permissions();
    perms.set_mode(0o600);
    fs::set_permissions(root.join("a.md"), perms).unwrap();
    let mtime_before = fs::metadata(root.join("a.md")).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let hash = session.vault().unwrap().read_doc("a.md").unwrap().hash;
    let (_h, _) = set(&session, "title", json!("y"), &hash).unwrap();
    let meta = fs::metadata(root.join("a.md")).unwrap();
    assert_eq!(meta.permissions().mode() & 0o777, 0o600, "mode 应保留");
    assert!(meta.modified().unwrap() > mtime_before, "mtime 应前进");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn command_layer_property_set_contract() {
    let (root, mut session, hash) = open_with("cmd", "---\ntype: source\ntitle: x\n---\n");
    // 注册表含内部命令
    let desc = commands::registry()
        .iter()
        .find(|d| d.id == "property.set")
        .unwrap();
    assert_eq!(
        desc.visibility,
        iris_core::model::CommandVisibility::Internal
    );
    // 返回形状 {hash, key, value}
    let out = commands::execute(
        &mut session,
        "property.set",
        json!({"doc": "a.md", "key": "title", "value": "y", "expectedHash": hash}),
        &json!({"hasDoc": true, "isDirty": true}),
    )
    .unwrap();
    assert_eq!(out["key"], "title");
    assert_eq!(out["value"], "y");
    assert!(out["hash"].is_string());
    // 参数类型严格：value 为对象 → INVALID_PARAMS
    let err = commands::execute(
        &mut session,
        "property.set",
        json!({"doc": "a.md", "key": "title", "value": {"a": 1}, "expectedHash": out["hash"]}),
        &json!({"hasDoc": true, "isDirty": true}),
    )
    .unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS");
    // 缺 expectedHash → INVALID_PARAMS
    let err = commands::execute(
        &mut session,
        "property.set",
        json!({"doc": "a.md", "key": "title", "value": "z"}),
        &json!({"hasDoc": true, "isDirty": true}),
    )
    .unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn golden_write_cases_from_corpus() {
    // S0 语料 write_cases 全部可执行（S2 黄金向量）
    let corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frontmatter/expected.json");
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(corpus).unwrap()).unwrap();
    let mut ran = 0;
    for case in v["cases"].as_array().unwrap() {
        let Some(writes) = case["write_cases"].as_array() else {
            continue;
        };
        for w in writes {
            let key = w["key"].as_str().unwrap();
            let value = &w["value"];
            let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/frontmatter")
                .join(case["file"].as_str().unwrap());
            let content = fs::read_to_string(&fixture).unwrap();
            let (root, session, hash) =
                open_with(&format!("g-{}", case["file"].as_str().unwrap()), &content);
            let outcome = set(&session, key, value.clone(), &hash);
            match w["expect"].as_str().unwrap() {
                "delete-key" => {
                    outcome.unwrap();
                    assert!(!fs::read_to_string(root.join("a.md")).unwrap().contains(key));
                }
                expect => {
                    outcome.unwrap();
                    let after = fs::read_to_string(root.join("a.md")).unwrap();
                    if expect.starts_with("value-span-only") {
                        assert!(after.contains(key), "{after}");
                    }
                    if expect == "insert-before-close" {
                        assert!(after.contains(&format!("{key}:")), "{after}");
                    }
                    ran += 1;
                }
            }
            let _ = fs::remove_dir_all(&root);
        }
    }
    assert!(ran > 0, "golden write_cases 应有可执行向量");
}
