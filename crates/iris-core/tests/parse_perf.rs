//! parse / IR 成本（v0.12.0 收口）。
//!
//! ADR-0043 的重估触发线：**IR 重建在 3 万字文档上 P95 > 8ms**。这条线此前只是口头约定，
//! 本测试把它变成机械断言——超线即红，由 `xtask perf`（发布门「基准可编译」
//! 步骤）显式运行。
//!
//! 显式运行：`cargo test --locked --release -p iris-core --test parse_perf -- --ignored --nocapture --test-threads=1`
//!
//! 口径：IR 成本取 `parser::parse_stats().syntax_build_nanos` 的**本线程差值**（parse_doc
//! 内部对 `syntax::build::build` 计时累加），因此不受其它线程与测试并行污染。

use iris_core::parser::parse_stats;
use iris_core::syntax::build::parse_document;
use std::time::{Duration, Instant};

/// 与 perf 探针同构的 3 万字文档（标题 / 段落 / 强调 / 行内代码 / 链接 / 实体 / 列表 / 任务 / 引用 / 围栏）。
fn doc_30k() -> String {
    let mut doc = String::new();
    let mut i = 0usize;
    while doc.len() < 30_000 {
        doc.push_str(&format!(
            "## 小节 {i}\n\n段落文字 *强调* 与 `代码` 和 [链接](doc.md) 与 &amp; 实体。\n\n- 列表项 {i}\n- [ ] 任务\n\n> 引用\n\n```rust\nfn f() {{}}\n```\n\n"
        ));
        i += 1;
    }
    doc
}

fn percentile(xs: &mut [Duration], p: f64) -> Duration {
    xs.sort();
    let idx = (((xs.len() as f64) - 1.0) * p).round() as usize;
    xs[idx]
}

#[test]
#[ignore = "30k 字 parse / IR 成本；由 xtask perf 显式运行"]
fn parse_and_ir_cost_on_30k_doc() {
    let doc = doc_30k();
    let rounds = 20usize;
    let mut parse_times: Vec<Duration> = Vec::with_capacity(rounds);
    let mut ir_times: Vec<Duration> = Vec::with_capacity(rounds);
    let mut constructs = 0usize;
    let mut masks = 0usize;

    for _ in 0..rounds {
        let before = parse_stats();
        let started = Instant::now();
        let parsed = parse_document(&doc, true);
        parse_times.push(started.elapsed());
        let after = parse_stats();
        ir_times.push(Duration::from_nanos(
            after.syntax_build_nanos - before.syntax_build_nanos,
        ));
        constructs = parsed.syntax.as_ref().unwrap().constructs.len();
        masks = parsed.syntax.as_ref().unwrap().masks.len();
    }

    let parse_p50 = percentile(&mut parse_times, 0.50);
    let parse_p95 = percentile(&mut parse_times, 0.95);
    let ir_p50 = percentile(&mut ir_times, 0.50);
    let ir_p95 = percentile(&mut ir_times, 0.95);

    println!("文档字节数 = {}", doc.len());
    println!("constructs={constructs} masks={masks}");
    println!("parse_doc P50={parse_p50:?} P95={parse_p95:?}");
    println!("IR 构建 P50={ir_p50:?} P95={ir_p95:?}");

    // ADR-0043 重估触发线：IR 重建 3 万字 P95 > 8ms → 重新评估增量策略或退回逐层缓存方案。
    assert!(
        ir_p95 <= Duration::from_millis(8),
        "IR 重建 P95 {ir_p95:?} 超过 ADR-0043 重估触发线 8ms：需重新评估增量策略或退回逐层缓存方案"
    );
}
