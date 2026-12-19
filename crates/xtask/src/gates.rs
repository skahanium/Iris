//! 门禁编排（取代 scripts/gates.sh，v0.12.21 大清理）。
//!
//! 三层：
//!   commit   机械检查（xtask 自测、版本、fmt、clippy、pnpm install/typecheck/lint、
//!            boundaries、doc-check、design-check、diff --check）
//!   behavior 编译与行为（export-deps、clippy 全 workspace、cargo test、bindings 漂移、
//!            pnpm test、pnpm build、xtask perf）
//!   release  = commit ∪ behavior ∪ {视觉回归}（写证据、拒脏树）
//!
//! 与旧 gates.sh 的差异（ADR-0054）：
//!   - 删除「发布门恰 28 步」步数断言与步骤名快照；步骤可自由增删。
//!   - 删除里程碑证据目录推导、历史证据路径白名单、机器负载守卫、SKIP 计数报表。
//!   - 保留 `--out` 写原始输出、拒覆盖已跟踪文件、release 脏树守卫。
//!   - commit 层加 `cargo test -p xtask`（门禁自身的正/负夹具）。
//!
//! 退出码：0 全绿；1 有 FAIL；3 无 FAIL 但有 SKIP；2 参数/守卫拒绝。

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::util;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Commit,
    Behavior,
    Release,
}

impl Tier {
    fn wants(self, which: Tier) -> bool {
        match self {
            Tier::Commit => which == Tier::Commit,
            Tier::Behavior => which == Tier::Behavior,
            Tier::Release => which != Tier::Release,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Status {
    Pass,
    Fail(i32),
    Skip(String),
}

struct StepResult {
    name: String,
    status: Status,
}

/// 同时写终端与（可选）文件的输出器。
struct Log {
    file: Option<File>,
    lines: Vec<String>,
}

impl Log {
    fn new(file: Option<File>) -> Self {
        Log {
            file,
            lines: Vec::new(),
        }
    }
    fn line(&mut self, s: &str) {
        println!("{s}");
        self.lines.push(s.to_string());
    }
    fn block(&mut self, s: &str) {
        print!("{s}");
        push_text(&mut self.lines, s);
    }
    fn finish(&mut self) {
        if let Some(f) = self.file.as_mut() {
            let _ = f.write_all(self.lines.join("\n").as_bytes());
            let _ = f.write_all(b"\n");
        }
    }
}

fn push_text(lines: &mut Vec<String>, s: &str) {
    for l in s.split_inclusive('\n') {
        lines.push(l.trim_end_matches('\n').to_string());
    }
    if !s.ends_with('\n') && !s.is_empty() {
        // already pushed full segment
    }
}

pub fn run(args: &[String]) -> i32 {
    let root = util::root();
    let mut tier = Tier::Release;
    let mut out: Option<PathBuf> = None;
    let mut version: Option<String> = None;
    let mut force = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tier" => {
                i += 1;
                tier = match args.get(i).map(|s| s.as_str()) {
                    Some("commit") => Tier::Commit,
                    Some("behavior") => Tier::Behavior,
                    Some("release") => Tier::Release,
                    other => {
                        eprintln!(
                            "未知层：{}（可选 commit / behavior / release）",
                            other.unwrap_or("<空>")
                        );
                        return 2;
                    }
                };
            }
            "--out" => {
                i += 1;
                match args.get(i) {
                    Some(p) => out = Some(PathBuf::from(p)),
                    None => {
                        eprintln!("--out 需要路径");
                        return 2;
                    }
                }
            }
            "--version" => {
                i += 1;
                version = args.get(i).cloned();
            }
            "--force" => force = true,
            "--list" => {
                for (n, _) in steps(tier) {
                    println!("{n}");
                }
                return 0;
            }
            "-h" | "--help" => {
                println!(
                    "用法：xtask gates --tier commit|behavior|release [--out <file>] [--version X.Y.Z] [--force]\n\
                     \n\
                     缺少 --out 时 behavior 层会把原始输出写到 target/iris-evidence/behavior-<tree>.txt（verify-merge 用）。"
                );
                return 0;
            }
            other => {
                eprintln!("未知参数：{other}");
                return 2;
            }
        }
        i += 1;
    }

    let version = version
        .or_else(|| crate::version::print_expected(&root))
        .unwrap_or_else(|| "0.0.0".into());

    if let Some(ref p) = out {
        if !force && is_git_tracked(&root, p) {
            eprintln!(
                "拒绝覆盖已入库文件：{}（用 --force 显式覆盖，或指定新路径）",
                p.display()
            );
            return 2;
        }
    }

