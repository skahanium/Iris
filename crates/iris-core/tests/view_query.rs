//! M2 S2 视图查询 E2：金样最小集执行对拍（fixtures/views + m2-queries.json）。
//!
//! S2 最小集 = `where`（= != > < >= <= + and）、`sort`、`columns`、`limit`、
//! `group`（解析收下）；含 `contains/in/...` 的向量归 S4 执行。此处把每条
//! 向量写成临时视图笔记走 `view_query`，断言行序/行数/分组/错误态。

use std::fs;
use std::path::PathBuf;

use iris_core::session::Session;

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

fn corpus_vault(tag: &str) -> (PathBuf, Session) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views");
    let root = temp_dir(tag);
    for entry in fs::read_dir(&fixtures).unwrap() {
        let entry = entry.unwrap();
        if entry
            .path()
            .extension()
            .is_some_and(|x| x == "md" || x == "yaml")
            || entry.file_name() == "iris.yaml"
        {
            fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
        }
    }
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    (root, session)
}

fn write_view(root: &Path, name: &str, iris: &str) {
    let body = format!("---\ntype: view\nname: {name}\nlayout: table\n---\n```iris\n{iris}```\n");
    fs::write(root.join(name), body).unwrap();
}

/// DSL v0.5 全量（S4）：金样全部向量均可执行对拍。
fn is_minimal(iris: &str) -> bool {
    iris_core::view::parse_query(iris, 1).is_ok()
}

use std::path::Path;

/// 金样执行对拍（S4 全量）：行序/行数/字段值与 `m2-queries.json` 一致。
#[test]
fn query_golden_executes() {
    let golden_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/m2-queries.json");
    let golden: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(golden_path).unwrap()).unwrap();
    let mut ran = 0usize;
    for case in golden["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let iris = case["iris"].as_str().unwrap();
        if !is_minimal(iris) {
            panic!("{name}：金样必须可解析");
        }
        let (root, session) = corpus_vault(&format!("q-{name}"));
        let view = format!("{name}.md");
        write_view(&root, &view, iris);
        // 视图笔记写入后重建索引（含新视图与行集）
        session.rebuild_index().unwrap();
        let result = session.view_query(&view).unwrap();
        assert!(result.errors.is_empty(), "{name}：{:?}", result.errors);

        match case["expect_rows"].as_array() {
            Some(rows) => {
                let expect: Vec<&str> = rows.iter().map(|r| r.as_str().unwrap()).collect();
                let got: Vec<&str> = result.rows.iter().map(|r| r.path.as_str()).collect();
                assert_eq!(got, expect, "{name}：行序/行集不符");
            }
            None => {
                let groups = case["expect_groups"].as_object().unwrap();
                let expect_flat: Vec<&str> = groups
                    .values()
                    .flat_map(|v| v.as_array().unwrap().iter().map(|r| r.as_str().unwrap()))
                    .collect();
                let got: Vec<&str> = result.rows.iter().map(|r| r.path.as_str()).collect();
                assert_eq!(got.len(), expect_flat.len(), "{name}：行数不符（{got:?}）");
                for p in &expect_flat {
                    assert!(got.contains(p), "{name}：缺行 {p}");
                }
                assert_eq!(
                    result.group.as_deref(),
                    Some("status"),
                    "{name}：group 应解析返回"
                );
            }
        }
        // 字段值对拍（spec v0.29 自检补缺：行序/行数/字段值）
        if let Some(expect_fields) = case["expect_fields"].as_object() {
            for (path, want) in expect_fields {
                let row = result
                    .rows
                    .iter()
                    .find(|r| r.path == *path)
                    .unwrap_or_else(|| panic!("{name}：缺行 {path}"));
                for (k, v) in want.as_object().unwrap() {
                    let got = row.fields.get(k).unwrap_or(&serde_json::Value::Null);
                    assert_eq!(got, v, "{name}：{path} 字段 {k} 值不符");
                }
            }
        }
        ran += 1;
        let _ = fs::remove_dir_all(&root);
    }
    // S4 全量：DoD 十条 + 补强向量全部执行对拍
    assert!(ran >= 11, "DSL v0.5 应执行全部金样向量，实际 {ran}");
}

