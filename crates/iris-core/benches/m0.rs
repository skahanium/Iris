//! M0 固定基准（spec §4）：release 构建、固定语料、输出 P50/P95/max。
//! 用法：cargo bench -p iris-core --bench m0

use std::time::{Duration, Instant};

use iris_core::index::Indexer;
use iris_core::model::Actor;
use iris_core::session::Session;
use iris_core::vault::scan_vault;

fn temp_vault(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "iris-bench-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn percentile(mut xs: Vec<Duration>, p: f64) -> Duration {
    xs.sort();
    let idx = ((xs.len() as f64 - 1.0) * p).round() as usize;
    xs[idx]
}

fn main() {
    let root = temp_vault("2k");
    for i in 0..2000 {
        let dir = format!("d{:02}", i % 20);
        std::fs::create_dir_all(root.join(&dir)).unwrap();
        let body = if i < 10 {
            let para = "中文段落 with emoji 😀 and **bold**.\n\n";
            format!("# long {i}\n\n{}", para.repeat(800))
        } else {
            format!("# note {i}\n\n正文第 {i} 篇。\n")
        };
        std::fs::write(root.join(&dir).join(format!("note-{i}.md")), body).unwrap();
    }
    let t = Instant::now();
    let info = scan_vault(&root).unwrap();
    println!("scan_2k: {:?} ({} docs)", t.elapsed(), info.docs.len());

    let mut idx = Indexer::open(&root).unwrap();
    let t = Instant::now();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    println!("index_2k_cold: {:?}", t.elapsed());
    drop(idx);

    let mut session = Session::new();
    session.open_vault(root.to_str().unwrap()).unwrap();
    let content = "中文段落 with emoji 😀 and **bold**.\n\n".repeat(800);
    let (rel, result) = session.create_doc("", "big", &content).unwrap();
    let mut hash = result.hash;
    let mut samples = Vec::new();
    for i in 0..10 {
        let next = format!("{content}\n\n第 {i} 次修改");
        let t = Instant::now();
        let r = session
            .save_doc(&rel, &next, &hash, &Actor::Editor)
            .unwrap();
        samples.push(t.elapsed());
        hash = r.hash;
    }
    let p50 = percentile(samples.clone(), 0.50);
    let p95 = percentile(samples.clone(), 0.95);
    let max = *samples.iter().max().unwrap();
    println!(
        "save_30k: p50={p50:?} p95={p95:?} max={max:?} ({} samples)",
        samples.len()
    );
    assert!(
        p95 < Duration::from_millis(100),
        "30k save p95 超 100ms: {p95:?}"
    );

    let _ = std::fs::remove_dir_all(&root);
}
