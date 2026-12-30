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
    write_view_with_layout(root, name, iris, "table");
}

/// 写视图笔记；`layout` 由金样 `case["layout"]` 决定（v0.4.1）。
/// 此前硬编码 `table`，使唯一看板金样 `q6-status-board` 走 `columns=None` 分支侥幸通过，
/// 掩盖了「group 字段未进投影」这一 P0（spec v0.31 / ADR-0015）。
fn write_view_with_layout(root: &Path, name: &str, iris: &str, layout: &str) {
    let body =
        format!("---\ntype: view\nname: {name}\nlayout: {layout}\n---\n```iris\n{iris}```\n");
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
        let layout = case["layout"].as_str().unwrap_or("table");
        write_view_with_layout(&root, &view, iris, layout);
        // 视图笔记写入后重建索引（含新视图与行集）
        session.rebuild_index().unwrap();
        let result = session.view_query(&view).unwrap();
        assert!(result.errors.is_empty(), "{name}：{:?}", result.errors);
        println!(
            "GOLDEN {name} ok layout={layout} rows={}",
            result.rows.len()
        );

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

/// v0.4.1 P0-1：看板 `group` 字段必须进行字段投影（spec v0.31 / ADR-0015）。
/// 用仓库自带 fixture `状态看板.md`（`group: status` + `columns: [title, rating]`）——
/// 这正是 v0.4.0 塌成单列「未分组」的形状。
#[test]
fn board_group_field_is_projected() {
    let (root, session) = corpus_vault("board-group");
    session.rebuild_index().unwrap();
    let result = session.view_query("状态看板.md").unwrap();
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(result.layout, iris_core::view::Layout::Board);
    assert_eq!(result.group.as_deref(), Some("status"));
    assert!(!result.rows.is_empty(), "看板应有行");
    for row in &result.rows {
        let status = row.fields.get("status");
        assert!(
            status.is_some_and(|v| !v.is_null()),
            "{} 缺 group 字段 status（fields={:?}）",
            row.path,
            row.fields.keys().collect::<Vec<_>>()
        );
    }
    // 分组值必须真的来自 status，而不是全部落进「未分组」。
    let statuses: std::collections::BTreeSet<String> = result
        .rows
        .iter()
        .filter_map(|r| {
            r.fields
                .get("status")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .collect();
    assert!(statuses.len() >= 2, "看板应至少分出两组，实际 {statuses:?}");
    let _ = fs::remove_dir_all(&root);
}

/// v0.4.1 P0-2：`view.addRow` 按 `row_type`/where 推导行类型，新行可见且可编辑。
#[test]
fn add_row_derives_row_type_and_stays_editable() {
    let (root, session) = corpus_vault("add-row");
    fs::create_dir_all(root.join("library")).unwrap();
    session.rebuild_index().unwrap();

    // 状态看板：where 只有 type 等值 → 新行 type=source，应可见。
    let (rel, _write, visible) = session.view_add_row("状态看板.md").unwrap();
    assert!(rel.starts_with("library/"), "{rel}");
    assert!(visible, "type 等值视图的新行应可见");
    let text = fs::read_to_string(root.join(&rel)).unwrap();
    assert!(
        text.contains("type: source"),
        "新行应写入推导出的行类型：{text}"
    );

    // 可编辑：source.status 是注册表声明的 select。
    let doc = session.vault().unwrap().read_doc(&rel).unwrap();
    let value = iris_core::properties::PropertyValue::Text("在读".into());
    session
        .set_property(&rel, "status", &value, &doc.hash)
        .expect("新行必须可编辑（类型已注册）");

    // 文献库：where 含 rating >= 4 → 新行不满足范围条件，visible 必须为 false。
    let (rel2, _w2, visible2) = session.view_add_row("文献库.md").unwrap();
    assert!(!visible2, "范围条件无法自动满足时 visible 必须为 false");
    assert!(root.join(&rel2).exists());
    let _ = fs::remove_dir_all(&root);
}

/// v0.4.1 P0-2：无法确定行类型时显式失败，不得创建不可编辑的行。
#[test]
fn add_row_rejects_unresolvable_or_unregistered_row_type() {
    let (root, session) = corpus_vault("add-row-bad");
    fs::create_dir_all(root.join("library")).unwrap();
    // 无 row_type、where 也无 type 等值 → INVALID_PARAMS
    fs::write(
        root.join("无类型.md"),
        "---\ntype: view\nname: 无类型\nlayout: table\nfolder: library/\n---\n```iris\nwhere: rating >= 4\n```\n",
    )
    .unwrap();
    // row_type 未在注册表声明 → INVALID_PARAMS
    fs::write(
        root.join("未注册.md"),
        "---\ntype: view\nname: 未注册\nlayout: table\nfolder: library/\nrow_type: 未注册类型\n---\n```iris\nwhere: rating >= 4\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();

    let err = session.view_add_row("无类型.md").unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS", "{err}");
    let err = session.view_add_row("未注册.md").unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS", "{err}");
    // 不得留下半成品文件
    let leftovers: Vec<_> = fs::read_dir(root.join("library"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("未命名-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "失败路径不得创建行文件：{leftovers:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// v0.4.1：frontmatter 损坏但正文含 `iris` 块的疑似视图返回结构化 `errors`，而非 `NOT_FOUND`。
#[test]
fn suspected_view_with_broken_frontmatter_returns_errors() {
    let (root, session) = corpus_vault("suspect-view");
    // 重复键 → parse_entries 报错
    fs::write(
        root.join("坏视图.md"),
        "---\ntype: view\ntype: view\n---\n```iris\nwhere: type = \"source\"\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();

    let result = session
        .view_query("坏视图.md")
        .expect("疑似视图不得返回 NOT_FOUND");
    assert!(!result.errors.is_empty(), "应带结构化 errors");
    assert!(result.rows.is_empty(), "errors 非空时行集必须为空");
    assert!(!result.truncated, "errors 非空时 truncated 必须为 false");

    // 普通非视图笔记仍返回 NOT_FOUND。
    let err = session.view_query("综述.md").unwrap_err();
    assert_eq!(err.code(), "NOT_FOUND");
    let _ = fs::remove_dir_all(&root);
}

/// v0.12.15 / B6b：`view_note_model` 与 `view_query` 的准入语义同源——疑似视图放行并带
/// 同一句 `errors`，普通非视图笔记仍 `NOT_FOUND`（两个只读投影不允许分叉）。
#[test]
fn note_model_suspected_view_matches_view_query() {
    let (root, session) = corpus_vault("suspect-note-model");
    fs::write(
        root.join("坏视图.md"),
        "---\ntype: view\ntype: view\n---\n```iris\nwhere: type = \"source\"\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();

    let query = session.view_query("坏视图.md").expect("view_query 放行");
    let model = session
        .view_note_model("坏视图.md")
        .expect("view_note_model 不得返回 NOT_FOUND");
    assert!(!model.errors.is_empty(), "应带结构化 errors");
    assert_eq!(model.errors, query.errors, "两个投影的 errors 必须一致");
    assert!(model.iris.is_some(), "正文 iris 块照常给出源码");

    let err = session.view_note_model("综述.md").unwrap_err();
    assert_eq!(err.code(), "NOT_FOUND");
    let _ = fs::remove_dir_all(&root);
}

/// v0.4.1：`view_query` 返回 `folder` / `row_type`（界面据此禁用「新建行」）。
#[test]
fn view_query_returns_folder_and_row_type() {
    let (root, session) = corpus_vault("folder-rowtype");
    fs::write(
        root.join("带行类型.md"),
        "---\ntype: view\nname: 带行类型\nlayout: table\nfolder: library/\nrow_type: source\n---\n```iris\ncolumns: [title]\n```\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();

    let r = session.view_query("带行类型.md").unwrap();
    assert_eq!(r.folder.as_deref(), Some("library/"));
    assert_eq!(r.row_type.as_deref(), Some("source"));

    // 未声明 row_type 时返回 where 推导出的实际行类型（界面据此判断「新建行」可用）。
    let r2 = session.view_query("状态看板.md").unwrap();
    assert_eq!(r2.folder.as_deref(), Some("library/"));
    assert_eq!(
        r2.row_type.as_deref(),
        Some("source"),
        "应返回 where 的 type = 唯一候选"
    );
    // 既无 row_type 也无 type 等值 → null，界面必须禁用「新建行」。
    write_view(
        &root,
        "无行类型.md",
        "where: rating >= 4\ncolumns: [title]\n",
    );
    session.rebuild_index().unwrap();
    let r3 = session.view_query("无行类型.md").unwrap();
    assert_eq!(r3.row_type, None, "无法推导行类型时必须为 None");
    let _ = fs::remove_dir_all(&root);
}

/// v0.4.1：`columns` 重复项去重（`columns: [a, a, b]` 曾渲染两个同名列）。
#[test]
fn duplicate_columns_are_deduped() {
    let (root, session) = corpus_vault("dup-cols");
    write_view(
        &root,
        "重复列.md",
        "where: type = \"source\"\ncolumns: [title, title, rating]\n",
    );
    session.rebuild_index().unwrap();
    let r = session.view_query("重复列.md").unwrap();
    assert_eq!(r.columns, vec!["title".to_string(), "rating".to_string()]);
    let _ = fs::remove_dir_all(&root);
}

/// v0.15.2 步骤 03（debt C51）：`view_query` 返回因解析失败而未入集的笔记数。
///
/// 口径：`documents.parse_status = 'error'`，与 `parse_errors`（状态栏「解析错误」列表）
/// 同谓词、同源——计数与清单不允许分叉（v0.9.0 S9 的死控件教训）。
#[test]
fn view_query_reports_excluded_parse_errors() {
    let (root, session) = corpus_vault("excluded");

    // 基线：语料里没有解析失败的笔记 → 计数为 0（界面此时不得显示提示条）。
    let baseline = session.view_query("文献库.md").unwrap();
    assert_eq!(baseline.excluded_parse_errors, 0, "基线应为 0");

    // 两篇 frontmatter 解析失败（`title` 含 `: ` 未加引号 → YAML 坏）。
    fs::write(
        root.join("坏一.md"),
        "---\ntype: source\ntitle: BERT: Pre-training\nrating: 5\n---\n正文。\n",
    )
    .unwrap();
    fs::write(
        root.join("坏二.md"),
        "---\ntype: source\ntitle: LoRA: Low-Rank\nrating: 5\n---\n正文。\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();

    let r = session.view_query("文献库.md").unwrap();
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert_eq!(r.excluded_parse_errors, 2, "两篇解析失败必须被计数");
    assert!(
        r.rows
            .iter()
            .all(|row| row.path != "坏一.md" && row.path != "坏二.md"),
        "解析失败的笔记不得入集（spec §2.6）"
    );
    // 计数与清单同源：状态栏列表长度即此数。
    assert_eq!(session.parse_errors().unwrap().len(), 2);

    // 修好一篇 → 计数减一。
    fs::write(
        root.join("坏一.md"),
        "---\ntype: source\ntitle: \"BERT: Pre-training\"\nrating: 5\n---\n正文。\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();
    let r2 = session.view_query("文献库.md").unwrap();
    assert_eq!(r2.excluded_parse_errors, 1, "修好一篇后应为 1");
    assert_eq!(session.parse_errors().unwrap().len(), 1);

    // 全部修好 → 回到 0，且修好的那篇重新入集。
    fs::write(
        root.join("坏二.md"),
        "---\ntype: source\ntitle: \"LoRA: Low-Rank\"\nrating: 5\n---\n正文。\n",
    )
    .unwrap();
    session.rebuild_index().unwrap();
    let r3 = session.view_query("文献库.md").unwrap();
    assert_eq!(r3.excluded_parse_errors, 0);
    assert!(
        r3.rows.iter().any(|row| row.path == "坏二.md"),
        "修好后必须重新入集"
    );
    let _ = fs::remove_dir_all(&root);
}
