//! 性能与规模测试集驱动 + 记录与对拍（取代 perf-headless.sh / perf-views.sh 的测试名单）。
//!
//! `perf`（behavior 层，release 口径，单线程）。blockIds 800 块的**计数**断言已并入
//! 默认 `pnpm test`（v0.12.18 把墙钟改为确定性计数，debt G23），不再在此重复。
//!
//!   - cargo bench m0（save_30k / save_id_2k / save_hub_1000_inbound 的 p95 断言）
//!   - view_perf 2k 五项（limit:200 / 无 limit / backlinks / full DSL / tag）
//!   - search_2k_p95_budget + parse_perf（IR P95 ≤ 8ms）
//!   - crash_recovery（kill -9 注入）+ disk_full（macOS 8MB 小卷）
//!
//! `scale`（heavy）：20k 规模 + 20k 视图三项 + 20k 首开 / verify / rebuild 基线。
//!
//! v0.13.4（M6-9）：两个子命令都写一份**可对拍记录**（`--out`，缺省落
//! `target/iris-evidence/{perf,scale}-<tree>.txt`；拒覆盖已入库文件），并可用
//! `--compare <上一次记录>` 机械判定「同一 tree 两次测量一致」——verdict 段必须零 diff
//! （含项集差异），数值漂移只记录（时间量 `>10%` 标注 `drift_over_10pct`，不判失败）。
//! 用例名单、命令、顺序与退出码语义与 v0.13.3 逐字一致；本阶段**不改任何断言**。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::util;

/// 记录项的分级：只用于记录口径，**不参与判定**（判定仍只用例退出码）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    /// spec §4.1 硬门槛（超出即缺陷）。
    Hard,
    /// spec §4.1 记录线 / 只记录不判缺陷。
    Record,
    /// spec §4.2 目标线（只记录趋势）。
    Target,
    /// 健壮性用例（崩溃注入 / 磁盘满），非性能项。
    Robustness,
}

impl Tier {
    fn as_str(self) -> &'static str {
        match self {
            Tier::Hard => "hard",
            Tier::Record => "record",
            Tier::Target => "target",
            Tier::Robustness => "robustness",
        }
    }
}

/// 一个测量用例：名字 + 分级 + 预算文本 + cargo 参数（与 v0.13.3 逐字一致）。
pub struct Case {
    pub name: &'static str,
    pub tier: Tier,
    pub budget: &'static str,
    pub args: Vec<String>,
    /// 仅在环境变量未设置时注入（v0.13.3 用 `set_var` 实现的等价物）。
    pub env_default: Vec<(&'static str, &'static str)>,
}

pub struct CaseResult {
    pub name: &'static str,
    pub tier: Tier,
    pub budget: &'static str,
    /// `pass` / `fail`（无头用例来自退出码）；GUI 装置另有 `observed` / `unavailable`。
    pub verdict: String,
    pub exit: i32,
    /// 从输出里 best-effort 抽出的 `key=value`（抽不到不算失败）。
    pub metrics: Vec<(String, String)>,
    pub stdout: String,
    pub stderr: String,
}

/// 一次运行的记录（`[meta]` / `[items]` / `[raw]` / `[verdicts]` 四段）。
pub struct Record {
    pub tool: String,
    pub args: Vec<String>,
    pub tree: String,
    pub date: String,
    pub machine: String,
    pub rustc: String,
    pub profile: String,
    pub status: String,
    pub notes: Vec<String>,
    pub items: Vec<CaseResult>,
}

/// 上一次记录里对拍需要的部分。
#[derive(Debug, Default, PartialEq)]
pub struct PrevRecord {
    pub tree: String,
    pub verdicts: Vec<(String, String)>,
    pub metrics: BTreeMap<String, Vec<(String, String)>>,
}

fn arg(s: &str) -> String {
    s.to_string()
}

fn perf_cases() -> Vec<Case> {
    let view = |name: &'static str, budget: &'static str| Case {
        name,
        tier: Tier::Hard,
        budget,
        args: vec![
            arg("test"),
            arg("--locked"),
            arg("--release"),
            arg("-p"),
            arg("iris-core"),
            arg("--test"),
            arg("view_perf"),
            arg(name),
            arg("--"),
            arg("--ignored"),
            arg("--nocapture"),
            arg("--test-threads=1"),
        ],
        env_default: vec![],
    };
    vec![
        Case {
            name: "bench_m0",
            tier: Tier::Hard,
            budget: "save_30k / save_id_2k / save_hub_1000_inbound p95<100ms",
            args: vec![
                arg("bench"),
                arg("--locked"),
                arg("-p"),
                arg("iris-core"),
                arg("--bench"),
                arg("m0"),
            ],
            env_default: vec![],
        },
        view("view_query_2k_p50_p95", "2k cold/p95<50ms"),
        view(
            "view_query_no_limit_2k_p50_p95",
            "2k 无 limit cold/p95<50ms",
        ),
        view("view_query_backlinks_2k_p50_p95", "2k 反链 cold/p95<50ms"),
        view("view_query_full_dsl_2k_p50_p95", "2k 全量 DSL p95<50ms"),
        view("tag_filter_2k_p50_p95", "2k tag: p95<50ms"),
        Case {
            name: "search_2k_p95_budget",
            tier: Tier::Hard,
            budget: "2k 首次结果 <50ms（长查询）/ <100ms（1–2 标量短查询）",
            args: vec![
                arg("test"),
                arg("--locked"),
                arg("--release"),
                arg("-p"),
                arg("iris-core"),
                arg("--test"),
                arg("search"),
                arg("search_2k_p95_budget"),
                arg("--"),
                arg("--ignored"),
                arg("--nocapture"),
            ],
            env_default: vec![],
        },
        Case {
            name: "parse_perf",
            tier: Tier::Hard,
            budget: "30k 字 IR P95≤8ms（ADR-0043 重估线）",
            args: vec![
                arg("test"),
                arg("--locked"),
                arg("--release"),
                arg("-p"),
                arg("iris-core"),
                arg("--test"),
                arg("parse_perf"),
                arg("--"),
                arg("--ignored"),
                arg("--nocapture"),
                arg("--test-threads=1"),
            ],
            env_default: vec![],
        },
        Case {
            name: "crash_recovery",
            tier: Tier::Robustness,
            budget: "kill -9 注入（默认 10 轮）无数据丢失",
            args: vec![
                arg("test"),
                arg("--locked"),
                arg("-p"),
                arg("iris-core"),
                arg("--test"),
                arg("crash_recovery"),
                arg("--"),
                arg("--ignored"),
                arg("--nocapture"),
            ],
            env_default: vec![("IRIS_CRASH_ROUNDS", "10")],
        },
        Case {
            name: "disk_full",
            tier: Tier::Robustness,
            budget: "macOS 8MB 小卷：失败路径零半截产物",
            args: vec![
                arg("test"),
                arg("--locked"),
                arg("-p"),
                arg("iris-core"),
                arg("--test"),
                arg("disk_full"),
                arg("--"),
                arg("--ignored"),
                arg("--nocapture"),
            ],
            env_default: vec![],
        },
    ]
}

