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

/// 无 `limit` 视图：spec §4.1 要求「`limit: 200` 与无 `limit` 两种形态分别记录」。
///
/// 无 `limit` 时服务端 5000 行上限生效（`view.rs::MAX_VIEW_ROWS`），2k 命中 2000 行
/// 不截断、20k 命中 20000 行截到 5000 并置 `truncated=true`。注意截断发生在
/// `session.rs:1562-1568`——**投影之后**，所以无 limit 路径会为 20000 行建 `RowOut`
/// 再丢掉 15000 个；这正是该形态此前零覆盖而被漏掉的成本。
const NO_LIMIT_VIEW: &str = "---\ntype: view\nname: 无上限库\nlayout: table\nfolder: library/\n---\n```iris\nwhere: type = \"source\"\nsort: rating desc, title asc\ncolumns: [title, year, rating, status]\n```\n";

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

/// 视图观测：首轮未命中行集缓存，返回 `(冷启动, p50, p95)`。
///
/// v0.11.7：此前本函数把 cold 首轮**折进**样本向量——20 轮时 p95 索引落在第 18 位，
/// 而 cold 是 `times[0]`，于是「p95」实际只反映缓存命中后的排序与行装配，行集装配的
/// 真实开销从未进门禁。改为与 `measure_backlinks` 同口径：cold 单独测并单独断言。
fn measure(
    session: &Session,
    view: &str,
    rounds: usize,
    expect_rows: usize,
) -> (Duration, Duration, Duration) {
    let started = Instant::now();
    let first = session.view_query(view).unwrap();
    let cold = started.elapsed();
    assert!(first.errors.is_empty(), "{:?}", first.errors);
    assert_eq!(first.rows.len(), expect_rows, "行数与预期不符");
    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let started = Instant::now();
        let result = session.view_query(view).unwrap();
        times.push(started.elapsed());
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.rows.len(), expect_rows, "行数与预期不符");
    }
    times.sort();
    let p50 = times[(times.len() - 1) * 50 / 100];
    let p95 = times[(times.len() - 1) * 95 / 100];
    (cold, p50, p95)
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
    let (cold, p50, p95) = measure(&session, "文献库.md", 20, 200);
    eprintln!("view_query_2k index={index_ms:?} cold={cold:?} p50={p50:?} p95={p95:?} rows=200");
    assert!(
        cold < Duration::from_millis(50),
        "2k 视图查询冷启动超 spec §4.1 硬门槛（50ms）：{cold:?}"
    );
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
    let (cold, p50, p95) = measure(&session, "文献库.md", 5, 200);
    eprintln!("view_query_20k index={index_ms:?} cold={cold:?} p50={p50:?} p95={p95:?} rows=200");
    assert!(
        cold < Duration::from_millis(200),
        "20k 冷启动超记录线：{cold:?}"
    );
    assert!(p95 < Duration::from_millis(200), "20k 防退化上界：{p95:?}");
    let _ = fs::remove_dir_all(&root);
}