    if tier == Tier::Release && !force && has_dirty_code(&root) {
        eprintln!(
            "拒绝在脏树上跑 release 门禁：证据无法绑定到已入库的树。先提交，或用 --force 显式接受。"
        );
        return 2;
    }

    // behavior 层缺省落 target/iris-evidence/behavior-<tree>.txt（verify-merge 读它）
    let mut out_file = out.clone();
    if out_file.is_none() && tier == Tier::Behavior {
        if let Some(tree) = git_tree(&root) {
            out_file = Some(
                root.join("target/iris-evidence")
                    .join(format!("behavior-{tree}.txt")),
            );
        }
    }
    if let Some(raw) = &out_file {
        let abs = if raw.is_absolute() {
            raw.clone()
        } else {
            root.join(raw)
        };
        if let Some(parent) = abs.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        out_file = Some(abs);
    }

    let file = out_file.as_ref().and_then(|p| File::create(p).ok());
    let mut log = Log::new(file);

    let mut results: Vec<StepResult> = Vec::new();
    for (name, kind) in steps(tier) {
        log.line(&format!("\n=== {name} ==="));
        let status = run_step(&root, &name, &kind, &mut log);
        if let Status::Skip(reason) = &status {
            log.line(&format!("--- {name}: SKIP（{reason}）"));
        }
        results.push(StepResult { name, status });
    }

    let failed = results
        .iter()
        .filter(|s| matches!(s.status, Status::Fail(_)))
        .count();
    let skipped = results
        .iter()
        .filter(|s| matches!(s.status, Status::Skip(_)))
        .count();
    log.line("\n=== 汇总 ===");
    log.line(&format!("failed={failed} skipped={skipped}"));
    let skipped_names: Vec<&str> = results
        .iter()
        .filter(|s| matches!(s.status, Status::Skip(_)))
        .map(|s| s.name.as_str())
        .collect();
    if !skipped_names.is_empty() {
        log.line(&format!("SKIP：{}", skipped_names.join("、")));
    }
    let code = if failed > 0 {
        log.line("ok=failed");
        1
    } else if skipped > 0 {
        log.line("ok=gates-with-skips");
        if std::env::var("IRIS_ALLOW_SKIP").unwrap_or_default() == "1" {
            log.line("（IRIS_ALLOW_SKIP=1：SKIP 不计入失败）");
            0
        } else {
            3
        }
    } else {
        log.line("ok=gates");
        0
    };
    log.finish();
    if let Some(p) = &out_file {
        eprintln!("门禁原始输出：{}（exit {code}）", p.display());
    }
    let _ = version;
    code
}

enum StepKind {
    Xtask(Vec<String>),
    Cargo(Vec<String>),
    Pnpm(Vec<String>),
    Node(Vec<String>),
    Git(Vec<String>),
}

impl StepKind {
    fn program(&self) -> &'static str {
        match self {
            StepKind::Xtask(_) => "xtask",
            StepKind::Cargo(_) => "cargo",
            StepKind::Pnpm(_) => "pnpm",
            StepKind::Node(_) => "node",
            StepKind::Git(_) => "git",
        }
    }
    fn args(&self) -> &[String] {
        match self {
            StepKind::Xtask(a)
            | StepKind::Cargo(a)
            | StepKind::Pnpm(a)
            | StepKind::Node(a)
            | StepKind::Git(a) => a,
        }
    }
}

fn arg(s: &str) -> String {
    s.to_string()
}