fn scale_cases() -> Vec<Case> {
    let view = |name: &'static str, budget: &'static str| Case {
        name,
        tier: Tier::Record,
        budget,
        args: vec![
            arg("test"),
            arg("--release"),
            arg("-p"),
            arg("iris-core"),
            arg("--test"),
            arg("view_perf"),
            arg(name),
            arg("--"),
            arg("--ignored"),
            arg("--nocapture"),
            arg("--test-threads=1"),
        ],
        env_default: vec![],
    };
    vec![
        Case {
            name: "scale_20k_docs_500mb_budget",
            tier: Tier::Record,
            budget: "20k 篇 / 500MB + .iris < 文本 ×3（用例内断言）",
            args: vec![
                arg("test"),
                arg("--release"),
                arg("-p"),
                arg("iris-core"),
                arg("--lib"),
                arg("scale_20k_docs_500mb_budget"),
                arg("--"),
                arg("--ignored"),
                arg("--nocapture"),
            ],
            env_default: vec![],
        },
        view("view_query_20k_p50_p95", "20k 记录线 cold/p95<200ms"),
        view(
            "view_query_backlinks_20k_p50_p95",
            "20k 反链记录线 cold/p95<200ms",
        ),
        view(
            "view_query_no_limit_20k_p50_p95",
            "20k 无 limit 记录线 200ms（5000 行上限，truncated）",
        ),
        view(
            "open_20k_and_verify_baseline",
            "只记录：首开 / 重开 / verify / rebuild（无断言）",
        ),
    ]
}

fn run_case(root: &Path, case: &Case) -> CaseResult {
    let mut c = Command::new("cargo");
    c.current_dir(root).args(&case.args);
    for (k, v) in &case.env_default {
        if std::env::var(k).is_err() {
            c.env(k, v);
        }
    }
    match c.output() {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).to_string();
            let stderr = String::from_utf8_lossy(&o.stderr).to_string();
            let exit = o.status.code().unwrap_or(1);
            let metrics = extract_metrics(&format!("{stdout}\n{stderr}"));
            CaseResult {
                name: case.name,
                tier: case.tier,
                budget: case.budget,
                verdict: if exit == 0 {
                    "pass".into()
                } else {
                    "fail".into()
                },
                exit,
                metrics,
                stdout,
                stderr,
            }
        }
        Err(e) => CaseResult {
            name: case.name,
            tier: case.tier,
            budget: case.budget,
            verdict: "fail".into(),
            exit: 1,
            metrics: Vec::new(),
            stdout: String::new(),
            stderr: format!("启动 cargo 失败：{e}\n"),
        },
    }
}

/// 回显一个用例：子 stdout → 自身 stdout、子 stderr → 自身 stderr
/// （保持 gates `is_strict` 对 `warning:` 行的判定不变）。
fn print_case(r: &CaseResult) {
    println!("\n=== {}（tier={}）===", r.name, r.tier.as_str());
    if !r.stdout.is_empty() {
        print!("{}", r.stdout);
        if !r.stdout.ends_with('\n') {
            println!();
        }
    }
    if !r.stderr.is_empty() {
        eprint!("{}", r.stderr);
        if !r.stderr.ends_with('\n') {
            eprintln!();
        }
    }
    if r.exit == 0 {
        println!("--- {}: PASS", r.name);
    } else {
        println!("--- {}: FAIL (exit {})", r.name, r.exit);
    }
}

/// 从输出里 best-effort 抽 `key=value`（数值 + 可选单位）；同名键保留首次出现。
///
/// 行首带标签（`save_hub_1000_inbound: p50=… p95=…`）时改抽 `标签.key=value`：
/// bench 里三个保存形态各打一行 `p50` / `p95`，不加前缀会被首个形态占位，
/// hub-note 形态就拿不到可对拍的数值。
pub fn extract_metrics(text: &str) -> Vec<(String, String)> {
    let kv = regex::Regex::new(
        r"([A-Za-z_][A-Za-z0-9_]*)=([0-9]+(?:\.[0-9]+)?(?:ms|µs|ns|s|KB|MB|GB|B)?)",
    )
    .unwrap();
    let label = regex::Regex::new(r"^([A-Za-z_][A-Za-z0-9_]*):").unwrap();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        // 只认「标签: 指标」形态：`p95=1.4ms` 这类行首标识符后面是 `=`，正则要求 `:`，不会误判。
        let prefix = label.captures(line.trim_start()).map(|c| c[1].to_string());
        for cap in kv.captures_iter(line) {
            let k = match &prefix {
                Some(l) => format!("{l}.{}", &cap[1]),
                None => cap[1].to_string(),
            };
            let v = cap[2].to_string();
            if seen.insert(k.clone()) {
                out.push((k, v));
            }
        }
    }
    out
}

/// 解析一个指标值：`(数值, 是否时间量)`；无法解析返回 `None`。
pub fn parse_metric(v: &str) -> Option<(f64, bool)> {
    for unit in ["ms", "µs", "ns", "KB", "MB", "GB", "s", "B"] {
        if let Some(num) = v.strip_suffix(unit) {
            let is_time = matches!(unit, "ms" | "µs" | "ns" | "s");
            return num.parse::<f64>().ok().map(|n| (n, is_time));
        }
    }
    v.parse::<f64>().ok().map(|n| (n, false))
}

fn sh(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn render(rec: &Record) -> String {
    let mut s = String::new();
    s.push_str("[meta]\n");
    for (k, v) in [
        ("tool", rec.tool.as_str()),
        ("args", rec.args.join(" ").as_str()),
        ("tree", rec.tree.as_str()),
        ("date", rec.date.as_str()),
        ("machine", rec.machine.as_str()),
        ("rustc", rec.rustc.as_str()),
        ("profile", rec.profile.as_str()),
        ("status", rec.status.as_str()),
    ] {
        s.push_str(&format!("{k}={v}\n"));
    }
    for n in &rec.notes {
        s.push_str(&format!("note={n}\n"));
    }
    s.push_str("\n[items]\n");
    for it in &rec.items {
        let metrics = it
            .metrics
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        s.push_str(&format!(
            "item={} tier={} budget={} verdict={} exit={} metrics={}\n",
            it.name,
            it.tier.as_str(),
            it.budget,
            it.verdict,
            it.exit,
            metrics
        ));
    }
    s.push_str("\n[raw]\n");
    for it in &rec.items {
        s.push_str(&format!("--- case {} stdout ---\n", it.name));
        s.push_str(&it.stdout);
        if !it.stdout.ends_with('\n') {
            s.push('\n');
        }
        s.push_str(&format!("--- case {} stderr ---\n", it.name));
        s.push_str(&it.stderr);
        if !it.stderr.ends_with('\n') {
            s.push('\n');
        }
    }
    s.push_str("\n[verdicts]\n");
    for it in &rec.items {
        s.push_str(&format!("v {} {}\n", it.name, it.verdict));
    }
    s
}

/// 解析上一次记录：只取对拍需要的 `tree` / 每项 metrics / verdict 段。
pub fn parse_record(text: &str) -> PrevRecord {
    let mut prev = PrevRecord::default();
    let mut section = "";
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            section = t;
            continue;
        }
        match section {
            "[meta]" => {
                if let Some(v) = t.strip_prefix("tree=") {
                    prev.tree = v.to_string();
                }
            }
            "[items]" => {
                let Some(rest) = t.strip_prefix("item=") else {
                    continue;
                };
                let Some(name) = rest.split_whitespace().next() else {
                    continue;
                };
                let m = t
                    .find("metrics=")
                    .map(|i| &t[i + "metrics=".len()..])
                    .unwrap_or("");
                let pairs = m
                    .split_whitespace()
                    .filter_map(|tok| tok.split_once('='))
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
                prev.metrics.insert(name.to_string(), pairs);
            }
            "[verdicts]" => {
                let mut it = t.split_whitespace();
                if it.next() == Some("v")
                    && let (Some(n), Some(v)) = (it.next(), it.next())
                {
                    prev.verdicts.push((n.to_string(), v.to_string()));
                }
            }
            _ => {}
        }
    }
    prev
}

