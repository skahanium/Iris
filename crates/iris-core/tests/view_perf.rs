//! 视图查询性能门（spec §4.1「视图查询」：2k p95 < 50ms 硬门槛；20k p95 < 200ms 记录线）。
//!
//! 这些用例默认 `#[ignore]`（与 M1b 搜索预算同一纪律），由
//! `scripts/perf-views.sh` 显式运行并把观测值写入
//! `docs/m2/evidence/v0.4.1/`。
//!
//! v0.4.1：阈值从「防退化宽松上界」（1s / 5s，比实测宽 60 倍、10× 回归也不会红）
//! 收紧为 spec 预算本身。优化后实测（单线程，与脚本同口径）：
//! 2k p50≈1.0ms / p95≈1.4ms，20k p50≈13.7ms / p95≈13.7ms，DSL 全量 2k p50≈0.9ms。
//!
//! v0.5.0（M3 S1 自检）：补 `backlinks_count` / `backlinks` 引用路径的门禁——
//! 该路径要全量装载 `links` 与 `note_ref_links`，此前零覆盖。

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
      related: { type: note_ref, label: 关联 }
      refs: { type: note_refs, label: 引用 }
plugins:
  enabled: []
"#;

/// 反链视图：排序与列都引用 `backlinks_count` / `backlinks`（触发反链装配）。
const BACKLINK_VIEW: &str = "---\ntype: view\nname: 反链库\nlayout: table\nfolder: library/\n---\n```iris\nwhere: type = \"source\"\nsort: backlinks_count desc, title asc\ncolumns: [title, year, rating, status, backlinks]\nlimit: 200\n```\n";

fn build_vault(root: &Path, notes: usize) {
    fs::write(root.join("iris.yaml"), REGISTRY).unwrap();
    fs::write(
        root.join("文献库.md"),
        "---\ntype: view\nname: 文献库\nlayout: table\nfolder: library/\n---\n```iris\nwhere: type = \"source\" and rating >= 4\nsort: rating desc, title asc\ncolumns: [title, year, rating, status]\nlimit: 200\n```\n",
    )
    .unwrap();
    for i in 0..notes {
        let mut front = format!(
            "---\ntype: source\ntitle: 文献 {i}\nyear: 20{:02}\nrating: {}\nstatus: {}\ntags: [t{}, t{}]",
            i % 100,
            i % 6,
            ["待读", "在读", "已读"][i % 3],
            i % 10,
            i % 7,
        );
        // 每 5 篇 1 篇持有 note_ref（20%）：标量 1 个 + 列表 1–2 个 = 2–3 条入链。
        // 目标一律指向库内已存在文档，反链装配走的是真实命中而非空表。
        if i % 5 == 0 {
            let scalar = (i * 7 + 1) % notes;
            let first = (i * 13 + 5) % notes;
            let second = (i * 29 + 11) % notes;
            front.push_str(&format!("\nrelated: doc{scalar:05}.md"));
            if i % 10 == 0 {
                front.push_str(&format!(
                    "\nrefs: [\"doc{first:05}.md\", \"doc{second:05}.md\"]"
                ));
            } else {
                front.push_str(&format!("\nrefs: [\"doc{first:05}.md\"]"));
            }
        }
        front.push_str(&format!("\n---\n正文 {i}。\n"));
        fs::write(root.join(format!("doc{i:05}.md")), front).unwrap();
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

/// 反链视图观测：首轮未命中行集缓存，返回 `(冷启动, p50, p95)`。
///
/// 冷启动包含 `links` + `note_ref_links` 的全量装载，是新增开销的真正落点；
/// 缓存命中后的 p50/p95 只反映排序与行装配。
fn measure_backlinks(session: &Session, rounds: usize) -> (Duration, Duration, Duration) {
    let started = Instant::now();
    let first = session.view_query("反链库.md").unwrap();
    let cold = started.elapsed();
    assert!(first.errors.is_empty(), "{:?}", first.errors);
    assert_eq!(first.rows.len(), 200, "limit 200");
    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let started = Instant::now();
        let result = session.view_query("反链库.md").unwrap();
        times.push(started.elapsed());
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.rows.len(), 200, "limit 200");
    }
    times.sort();
    let p50 = times[(times.len() - 1) * 50 / 100];
    let p95 = times[(times.len() - 1) * 95 / 100];
    (cold, p50, p95)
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

/// 引用 `backlinks_count` / `backlinks` 的 2k 视图查询（spec §4.1 硬门槛 50ms）。
///
/// 该路径要全量装载 `links` 与 `note_ref_links`；冷启动与缓存命中都纳入门槛，
/// 否则行集缓存会把新增开销整个摊掉，门禁形同虚设。
#[test]
#[ignore = "2k 反链视图查询观测；由 scripts/perf-views.sh 显式运行"]
fn view_query_backlinks_2k_p50_p95() {
    let root = temp_dir("backlinks-2k");
    build_vault(&root, 2_000);
    fs::write(root.join("反链库.md"), BACKLINK_VIEW).unwrap();
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let (cold, p50, p95) = measure_backlinks(&session, 20);
    eprintln!(
        "view_query_backlinks_2k index={index_ms:?} cold={cold:?} p50={p50:?} p95={p95:?} rows=200"
    );
    assert!(
        cold < Duration::from_millis(50),
        "2k 反链视图冷启动超 spec §4.1 硬门槛（50ms）：{cold:?}"
    );
    assert!(
        p95 < Duration::from_millis(50),
        "2k 反链视图查询 p95 超 spec §4.1 硬门槛（50ms）：{p95:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// 引用 `backlinks_count` / `backlinks` 的 20k 视图查询（记录线 200ms）。
#[test]
#[ignore = "20k 反链视图查询观测；由 scripts/perf-views.sh --full 显式运行"]
fn view_query_backlinks_20k_p50_p95() {
    let root = temp_dir("backlinks-20k");
    build_vault(&root, 20_000);
    fs::write(root.join("反链库.md"), BACKLINK_VIEW).unwrap();
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let (cold, p50, p95) = measure_backlinks(&session, 5);
    eprintln!(
        "view_query_backlinks_20k index={index_ms:?} cold={cold:?} p50={p50:?} p95={p95:?} rows=200"
    );
    assert!(
        cold < Duration::from_millis(200),
        "20k 反链视图冷启动超记录线（200ms）：{cold:?}"
    );
    assert!(
        p95 < Duration::from_millis(200),
        "20k 反链视图查询 p95 超记录线（200ms）：{p95:?}"
    );
    let _ = fs::remove_dir_all(&root);
}
