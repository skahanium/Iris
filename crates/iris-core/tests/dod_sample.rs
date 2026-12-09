//! M2 S6 DoD 真实库抽样：dogfood/m1b（120 条 curated 文献）上复现 10 个代表性查询。
//!
//! 与 `tests/corpus/m2-queries.json` 的金样同语义，字段适配 literature 注册表
//! （type=literature 代替 source；其余字段同名）。由
//! `scripts/accept-m2-dod.sh` 显式运行（`#[ignore]`，环境变量 `IRIS_DOD_VAULT` 可换库）。
//!
//! 每条查询输出 PASS 行数与样本路径；S6 记录进 docs/m2/evidence/v0.4.0/。

use std::fs;
use std::path::{Path, PathBuf};

use iris_core::session::Session;

fn dod_vault() -> PathBuf {
    std::env::var("IRIS_DOD_VAULT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dogfood/m1b"))
}

fn temp_view(root: &Path, name: &str, iris: &str) -> String {
    let path = root.join(name);
    let body = format!(
        "---\ntype: view\nname: dod\nlayout: table\nfolder: 文献/\n---\n```iris\n{iris}```\n"
    );
    fs::write(&path, body).unwrap();
    name.to_string()
}

fn run(session: &Session, name: &str) -> usize {
    let result = session.view_query(name).unwrap();
    assert!(result.errors.is_empty(), "{name}：{:?}", result.errors);
    let rows = result.rows.len();
    println!(
        "DOD {name} rows={rows} sample={:?}",
        result
            .rows
            .iter()
            .take(3)
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>()
    );
    rows
}

#[test]
#[ignore = "真实库 DoD 抽样；由 scripts/accept-m2-dod.sh 显式运行"]
fn dod_ten_queries_on_real_library() {
    let vault = dod_vault();
    assert!(vault.is_dir(), "缺 dogfood 库：{vault:?}");
    let mut session = Session::new();
    session.open_vault(vault.to_str().unwrap()).unwrap();

    // 在 dogfood 库中放临时视图（不提交；脚本负责清理）
    let views = [
        (
            "dod-q1.md",
            "where: type = \"literature\"\n",
            "类型过滤",
            120,
        ),
        (
            "dod-q2.md",
            "where: type = \"literature\" and rating >= 4\nsort: rating desc, title asc\n",
            "评分过滤",
            40,
        ),
        ("dod-q3.md", "where: status = \"在读\"\n", "状态过滤", 40),
        (
            "dod-q4.md",
            "where: type = \"literature\"\nsort: year desc, rating asc\n",
            "多字段排序",
            120,
        ),
        (
            "dod-q5.md",
            "where: year >= 2017 and status != \"已读\"\n",
            "复合过滤",
            16,
        ),
        (
            "dod-q6.md",
            "where: type = \"literature\"\ngroup: status\n",
            "状态分组",
            120,
        ),
        // v0.9.1：期望行数 10 → 11。M3 S1 起 frontmatter 的 note_ref / note_refs 计入反链
        // （spec §2.4；index.rs 的 note_ref_links 并入 backlinks，backlinks_count = bl.len()），
        // 而 dogfood/m1b 的 iris.yaml 把 `related` 声明为 { type: note_ref }，6 篇文献以
        // `related: 文献/lit-000.md` 指向 lit-000——lit-000 因此从「无入链」变为有入链，
        // 行集由 lit-001…lit-010（10 行）扩为 lit-000…lit-010（11 行）。
        // docs/m2/evidence/v0.4.0|m2-dod-report.txt 记的 rows=10 是 M3 S1 之前的口径，
        // 历史证据不改写（裁定见 ADR-0032）。
        (
            "dod-q7.md",
            "where: backlinks_count > 0\nsort: backlinks_count desc, title asc\n",
            "反链关联",
            11,
        ),
        (
            "dod-q8.md",
            "where: tags contains \"主题1\"\n",
            "标签成员",
            10,
        ),
        (
            "dod-q9.md",
            "where: status in [\"待读\", \"在读\"]\n",
            "枚举 in",
            80,
        ),
        (
            "dod-q10.md",
            "where: type = \"literature\"\nsort: title asc\nlimit: 200\n",
            "全量标题序",
            120,
        ),
    ];

    for (name, iris, desc, expect_rows) in views {
        let rel = temp_view(&vault, name, iris);
        session.rebuild_index().unwrap();
        let rows = run(&session, &rel);
        // v0.4.1：DoD 从「非空 smoke」升级为精确行数门禁——此前 `rows > 0` 下
        // 行集退化成 1 行仍然 PASS。
        assert_eq!(rows, expect_rows, "{desc}（{name}）行数不符");
    }

    // 清理临时视图（失败路径也要清：断言 panic 时不能留下 dod-q*.md 污染仓库）
    for (name, _, _, _) in views {
        let _ = fs::remove_file(vault.join(name));
    }
}
