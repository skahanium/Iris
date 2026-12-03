//! 视图查询性能门（spec §4.1「视图查询」：2k p95 < 50ms 硬门槛；20k p95 < 200ms 记录线）。
//!
//! 这些用例默认 `#[ignore]`（与 M1b 搜索预算同一纪律），由
//! `scripts/perf-views.sh` 显式运行并把观测值写入
//! `docs/m2/evidence/v0.4.1/`。
//!
//! v0.4.1：阈值从「防退化宽松上界」（1s / 5s，比实测宽 60 倍、10× 回归也不会红）
//! 收紧为 spec 预算本身。优化后实测（单线程，与脚本同口径）：
//! 2k p50≈1.0ms / p95≈1.4ms，20k p50≈13.7ms / p95≈13.7ms，DSL 全量 2k p50≈0.9ms。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iris_core::session::Session;

fn temp_dir(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "iris-view-perf-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

const REGISTRY: &str = r#"dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      year: { type: number, label: 年份 }
      rating: { type: number, label: 评分 }
      status: { type: select, label: 状态, options: [待读, 在读, 已读] }
      tags: { type: multi_select, label: 标签 }
plugins:
  enabled: []
"#;

fn build_vault(root: &Path, notes: usize) {
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(
        root.join("文献库.md"),
        "---\ntype: view\nname: 文献库\nlayout: table\nfolder: library/\n---\n```iris\nwhere: type = \"source\" and rating >= 4\nsort: rating desc, title asc\ncolumns: [title, year, rating, status]\nlimit: 200\n```\n",
    )
    .unwrap();
    for i in 0..notes {
        fs::write(
            root.join(format!("doc{i:05}.md")),
            format!(
                "---\ntype: source\ntitle: 文献 {i}\nyear: 20{:02}\nrating: {}\nstatus: {}\ntags: [t{}, t{}]\n---\n正文 {i}。\n",
                i % 100,
                i % 6,
                ["待读", "在读", "已读"][i % 3],
                i % 10,
                i % 7,
            ),
        )
        .unwrap();
    }
}

fn measure(session: &Session, rounds: usize) -> (Duration, Duration) {
    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let started = Instant::now();
        let result = session.view_query("文献库.md").unwrap();
        times.push(started.elapsed());
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.rows.len(), 200, "limit 200");
    }
    times.sort();
    let p50 = times[(times.len() - 1) * 50 / 100];
    let p95 = times[(times.len() - 1) * 95 / 100];
    (p50, p95)
}

#[test]
#[ignore = "2k 视图查询观测；由 scripts/perf-views.sh 显式运行"]
fn view_query_2k_p50_p95() {
    let root = temp_dir("2k");
    build_vault(&root, 2_000);
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let (p50, p95) = measure(&session, 20);
    eprintln!("view_query_2k index={index_ms:?} p50={p50:?} p95={p95:?} rows=200");
    assert!(
        p95 < Duration::from_millis(50),
        "2k 视图查询 p95 超 spec §4.1 硬门槛（50ms）：{p95:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
#[ignore = "20k 视图查询观测；由 scripts/perf-views.sh 显式运行"]
fn view_query_20k_p50_p95() {
    let root = temp_dir("20k");
    build_vault(&root, 20_000);
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let (p50, p95) = measure(&session, 5);
    eprintln!("view_query_20k index={index_ms:?} p50={p50:?} p95={p95:?} rows=200");
    assert!(p95 < Duration::from_millis(200), "20k 防退化上界：{p95:?}");
    let _ = fs::remove_dir_all(&root);
}

/// `tag:` 过滤装配（file_list + tags_by_path）2k 观测（M2 S4）。
#[test]
#[ignore = "2k tag: 过滤观测；由 scripts/perf-views.sh 显式运行"]
fn tag_filter_2k_p50_p95() {
    let root = temp_dir("tag-2k");
    build_vault(&root, 2_000);
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let mut times = Vec::with_capacity(20);
    for _ in 0..20 {
        let started = Instant::now();
        let list = session.file_list(None).unwrap();
        times.push(started.elapsed());
        // 语义：行的 tags 已从索引装配；成员可被精确过滤（tree.ts 的 tag: 逻辑）
        let hit = list
            .entries
            .iter()
            .filter(|e| e.tags.iter().any(|t| t == "t3"))
            .count();
        assert!(hit > 0, "tag:t3 应有命中");
        let tagged = list.entries.iter().filter(|e| !e.tags.is_empty()).count();
        assert!(tagged > 100, "装配 tags 的行过少：{tagged}");
    }
    times.sort();
    let p50 = times[(times.len() - 1) * 50 / 100];
    let p95 = times[(times.len() - 1) * 95 / 100];
    eprintln!("tag_filter_2k index={index_ms:?} p50={p50:?} p95={p95:?}");
    assert!(
        p95 < Duration::from_millis(50),
        "2k tag: 防退化上界：{p95:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// DSL 全量算子（contains/in/or/not）2k 观测（M2 S4）。
#[test]
#[ignore = "2k DSL 全量观测；由 scripts/perf-views.sh 显式运行"]
fn view_query_full_dsl_2k_p50_p95() {
    let root = temp_dir("dsl-2k");
    build_vault(&root, 2_000);
    fs::write(
        root.join("全量.md"),
        "---\ntype: view\nname: 全量\nlayout: table\nfolder: library/\n---\n```iris\nwhere: (tags contains \"t3\" or rating >= 4) and not status = \"已读\"\nsort: rating desc, title asc\ncolumns: [title, rating, status, tags]\nlimit: 200\n```\n",
    )
    .unwrap();
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let mut times = Vec::with_capacity(20);
    for _ in 0..20 {
        let started = Instant::now();
        let result = session.view_query("全量.md").unwrap();
        times.push(started.elapsed());
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert!(!result.rows.is_empty());
    }
    times.sort();
    let p50 = times[(times.len() - 1) * 50 / 100];
    let p95 = times[(times.len() - 1) * 95 / 100];
    eprintln!("view_query_full_dsl_2k index={index_ms:?} p50={p50:?} p95={p95:?}");
    assert!(
        p95 < Duration::from_millis(50),
        "2k DSL 防退化上界：{p95:?}"
    );
    let _ = fs::remove_dir_all(&root);
}
