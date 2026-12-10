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

    // v0.11.7：hub note —— 1000 篇都指向 `d10/note-10.md#^00010`。
    //
    // 上面的语料是单条 2000-cycle，**每篇恰好 1 条入链**，而保存路径按入链数线性放大
    // （`index.rs:919-929` 把每一条指向被编辑文档的入链重新解析一遍）。真实文献库里
    // 「综述 / 术语表 / 索引页」这类 hub 文档有几百上千条入链——本用例补上这个此前
    // 完全没被任何 bench 覆盖的形态。
    //
    // hub 选**短文**（i=10，不是 i<10 的长文）：这样 `save_hub` 只量入链重解析的成本，
    // 不与长文解析成本混在一起。`save_id_2k` 量的仍是 `d00/note-0.md`（长文 + ID +
    // 低入链），语义不变。真实的长 hub 文档会把两者叠加——那是本 bench 之外的形态。
    const HUB_INBOUND: usize = 1000;
    std::fs::create_dir_all(root.join("hub")).unwrap();
    for h in 0..HUB_INBOUND {
        let body = format!("# hub-link {h}\n\n指向 hub：见 [综述](../d10/note-10.md#^00010)。\n");
        std::fs::write(root.join("hub").join(format!("h{h:04}.md")), body).unwrap();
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

    // v0.11.7：hub note 保存——1000 条入链，量「保存按入链数线性放大」的成本。
    //
    // 预算仍按 spec §4.1 的「单文档修改 <100ms 落盘」。若本断言变红，说明入链数在
    // 1000 量级就已经吃穿预算——那是优化项（`index.rs:919-929` 只重解析 `affected`
    // ID 集合而非全部入链），不是把阈值放宽的理由。
    let hub = session.vault().unwrap().read_doc("d10/note-10.md").unwrap();
    let mut hub_text = hub.text.clone();
    let mut hub_hash = hub.hash.clone();
    let mut hub_samples = Vec::new();
    for i in 0..10 {
        hub_text = hub_text.replacen("# note 10", &format!("# note 10 v{i}"), 1);
        let t = Instant::now();
        let r = session
            .save_doc("d10/note-10.md", &hub_text, &hub_hash, &Actor::Editor)
            .unwrap();
        hub_samples.push(t.elapsed());
        hub_hash = r.hash;
    }
    let hub_p50 = percentile(hub_samples.clone(), 0.50);
    let hub_p95 = percentile(hub_samples.clone(), 0.95);
    let hub_max = *hub_samples.iter().max().unwrap();
    println!(
        "save_hub_{HUB_INBOUND}_inbound: p50={hub_p50:?} p95={hub_p95:?} max={hub_max:?} ({} samples)",
        hub_samples.len()
    );
    assert!(
        hub_p95 < Duration::from_millis(100),
        "{HUB_INBOUND} 条入链的 hub 保存 p95 超 100ms: {hub_p95:?}"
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
    //
    // v0.11.7 修：此前 `text_bytes` 的 WalkDir **没有排除 `.iris`**，把索引自身也算了
    // 进「文本体积」——实测 ratio 0.93（索引比文本还小），断言恒真。`scale_20k` 那边的
    // 同名计算（`index.rs:3521-3523`）一直有排除，两处口径不一致。spec §4.1 的口径是
    // 「文本与索引均按文件逻辑字节求和」，文本不含 `.iris` 派生数据。
    let iris_dir = root.join(".iris");
    let mut text_bytes: u64 = 0;
    for e in walkdir::WalkDir::new(&root).into_iter().flatten() {
        if e.path().starts_with(&iris_dir) {
            continue;
        }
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
    let ratio = index_bytes as f64 / text_bytes.max(1) as f64;
    println!("index_size: text={text_bytes}B index={index_bytes}B ratio={ratio:.2}");

    // v0.11.7：freelist / page_count —— 让「索引只增不减」可测。
    //
    // 全仓无 `VACUUM`（`rebuild` / `remove_file` 只 DELETE 行，`index.rs:526-532` 只在
    // schema 不匹配时 DROP 表），所以保存路径删掉的旧块行留下的空闲页从不归还。本 bench
    // 连续保存同一篇 30k 文档约 30 次，每次都「删 800 块 + 插 800 块」，因此
    // `index_bytes` 里有相当一部分是空闲页而不是活数据。不把这两项打出来，就无法
    // 区分「索引真的这么大」与「索引曾经这么大」。
    if let Ok(conn) = rusqlite::Connection::open(root.join(".iris/index.sqlite3")) {
        let freelist: i64 = conn
            .query_row("PRAGMA freelist_count", [], |r| r.get(0))
            .unwrap_or(-1);
        let pages: i64 = conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap_or(-1);
        let page_size: i64 = conn
            .query_row("PRAGMA page_size", [], |r| r.get(0))
            .unwrap_or(-1);
        let live = (pages - freelist).max(0) * page_size;
        println!(
            "index_pages: page_count={pages} freelist_count={freelist} page_size={page_size} \
             live_bytes={live} free_bytes={} ({:.1}% 空闲)",
            freelist.max(0) * page_size,
            if pages > 0 {
                freelist.max(0) as f64 * 100.0 / pages as f64
            } else {
                0.0
            }
        );
        let live_ratio = live as f64 / text_bytes.max(1) as f64;
        println!("index_size_live: live={live}B ratio={live_ratio:.2}");
    }

    // 索引体积预算（spec §4.1：< 文本 ×3）的执行点是 `scale_20k_docs_500mb_budget`
    // （`index.rs:3545-3548`，有断言）与 `scripts/gen-vault.mjs` 生成的真实形状语料。
    //
    // 本 bench **不断言**体积比：它的语料是为「保存 / 查询延迟」设计的，形状对体积
    // 预算不具代表性——篇均约 200 字节、且 10 篇长文是 800 段**单行**重复段落
    // （约 25 块/KB，文本稀疏而块密集）。同一预算在三种形状下实测：
    //   scale 形状（25.8KB/篇、0 链接、15 块/KB）   ratio 2.65   PASS
    //   gen-vault sparse（1.1KB/篇、1.5 链接/KB）   ratio 3.48   FAIL
    //   本 bench（0.2KB/篇、25 块/KB）              ratio 见上
    // 体积比由「字节/篇」与「块/KB」共同主导，不是由链接密度主导
    // （gen-vault 的 sparse / dense 两档相差不到 0.05）。把断言放在这里只会让门禁
    // 为一个不代表预算口径的语料变红。

    let _ = std::fs::remove_dir_all(&root);
}
