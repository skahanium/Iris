//! Iris 仓库门禁与工具（v0.12.21 大清理）。
//!
//! 取代 scripts/ 下的 shell/Python 门禁：唯一入口是 `cargo run -p xtask -- <cmd>`。
//! 子命令：
//!   gates --tier commit|behavior|release [--out <file>] [--version X.Y.Z]
//!   version-check [expected]
//!   boundaries
//!   doc-check
//!   doc-report [--limit N]
//!   design-check
//!   export-deps [--check|--force|--self-test]
//!   perf / scale / gen-vault / verify-merge

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print_help();
        return ExitCode::from(if args.is_empty() { 2 } else { 0 });
    }
    let cmd = args[0].as_str();
    let rest = &args[1..];
    let code = match cmd {
        "version-check" => xtask::version_check(rest),
        "gates" => xtask::gates(rest),
        "boundaries" => xtask::boundaries(rest),
        "doc-check" => xtask::doc_check(rest),
        "doc-report" => xtask::doc_report(rest),
        "design-check" => xtask::design_check(rest),
        "export-deps" => xtask::export_deps(rest),
        "perf" => xtask::perf(rest),
        "scale" => xtask::scale(rest),
        "gen-vault" => xtask::gen_vault(rest),
        "verify-merge" => xtask::verify_merge(rest),
        other => {
            eprintln!("未知子命令：{other}（cargo run -p xtask -- --help）");
            2
        }
    };
    ExitCode::from(code as u8)
}

fn print_help() {
    println!(
        "Iris xtask — 仓库门禁与工具\n\
         \n\
         用法：cargo run -p xtask -- <command> [args]\n\
         \n\
         命令：\n\
         \x20 gates --tier commit|behavior|release [--out <file>] [--version X.Y.Z]\n\
         \x20 version-check [expected]\n\
         \x20 boundaries\n\
         \x20 doc-check\n\
         \x20 doc-report [--limit N]\n\
         \x20 design-check\n\
         \x20 export-deps [--check|--force|--self-test]\n\
         \x20 perf | scale | gen-vault | verify-merge\n"
    );
}