/// 对拍结果：verdict 差异（含项集差异）与数值漂移。
#[derive(Debug, Default, PartialEq)]
pub struct Compare {
    pub verdict_diffs: Vec<String>,
    pub drift: Vec<String>,
}

impl Compare {
    fn consistent(&self) -> bool {
        self.verdict_diffs.is_empty()
    }
}

pub fn compare(prev: &PrevRecord, cur: &Record) -> Compare {
    let mut out = Compare::default();
    let cur_verdicts: BTreeMap<&str, &str> = cur
        .items
        .iter()
        .map(|it| (it.name, it.verdict.as_str()))
        .collect();
    let prev_verdicts: BTreeMap<&str, &str> = prev
        .verdicts
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    for (name, pv) in &prev_verdicts {
        match cur_verdicts.get(name) {
            None => out
                .verdict_diffs
                .push(format!("项集差异：{name} 只在上一次记录里（verdict={pv}）")),
            Some(cv) if cv != pv => out
                .verdict_diffs
                .push(format!("判定不一致：{name} 上一次={pv} 本次={cv}")),
            Some(_) => {}
        }
    }
    for name in cur_verdicts.keys() {
        if !prev_verdicts.contains_key(name) {
            out.verdict_diffs
                .push(format!("项集差异：{name} 只在本次记录里"));
        }
    }
    for it in &cur.items {
        let Some(old) = prev.metrics.get(it.name) else {
            continue;
        };
        let old_map: BTreeMap<&str, &str> =
            old.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        for (k, v) in &it.metrics {
            let Some(ov) = old_map.get(k.as_str()) else {
                continue;
            };
            if *ov == v.as_str() {
                continue;
            }
            let line = match (parse_metric(ov), parse_metric(v)) {
                (Some((o, is_time)), Some((n, _))) if o > 0.0 => {
                    let pct = (n - o) / o * 100.0;
                    let flag = if is_time && pct.abs() > 10.0 {
                        " drift_over_10pct"
                    } else {
                        ""
                    };
                    format!(
                        "drift {}/{} {} → {} ({:+.1}%){flag}",
                        it.name, k, ov, v, pct
                    )
                }
                _ => format!("drift {}/{} {} → {}", it.name, k, ov, v),
            };
            out.drift.push(line);
        }
    }
    out
}

struct Opts {
    out: Option<PathBuf>,
    compare: Option<PathBuf>,
    gui: Option<GuiOpts>,
}

/// `perf --gui` 的可选项。
#[derive(Clone, Debug, PartialEq)]
pub struct GuiOpts {
    pub profile: String,
    pub links: String,
    pub keys: usize,
    pub strict: bool,
}

impl Default for GuiOpts {
    fn default() -> Self {
        GuiOpts {
            profile: "release".into(),
            links: "sparse".into(),
            keys: 100,
            strict: false,
        }
    }
}

fn usage(tool: &str, gui_allowed: bool) -> String {
    let gui = if gui_allowed {
        "\n--gui [--strict] [--profile debug|release] [--links sparse|dense] [--keys N]\n\
         \x20         GUI 测量装置（macOS）：真实击键驱动既有 in-app 探针；不进发布门、不进 CI\n\
         \x20         --strict 只断言冷启动 / 内存 / 输入 P95 三项硬门槛，永不判 paint 与 frame_proxy"
    } else {
        ""
    };
    format!(
        "用法：cargo run -p xtask -- {tool} [--out <记录文件>] [--compare <上一次记录>]{gui}\n\
         \n\
         --out      写记录（缺省 target/iris-evidence/{tool}-<tree>.txt；拒覆盖已入库文件）\n\
         --compare  与上一次记录对拍：verdict 段必须零 diff（含项集），数值漂移只记录\n\
         \n\
         同一 tree 两次测量一致的口径：verdict 段零 diff；时间量漂移 >10% 标注 drift_over_10pct，不判失败。"
    )
}

/// 解析 argv：未知参数 / 缺值一律报错（fail-closed），`-h` / `--help` 打印用法。
fn parse_args(tool: &str, args: &[String], gui_allowed: bool) -> Result<Option<Opts>, String> {
    let mut opts = Opts {
        out: None,
        compare: None,
        gui: None,
    };
    let mut gui = GuiOpts::default();
    let mut gui_on = false;
    let mut gui_touched = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--out" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("--out 需要路径".into());
                };
                opts.out = Some(PathBuf::from(p));
            }
            "--compare" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("--compare 需要上一次记录的路径".into());
                };
                opts.compare = Some(PathBuf::from(p));
            }
            "--gui" | "--strict" | "--profile" | "--links" | "--keys" if !gui_allowed => {
                return Err(format!("未知参数：{a}（{tool} 不支持 GUI 测量装置）"));
            }
            "--gui" => gui_on = true,
            "--strict" => {
                gui.strict = true;
                gui_touched = true;
            }
            "--profile" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("--profile 需要 debug | release".into());
                };
                if v != "debug" && v != "release" {
                    return Err(format!("--profile 只接受 debug | release（当前：{v}）"));
                }
                gui.profile = v.clone();
                gui_touched = true;
            }
            "--links" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("--links 需要 sparse | dense".into());
                };
                if v != "sparse" && v != "dense" {
                    return Err(format!("--links 只接受 sparse | dense（当前：{v}）"));
                }
                gui.links = v.clone();
                gui_touched = true;
            }
            "--keys" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("--keys 需要整数".into());
                };
                let n: usize = v
                    .parse()
                    .map_err(|_| format!("--keys 需要整数（当前：{v}）"))?;
                if n < 20 {
                    return Err("--keys 至少 20（样本过少算不出 P95）".into());
                }
                gui.keys = n;
                gui_touched = true;
            }
            "-h" | "--help" => {
                println!("{}", usage(tool, gui_allowed));
                return Ok(None);
            }
            other => return Err(format!("未知参数：{other}")),
        }
        i += 1;
    }
    if gui_touched && !gui_on {
        return Err("--strict / --profile / --links / --keys 只能与 --gui 同用".into());
    }
    if gui_on {
        opts.gui = Some(gui);
    }
    Ok(Some(opts))
}

fn resolve_out(
    root: &Path,
    file_prefix: &str,
    tree: &str,
    out: Option<PathBuf>,
) -> Result<PathBuf, String> {
    let path = out.unwrap_or_else(|| {
        root.join("target/iris-evidence")
            .join(format!("{file_prefix}-{tree}.txt"))
    });
    let abs = if path.is_absolute() {
        path
    } else {
        root.join(path)
    };
    if crate::gates::is_git_tracked(root, &abs) {
        return Err(format!(
            "拒绝覆盖已入库文件：{}（记录只能落在未跟踪路径，如 target/iris-evidence/）",
            abs.display()
        ));
    }
    Ok(abs)
}

struct Prepared {
    tree: String,
    out_path: PathBuf,
    prev: Option<PrevRecord>,
}