fn steps(tier: Tier) -> Vec<(String, StepKind)> {
    let mut v: Vec<(String, StepKind)> = Vec::new();
    if tier.wants(Tier::Commit) {
        v.push((
            "cargo test -p xtask".into(),
            StepKind::Cargo(vec![arg("test"), arg("-p"), arg("xtask"), arg("--locked")]),
        ));
        v.push((
            "xtask version-check".into(),
            StepKind::Xtask(vec![arg("version-check")]),
        ));
        v.push((
            "cargo fmt".into(),
            StepKind::Cargo(vec![arg("fmt"), arg("--check")]),
        ));
        v.push((
            "cargo clippy".into(),
            StepKind::Cargo(vec![
                arg("clippy"),
                arg("-p"),
                arg("iris-core"),
                arg("--locked"),
                arg("--all-targets"),
                arg("--"),
                arg("-D"),
                arg("warnings"),
            ]),
        ));
        v.push((
            "pnpm install".into(),
            StepKind::Pnpm(vec![arg("install"), arg("--frozen-lockfile")]),
        ));
        v.push((
            "pnpm typecheck".into(),
            StepKind::Pnpm(vec![arg("typecheck")]),
        ));
        v.push(("pnpm lint".into(), StepKind::Pnpm(vec![arg("lint")])));
        v.push((
            "xtask boundaries".into(),
            StepKind::Xtask(vec![arg("boundaries")]),
        ));
        v.push((
            "xtask doc-check".into(),
            StepKind::Xtask(vec![arg("doc-check")]),
        ));
        v.push((
            "xtask design-check".into(),
            StepKind::Xtask(vec![arg("design-check")]),
        ));
        v.push((
            "git diff --check".into(),
            StepKind::Git(vec![arg("diff"), arg("--check")]),
        ));
    }
    if tier.wants(Tier::Behavior) {
        v.push((
            "xtask export-deps".into(),
            StepKind::Xtask(vec![arg("export-deps")]),
        ));
        v.push((
            "cargo clippy --workspace".into(),
            StepKind::Cargo(vec![
                arg("clippy"),
                arg("--workspace"),
                arg("--locked"),
                arg("--all-targets"),
                arg("--"),
                arg("-D"),
                arg("warnings"),
            ]),
        ));
        v.push((
            "cargo test".into(),
            StepKind::Cargo(vec![arg("test"), arg("--workspace"), arg("--locked")]),
        ));
        v.push((
            "bindings 漂移".into(),
            StepKind::Git(vec![
                arg("diff"),
                arg("--exit-code"),
                arg("--"),
                arg("src/ipc/bindings"),
            ]),
        ));
        v.push(("pnpm test".into(), StepKind::Pnpm(vec![arg("test")])));
        v.push(("pnpm build".into(), StepKind::Pnpm(vec![arg("build")])));
        v.push(("xtask perf".into(), StepKind::Xtask(vec![arg("perf")])));
    }
    if tier == Tier::Release {
        v.push((
            "视觉回归".into(),
            StepKind::Node(vec![arg("scripts/visual-regression.mjs")]),
        ));
    }
    v
}

/// strict：cargo 步骤的 `^warning:` 行 / xtask 自检输出里的 warning 视为失败。
fn is_strict(name: &str) -> bool {
    name.starts_with("cargo ") || name.starts_with("xtask ") || name == "pnpm build"
}

fn run_step(root: &Path, name: &str, kind: &StepKind, log: &mut Log) -> Status {
    let mut cmd = if let StepKind::Xtask(_) = kind {
        Command::new(std::env::current_exe().unwrap_or_else(|_| PathBuf::from("xtask")))
    } else {
        Command::new(kind.program())
    };
    cmd.args(kind.args());
    cmd.current_dir(root);
    cmd.env("IRIS_XTASK_ROOT", root);
    // perf 的 release 口径由 crate 本身在 argv 里传 --release；这里只给子进程继承环境。
    let output = cmd.output();
    match output {
        Err(e) => {
            log.block(&format!("启动失败：{e}\n"));
            Status::Fail(1)
        }
        Ok(o) => {
            let code = o.status.code().unwrap_or(1);
            let stdout = String::from_utf8_lossy(&o.stdout);
            let stderr = String::from_utf8_lossy(&o.stderr);
            if !stdout.is_empty() {
                log.block(&stdout);
                if !stdout.ends_with('\n') {
                    log.line("");
                }
            }
            if !stderr.is_empty() {
                log.block(&stderr);
                if !stderr.ends_with('\n') {
                    log.line("");
                }
            }
            if code == 77 {
                return Status::Skip("exit 77".into());
            }
            if code != 0 {
                log.line(&format!("--- {name}: FAIL (exit {code})"));
                return Status::Fail(code);
            }
            if is_strict(name) {
                let hit = stdout
                    .lines()
                    .chain(stderr.lines())
                    .any(|l| l.starts_with("warning:"));
                if hit {
                    log.line(&format!("--- {name}: FAIL（输出含 `warning:` 行）"));
                    return Status::Fail(1);
                }
            }
            log.line(&format!("--- {name}: PASS"));
            Status::Pass
        }
    }
}

