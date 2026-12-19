//! 性能与规模测试集驱动（取代 perf-headless.sh / perf-views.sh 的测试名单）。
//!
//! `perf`（behavior 层，release 口径，单线程）：
//!   - cargo bench m0（save_30k / save_id_2k / save_hub_1000_inbound 的 p95 断言）
//!   - view_perf 2k 五项（limit:200 / 无 limit / backlinks / full DSL / tag）
//!   - search_2k_p95_budget + parse_perf（IR P95 ≤ 8ms）
//!   - blockIds 800 块墙钟（IRIS_PERF_TESTS=1 的 vitest 用例）
//! `scale`（heavy）：20k 规模 + 20k 视图三项 + 全量 #[ignore]。

use std::process::Command;

use crate::util;

fn cargo(root: &std::path::Path, args: &[&str]) -> i32 {
    let mut c = Command::new("cargo");
    c.current_dir(root).args(args);
    match c.status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("启动 cargo 失败：{e}");
            1
        }
    }
}

fn pnpm(root: &std::path::Path, args: &[&str], extra_env: &[(&str, &str)]) -> i32 {
    let mut c = Command::new("pnpm");
    c.current_dir(root).args(args);
    for (k, v) in extra_env {
        c.env(k, v);
    }
    match c.status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("启动 pnpm 失败：{e}");
            1
        }
    }
}

pub fn run_perf(_args: &[String]) -> i32 {
    let root = util::root();
    let mut bad = 0;
    // 1. 内核基准（m0：保存 p95 + 索引体积形状断言）
    println!("--- cargo bench -p iris-core --bench m0 ---");
    if cargo(
        &root,
        &["bench", "--locked", "-p", "iris-core", "--bench", "m0"],
    ) != 0
    {
        bad += 1;
    }
    // 2. view_perf 2k 五项
    println!("--- view_perf 2k ---");
    for t in [
        "view_query_2k_p50_p95",
        "view_query_no_limit_2k_p50_p95",
        "view_query_backlinks_2k_p50_p95",
        "view_query_full_dsl_2k_p50_p95",
        "tag_filter_2k_p50_p95",
    ] {
        if cargo(
            &root,
            &[
                "test",
                "--locked",
                "--release",
                "-p",
                "iris-core",
                "--test",
                "view_perf",
                t,
                "--",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ],
        ) != 0
        {
            bad += 1;
        }
    }
    // 3. service tests
    println!("--- search_2k_p95_budget ---");
    if cargo(
        &root,
        &[
            "test",
            "--locked",
            "--release",
            "-p",
            "iris-core",
            "--test",
            "search",
            "search_2k_p95_budget",
            "--",
            "--ignored",
            "--nocapture",
        ],
    ) != 0
    {
        bad += 1;
    }
    println!("--- parse_perf ---");
    if cargo(
        &root,
        &[
            "test",
            "--locked",
            "--release",
            "-p",
            "iris-core",
            "--test",
            "parse_perf",
            "--",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ],
    ) != 0
    {
        bad += 1;
    }
    // 3b. 崩溃注入 + 磁盘满（原 scripts/crash-write.sh + disk-full-check.sh）
    println!("--- crash_recovery（kill -9 注入，默认 10 轮）---");
    if std::env::var("IRIS_CRASH_ROUNDS").is_err() {
        unsafe { std::env::set_var("IRIS_CRASH_ROUNDS", "10") };
    }
    if cargo(
        &root,
        &[
            "test",
            "--locked",
            "-p",
            "iris-core",
            "--test",
            "crash_recovery",
            "--",
            "--ignored",
            "--nocapture",
        ],
    ) != 0
    {
        bad += 1;
    }
    println!("--- disk_full（macOS 8MB 小卷）---");
    if cargo(
        &root,
        &[
            "test",
            "--locked",
            "-p",
            "iris-core",
            "--test",
            "disk_full",
            "--",
            "--ignored",
            "--nocapture",
        ],
    ) != 0
    {
        bad += 1;
    }
    // 4. blockIds 800 块墙钟（原 IRIS_PERF_TESTS=1）
    println!("--- blockIds 800 块墙钟 ---");
    if pnpm(
        &root,
        &["vitest", "run", "src/editor/__tests__/blockIds.test.ts"],
        &[("IRIS_PERF_TESTS", "1")],
    ) != 0
    {
        bad += 1;
    }
    if bad == 0 {
        println!("无头性能门完成（2k 规模 + blockIds 800 块墙钟全绿）");
        0
    } else {
        eprintln!("性能门失败：{bad} 项");
        1
    }
}

pub fn run_scale(_args: &[String]) -> i32 {
    let root = util::root();
    let mut bad = 0;
    println!("--- 20k/500MB scale ---");
    if cargo(
        &root,
        &[
            "test",
            "--release",
            "-p",
            "iris-core",
            "--lib",
            "scale_20k_docs_500mb_budget",
            "--",
            "--ignored",
            "--nocapture",
        ],
    ) != 0
    {
        bad += 1;
    }
    println!("--- 20k views ---");
    for t in [
        "view_query_20k_p50_p95",
        "view_query_backlinks_20k_p50_p95",
        "view_query_no_limit_20k_p50_p95",
        "open_20k_and_verify_baseline",
    ] {
        if cargo(
            &root,
            &[
                "test",
                "--release",
                "-p",
                "iris-core",
                "--test",
                "view_perf",
                t,
                "--",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ],
        ) != 0
        {
            bad += 1;
        }
    }
    if bad == 0 {
        println!("规模门完成");
        0
    } else {
        eprintln!("规模门失败：{bad} 项");
        1
    }
}