/// 落点与对拍前置：解析 tree、拒覆盖已入库文件、读上一次记录并拒跨 tree 对拍。
fn prepare(root: &Path, file_prefix: &str, opts: &Opts) -> Result<Prepared, i32> {
    let tree = crate::gates::git_tree(root).unwrap_or_else(|| "unknown".into());
    let out_path = match resolve_out(root, file_prefix, &tree, opts.out.clone()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return Err(2);
        }
    };
    let prev = match &opts.compare {
        None => None,
        Some(p) => {
            let abs = if p.is_absolute() {
                p.clone()
            } else {
                root.join(p)
            };
            if abs == out_path {
                eprintln!("--compare 与 --out 指向同一文件：{}", abs.display());
                return Err(2);
            }
            match std::fs::read_to_string(&abs) {
                Err(e) => {
                    eprintln!("读不到上一次记录 {}：{e}", abs.display());
                    return Err(2);
                }
                Ok(t) => {
                    let parsed = parse_record(&t);
                    if parsed.tree != tree {
                        eprintln!(
                            "--compare 跨 tree 对拍被拒绝：上一次 tree={} 本次 tree={}",
                            parsed.tree, tree
                        );
                        return Err(2);
                    }
                    Some(parsed)
                }
            }
        }
    };
    Ok(Prepared {
        tree,
        out_path,
        prev,
    })
}

/// 写记录 + 与上一次记录对拍；返回最终退出码。
fn finish(prepared: &Prepared, record: &Record, base_code: i32) -> i32 {
    let text = render(record);
    if let Some(parent) = prepared.out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(&prepared.out_path, &text) {
        eprintln!("写记录失败 {}：{e}", prepared.out_path.display());
        return 1;
    }
    println!("\n记录：{}", prepared.out_path.display());
    let mut code = base_code;
    if let Some(prev) = &prepared.prev {
        let cmp = compare(prev, record);
        println!("\n=== 对拍（--compare）===");
        if cmp.consistent() {
            println!("verdict 段零 diff（项集与判定一致）");
        } else {
            for d in &cmp.verdict_diffs {
                eprintln!("{d}");
            }
            eprintln!("两次测量的项集 / 判定不一致");
            code = 1;
        }
        if cmp.drift.is_empty() {
            println!("数值无漂移");
        } else {
            for d in &cmp.drift {
                println!("{d}");
            }
        }
    }
    code
}

fn machine_line() -> String {
    format!(
        "{} / {}",
        sh("sysctl", &["-n", "machdep.cpu.brand_string"]),
        sh("sw_vers", &["-productVersion"])
    )
}

