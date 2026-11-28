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
        // 每篇一个全库唯一 ID，让保存路径覆盖 ID 唯一性刷新。
        let id = format!("{i:05}");
        let body = if i < 10 {
            let para = "中文段落 with emoji 😀 and **bold**.\n\n";
            format!("# long {i}\n\n{} ^{id}\n", para.repeat(800).trim_end())
        } else {
            format!("# note {i}\n\n正文第 {i} 篇。 ^{id}\n")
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

    // R1：带 ID 的 30k 文档保存，触发全库 ID 唯一性刷新。
    let doc0 = session.vault().unwrap().read_doc("d00/note-0.md").unwrap();
    let mut text = doc0.text.clone();
    let mut hash = doc0.hash.clone();
    let mut id_samples = Vec::new();
    for i in 0..10 {
        text = text.replacen("# long 0", &format!("# long 0 v{i}"), 1);
        let t = Instant::now();
        let r = session
            .save_doc("d00/note-0.md", &text, &hash, &Actor::Editor)
            .unwrap();
        id_samples.push(t.elapsed());
        hash = r.hash;
    }
    let id_p50 = percentile(id_samples.clone(), 0.50);
    let id_p95 = percentile(id_samples.clone(), 0.95);
    let id_max = *id_samples.iter().max().unwrap();
    println!(
        "save_id_2k: p50={id_p50:?} p95={id_p95:?} max={id_max:?} ({} samples)",
        id_samples.len()
    );
    assert!(
        id_p95 < Duration::from_millis(100),
        "带 ID 的 2k vault 保存 p95 超 100ms: {id_p95:?}"
    );

    let _ = std::fs::remove_dir_all(&root);
}
