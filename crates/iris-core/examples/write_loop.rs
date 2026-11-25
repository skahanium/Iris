//! 崩溃注入测试用写入循环（S2 §4.6）。
//!
//! 用法：
//!   write_loop <vault_root> <rel_path>   循环写入 1MB 固定内容（原子写入闸门）
//!   write_loop --purge <vault_root>      立即清理 `.iris/tmp/` 全部临时文件

use std::time::Duration;

use iris_core::model::Actor;
use iris_core::write::{cleanup_temp_files_older_than, write_doc};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--purge") {
        cleanup_temp_files_older_than(&args[2], Duration::ZERO);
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
        hash = Some(result.hash);
    }
}
