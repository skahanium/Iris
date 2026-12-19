//! 版本一致性检查：`v0.12.21` 起取代 `scripts/check-version.sh`。
//!
//! 校验对象：Cargo.toml `[workspace.package].version`、package.json、
//! src-tauri/tauri.conf.json、AGENTS.md「当前版本：**X.Y.Z**」、Cargo.lock 的全部
//! workspace 成员。期望版本来自显式参数 / 版本分支名 `branch-vX.Y.Z` / Cargo 回退。

use std::path::Path;
use std::process::Command;

use crate::util;

fn cargo_version(root: &Path) -> Option<String> {
    let text = util::read(&root.join("Cargo.toml"));
    let mut in_section = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_section = t == "[workspace.package]";
            continue;
        }
        if in_section {
            if let Some(rest) = t.strip_prefix("version") {
                let rest = rest.trim_start().strip_prefix('=')?.trim();
                let v = rest.trim_matches('"').trim_matches('\'').to_string();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn json_version(root: &Path, rel: &str) -> Option<String> {
    let text = util::read(&root.join(rel));
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("version")?.as_str().map(|s| s.to_string())
}

fn agents_version(root: &Path) -> Option<String> {
    let text = util::read(&root.join("AGENTS.md"));
    let re = regex::Regex::new(r"当前版本：\*\*([0-9][0-9.]*)\*\*").ok()?;
    re.captures(&text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

/// 从 Cargo.toml 的 `members = [...]` 解析 workspace 成员，再取各成员 Cargo.toml 的 name。
pub fn workspace_members(root: &Path) -> Vec<String> {
    let text = util::read(&root.join("Cargo.toml"));
    let re = regex::Regex::new(r"(?s)\[workspace\][^\[]*?members\s*=\s*\[(.*?)\]").unwrap();
    let mut out = Vec::new();
    if let Some(cap) = re.captures(&text) {
        for m in cap.get(1).unwrap().as_str().split(',') {
            let dir = m.trim().trim_matches('"').trim();
            if dir.is_empty() {
                continue;
            }
            let manifest = root.join(dir).join("Cargo.toml");
            let t = util::read(&manifest);
            let name_re = regex::Regex::new(r#"(?m)^\s*name\s*=\s*"([^"]+)""#).unwrap();
            if let Some(n) = name_re.captures(&t) {
                out.push(n.get(1).unwrap().as_str().to_string());
            }
        }
    }
    out
}

/// 从 Cargo.lock 解析每个包的 version（只返回 `name` 匹配的第一个）。
pub fn lock_versions(root: &Path) -> std::collections::BTreeMap<String, String> {
    let text = util::read(&root.join("Cargo.lock"));
    let mut out = std::collections::BTreeMap::new();
    let mut name: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("name = ") {
            name = Some(rest.trim_matches('"').to_string());
        } else if let Some(rest) = t.strip_prefix("version = ") {
            if let Some(n) = name.take() {
                out.entry(n)
                    .or_insert_with(|| rest.trim_matches('"').to_string());
            }
        }
    }
    out
}

/// 返回 (期望版本, 来源)；或 Err(错误信息)。
fn expected_version(root: &Path, explicit: Option<String>) -> Result<(String, String), String> {
    let cargo = cargo_version(root)
        .ok_or_else(|| "版本检查失败：Cargo.toml 未找到 workspace.package.version".to_string())?;
    if let Some(v) = explicit {
        return Ok((v, "参数".to_string()));
    }
    let mut refs: Vec<String> = Vec::new();
    if let Ok(r) = std::env::var("IRIS_BRANCH") {
        if !r.is_empty() {
            refs.push(r);
        }
    } else {
        for k in ["GITHUB_HEAD_REF", "GITHUB_REF_NAME"] {
            if let Ok(r) = std::env::var(k) {
                if r.is_empty() {
                    continue;
                }
                if k == "GITHUB_REF_NAME"
                    && std::env::var("GITHUB_REF_TYPE").unwrap_or_else(|_| "branch".into()) == "tag"
                {
                    continue;
                }
                refs.push(r);
            }
        }
        if let Ok(out) = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()
        {
            let b = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !b.is_empty() {
                refs.push(b);
            }
        }
    }
    for r in refs {
        let re_new = regex::Regex::new(r"^branch-v([0-9]+\.[0-9]+\.[0-9]+)$").unwrap();
        if let Some(c) = re_new.captures(&r) {
            return Ok((
                c.get(1).unwrap().as_str().to_string(),
                format!("branch branch-v{}", &c[1]),
            ));
        }
        if regex::Regex::new(r"^v[0-9]+\.[0-9]+\.[0-9]+$")
            .unwrap()
            .is_match(&r)
        {
            return Err(format!(
                "版本检查失败：分支名 \"{r}\" 是旧式裸版本名，与同名 tag 冲突——请改名为 branch-{r}"
            ));
        }
    }
    Ok((cargo, "cargo（非版本分支，回退）".to_string()))
}

/// 只推导期望版本（供 gates 推导证据目录），不校验。
pub fn print_expected(root: &Path) -> Option<String> {
    match expected_version(root, None) {
        Ok((v, _)) => Some(v),
        Err(_) => cargo_version(root),
    }
}

pub fn run(args: &[String]) -> i32 {
    let root = util::root();
    let mut explicit: Option<String> = None;
    let mut print_expected = false;
    let mut self_test = false;
    for a in args {
        match a.as_str() {
            "--print-expected" => print_expected = true,
            "--self-test" => self_test = true,
            "-h" | "--help" => {
                println!(
                    "用法：xtask version-check [期望版本 | --from-branch | --print-expected | --self-test]"
                );
                return 0;
            }
            "--from-branch" => {}
            s => explicit = Some(s.trim().trim_start_matches('v').to_string()),
        }
    }
    if self_test {
        return self_test_version(&root);
    }
    let cargo = match cargo_version(&root) {
        Some(v) => v,
        None => {
            eprintln!("版本检查失败：Cargo.toml 未找到 workspace.package.version");
            return 1;
        }
    };
    let exp = match expected_version(&root, explicit.clone()) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if print_expected {
        println!("{}", exp.0);
        return 0;
    }
    let (expected, source) = exp;
    let mut problems = Vec::new();
    let node = json_version(&root, "package.json");
    let tauri = json_version(&root, "src-tauri/tauri.conf.json");
    let agents = agents_version(&root);
    let lock = lock_versions(&root);
    let members = workspace_members(&root);
    if agents.is_none() {
        problems.push("AGENTS.md 未找到「当前版本：**X.Y.Z**」行".to_string());
    }
    if node.as_deref() != Some(&expected) {
        problems.push(format!(
            "package.json version={:?}（期望 {expected}）",
            node
        ));
    }
    if tauri.as_deref() != Some(&expected) {
        problems.push(format!(
            "src-tauri/tauri.conf.json version={:?}（期望 {expected}）",
            tauri
        ));
    }
    if agents.as_deref() != Some(&expected) {
        problems.push(format!(
            "AGENTS.md 当前版本={:?}（期望 {expected}）",
            agents
        ));
    }
    if cargo != expected {
        problems.push(format!("Cargo.toml version={cargo}（期望 {expected}）"));
    }
    if members.is_empty() {
        problems.push("Cargo.toml 未解析出 workspace members".to_string());
    }
    for m in &members {
        match lock.get(m) {
            None => problems.push(format!("Cargo.lock 缺少 workspace 成员 {m}")),
            Some(v) if v != &expected => problems.push(format!(
                "Cargo.lock 成员 {m} version={v}（期望 {expected}）"
            )),
            _ => {}
        }
    }
    if problems.is_empty() {
        println!(
            "版本一致：{expected}（期望来源：{source}；cargo/package.json/tauri.conf.json/AGENTS.md/Cargo.lock[{}] 全部同步）",
            members.join(",")
        );
        0
    } else {
        for p in problems {
            eprintln!("版本检查失败：{p}");
        }
        1
    }
}

fn self_test_version(root: &Path) -> i32 {
    let _ = root;
    let tmp = match std::env::temp_dir().join(format!("iris-xtask-version-{}", std::process::id()))
    {
        p => p,
    };
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    // 自检：只验证核心函数在临时夹具上的行为。
    let mut fails = 0;
    let mk = |dir: &str,
              cargo: &str,
              node: &str,
              tauri: &str,
              agents: &str,
              lock_members: &[(&str, &str)]| {
        let d = tmp.join(dir);
        std::fs::create_dir_all(d.join("src-tauri")).unwrap();
        std::fs::write(d.join("Cargo.toml"), format!("[workspace]\nmembers = [\"crates/a\"]\n\n[workspace.package]\nversion = \"{cargo}\"\n")).unwrap();
        std::fs::create_dir_all(d.join("crates/a")).unwrap();
        std::fs::write(
            d.join("crates/a/Cargo.toml"),
            "[package]\nname = \"iris-core\"\nversion.workspace = true\n",
        )
        .unwrap();
        std::fs::write(
            d.join("package.json"),
            format!("{{\"name\":\"iris\",\"version\":\"{node}\"}}"),
        )
        .unwrap();
        std::fs::write(
            d.join("src-tauri/tauri.conf.json"),
            format!("{{\"productName\":\"Iris\",\"version\":\"{tauri}\"}}"),
        )
        .unwrap();
        std::fs::write(
            d.join("AGENTS.md"),
            format!("# AGENTS\n\n- 当前版本：**{agents}**。\n"),
        )
        .unwrap();
        let mut lock = String::new();
        for (n, v) in lock_members {
            lock.push_str(&format!("[[package]]\nname = \"{n}\"\nversion = \"{v}\"\n"));
        }
        std::fs::write(d.join("Cargo.lock"), lock).unwrap();
        d
    };
    let ok = mk(
        "ok",
        "0.5.0",
        "0.5.0",
        "0.5.0",
        "0.5.0",
        &[("iris-core", "0.5.0")],
    );
    if cargo_version(&ok).as_deref() != Some("0.5.0") {
        fails += 1;
        println!("自检失败：cargo_version");
    }
    if json_version(&ok, "package.json").as_deref() != Some("0.5.0") {
        fails += 1;
        println!("自检失败：package.json");
    }
    if json_version(&ok, "src-tauri/tauri.conf.json").as_deref() != Some("0.5.0") {
        fails += 1;
        println!("自检失败：tauri");
    }
    if agents_version(&ok).as_deref() != Some("0.5.0") {
        fails += 1;
        println!("自检失败：AGENTS");
    }
    if workspace_members(&ok) != vec!["iris-core".to_string()] {
        fails += 1;
        println!("自检失败：workspace_members");
    }
    if lock_versions(&ok).get("iris-core").map(|s| s.as_str()) != Some("0.5.0") {
        fails += 1;
        println!("自检失败：lock_versions");
    }
    // 漂移应被检出
    let drift = mk(
        "drift",
        "0.5.0",
        "0.5.0",
        "0.5.0",
        "0.5.0",
        &[("iris-core", "0.4.9")],
    );
    if lock_versions(&drift).get("iris-core").map(|s| s.as_str()) == Some("0.5.0") {
        fails += 1;
        println!("自检失败：lock drift 应检出");
    }
    // 版本分支推导
    unsafe {
        std::env::set_var("IRIS_BRANCH", "branch-v1.2.3");
    }
    let e = expected_version(&ok, None);
    if e.as_ref().map(|(v, _)| v.as_str()) != Ok("1.2.3") {
        fails += 1;
        println!("自检失败：branch 推导");
    }
    unsafe {
        std::env::set_var("IRIS_BRANCH", "v1.2.3");
    }
    if expected_version(&ok, None).is_ok() {
        fails += 1;
        println!("自检失败：裸 v 分支应硬失败");
    }
    unsafe {
        std::env::remove_var("IRIS_BRANCH");
    }
    let _ = std::fs::remove_dir_all(&tmp);
    if fails == 0 {
        println!("版本一致性脚本自检全部通过");
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 旧 shell 的 `--self-test` 夹具（版本漂移/旧式裸分支等）以单测形式跑。
    #[test]
    fn self_test_passes() {
        let root = util::root();
        assert_eq!(self_test_version(&root), 0, "版本检查自检失败");
    }
}
