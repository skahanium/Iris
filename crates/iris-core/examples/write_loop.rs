//! 崩溃注入测试用写入循环（S2 §4.6）。
//!
//! 用法：
//!   write_loop <vault_root> <rel_path>   循环写入 1MB 固定内容（原子写入闸门）
//!   write_loop --purge <vault_root>      立即清理 `.iris/tmp/` 全部临时文件
//!   write_loop --verify-index <root>     打开索引并全量重建，校验可重建（S5 崩溃注入）
//!   write_loop --write-once <root> <rel> <bytes>  单次条件写入（磁盘满等失败路径检查）
//!   write_loop --session-loop <root> <rel>        会话级循环保存（应用级崩溃注入代理）
//!   write_loop --open-once <root>                 计时：打开 vault（扫描+对账+监听）

use std::io::Write as _;
use std::time::Duration;

use iris_core::model::Actor;
use iris_core::write::{cleanup_temp_files, cleanup_temp_files_older_than, write_doc};

fn trace_write(path: &str, hash: &str) {
    let Ok(trace) = std::env::var("IRIS_WRITE_TRACE") else {
        return;
    };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(trace)
    {
        let _ = writeln!(f, "{{\"path\":\"{path}\",\"hash\":\"{hash}\"}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--hash") {
        let bytes = std::fs::read(&args[2]).expect("读取失败");
        println!("{}", blake3::hash(&bytes).to_hex());
        return;
    }
    if args.get(1).map(String::as_str) == Some("--purge") {
        cleanup_temp_files_older_than(&args[2], Duration::ZERO);
        return;
    }
    if args.get(1).map(String::as_str) == Some("--cleanup-production") {
        cleanup_temp_files(&args[2]);
        return;
    }
    if args.get(1).map(String::as_str) == Some("--open-once") {
        let root = &args[2];
        let t0 = std::time::Instant::now();
        let mut session = iris_core::session::Session::new();
        let info = session.open_vault(root).expect("打开失败");
        let status = session.index_status().expect("状态失败");
        println!(
            "open_ms={} docs={} blocks={}",
            t0.elapsed().as_millis(),
            info.docs.len(),
            status.blocks
        );
        return;
    }
    if args.get(1).map(String::as_str) == Some("--session-loop") {
        // 应用级代理：完整会话栈（写闸门 + 索引 + 监听）循环保存
        let root = &args[2];
        let rel = &args[3];
        let mut session = iris_core::session::Session::new();
        session.open_vault(root).expect("打开 vault 失败");
        let content = "A".repeat(1024 * 1024);
        let mut hash = std::fs::read(format!("{root}/{rel}"))
            .ok()
            .map(|b| blake3::hash(&b).to_hex().to_string());
        loop {
            match session.save_doc(rel, &content, hash.as_deref().unwrap_or(""), &Actor::User) {
                Ok(r) => {
                    trace_write(rel, &r.hash);
                    hash = Some(r.hash);
                }
                Err(e) => {
                    // 首轮文件不存在走 create
                    if hash.is_none() {
                        match session.create_doc(
                            "",
                            rel.strip_suffix(".md").unwrap_or(rel),
                            &content,
                        ) {
                            Ok((_, r)) => {
                                trace_write(rel, &r.hash);
                                hash = Some(r.hash);
                            }
                            Err(e2) => panic!("创建失败: {}", e2.code()),
                        }
                    } else {
                        panic!("保存失败: {}", e.code());
                    }
                }
            }
        }
    }
    if args.get(1).map(String::as_str) == Some("--write-once") {
        let root = &args[2];
        let rel = &args[3];
        let bytes: usize = args[4].parse().expect("bytes");
        let content = "B".repeat(bytes);
        // 已存在则条件覆盖；失败路径按退出码 2 报告
        let current = std::fs::read(format!("{root}/{rel}"))
            .ok()
            .map(|b| blake3::hash(&b).to_hex().to_string());
        match write_doc(root, rel, &content, current.as_deref(), &Actor::User) {
            Ok(r) => {
                trace_write(rel, &r.hash);
                println!("write ok {}", r.hash)
            }
            Err(e) => {
                eprintln!("write failed: {}", e.code());
                std::process::exit(2);
            }
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("--verify-index") {
        let root = std::path::Path::new(&args[2]);
        let mut idx = iris_core::index::Indexer::open(root).expect("索引打开失败");
        let status = idx.rebuild(root, &mut |_, _| {}).expect("索引重建失败");
        println!(
            "index rebuild ok: docs={} blocks={}",
            status.docs, status.blocks
        );
        return;
    }
    let root = args.get(1).expect("用法：write_loop <root> <rel>");
    let rel = args.get(2).expect("用法：write_loop <root> <rel>");
    let content = "A".repeat(1024 * 1024);

    // 已有文件则从当前 hash 接力（Some=条件写入），否则新建（None=must-not-exist）
    let mut hash = std::fs::read(format!("{root}/{rel}"))
        .ok()
        .map(|bytes| blake3::hash(&bytes).to_hex().to_string());

    loop {
        let result =
            write_doc(root, rel, &content, hash.as_deref(), &Actor::User).expect("写入失败");
        trace_write(rel, &result.hash);
        hash = Some(result.hash);
    }
}
