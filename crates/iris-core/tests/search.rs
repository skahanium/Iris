//! M1b S4 全文检索 E2：FTS5 块结果、短查询、标题、特殊字符、增量与重建。

use std::fs;
use std::path::PathBuf;

use iris_core::index::Indexer;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s4-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn indexed(tag: &str) -> (PathBuf, Indexer) {
    let root = temp_dir(tag);
    fs::write(
        root.join("a.md"),
        "# 注意力\n\n中文段落包含注意力机制。\n\n另一个段落 architecture hello world foo-bar AND gate 进度 100%_done。\n",
    )
    .unwrap();
    fs::write(
        root.join("b.md"),
        "# 普通\n\n这是另一篇文档，包含中文内容。\n",
    )
    .unwrap();
    fs::write(root.join("文献库.md"), "# 文献库\n\n仅标题命中。\n").unwrap();
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    (root, idx)
}

#[test]
fn search_fts_body_returns_block_address_snippet_and_ranges() {
    let (root, idx) = indexed("body");
    let hits = idx.search("注意力机制", 20).unwrap();
    assert!(!hits.is_empty(), "{hits:?}");
    let hit = hits.iter().find(|h| h.path == "a.md").unwrap();
    assert!(hit.address.is_some(), "{hit:?}");
    assert!(hit.snippet.contains("注意力机制"), "{hit:?}");
    assert!(!hit.ranges.is_empty(), "{hit:?}");
    let units: Vec<u16> = hit.snippet.encode_utf16().collect();
    let r = &hit.ranges[0];
    assert_eq!(
        String::from_utf16(&units[r.start..r.end]).unwrap(),
        "注意力机制"
    );
    assert!(!hit.short_query);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn search_short_query_falls_back_and_marks_flag() {
    let (_root, idx) = indexed("short");
    let hits = idx.search("中文", 20).unwrap();
    assert!(!hits.is_empty(), "{hits:?}");
    assert!(hits.iter().all(|h| h.short_query));
    assert!(hits.iter().any(|h| h.path == "b.md"));
}

#[test]
fn search_title_hit_has_null_address_and_wins_order() {
    let (_root, idx) = indexed("title");
    let hits = idx.search("文献库", 20).unwrap();
    let title_hit = hits
        .iter()
        .find(|h| h.path == "文献库.md" && h.address.is_none())
        .expect("标题命中");
    assert_eq!(hits[0].path, "文献库.md");
    assert!(title_hit.snippet.contains("文献库"));
    assert!(!title_hit.ranges.is_empty());
}

#[test]
fn search_multi_segment_query_uses_fts_and_requires_exact_substring() {
    let (_root, idx) = indexed("multi");
    let hits = idx.search("hello world", 20).unwrap();
    let hit = hits.iter().find(|h| h.path == "a.md").expect("多词命中");
    assert!(hit.snippet.contains("hello world"), "{hit:?}");
    assert!(!hit.short_query);

    let hits = idx.search("foo-bar", 20).unwrap();
    assert!(hits.iter().any(|h| h.path == "a.md"), "{hits:?}");

    // 标点按字面匹配：词都在但原文不是 "hello, world" 时不得命中。
    assert!(idx.search("hello, world", 20).unwrap().is_empty());

    // FTS 操作符字样（AND/OR/NOT）必须按普通词处理，不能变成语法。
    let hits = idx.search("AND", 20).unwrap();
    assert!(hits.iter().any(|h| h.path == "a.md"), "{hits:?}");

    // LIKE 通配符按字面匹配，不能把 `%`/`_` 当模式。
    for q in ["100%_done", "100%", "_done"] {
        let hits = idx.search(q, 20).unwrap();
        assert!(hits.iter().any(|h| h.path == "a.md"), "{q}: {hits:?}");
    }
}

#[test]
fn search_matches_across_soft_line_breaks_with_cjk_normalization() {
    let root = temp_dir("softbreak");
    fs::write(root.join("a.md"), "第一行中文\n第二行中文\n").unwrap();
    fs::write(root.join("b.md"), "hello\nworld\n").unwrap();
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();

    for q in [
        "中文第二行",
        "第一行中文 第二行中文",
        "第一行中文\n第二行中文",
    ] {
        let hits = idx.search(q, 20).unwrap();
        assert!(
            hits.iter().any(|h| h.path == "a.md"),
            "{q:?} 必须命中跨软换行的中文：{hits:?}"
        );
    }
    // 英文软换行归一为单空格，与 `hello world` 的查询一致。
    let hits = idx.search("hello world", 20).unwrap();
    assert!(hits.iter().any(|h| h.path == "b.md"), "{hits:?}");

    // 快照包含归一化后的命中（snippet 内 ranges 指回归一化文本）。
    let hit = idx
        .search("中文第二行", 20)
        .unwrap()
        .into_iter()
        .find(|h| h.path == "a.md")
        .unwrap();
    assert!(hit.snippet.contains("中文第二行"), "{hit:?}");
    assert!(!hit.ranges.is_empty(), "{hit:?}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn search_special_chars_are_literal_and_empty_is_empty() {
    let (_root, idx) = indexed("special");
    assert!(idx.search("", 20).unwrap().is_empty());
    assert!(idx.search("*", 20).unwrap().is_empty());
    assert!(idx.search("\"", 20).unwrap().is_empty());
    assert!(idx.search("[", 20).unwrap().is_empty());
}

#[test]
fn search_limit_is_clamped_and_dedupes_blocks() {
    let (_root, idx) = indexed("limit");
    let hits = idx.search("中文", 1).unwrap();
    assert_eq!(hits.len(), 1);
    let all = idx.search("中文", 100).unwrap();
    let mut keys = std::collections::HashSet::new();
    for hit in all {
        assert!(keys.insert((hit.path, hit.address)), "同块重复返回");
    }
}

#[test]
#[ignore = "2k 搜索预算；发布门/夜间显式运行"]
fn search_2k_p95_budget() {
    let root = temp_dir("perf2k");
    let body = "中文段落包含注意力机制与 architecture 关键词。\n\n";
    for i in 0..2_000 {
        fs::write(
            root.join(format!("doc{i:04}.md")),
            format!("# 文档 {i}\n\n{body}"),
        )
        .unwrap();
    }
    let mut idx = Indexer::open(&root).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();

    let mut long = Vec::new();
    let mut short = Vec::new();
    let mut mixed = Vec::new();
    for _ in 0..40 {
        let t = std::time::Instant::now();
        assert!(!idx.search("注意力机制", 50).unwrap().is_empty());
        long.push(t.elapsed());

        let t = std::time::Instant::now();
        assert!(!idx.search("中文", 50).unwrap().is_empty());
        short.push(t.elapsed());

        // 含空格的多段查询也走 FTS 候选 + 精确复核，不得退回全表扫描。
        let t = std::time::Instant::now();
        assert!(!idx.search("architecture 关键词", 50).unwrap().is_empty());
        mixed.push(t.elapsed());
    }
    long.sort();
    short.sort();
    mixed.sort();
    let long_p50 = long[(long.len() - 1) * 50 / 100];
    let long_p95 = long[(long.len() - 1) * 95 / 100];
    let short_p50 = short[(short.len() - 1) * 50 / 100];
    let short_p95 = short[(short.len() - 1) * 95 / 100];
    let mixed_p50 = mixed[(mixed.len() - 1) * 50 / 100];
    let mixed_p95 = mixed[(mixed.len() - 1) * 95 / 100];
    eprintln!(
        "search_2k p50_long={long_p50:?} p95_long={long_p95:?}; \
         p50_short={short_p50:?} p95_short={short_p95:?}; \
         p50_mixed={mixed_p50:?} p95_mixed={mixed_p95:?}"
    );
    assert!(
        long_p95 < std::time::Duration::from_millis(50),
        "2k FTS P95 超预算：{long_p95:?}"
    );
    assert!(
        short_p95 < std::time::Duration::from_millis(100),
        "2k 短查询 P95 超预算：{short_p95:?}"
    );
    assert!(
        mixed_p95 < std::time::Duration::from_millis(50),
        "2k 多段查询 P95 超预算：{mixed_p95:?}"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn search_clears_rows_when_doc_becomes_unreadable() {
    let (root, mut idx) = indexed("error");
    assert!(!idx.search("注意力机制", 20).unwrap().is_empty());
    fs::write(root.join("a.md"), [0xff, 0xfe, 0xfd]).unwrap();
    let outcome = idx.index_file(&root.to_string_lossy(), "a.md").unwrap();
    assert!(outcome.parse_error.is_some());
    assert!(
        idx.search("注意力机制", 20).unwrap().is_empty(),
        "解析失败后旧 FTS 行必须清除"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn search_rebuild_and_incremental_are_consistent() {
    let (root, mut idx) = indexed("rebuild");
    let before = idx.search("注意力机制", 20).unwrap();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    let after = idx.search("注意力机制", 20).unwrap();
    assert_eq!(
        before
            .iter()
            .map(|h| (&h.path, &h.address, &h.snippet))
            .collect::<Vec<_>>(),
        after
            .iter()
            .map(|h| (&h.path, &h.address, &h.snippet))
            .collect::<Vec<_>>()
    );

    fs::write(root.join("a.md"), "# 新标题\n\n完全不同的正文。\n").unwrap();
    idx.index_file(&root.to_string_lossy(), "a.md").unwrap();
    assert!(idx.search("注意力机制", 20).unwrap().is_empty());
    assert!(!idx.search("完全不同的正文", 20).unwrap().is_empty());

    fs::remove_file(root.join("a.md")).unwrap();
    assert_eq!(
        idx.index_file(&root.to_string_lossy(), "a.md")
            .unwrap()
            .skipped
            .as_deref(),
        Some("文件不存在")
    );
    assert!(idx.search("新标题", 20).unwrap().is_empty());
    let _ = fs::remove_dir_all(root);
}