fn run_suite(
    root: &Path,
    tool: &str,
    args: &[String],
    opts: &Opts,
    cases: Vec<Case>,
    notes: Vec<String>,
) -> i32 {
    let prepared = match prepare(root, tool, opts) {
        Ok(p) => p,
        Err(c) => return c,
    };
    let mut items = Vec::with_capacity(cases.len());
    for case in &cases {
        let result = run_case(root, case);
        print_case(&result);
        items.push(result);
    }
    let failed = items.iter().filter(|r| r.exit != 0).count();
    let record = Record {
        tool: format!("xtask {tool}"),
        args: args.to_vec(),
        tree: prepared.tree.clone(),
        date: sh("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]),
        machine: machine_line(),
        rustc: sh("rustc", &["-V"]),
        profile: "release".into(),
        status: if failed == 0 { "complete" } else { "failed" }.into(),
        notes,
        items,
    };
    if failed == 0 {
        println!(
            "{}完成（{} 项全绿）",
            if tool == "perf" {
                "无头性能门"
            } else {
                "规模门"
            },
            record.items.len()
        );
    } else {
        eprintln!(
            "{}失败：{failed} 项",
            if tool == "perf" {
                "性能门"
            } else {
                "规模门"
            }
        );
    }
    finish(&prepared, &record, if failed == 0 { 0 } else { 1 })
}

// ───────────────────────── GUI 测量装置（`xtask perf --gui`） ─────────────────────────

/// 进程守卫：任何退出路径都杀掉被测应用，不留孤儿进程。
struct ChildGuard(std::process::Child);

impl ChildGuard {
    fn pid(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn_app(
    app: &Path,
    vault: &Path,
    doc: &str,
    evidence: &Path,
    audit: &Path,
    extra: &[(&str, &str)],
    log: &Path,
) -> std::io::Result<ChildGuard> {
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let err = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let mut c = Command::new(app);
    c.env("IRIS_TEST_HOOK", "1")
        .env("IRIS_TEST_VAULT", vault)
        .env("IRIS_TEST_DOC", doc)
        .env("IRIS_EVIDENCE_DIR", evidence)
        .env("IRIS_AUDIT_DIR", audit)
        .stdout(out)
        .stderr(err);
    for (k, v) in extra {
        c.env(k, v);
    }
    Ok(ChildGuard(c.spawn()?))
}

fn read_markers(path: &Path) -> Vec<serde_json::Value> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .collect()
}

fn count_step(markers: &[serde_json::Value], step: &str) -> usize {
    markers
        .iter()
        .filter(|m| m.get("step").and_then(|s| s.as_str()) == Some(step))
        .count()
}

fn wait_marker(path: &Path, step: &str, count: usize, timeout: Duration) -> bool {
    let started = std::time::Instant::now();
    loop {
        if count_step(&read_markers(path), step) >= count {
            return true;
        }
        if started.elapsed() > timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn step_samples(markers: &[serde_json::Value], step: &str) -> Vec<f64> {
    markers
        .iter()
        .filter(|m| m.get("step").and_then(|s| s.as_str()) == Some(step))
        .filter_map(|m| {
            m.get("data")
                .and_then(|d| d.get("ms"))
                .and_then(|v| v.as_f64())
        })
        .collect()
}

/// P95 口径与旧脚本一致：升序后取 `vals[int((len-1)*0.95)]`。
pub fn p95(mut xs: Vec<f64>) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(xs[(xs.len() - 1) * 95 / 100])
}

/// 样本数不足 `min` 时返回 `None`（记 `unavailable`，不写假数字）；够数才按既有 P95 口径取值。
fn gated_p95(samples: Vec<f64>, min: usize, label: &str) -> Option<f64> {
    if samples.len() >= min {
        return p95(samples);
    }
    eprintln!(
        "{label} 样本不足（{} < {min}）：记 unavailable，不写假数字",
        samples.len()
    );
    None
}

/// 进程树 RSS（KB）：`ps -axo pid,ppid,rss` 汇总 root_pid 及其全部后代。
fn process_tree_rss_kb(root_pid: u32) -> u64 {
    let Ok(out) = Command::new("ps").args(["-axo", "pid,ppid,rss"]).output() else {
        return 0;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rss: BTreeMap<u32, u64> = BTreeMap::new();
    let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let mut it = line.split_whitespace();
        let (Some(p), Some(pp), Some(r)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let (Ok(p), Ok(pp), Ok(r)) = (p.parse::<u32>(), pp.parse::<u32>(), r.parse::<u64>()) else {
            continue;
        };
        rss.insert(p, r);
        children.entry(pp).or_default().push(p);
    }
    let mut total = 0u64;
    let mut stack = vec![root_pid];
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    while let Some(p) = stack.pop() {
        if !seen.insert(p) {
            continue;
        }
        total += rss.get(&p).copied().unwrap_or(0);
        if let Some(cs) = children.get(&p) {
            stack.extend(cs.iter().copied());
        }
    }
    total
}

fn tail(path: &Path, lines: usize) -> String {
    let Ok(text) = std::fs::read_to_string(path) else {
        return String::new();
    };
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}

/// 硬门槛项的 verdict：`--strict` 才判（pass / fail），否则只记 `observed`；无值记 `unavailable`。
fn judged(strict: bool, value: Option<f64>, limit: f64) -> String {
    match value {
        None => "unavailable".into(),
        Some(_) if !strict => "observed".into(),
        Some(v) if v < limit => "pass".into(),
        Some(_) => "fail".into(),
    }
}

/// 目标线项的 verdict：永不判失败。
fn target_verdict(value: Option<f64>) -> String {
    if value.is_none() {
        "unavailable".into()
    } else {
        "observed".into()
    }
}

fn gui_item(
    name: &'static str,
    tier: Tier,
    budget: &'static str,
    verdict: String,
    metrics: Vec<(String, String)>,
    detail: String,
    log_tail: String,
) -> CaseResult {
    CaseResult {
        name,
        tier,
        budget,
        verdict,
        exit: 0,
        metrics,
        stdout: detail,
        stderr: log_tail,
    }
}

/// GUI 测量装置：冷启动 / 常驻内存 / 输入 P95（硬门槛）+ frame_proxy / paint（目标线）。
///
/// 复用既有 in-app 探针（`perf-probe` 特性 + `IRIS_TEST_*` + `test_config` / `test_marker`），
/// **不新增 IPC / 命令 / 事件**。真实击键走 `osascript`（合成事件不产生 Event Timing entry）。
/// 任何阶段失败都如实记 `unavailable` / `status=incomplete`，**不写假数字**。
fn run_gui(root: &Path, args: &[String], opts: &Opts, g: &GuiOpts) -> i32 {
    if !cfg!(target_os = "macos") {
        eprintln!("GUI 测量装置只在 macOS 兑现（docs/platforms.md）：本平台不测");
        return 2;
    }
    let prepared = match prepare(root, "gui", opts) {
        Ok(p) => p,
        Err(c) => return c,
    };
    let tmp = std::env::temp_dir().join(format!(
        "iris-gui-perf-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    if let Err(e) = std::fs::create_dir_all(&tmp) {
        eprintln!("创建临时目录失败：{e}");
        return 1;
    }
    let cleanup = |p: &Path| {
        let _ = std::fs::remove_dir_all(p);
    };

    // 1. 构建（release 走 perf-probe 特性；发布构建不得带本特性）。
    let app = root.join(if g.profile == "release" {
        "target/release/iris-app"
    } else {
        "target/debug/iris-app"
    });
    let mut build_args: Vec<&str> = vec!["tauri", "build", "--no-bundle"];
    if g.profile == "release" {
        build_args.push("--features");
        build_args.push("perf-probe");
    } else {
        build_args.push("--debug");
    }
    println!("构建应用（profile={}）…", g.profile);
    match Command::new("pnpm")
        .current_dir(root)
        .args(&build_args)
        .output()
    {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            eprint!("{}", String::from_utf8_lossy(&o.stdout));
            eprint!("{}", String::from_utf8_lossy(&o.stderr));
            eprintln!("构建失败（exit {}）", o.status.code().unwrap_or(1));
            cleanup(&tmp);
            return 1;
        }
        Err(e) => {
            eprintln!("启动 pnpm 失败：{e}");
            cleanup(&tmp);
            return 1;
        }
    }
    if !app.is_file() {
        eprintln!("构建产物不存在：{}", app.display());
        cleanup(&tmp);
        return 1;
    }

    // 2. 夹具：复用既有 `xtask gen-vault`（不新增脚本）。
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("xtask"));
    let cold = tmp.join("cold-vault");
    let perf_vault = tmp.join("perf-vault");
    for (dir, extra) in [
        (&cold, vec!["--notes", "2000"]),
        (&perf_vault, vec!["--notes", "12", "--long", "1"]),
    ] {
        // xtask 的首参必须是子命令名；`gen-vault` 的位置参数（输出目录）随后给出。
        let mut a: Vec<String> = vec!["gen-vault".into(), dir.to_string_lossy().to_string()];
        a.extend(extra.iter().map(|s| s.to_string()));
        a.push("--links".into());
        a.push(g.links.clone());
        match Command::new(&exe).args(&a).output() {
            Ok(o) if o.status.success() => {}
            Ok(o) => {
                eprintln!(
                    "gen-vault 失败（{}）：{}",
                    dir.display(),
                    String::from_utf8_lossy(&o.stderr)
                );
                cleanup(&tmp);
                return 1;
            }
            Err(e) => {
                eprintln!("启动 gen-vault 失败：{e}");
                cleanup(&tmp);
                return 1;
            }
        }
    }

    // 3. 索引预热：冷启动预算的口径是「已有索引」。
    let prewarm_note = match Command::new("cargo")
        .current_dir(root)
        .args([
            "run",
            "--locked",
            "-q",
            "-p",
            "iris-core",
            "--example",
            "write_loop",
            "--",
            "--open-once",
        ])
        .arg(&cold)
        .output()
    {
        Ok(o) if o.status.success() => format!(
            "prewarmed=yes（write_loop --open-once：{}）",
            String::from_utf8_lossy(&o.stdout).trim()
        ),
        Ok(o) => {
            eprintln!("索引预热失败：{}", String::from_utf8_lossy(&o.stderr));
            cleanup(&tmp);
            return 1;
        }
        Err(e) => {
            eprintln!("启动 write_loop 失败：{e}");
            cleanup(&tmp);
            return 1;
        }
    };

    let doc = "长文/note-0000.md";
    let mut notes = vec![
        prewarm_note,
        format!(
            "冷启动 vault = xtask gen-vault 2k（links={}）；输入 vault = gen-vault 1 篇 3 万字长文（含公式 / 表格 / mermaid / callout / 脚注）",
            g.links
        ),
        "cold_start_input_ms 含 App 在 editor_ready 后 setTimeout(50) 再注入的偏差（input_inject_delay_ms=50）：跨版本口径一致，但不是绝对值".into(),
        "memory_rss_kb = input_accepted 后 0.2s 的进程树 RSS，非稳态；600MB 预算按此口径判".into(),
        "keystroke_p95_ms = keydown→rAF（输入延迟硬门槛），不是 paint；frame_proxy_p95_ms = keydown→double-rAF（趋势代理，不得冒充 paint）；两者样本 <20 一律记 unavailable".into(),
        "paint_p95_ms = Event Timing（source=event_timing；durationThreshold=16ms 只上报 ≥16ms，是有下限的趋势值；目标线不判）".into(),
        "驱动：osascript System Events 真实击键（合成事件不产生 Event Timing entry）；需为驱动进程授予辅助功能权限并让应用在前台".into(),
        format!(
            "profile={}（release 走 perf-probe 特性构建；发布构建不得带本特性）；strict={}",
            if g.profile == "release" {
                "release+perf-probe"
            } else {
                "debug"
            },
            if g.strict { 1 } else { 0 }
        ),
    ];
    let mut items: Vec<CaseResult> = Vec::new();
    let mut phase_failed = false;

    // 4. 阶段 A：冷启动 + 常驻内存（不需要辅助功能权限）。
    let cold_ev = tmp.join("cold-evidence");
    let cold_log = tmp.join("cold.log");
    let cold_markers = cold_ev.join("markers.jsonl");
    let mut cold_detail = String::new();
    let mut cold_ms: Option<f64> = None;
    let mut cold_accepted = false;
    let mut rss_kb: u64 = 0;
    match spawn_app(
        &app,
        &cold,
        doc,
        &cold_ev,
        &tmp.join("cold-audit"),
        &[("IRIS_TEST_INPUT", "1")],
        &cold_log,
    ) {
        Ok(guard) => {
            let pid = guard.pid();
            let ready = wait_marker(&cold_markers, "editor_ready", 1, Duration::from_secs(30));
            let accepted =
                ready && wait_marker(&cold_markers, "input_accepted", 1, Duration::from_secs(15));
            cold_ms = read_markers(&cold_markers)
                .iter()
                .find(|m| m.get("step").and_then(|s| s.as_str()) == Some("input_accepted"))
                .and_then(|m| m.get("elapsed_ms").and_then(|v| v.as_f64()));
            std::thread::sleep(Duration::from_millis(200));
            rss_kb = process_tree_rss_kb(pid);
            drop(guard);
            cold_accepted = accepted && cold_ms.is_some();
            cold_detail = format!("editor_ready={ready} input_accepted={accepted} pid={pid}");
            if !accepted || cold_ms.is_none() {
                phase_failed = true;
                eprintln!("冷启动阶段失败：{cold_detail}");
            }
        }
        Err(e) => {
            phase_failed = true;
            eprintln!("启动应用失败（冷启动阶段）：{e}");
        }
    }
    items.push(gui_item(
        "gui_cold_start",
        Tier::Hard,
        "2k vault 到可输入 <1s（含 input_inject_delay_ms=50 偏差）",
        judged(g.strict, cold_ms, 1000.0),
        cold_ms
            .map(|v| {
                vec![
                    ("cold_start_input_ms".to_string(), format!("{v:.1}ms")),
                    ("input_inject_delay_ms".to_string(), "50ms".to_string()),
                ]
            })
            .unwrap_or_else(|| {
                vec![("cold_start_input_ms".to_string(), "unavailable".to_string())]
            }),
        cold_detail.clone(),
        tail(&cold_log, 40),
    ));
    items.push(gui_item(
        "gui_memory_rss",
        Tier::Hard,
        "常驻内存 <600MB（input_accepted 后 0.2s 进程树 RSS，非稳态）",
        // 采样点以「已可输入」为前提：冷启动阶段没到 input_accepted 时不报预算口径的数字。
        judged(
            g.strict,
            cold_accepted.then_some(rss_kb as f64),
            600.0 * 1024.0,
        ),
        vec![(
            "memory_rss_kb".to_string(),
            if cold_accepted {
                format!("{rss_kb}KB")
            } else {
                "unavailable".to_string()
            },
        )],
        format!("{cold_detail}（采样时 rss_kb={rss_kb}，未到 input_accepted 时不计入预算口径）"),
        String::new(),
    ));

    // 5. 阶段 B：输入 P95 + 帧预算代理 + 真实 paint（需真实击键）。
    let perf_ev = tmp.join("perf-evidence");
    let perf_log = tmp.join("perf.log");
    let perf_markers = perf_ev.join("markers.jsonl");
    let mut input_detail = String::new();
    let mut osa_note = String::new();
    let mut perf_samples: Vec<f64> = Vec::new();
    let mut frame_samples: Vec<f64> = Vec::new();
    let mut paint_samples: Vec<f64> = Vec::new();
    match spawn_app(
        &app,
        &perf_vault,
        doc,
        &perf_ev,
        &tmp.join("perf-audit"),
        &[("IRIS_TEST_PERF", "1")],
        &perf_log,
    ) {
        Ok(guard) => {
            let pid = guard.pid();
            let ready = wait_marker(&perf_markers, "editor_ready", 1, Duration::from_secs(30));
            if !ready {
                phase_failed = true;
                eprintln!("输入阶段失败：editor_ready 超时");
            }
            std::thread::sleep(Duration::from_millis(1200));
            let script = format!(
                "tell application \"System Events\"\n  set frontmost of (first process whose unix id is {pid}) to true\n  delay 0.3\n  repeat {keys} times\n    keystroke \"a\"\n    delay 0.01\n  end repeat\nend tell",
                keys = g.keys
            );
            match Command::new("osascript").arg("-e").arg(&script).output() {
                Ok(o) if o.status.success() => {
                    osa_note = "osascript=ok".into();
                }
                Ok(o) => {
                    phase_failed = true;
                    osa_note = format!(
                        "osascript=failed exit={} stderr={}",
                        o.status.code().unwrap_or(1),
                        String::from_utf8_lossy(&o.stderr).trim()
                    );
                    eprintln!(
                        "osascript 真实击键失败（需为驱动进程授予辅助功能权限，并让应用在前台）：{osa_note}"
                    );
                }
                Err(e) => {
                    phase_failed = true;
                    osa_note = format!("osascript=spawn_failed {e}");
                    eprintln!("启动 osascript 失败：{e}");
                }
            }
            let _ = wait_marker(
                &perf_markers,
                "perf",
                g.keys,
                Duration::from_secs(g.keys as u64 / 5 + 15),
            );
            std::thread::sleep(Duration::from_millis(500));
            let markers = read_markers(&perf_markers);
            perf_samples = step_samples(&markers, "perf");
            frame_samples = step_samples(&markers, "perf_frame");
            paint_samples = step_samples(&markers, "perf_paint");
            input_detail = format!(
                "pid={pid} keys={} perf_samples={} frame_samples={} paint_samples={} {osa_note}",
                g.keys,
                perf_samples.len(),
                frame_samples.len(),
                paint_samples.len()
            );
            drop(guard);
        }
        Err(e) => {
            phase_failed = true;
            eprintln!("启动应用失败（输入阶段）：{e}");
        }
    }
    const MIN_SAMPLES: usize = 20;
    let input_p95 = gated_p95(perf_samples.clone(), MIN_SAMPLES, "输入 P95");
    if input_p95.is_none() && (!perf_samples.is_empty() || !osa_note.starts_with("osascript=ok")) {
        phase_failed = true;
    }
    // frame_proxy 与输入 P95 同源（每次击键一个 double-rAF 样本）：同样按最小样本门控，
    // 否则只剩个位数样本时会报出一个没有意义的「P95」。
    let frame_p95 = gated_p95(frame_samples.clone(), MIN_SAMPLES, "frame_proxy");
    // paint 不门控：Event Timing 的 durationThreshold=16ms 只上报 ≥16ms 的交互，样本天然稀少；
    // 样本为 0 时仍记 unavailable（不得用 frame_proxy 冒充），样本数随记录给出。
    let paint_p95 = p95(paint_samples.clone());
    items.push(gui_item(
        "gui_input_p95",
        Tier::Hard,
        "输入延迟 P95 <50ms（keydown→rAF；不是 paint）",
        judged(g.strict, input_p95, 50.0),
        vec![
            (
                "keystroke_p95_ms".to_string(),
                input_p95
                    .map(|v| format!("{v:.2}ms"))
                    .unwrap_or_else(|| "unavailable".into()),
            ),
            ("samples".to_string(), perf_samples.len().to_string()),
        ],
        input_detail.clone(),
        tail(&perf_log, 40),
    ));
    items.push(gui_item(
        "gui_frame_proxy",
        Tier::Target,
        "帧预算趋势代理（keydown→double-rAF；不得冒充 paint；只记录）",
        target_verdict(frame_p95),
        vec![
            (
                "frame_proxy_p95_ms".to_string(),
                frame_p95
                    .map(|v| format!("{v:.2}ms"))
                    .unwrap_or_else(|| "unavailable".into()),
            ),
            ("samples".to_string(), frame_samples.len().to_string()),
        ],
        input_detail.clone(),
        String::new(),
    ));
    items.push(gui_item(
        "gui_paint",
        Tier::Target,
        "击键到绘制 P95 <16ms（目标线；Event Timing，durationThreshold=16ms 有下限；不判）",
        target_verdict(paint_p95),
        vec![
            (
                "paint_p95_ms".to_string(),
                paint_p95
                    .map(|v| format!("{v:.2}ms"))
                    .unwrap_or_else(|| "unavailable".into()),
            ),
            (
                "source".to_string(),
                if paint_samples.is_empty() {
                    "unavailable".into()
                } else {
                    "event_timing".to_string()
                },
            ),
            ("samples".to_string(), paint_samples.len().to_string()),
        ],
        // 不得用 frame_proxy 冒充 paint：样本为空就写 unavailable。
        if paint_samples.is_empty() {
            "paint 样本为 0（WebKit 不支持 Event Timing 或未产生 ≥16ms 的交互）：记 unavailable，不得用 frame_proxy 冒充".to_string()
        } else {
            input_detail
        },
        String::new(),
    ));

    if phase_failed {
        notes.push(
            "status=incomplete：至少一个阶段失败或硬门槛项无值；记录如实保留 unavailable".into(),
        );
    }
    let strict_fail = g.strict && items.iter().any(|it| it.verdict == "fail");
    let record = Record {
        tool: "xtask perf --gui".into(),
        args: args.to_vec(),
        tree: prepared.tree.clone(),
        date: sh("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]),
        machine: machine_line(),
        rustc: sh("rustc", &["-V"]),
        profile: if g.profile == "release" {
            "release+perf-probe".into()
        } else {
            "debug".into()
        },
        status: if phase_failed {
            "incomplete".into()
        } else {
            "complete".into()
        },
        notes,
        items,
    };
    for it in &record.items {
        println!(
            "{}: {} {}",
            it.name,
            it.verdict,
            it.metrics
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    let base = if phase_failed || strict_fail { 1 } else { 0 };
    if base != 0 {
        eprintln!("GUI 测量未完成（phase_failed={phase_failed} strict_fail={strict_fail}）");
    }
    let code = finish(&prepared, &record, base);
    cleanup(&tmp);
    code
}

pub fn run_perf(args: &[String]) -> i32 {
    let root = util::root();
    let opts = match parse_args("perf", args, true) {
        Ok(Some(o)) => o,
        Ok(None) => return 0,
        Err(e) => {
            eprintln!("{e}（cargo run -p xtask -- perf --help）");
            return 2;
        }
    };
    if let Some(g) = &opts.gui {
        return run_gui(&root, args, &opts, g);
    }
    run_suite(
        &root,
        "perf",
        args,
        &opts,
        perf_cases(),
        vec![
            "口径：release、单线程（view_perf / parse_perf / search 显式 --release --test-threads=1；bench 走 cargo bench）".into(),
            "判定来自用例退出码；本阶段未改任何断言（v0.13.4 M6-9）".into(),
            "测量对机器负载敏感；不设负载守卫（ADR-0054 已删）".into(),
            "bench_m0 覆盖 hub-note 形态：save_hub_1000_inbound（2k vault、1000 条入链）".into(),
        ],
    )
}

pub fn run_scale(args: &[String]) -> i32 {
    let root = util::root();
    let opts = match parse_args("scale", args, false) {
        Ok(Some(o)) => o,
        Ok(None) => return 0,
        Err(e) => {
            eprintln!("{e}（cargo run -p xtask -- scale --help）");
            return 2;
        }
    };
    run_suite(
        &root,
        "scale",
        args,
        &opts,
        scale_cases(),
        vec![
            "20k 视图三项与 scale_20k 在 spec §4.1 是记录线，但用例内断言仍会「失败即整体失败」（debt G25 现状，未改）".into(),
            "open_20k_and_verify_baseline 只记录、无断言".into(),
            "测量对机器负载敏感；不设负载守卫（ADR-0054 已删）".into(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &'static str, verdict: &str, metrics: &[(&str, &str)]) -> CaseResult {
        CaseResult {
            name,
            tier: Tier::Hard,
            budget: "b",
            verdict: verdict.to_string(),
            exit: 0,
            metrics: metrics
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            stdout: String::new(),
            stderr: String::new(),
        }
    }

    fn record(items: Vec<CaseResult>) -> Record {
        Record {
            tool: "xtask perf".into(),
            args: vec![],
            tree: "tree-1".into(),
            date: "2026-12-26T00:00:00Z".into(),
            machine: "m".into(),
            rustc: "r".into(),
            profile: "release".into(),
            status: "complete".into(),
            notes: vec!["n".into()],
            items,
        }
    }

    #[test]
    fn extract_metrics_keeps_first_occurrence_and_units() {
        let text = "view_query_2k index=1.2s cold=1.4ms p95=1.4ms rows=200\np95=9.9ms\n";
        let m = extract_metrics(text);
        assert_eq!(
            m,
            vec![
                ("index".to_string(), "1.2s".to_string()),
                ("cold".to_string(), "1.4ms".to_string()),
                ("p95".to_string(), "1.4ms".to_string()),
                ("rows".to_string(), "200".to_string()),
            ]
        );
    }

    #[test]
    fn extract_metrics_prefixes_labelled_lines() {
        let text =
            "save_30k: p50=10.9ms p95=16.4ms\nsave_hub_1000_inbound: p50=19.7ms p95=21.7ms\n";
        let m = extract_metrics(text);
        assert_eq!(
            m,
            vec![
                ("save_30k.p50".to_string(), "10.9ms".to_string()),
                ("save_30k.p95".to_string(), "16.4ms".to_string()),
                (
                    "save_hub_1000_inbound.p50".to_string(),
                    "19.7ms".to_string()
                ),
                (
                    "save_hub_1000_inbound.p95".to_string(),
                    "21.7ms".to_string()
                ),
            ]
        );
    }

    #[test]
    fn parse_metric_detects_time_units() {
        assert_eq!(parse_metric("1.4ms"), Some((1.4, true)));
        assert_eq!(parse_metric("13.7ms"), Some((13.7, true)));
        assert_eq!(parse_metric("1.5s"), Some((1.5, true)));
        assert_eq!(parse_metric("200"), Some((200.0, false)));
        assert_eq!(parse_metric("2.65"), Some((2.65, false)));
        assert_eq!(parse_metric("1.382GB"), Some((1.382, false)));
        assert_eq!(parse_metric("abc"), None);
    }

    #[test]
    fn render_then_parse_roundtrips_verdicts_and_metrics() {
        let rec = record(vec![
            item("a", "pass", &[("p95", "1.4ms")]),
            item("b", "fail", &[("p95", "9.9ms")]),
        ]);
        let text = render(&rec);
        assert!(text.trim_end().ends_with("[verdicts]\nv a pass\nv b fail"));
        let prev = parse_record(&text);
        assert_eq!(prev.tree, "tree-1");
        assert_eq!(
            prev.verdicts,
            vec![
                ("a".to_string(), "pass".to_string()),
                ("b".to_string(), "fail".to_string())
            ]
        );
        assert_eq!(
            prev.metrics.get("a").unwrap(),
            &vec![("p95".to_string(), "1.4ms".to_string())]
        );
    }

    #[test]
    fn compare_identical_records_has_no_diff_and_no_drift() {
        let rec = record(vec![item("a", "pass", &[("p95", "1.4ms")])]);
        let prev = parse_record(&render(&rec));
        let cmp = compare(&prev, &rec);
        assert!(cmp.consistent());
        assert!(cmp.drift.is_empty());
    }

    #[test]
    fn compare_flags_verdict_mismatch_and_item_set_change() {
        let prev = parse_record(&render(&record(vec![
            item("a", "pass", &[]),
            item("gone", "pass", &[]),
        ])));
        let cur = record(vec![item("a", "fail", &[]), item("new", "pass", &[])]);
        let cmp = compare(&prev, &cur);
        assert!(!cmp.consistent());
        assert_eq!(cmp.verdict_diffs.len(), 3, "{:?}", cmp.verdict_diffs);
    }

    #[test]
    fn compare_marks_time_drift_over_ten_percent() {
        let prev = parse_record(&render(&record(vec![item(
            "a",
            "pass",
            &[("p95", "10ms"), ("rows", "200")],
        )])));
        let cur = record(vec![item("a", "pass", &[("p95", "12ms"), ("rows", "200")])]);
        let cmp = compare(&prev, &cur);
        assert!(cmp.consistent());
        assert_eq!(cmp.drift.len(), 1, "{:?}", cmp.drift);
        assert!(
            cmp.drift[0].contains("drift_over_10pct"),
            "{}",
            cmp.drift[0]
        );

        // 非时间量的变化只记录，不标 10% 阈值。
        let prev2 = parse_record(&render(&record(vec![item(
            "a",
            "pass",
            &[("rows", "200")],
        )])));
        let cur2 = record(vec![item("a", "pass", &[("rows", "500")])]);
        let cmp2 = compare(&prev2, &cur2);
        assert_eq!(cmp2.drift.len(), 1);
        assert!(
            !cmp2.drift[0].contains("drift_over_10pct"),
            "{}",
            cmp2.drift[0]
        );
    }

    #[test]
    fn compare_treats_observed_and_unavailable_as_verdicts() {
        let prev = parse_record(&render(&record(vec![item(
            "gui_paint",
            "unavailable",
            &[],
        )])));
        let cur = record(vec![item("gui_paint", "observed", &[])]);
        let cmp = compare(&prev, &cur);
        assert!(!cmp.consistent());
    }

    #[test]
    fn parse_args_rejects_unknown_and_missing_values() {
        assert!(parse_args("perf", &["--nope".to_string()], true).is_err());
        assert!(parse_args("perf", &["--out".to_string()], true).is_err());
        assert!(parse_args("perf", &["--compare".to_string()], true).is_err());
        let ok = parse_args(
            "perf",
            &[
                "--out".to_string(),
                "a.txt".to_string(),
                "--compare".to_string(),
                "b.txt".to_string(),
            ],
            true,
        )
        .unwrap()
        .unwrap();
        assert_eq!(ok.out, Some(PathBuf::from("a.txt")));
        assert_eq!(ok.compare, Some(PathBuf::from("b.txt")));
        assert!(ok.gui.is_none());
        assert!(
            parse_args("perf", &["--help".to_string()], true)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn parse_args_collects_gui_opts_and_rejects_misuse() {
        let opts = parse_args(
            "perf",
            &[
                "--gui".to_string(),
                "--strict".to_string(),
                "--profile".to_string(),
                "debug".to_string(),
                "--links".to_string(),
                "dense".to_string(),
                "--keys".to_string(),
                "40".to_string(),
            ],
            true,
        )
        .unwrap()
        .unwrap();
        let g = opts.gui.expect("--gui 应解析出 GuiOpts");
        assert_eq!(g.profile, "debug");
        assert_eq!(g.links, "dense");
        assert_eq!(g.keys, 40);
        assert!(g.strict);

        // scale 不支持 GUI 装置。
        assert!(parse_args("scale", &["--gui".to_string()], false).is_err());
        // GUI 专属 flag 不能脱离 --gui。
        assert!(parse_args("perf", &["--strict".to_string()], true).is_err());
        assert!(parse_args("perf", &["--keys".to_string(), "5".to_string()], true).is_err());
        assert!(
            parse_args(
                "perf",
                &[
                    "--gui".to_string(),
                    "--profile".to_string(),
                    "x".to_string()
                ],
                true
            )
            .is_err()
        );
        assert!(
            parse_args(
                "perf",
                &["--gui".to_string(), "--links".to_string(), "x".to_string()],
                true
            )
            .is_err()
        );
    }

    #[test]
    fn p95_matches_legacy_index_formula() {
        assert_eq!(p95(vec![]), None);
        assert_eq!(p95(vec![1.0]), Some(1.0));
        let xs: Vec<f64> = (1..=100).map(|i| i as f64).collect();
        // 旧脚本：vals[int((len-1)*0.95)] = vals[94] = 95
        assert_eq!(p95(xs), Some(95.0));
    }

    #[test]
    fn gated_p95_requires_min_samples() {
        let few: Vec<f64> = (1..=19).map(|i| i as f64).collect();
        assert_eq!(gated_p95(few, 20, "t"), None);
        let enough: Vec<f64> = (1..=20).map(|i| i as f64).collect();
        // 20 个样本：vals[int((20-1)*0.95)] = vals[18] = 19
        assert_eq!(gated_p95(enough, 20, "t"), Some(19.0));
    }

    #[test]
    fn judged_and_target_verdicts() {
        assert_eq!(judged(false, Some(10.0), 50.0), "observed");
        assert_eq!(judged(true, Some(10.0), 50.0), "pass");
        assert_eq!(judged(true, Some(60.0), 50.0), "fail");
        assert_eq!(judged(true, None, 50.0), "unavailable");
        assert_eq!(target_verdict(Some(20.0)), "observed");
        assert_eq!(target_verdict(None), "unavailable");
    }

    #[test]
    fn resolve_out_refuses_tracked_file() {
        let tmp = std::env::temp_dir().join(format!("iris-xtask-perf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let git = |args: &[&str]| {
            let ok = Command::new("git")
                .args(args)
                .current_dir(&tmp)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            assert!(ok, "git {args:?} 失败");
        };
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@t"]);
        git(&["config", "user.name", "t"]);
        std::fs::write(tmp.join("tracked.txt"), "a\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "init"]);

        assert!(resolve_out(&tmp, "perf", "tree", Some(PathBuf::from("tracked.txt"))).is_err());
        let ok = resolve_out(&tmp, "perf", "tree", Some(PathBuf::from("fresh.txt"))).unwrap();
        assert!(ok.ends_with("fresh.txt"));
        let dflt = resolve_out(&tmp, "perf", "tree", None).unwrap();
        assert!(dflt.ends_with("target/iris-evidence/perf-tree.txt"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn case_lists_keep_v0133_commands() {
        let perf = perf_cases();
        assert_eq!(perf[0].name, "bench_m0");
        assert_eq!(
            perf[0].args,
            vec!["bench", "--locked", "-p", "iris-core", "--bench", "m0"]
        );
        assert_eq!(perf.len(), 10);
        assert_eq!(
            perf.iter().map(|c| c.name).collect::<Vec<_>>(),
            vec![
                "bench_m0",
                "view_query_2k_p50_p95",
                "view_query_no_limit_2k_p50_p95",
                "view_query_backlinks_2k_p50_p95",
                "view_query_full_dsl_2k_p50_p95",
                "tag_filter_2k_p50_p95",
                "search_2k_p95_budget",
                "parse_perf",
                "crash_recovery",
                "disk_full",
            ]
        );
        assert_eq!(perf[8].env_default, vec![("IRIS_CRASH_ROUNDS", "10")]);
        let scale = scale_cases();
        assert_eq!(scale.len(), 5);
        assert_eq!(scale[0].name, "scale_20k_docs_500mb_budget");
        assert_eq!(
            scale[0].args[0..5],
            ["test", "--release", "-p", "iris-core", "--lib"]
        );
        assert!(scale.iter().all(|c| c.tier == Tier::Record));
    }
}