/// 无 `limit` 的 2k 视图（spec §4.1：两种形态分别记录）。
///
/// 2k 命中 2000 行 < `MAX_VIEW_ROWS`（5000），不截断。
#[test]
#[ignore = "2k 无 limit 视图观测；由 scripts/perf-views.sh 显式运行"]
fn view_query_no_limit_2k_p50_p95() {
    let root = temp_dir("nolimit-2k");
    build_vault(&root, 2_000);
    fs::write(root.join("无上限库.md"), NO_LIMIT_VIEW).unwrap();
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let (cold, p50, p95) = measure(&session, "无上限库.md", 20, 2_000);
    let probe = session.view_query("无上限库.md").unwrap();
    assert!(!probe.truncated, "2k 无 limit 不应触发 5000 行上限");
    eprintln!(
        "view_query_no_limit_2k index={index_ms:?} cold={cold:?} p50={p50:?} p95={p95:?} rows=2000 truncated=false"
    );
    assert!(
        cold < Duration::from_millis(50),
        "2k 无 limit 冷启动超 spec §4.1 硬门槛（50ms）：{cold:?}"
    );
    assert!(
        p95 < Duration::from_millis(50),
        "2k 无 limit p95 超 spec §4.1 硬门槛（50ms）：{p95:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// 无 `limit` 的 20k 视图（记录线 200ms）。
///
/// 20k 命中 20000 行 > `MAX_VIEW_ROWS`，截到 5000 并置 `truncated=true`。
/// 截断发生在投影**之后**（`session.rs:1562-1568`），所以本用例会暴露「为 20000 行
/// 建 `RowOut` 再丢 15000 个」的浪费——数字预期明显差于 `limit: 200` 形态。
#[test]
#[ignore = "20k 无 limit 视图观测；由 scripts/perf-views.sh --full 显式运行"]
fn view_query_no_limit_20k_p50_p95() {
    let root = temp_dir("nolimit-20k");
    build_vault(&root, 20_000);
    fs::write(root.join("无上限库.md"), NO_LIMIT_VIEW).unwrap();
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let index_ms = started.elapsed();
    let (cold, p50, p95) = measure(&session, "无上限库.md", 5, 5_000);
    let probe = session.view_query("无上限库.md").unwrap();
    assert!(
        probe.truncated,
        "20k 无 limit 必须触发 5000 行上限并置 truncated"
    );
    eprintln!(
        "view_query_no_limit_20k index={index_ms:?} cold={cold:?} p50={p50:?} p95={p95:?} rows=5000 truncated=true"
    );
    assert!(
        cold < Duration::from_millis(200),
        "20k 无 limit 冷启动超记录线：{cold:?}"
    );
    assert!(
        p95 < Duration::from_millis(200),
        "20k 无 limit p95 超记录线：{p95:?}"
    );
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

/// 20k 首开、已有索引重开、全量 verify 与 rebuild 基线（M5.5 B0）。
///
/// 现有 20k 视图测试把 `open_vault` 折进 `index=`；本用例单独输出：
/// - 空索引首开（首次填充，`open_vault` 内走 reconcile）；
/// - 已有索引重开（同一 vault，新 Session，走 reconcile）；
/// - 全量 verify；
/// - 显式 `rebuild_index`（页面缓存已被前几步预热，不是冷盘口径）。
///
/// 给 B3（首开批处理 / reconcile）提供 before/after 口径。只记录观测，不设硬断言。
#[test]
#[ignore = "20k 首开/verify 基线；由 scripts/perf-views.sh --full 或显式运行"]
fn open_20k_and_verify_baseline() {
    let root = temp_dir("open-20k");
    build_vault(&root, 20_000);
    let started = Instant::now();
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let first_open = started.elapsed();
    let status = session.index_status().unwrap();
    let verify_started = Instant::now();
    let verified = session.verify_index().unwrap();
    let verify = verify_started.elapsed();
    drop(session);

    let reopen_started = Instant::now();
    let mut reopened = Session::new();
    reopened.open_vault(root.to_str().unwrap()).unwrap();
    let existing_open = reopen_started.elapsed();
    let rebuild_started = Instant::now();
    let rebuilt = reopened.rebuild_index().unwrap();
    let rebuild = rebuild_started.elapsed();
    eprintln!(
        "open_20k_first={first_open:?} open_20k_existing={existing_open:?} verify_20k={verify:?} rebuild_20k={rebuild:?} docs={} blocks={} verified_docs={} rebuilt_docs={}",
        status.docs, status.blocks, verified.verified_docs, rebuilt.docs
    );
    drop(reopened);
    let _ = fs::remove_dir_all(&root);
}

/// B3：20k 大增量对账基线（before/after 用；只记录观测，不设性能断言）。
///
/// 场景：空库首开建好索引 → 关闭 → 外部改 5,000 篇（追加一行）、新增 200 篇、删除
/// 200 篇 → 重新打开（`open_vault` 内 `reconcile`）计时。`build_vault(20_000)` 还写了
/// 一篇 `文献库.md`，故初始 docs = 20001；+200 新增 −200 删除后仍为 20001。
#[test]
#[ignore = "20k 大增量对账基线；B3 证据用"]
fn reconcile_20k_large_delta_baseline() {
    let root = temp_dir("reconcile-20k-delta");
    build_vault(&root, 20_000);
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let initial = session.index_status().unwrap();
    drop(session);

    // 改 5,000 篇：size 变化 → 必须重索引。
    for i in (0..20_000).step_by(4) {
        let path = root.join(format!("doc{i:05}.md"));
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("\nB3 增量修改。\n");
        fs::write(&path, text).unwrap();
    }
    // 新增 200 篇。
    for i in 0..200 {
        fs::write(
            root.join(format!("new{i:05}.md")),
            format!("---\ntype: source\ntitle: 新 {i}\n---\n正文。\n"),
        )
        .unwrap();
    }
    // 删除 200 篇（其中有被 note_ref 指向的目标，覆盖 source 悬空化）。
    for i in 0..200 {
        fs::remove_file(root.join(format!("doc{i:05}.md"))).unwrap();
    }

    let started = Instant::now();
    let mut reopened = Session::new();
    reopened.open_vault(root.to_str().unwrap()).unwrap();
    let delta = started.elapsed();
    let status = reopened.index_status().unwrap();
    eprintln!(
        "reconcile_20k_large_delta={delta:?} docs={} blocks={} initial_docs={}",
        status.docs, status.blocks, initial.docs
    );
    assert_eq!(status.docs, initial.docs, "大增量对账后 docs 数应回到原值");
    drop(reopened);
    let _ = fs::remove_dir_all(&root);
}

/// B3：20k rename 全库扫描基线（决定「rename 双遍」是否纳入本批；只记录观测）。
///
/// `link_source_docs` 始终扫全库读+解析（v0.4.1 磁盘为准），随后对命中的来源再读改写。
/// 这里量 3 次单文件 rename 的总耗时；`rename_20k_median` 是 B3 决策口。
#[test]
#[ignore = "20k rename 全库扫描基线；B3 证据用"]
fn rename_20k_baseline() {
    let root = temp_dir("rename-20k");
    build_vault(&root, 20_000);
    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let mut samples = Vec::new();
    for i in 0..3 {
        let old = format!("doc{i:05}.md");
        let new = format!("renamed-{i:05}.md");
        let started = Instant::now();
        let result = session.rename_doc(&old, &new).unwrap();
        let elapsed = started.elapsed();
        assert!(!result.partial, "rename 不应部分失败：{:?}", result.failed);
        samples.push(elapsed);
        eprintln!(
            "rename_20k[{}]={elapsed:?} rewritten={} failed={}",
            old,
            result.rewritten.len(),
            result.failed.len()
        );
    }
    samples.sort();
    eprintln!(
        "rename_20k_median={:?} rename_20k_min={:?} rename_20k_max={:?}",
        samples[1], samples[0], samples[2]
    );
    drop(session);
    let _ = fs::remove_dir_all(&root);
}
