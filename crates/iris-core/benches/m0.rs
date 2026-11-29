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
        // 每篇一个全库唯一 ID，并链接到下一篇的块：让首索引覆盖 links 表。
        let id = format!("{i:05}");
        let next = (i + 1) % 2000;
        let next_dir = format!("d{:02}", next % 20);
        let link = format!("见 [下一片](../{next_dir}/note-{next}.md#^{next:05})。\n");
        let body = if i < 10 {
            let para = "中文段落 with emoji 😀 and **bold**.\n\n";
            format!(
                "# long {i}\n\n{} ^{id}\n\n{link}",
                para.repeat(800).trim_end()
            )
        } else {
            format!("# note {i}\n\n正文第 {i} 篇。 ^{id}\n\n{link}")
        };
        std::fs::write(root.join(&dir).join(format!("note-{i}.md")), body).unwrap();
    }
    let t = Instant::now();
    let info = scan_vault(&root).unwrap();
    println!("scan_2k: {:?} ({} docs)", t.elapsed(), info.docs.len());

    let mut idx = Indexer::open(&root).unwrap();
    let t = Instant::now();
    idx.rebuild(&root, &mut |_, _| {}).unwrap();
    println!("index_2k_cold（含 links）: {:?}", t.elapsed());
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

    // S1：2k 带链接的只读查询 p50/p95。
    let mut link_samples = Vec::new();
    let mut backlink_samples = Vec::new();
    for _ in 0..100 {
        let t = Instant::now();
        session.links_for_source("d00/note-0.md").unwrap();
        link_samples.push(t.elapsed());
        let t = Instant::now();
        session.backlinks_for("d01/note-1.md", None).unwrap();
        backlink_samples.push(t.elapsed());
    }
    let link_p50 = percentile(link_samples.clone(), 0.50);
    let link_p95 = percentile(link_samples, 0.95);
    let backlink_p50 = percentile(backlink_samples.clone(), 0.50);
    let backlink_p95 = percentile(backlink_samples, 0.95);
    println!("links_for_source_2k: p50={link_p50:?} p95={link_p95:?} (100 samples)");
    println!("backlinks_for_2k: p50={backlink_p50:?} p95={backlink_p95:?} (100 samples)");

    // S6：新操作 p50/p95 —— freeze（link.insert 首次引用同一写路径）、file_list、outline。
    let (fr, _) = session
        .create_doc(
            "",
            "freeze-bench",
            "段一\n\n段二\n\n段三\n\n段四\n\n段五\n\n段六\n\n段七\n\n段八\n\n段九\n\n段十\n",
        )
        .unwrap();
    let mut freeze_samples = Vec::new();
    for i in 1..=10 {
        let t = Instant::now();
        session.freeze_block(&fr, &format!("#0/¶{i}")).unwrap();
        freeze_samples.push(t.elapsed());
    }
    let freeze_p50 = percentile(freeze_samples.clone(), 0.50);
    let freeze_p95 = percentile(freeze_samples, 0.95);
    println!("freeze_block_2k: p50={freeze_p50:?} p95={freeze_p95:?} (10 samples)");

    let mut files_samples = Vec::new();
    let mut outline_samples = Vec::new();
    for _ in 0..100 {
        let t = Instant::now();
        session.file_list(None).unwrap();
        files_samples.push(t.elapsed());
        let t = Instant::now();
        session.outline("d00/note-0.md").unwrap();
        outline_samples.push(t.elapsed());
    }
    let files_p50 = percentile(files_samples.clone(), 0.50);
    let files_p95 = percentile(files_samples, 0.95);
    let outline_p50 = percentile(outline_samples.clone(), 0.50);
    let outline_p95 = percentile(outline_samples, 0.95);
    println!("file_list_2k: p50={files_p50:?} p95={files_p95:?} (100 samples)");
    println!("outline_2k: p50={outline_p50:?} p95={outline_p95:?} (100 samples)");

    // 索引体积 < 文本 ×3（spec §4.1）。
    let mut text_bytes: u64 = 0;
    for e in walkdir::WalkDir::new(&root).into_iter().flatten() {
        if e.file_type().is_file() {
            text_bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    let mut index_bytes: u64 = 0;
    for e in walkdir::WalkDir::new(root.join(".iris"))
        .into_iter()
        .flatten()
    {
        if e.file_type().is_file() {
            index_bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    println!(
        "index_size: text={text_bytes}B index={index_bytes}B ratio={:.2}",
        index_bytes as f64 / text_bytes.max(1) as f64
    );

    let _ = std::fs::remove_dir_all(&root);
}