fn is_git_tracked(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let rel = rel.to_string_lossy().replace('\\', "/");
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "--error-unmatch", "--", &rel])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// 脏树：源码/配置/测试/门禁路径的修改。docs/** 与根 *.md 不算。
fn dirty_code(root: &Path) -> Vec<String> {
    let out = match Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["status", "--porcelain"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let mut paths = Vec::new();
    for line in text.lines() {
        if line.len() < 4 {
            continue;
        }
        let mut p = line[3..].trim().to_string();
        if let Some(idx) = p.find(" -> ") {
            p = p[idx + 4..].to_string();
        }
        let p = p.trim_matches('"').to_string();
        if p.is_empty() {
            continue;
        }
        if p.starts_with("docs/") || (!p.contains('/') && p.ends_with(".md")) {
            continue;
        }
        if p.starts_with("target/") || p.starts_with("node_modules/") || p.starts_with("deps/") {
            continue;
        }
        paths.push(p);
    }
    paths
}

fn has_dirty_code(root: &Path) -> bool {
    !dirty_code(root).is_empty()
}

fn git_tree(root: &Path) -> Option<String> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "HEAD^{tree}"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 合并前校验：当前 tree 必须有 behavior 全绿证据（`target/iris-evidence/behavior-<tree>.txt`）。
pub fn verify_merge(args: &[String]) -> i32 {
    let root = util::root();
    let tree = match git_tree(&root) {
        Some(t) => t,
        None => {
            eprintln!("verify-merge：无法获取当前 tree（git rev-parse HEAD^{{tree}}）");
            return 2;
        }
    };
    let explicit: Option<String> = args.iter().find(|a| !a.starts_with("--")).cloned();
    let path = if let Some(p) = explicit {
        root.join(p)
    } else {
        root.join("target/iris-evidence")
            .join(format!("behavior-{tree}.txt"))
    };
    if !path.is_file() {
        eprintln!("verify-merge：当前树没有 behavior 证据：{}", path.display());
        eprintln!("先运行：cargo run -p xtask -- gates --tier behavior");
        return 1;
    }
    let text = util::read(&path);
    let ok = text.lines().any(|l| l.trim() == "ok=gates") && text.contains("failed=0 skipped=0");
    if ok {
        let mut msg = format!(
            "verify-merge：当前树有 behavior 全绿证据（{}）",
            path.display()
        );
        if path.to_string_lossy().contains(&tree) {
            msg.push_str("；tree 与 HEAD 一致");
        } else {
            msg.push_str("；注意：证据路径不含当前 tree，可能是旧证据");
            println!("{msg}");
            return 1;
        }
        println!("{msg}");
        0
    } else {
        eprintln!(
            "verify-merge：当前树的 behavior 证据不是全绿：{}",
            path.display()
        );
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_and_behavior_steps_are_disjoint() {
        let c: Vec<String> = steps(Tier::Commit).into_iter().map(|(n, _)| n).collect();
        let b: Vec<String> = steps(Tier::Behavior).into_iter().map(|(n, _)| n).collect();
        for n in &c {
            assert!(!b.contains(n), "commit 与 behavior 步骤重名：{n}");
        }
        assert!(!c.is_empty() && !b.is_empty());
    }

    #[test]
    fn release_is_commit_plus_behavior_plus_visual() {
        let r: Vec<String> = steps(Tier::Release).into_iter().map(|(n, _)| n).collect();
        for (n, _) in steps(Tier::Commit) {
            assert!(r.contains(&n), "release 缺 commit 步骤：{n}");
        }
        for (n, _) in steps(Tier::Behavior) {
            assert!(r.contains(&n), "release 缺 behavior 步骤：{n}");
        }
        assert!(r.contains(&"视觉回归".to_string()));
        // 不再有步数断言：任何步数都合法（这里只要求 > 0）
        assert!(!r.is_empty());
    }

    #[test]
    fn dirty_code_ignores_docs_and_root_markdown_only() {
        let tmp = std::env::temp_dir().join(format!("iris-gates-dirty-{}", std::process::id()));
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
        std::fs::create_dir_all(tmp.join("docs")).unwrap();
        std::fs::write(tmp.join("docs/x.md"), "a\n").unwrap();
        std::fs::write(tmp.join("README.md"), "a\n").unwrap();
        std::fs::write(tmp.join("code.rs"), "fn main(){}\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "init"]);
        // 只有文档改动 → 不算脏代码
        std::fs::write(tmp.join("docs/x.md"), "b\n").unwrap();
        std::fs::write(tmp.join("README.md"), "b\n").unwrap();
        assert!(
            dirty_code(&tmp).is_empty(),
            "docs 与根 md 不应算脏代码：{:?}",
            dirty_code(&tmp)
        );
        // 改代码 → 算
        std::fs::write(tmp.join("code.rs"), "fn main(){ let _ = 1; }\n").unwrap();
        let d = dirty_code(&tmp);
        assert!(d.iter().any(|p| p == "code.rs"), "代码改动应算脏：{d:?}");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