#[test]
fn bad_syntax_views_report_errors_not_rows() {
    let (root, session) = corpus_vault("bad");
    session.rebuild_index().unwrap();
    for (view, needle) in [("坏语法.md", "where"), ("无块.md", "缺少 iris 查询块")] {
        let result = session.view_query(view).unwrap();
        assert!(result.rows.is_empty(), "{view}：解析失败不应有行");
        assert!(
            result.errors.iter().any(|e| e.contains(needle)),
            "{view}：{:?}",
            result.errors
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn views_list_and_virtual_fields() {
    let (root, session) = corpus_vault("list");
    session.rebuild_index().unwrap();
    let list = session.views_list().unwrap();
    let names: Vec<&str> = list.iter().map(|v| v.name.as_str()).collect();
    assert!(names.contains(&"文献库"), "{names:?}");
    assert!(names.contains(&"状态看板"), "{names:?}");
    assert!(!names.contains(&"综述笔记"), "非视图笔记不入清单");
    let board = list
        .iter()
        .find(|v| v.name == "状态看板")
        .expect("看板视图在清单中");
    assert_eq!(board.layout, iris_core::view::Layout::Board);
    assert_eq!(board.path, "状态看板.md");

    // 虚字段：Q10 用 backlinks_count 排序（lit-000 被综述/读书笔记引用 = 2）
    write_view(
        &root,
        "rank.md",
        "where: type = \"source\"\nsort: backlinks_count desc, title asc\n",
    );
    session.rebuild_index().unwrap();
    let result = session.view_query("rank.md").unwrap();
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(
        result
            .rows
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        vec![
            "lit-000.md",
            "lit-003.md",
            "lit-001.md",
            "lit-005.md",
            "lit-002.md",
            "lit-004.md"
        ]
    );
    let first = &result.rows[0];
    assert_eq!(
        first.fields.get("backlinks_count"),
        Some(&serde_json::Value::from(2)),
        "{:?}",
        first.fields
    );
    assert_eq!(
        first.fields.get("path"),
        Some(&serde_json::Value::String("lit-000.md".into()))
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn view_query_rejects_non_view_and_missing_paths() {
    let (root, session) = corpus_vault("notview");
    session.rebuild_index().unwrap();
    for (path, code) in [
        ("综述.md", "NOT_FOUND"),
        ("不存在.md", "NOT_FOUND"),
        ("", "INVALID_PARAMS"),
        ("view.txt", "INVALID_PARAMS"),
    ] {
        let err = session.view_query(path).unwrap_err();
        assert_eq!(err.code(), code, "{path}: {err}");
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn view_query_reports_multiple_iris_blocks_as_error() {
    let (root, session) = corpus_vault("multi");
    fs::write(
        root.join("多块.md"),
        "---\ntype: view\nname: 多块\n---\n```iris\nwhere: type = \"source\"\n```\n```iris\nwhere: type = \"note\"\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();
    let result = session.view_query("多块.md").unwrap();
    assert!(result.rows.is_empty());
    assert!(
        result.errors.iter().any(|e| e.contains("多个 iris")),
        "{:?}",
        result.errors
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn view_query_unknown_layout_warns_but_keeps_rows() {
    // 未知布局回退 table：进 warnings、不清行集（spec v0.29）。
    let (root, session) = corpus_vault("bad-layout");
    write_view(&root, "坏布局.md", "where: type = \"source\"\n");
    // 直接写带未知 layout 的视图笔记
    fs::write(
        root.join("坏布局.md"),
        "---\ntype: view\nname: 坏布局\nlayout: diagram\n---\n```iris\nwhere: type = \"source\"\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();
    let result = session.view_query("坏布局.md").unwrap();
    assert!(
        result.errors.is_empty(),
        "未知布局不应进 errors：{:?}",
        result.errors
    );
    assert!(
        result.warnings.iter().any(|w| w.contains("未知布局")),
        "{:?}",
        result.warnings
    );
    assert_eq!(result.layout, iris_core::view::Layout::Table);
    assert!(!result.rows.is_empty(), "警告不得清空行集");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn incremental_index_updates_view_rows() {
    let (root, session) = corpus_vault("incremental");
    // 视图：rating >= 4 的 source。
    write_view(
        &root,
        "评分.md",
        "where: type = \"source\" and rating >= 4\nsort: title asc\n",
    );
    session.rebuild_index().unwrap();
    let before = session.view_query("评分.md").unwrap();
    assert_eq!(before.rows.len(), 4, "{:?}", before.errors);

    // 新建一篇评分 5 的文献：create_doc 同步索引后立即可见。
    let (new_path, _) = session
        .create_doc(
            "",
            "新文献.md",
            "---\ntype: source\ntitle: 新文献\nrating: 5\n---\n正文。\n",
        )
        .unwrap();
    let after_create = session.view_query("评分.md").unwrap();
    assert!(
        after_create.rows.iter().any(|r| r.path == new_path),
        "{:?}",
        after_create
            .rows
            .iter()
            .map(|r| &r.path)
            .collect::<Vec<_>>()
    );

    // 改低评分：save_doc 同步索引后行消失。
    let doc = session.vault().unwrap().read_doc(&new_path).unwrap();
    session
        .save_doc(
            &new_path,
            "---\ntype: source\ntitle: 新文献\nrating: 2\n---\n正文。\n",
            &doc.hash,
            &iris_core::model::Actor::Editor,
        )
        .unwrap();
    let after_save = session.view_query("评分.md").unwrap();
    assert!(
        !after_save.rows.iter().any(|r| r.path == new_path),
        "{:?}",
        after_save.rows.iter().map(|r| &r.path).collect::<Vec<_>>()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rebuild_twice_identical_and_vault_untouched() {
    fn snapshots(root: &Path) -> Vec<(String, Vec<u8>)> {
        let mut out: Vec<(String, Vec<u8>)> = fs::read_dir(root)
            .unwrap()
            .filter_map(|e| {
                let entry = e.unwrap();
                let path = entry.path();
                if !path.is_file() {
                    return None;
                }
                Some((
                    entry.file_name().to_string_lossy().into_owned(),
                    fs::read(path).unwrap(),
                ))
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
    let (root, session) = corpus_vault("rebuild");
    let before = snapshots(&root);
    session.rebuild_index().unwrap();
    let first = session.view_query("文献库.md").unwrap();
    session.rebuild_index().unwrap();
    let second = session.view_query("文献库.md").unwrap();
    assert_eq!(first.rows.len(), second.rows.len());
    assert_eq!(first.rows.len(), 4, "文献库 rating>=4 应 4 行");
    let after = snapshots(&root);
    assert_eq!(before, after, "重建/查询不得修改 vault");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn view_query_or_not_parens_end_to_end() {
    // or/not/括号端到端（金样自洽校验仅覆盖 and 链，此处补执行对拍）。
    let (root, session) = corpus_vault("or-not");
    fs::write(
        root.join("或非.md"),
        "---\ntype: view\nname: 或非\nlayout: table\n---\n```iris\nwhere: (rating >= 4 or year >= 2019) and not status = \"已读\"\nsort: title asc\ncolumns: [title, rating, year, status]\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();
    let result = session.view_query("或非.md").unwrap();
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    // rating>=4 且非已读：lit-001(4,在读), lit-003(4,在读), lit-005(4.5,待读)
    // year>=2019 且非已读：lit-002(2020,待读), lit-005(2019,待读)
    // 并集按 title asc：图神经网络 / 强化学习基础 / 深度学习综述 / 知识图谱
    let got: Vec<&str> = result.rows.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(
        got,
        vec!["lit-002.md", "lit-003.md", "lit-001.md", "lit-005.md"],
        "{got:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// M2 S6 错误矩阵：失败注入（plan §4.2）。
/// 命令层真实 session 失败路径：无 folder 行创建、非视图、冲突写回、非法路径。
#[test]
fn m2_error_matrix_failure_injection() {
    let (root, session) = corpus_vault("err-matrix");
    // 视图缺 folder
    fs::write(
        root.join("无夹.md"),
        "---\ntype: view\nname: 无夹\nlayout: table\n---\n```iris\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();
    let err = session.view_add_row("无夹.md").unwrap_err();
    assert_eq!(
        err.code(),
        "INVALID_PARAMS",
        "view.addRow 无 folder 必须拒绝"
    );

    // 非视图笔记
    fs::write(root.join("a.md"), "---\ntype: note\n---\nhi\n").unwrap();
    session.rebuild_index().unwrap();
    let err = session.view_add_row("a.md").unwrap_err();
    assert_eq!(err.code(), "NOT_FOUND");

    // property.set 冲突：错误 expectedHash → 冲突失败，文件不变
    fs::write(root.join("b.md"), "---\ntype: note\ntitle: 旧\n---\n正文\n").unwrap();
    session.rebuild_index().unwrap();
    let before = fs::read(root.join("b.md")).unwrap();
    let value = iris_core::properties::PropertyValue::Text("新".into());
    let err = session
        .set_property("b.md", "title", &value, "wrong-hash")
        .map(|_| ())
        .unwrap_err();
    assert_eq!(err.code(), "WRITE_CONFLICT", "错误 hash 必须冲突失败");
    assert_eq!(fs::read(root.join("b.md")).unwrap(), before, "冲突不得写入");

    // 逃逸路径
    let err = session.view_add_row("../逃逸.md").unwrap_err();
    assert!(
        err.code() == "INVALID_PARAMS" || err.code() == "INVALID_PATH",
        "{}",
        err.code()
    );
    let _ = fs::remove_dir_all(&root);
}
