//! 文档同步/链接门禁（取代 check-doc-links.sh + check-doc-sync.sh + doc_sync_rules.py）。
//!
//! 保留的规则（v0.12.21 清理：规则 2/5/28 删除，1/1b/6a/6b 合并为版本指针，26 迁 TS 单测）：
//!   7   命令注册表 ↔ docs/commands.md（id / 可见性 / 参数 / 里程碑 / 公共文案术语黑名单）
//!   8   spec §3.5 ↔ 变更记录完整性（docs/spec-history.md，缺失时回退 spec §6）
//!   9   导出依赖版本三处对拍（export-pins.json ↔ PANDOC_VERSION_PIN ↔ Cargo.toml typst）
//!   10  mock-ipc.mjs 命令桩 ↔ 注册表
//!   11  KernelEvent ↔ commands.md 事件表
//!   27  roadmap §1.3 状态 ↔ git tag
//!   28a 只读 IPC 表 ↔ main.rs generate_handler!
//!   28b 事件桥 ↔ commands.md 事件表 ↔ 前端 listenKernel 订阅
//!   28c registry ↔ execute 的 match id 臂
//!   悬空 ADR/债务编号引用检查（docs/AGENTS/README/src/crates，含 decisions/debt 自身）
//!   链接检查：docs/**/*.md 与 README.md/AGENTS.md 的相对链接
//!
//! v0.13.0 新增的文档治理判据（docs/writing.md §4）：
//!   D1  文档生命周期：docs/**/*.md 必须有 frontmatter（kind / owner / review_when），kind 合法
//!   D2  ADR 完整性：决定非空且无省略号、状态四态、已被取代须写取代、断号须在索引声明（已删除 / 已折叠）
//!   D3  悬空引用：扫描面含 decisions.md 与 debt.md 自身；行内 `doc-check:ignore` 豁免；索引声明「已折叠」的编号视为已知锚点
//!   D4  文档规模：contract >600 行、transient >300 行阻断

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use regex::Regex;

use crate::util;

pub fn run(_args: &[String]) -> i32 {
    let root = util::root();
    let mut failed = 0usize;
    let mut f = |m: String| {
        eprintln!("文档检查失败：{m}");
        failed += 1;
    };
    // 链接检查
    let mut link_bad = 0;
    for p in util::walk_ext(&root.join("docs"), &["md"], &["evidence", "dogfood"]) {
        if let Some(msgs) = check_links(&p, &root) {
            for m in msgs {
                println!("断链：{}", p.display());
                println!("    {m}");
            }
            link_bad += 1;
        }
    }
    for name in ["README.md", "AGENTS.md"] {
        let p = root.join(name);
        if p.is_file()
            && let Some(msgs) = check_links(&p, &root)
        {
            for m in msgs {
                println!("断链：{}", p.display());
                println!("    {m}");
            }
            link_bad += 1;
        }
    }
    if link_bad > 0 {
        f(format!("{link_bad} 个文件有断链"));
    }

    check_rule7(&root, &mut f);
    check_rule8(&root, &mut f);
    check_rule9(&root, &mut f);
    check_rule10(&root, &mut f);
    check_rule11(&root, &mut f);
    check_rule27(&root, &mut f);
    check_rule28a(&root, &mut f);
    check_rule28b(&root, &mut f);
    check_rule28c(&root, &mut f);
    check_spec_version_pointer(&root, &mut f);
    check_dangling_refs(&root, &mut f);
    check_d1_lifecycle(&root, &mut f);
    check_d2_adr(&root, &mut f);
    check_d4_size(&root, &mut f);

    if failed > 0 {
        1
    } else {
        println!("文档检查通过");
        0
    }
}

fn check_links(path: &Path, root: &Path) -> Option<Vec<String>> {
    let text = util::read(path);
    let link = Regex::new(r"\]\(([^)#][^)]*)\)").unwrap();
    let inline_code = Regex::new(r"`[^`]*`").unwrap();
    let mut inside = false;
    let mut bad = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("```") {
            inside = !inside;
            continue;
        }
        if inside {
            continue;
        }
        // 剔除行内代码
        let stripped = inline_code.replace_all(line, "");
        for cap in link.captures_iter(&stripped) {
            let target = cap.get(1).unwrap().as_str();
            if target.starts_with("http://")
                || target.starts_with("https://")
                || target.starts_with("mailto:")
                || target.starts_with('#')
                || target.starts_with('<')
            {
                continue;
            }
            let t = target.split('#').next().unwrap_or("");
            if t.is_empty() {
                continue;
            }
            if !path.parent().unwrap_or(root).join(t).exists() {
                bad.push(format!("{}: {}", i + 1, target));
            }
        }
    }
    if bad.is_empty() { None } else { Some(bad) }
}

/// 简化：从 commands.rs 注册表提取 CommandDescriptor 字段。
struct RegEntry {
    title: String,
    description: String,
    visibility: String,
    milestone: String,
    params: Vec<(String, bool)>,
}

fn parse_registry(reg: &str) -> BTreeMap<String, RegEntry> {
    let mut out = BTreeMap::new();
    let block_re = Regex::new(r"CommandDescriptor\s*\{(?s:(.*?))\n\s*\}").unwrap();
    let id_re = Regex::new(r#"id:\s*"([^"]+)""#).unwrap();
    let pre = Regex::new(r#"param\("([^"]+)",\s*"[^"]*",\s*(true|false)\)"#).unwrap();
    for cap in block_re.captures_iter(reg) {
        let body = cap.get(1).unwrap().as_str();
        let Some(id) = id_re.captures(body).map(|c| c[1].to_string()) else {
            continue;
        };
        let get = |pat: &str| -> String {
            Regex::new(pat)
                .ok()
                .and_then(|r| r.captures(body))
                .map(|c| c[1].to_string())
                .unwrap_or_default()
        };
        let visibility = if get(r"visibility:\s*CommandVisibility::(\w+)") == "Internal" {
            "internal".to_string()
        } else {
            "public".to_string()
        };
        let mut params = Vec::new();
        for c in pre.captures_iter(body) {
            params.push((c[1].to_string(), &c[2] == "true"));
        }
        out.insert(
            id,
            RegEntry {
                title: get(r#"title:\s*"([^"]*)""#),
                description: get(r#"description:\s*"([^"]*)""#),
                visibility,
                milestone: get(r#"milestone:\s*"([^"]*)""#),
                params,
            },
        );
    }
    out
}

fn check_rule7(root: &Path, f: &mut impl FnMut(String)) {
    let reg = util::read(&root.join("crates/iris-core/src/commands.rs"));
    let doc = util::read(&root.join("docs/commands.md"));
    let entries = parse_registry(&reg);
    let table_split = doc
        .split("| ID | 参数 | 作用 | 可见性 | 里程碑 |")
        .collect::<Vec<_>>();
    let table = if table_split.len() > 1 {
        table_split[1].split("\n\n说明：").next().unwrap_or("")
    } else {
        ""
    };
    type DocRow = (String, String, Vec<(String, bool)>);
    let mut doc_rows: BTreeMap<String, DocRow> = BTreeMap::new();
    for line in table.lines() {
        let l = line.trim();
        if !l.starts_with("| `") {
            continue;
        }
        let cells: Vec<&str> = l.trim_matches('|').split('|').map(|s| s.trim()).collect();
        if cells.len() < 5 {
            continue;
        }
        let cid = cells[0].trim_matches('`').trim().to_string();
        let params_cell = cells[1];
        let mut params = Vec::new();
        if !params_cell.is_empty() && params_cell != "—" {
            for p in params_cell.split(',') {
                let p = p.trim();
                if !p.is_empty() {
                    params.push((p.trim_end_matches('?').to_string(), !p.ends_with('?')));
                }
            }
        }
        doc_rows.insert(
            cid,
            (
                if cells[3] == "内部" {
                    "internal".into()
                } else {
                    "public".into()
                },
                cells[4].to_string(),
                params,
            ),
        );
    }
    for (cid, (vis, ms, params)) in &doc_rows {
        match entries.get(cid) {
            None => f(format!("规则 7 · commands.md 登记了未注册的命令 {cid}")),
            Some(reg) => {
                if vis != &reg.visibility {
                    f(format!(
                        "规则 7 · {cid} 可见性不一致：commands.md={vis} / registry={}",
                        reg.visibility
                    ));
                }
                if ms != &reg.milestone {
                    f(format!(
                        "规则 7 · {cid} 里程碑不一致：commands.md={ms} / registry={}",
                        reg.milestone
                    ));
                }
                let mut a = params.clone();
                a.sort();
                let mut b = reg.params.clone();
                b.sort();
                if a != b {
                    f(format!(
                        "规则 7 · {cid} 参数不一致：commands.md={a:?} / registry={b:?}"
                    ));
                }
            }
        }
    }
    for cid in entries.keys() {
        if !doc_rows.contains_key(cid) {
            f(format!("规则 7 · 注册表有命令 {cid} 但 commands.md 未登记"));
        }
    }
    let banned = [
        "宿主 UI",
        "内部：",
        "spec §",
        "spec v",
        "frontmatter",
        "hash 必填",
        "黄金样例",
        "GFM",
        ".iris/",
        "vault",
        "（单层）",
        "row_type",
        "块级",
        "块 ID",
        "冻结 ID",
        "#^id",
        "升格为",
        "降格",
        "folder",
        "doc.rename",
        "type: view",
    ];
    for (cid, reg) in &entries {
        if reg.visibility != "public" {
            continue;
        }
        let blob = format!("{} {}", reg.title, reg.description);
        let hits: Vec<&str> = banned
            .iter()
            .filter(|t| blob.contains(**t))
            .cloned()
            .collect();
        if !hits.is_empty() {
            f(format!("规则 7 · {cid} 的用户可见文案含内核术语 {hits:?}"));
        }
    }
}

fn check_rule8(root: &Path, f: &mut impl FnMut(String)) {
    let text = util::read(&root.join("docs/spec.md"));
    let Some(s35) = section_after(&text, "### 3.5", "## 4.") else {
        return;
    };
    let s6_inline = Regex::new(r"(?s)## 6\.[^\n]*\n(.*)$")
        .unwrap()
        .captures(&text)
        .map(|c| c.get(1).unwrap().as_str().to_string())
        .unwrap_or_default();
    // 变更记录已迁出为独立记录类文档；存在时以它为准，缺失时回退 spec §6（历史形态）。
    let history = root.join("docs/spec-history.md");
    let s6 = if history.is_file() {
        util::read(&history)
    } else {
        s6_inline
    };
    let vre = Regex::new(r"v0\.\d+").unwrap();
    let v35: BTreeSet<String> = vre.find_iter(s35).map(|m| m.as_str().to_string()).collect();
    let v6: BTreeSet<String> = vre.find_iter(&s6).map(|m| m.as_str().to_string()).collect();
    let missing: Vec<_> = v35.difference(&v6).cloned().collect();
    if !missing.is_empty() {
        f(format!("规则 8 · §3.5 提到 {missing:?} 但变更记录无对应行"));
    }
    for (needle, label) in [
        ("--resizer-overlap", "区域线相邻性（--resizer-overlap）"),
        (
            "--sidebar-w",
            "侧栏/右栏缺省宽度（--sidebar-w / --panel-w）",
        ),
    ] {
        if !s35.contains(needle) {
            f(format!("规则 8 · §3.5 缺少必须条款：{label}"));
        }
    }
}

fn check_rule9(root: &Path, f: &mut impl FnMut(String)) {
    let pins_text = util::read(&root.join("export-pins.json"));
    let Ok(pins): Result<serde_json::Value, _> = serde_json::from_str(&pins_text) else {
        f("规则 9 · export-pins.json 无法解析".into());
        return;
    };
    let pin_pandoc = pins
        .pointer("/pandoc/version")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let modrs = util::read(&root.join("crates/iris-core/src/export/mod.rs"));
    let re = Regex::new(r#"PANDOC_VERSION_PIN:\s*&str\s*=\s*"([^"]+)""#).unwrap();
    match re.captures(&modrs) {
        None => f("规则 9 · export/mod.rs 找不到 PANDOC_VERSION_PIN".into()),
        Some(c) if &c[1] != pin_pandoc && !pin_pandoc.is_empty() => f(format!(
            "规则 9 · Pandoc 版本不一致：export-pins.json={pin_pandoc} / PANDOC_VERSION_PIN={}",
            &c[1]
        )),
        _ => {}
    }
    let pin_typst = pins
        .pointer("/typst/crate")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let cargo = util::read(&root.join("crates/iris-core/Cargo.toml"));
    if let Some(c) = Regex::new(r#"typst\s*=\s*"=([0-9.]+)""#)
        .unwrap()
        .captures(&cargo)
        && &c[1] != pin_typst
        && !pin_typst.is_empty()
    {
        f(format!(
            "规则 9 · typst 版本不一致：export-pins.json={pin_typst} / Cargo.toml={}",
            &c[1]
        ));
    }
}

fn check_rule10(root: &Path, f: &mut impl FnMut(String)) {
    let reg = util::read(&root.join("crates/iris-core/src/commands.rs"));
    let mock = util::read(&root.join("scripts/visual-regression/mock-ipc.mjs"));
    let entries = parse_registry(&reg);
    let block = mock
        .split_once("const COMMANDS = [")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(b, _)| b)
        .unwrap_or("");
    let mut mocks: BTreeMap<String, String> = BTreeMap::new();
    let re = Regex::new(r#"id:\s*"([^"]+)"\s*,\s*title:\s*"([^"]*)""#).unwrap();
    for c in re.captures_iter(block) {
        mocks.insert(c[1].to_string(), c[2].to_string());
    }
    let missing: Vec<&String> = entries.keys().filter(|k| !mocks.contains_key(*k)).collect();
    let extra: Vec<&String> = mocks.keys().filter(|k| !entries.contains_key(*k)).collect();
    if !missing.is_empty() {
        f(format!("规则 10 · mock-ipc.mjs 缺命令桩：{missing:?}"));
    }
    if !extra.is_empty() {
        f(format!(
            "规则 10 · mock-ipc.mjs 有未注册的命令桩：{extra:?}"
        ));
    }
    for k in entries.keys() {
        if let Some(t) = mocks.get(k)
            && &entries[k].title != t
        {
            f(format!(
                "规则 10 · {k} 标题不一致：registry={:?} / mock={:?}",
                entries[k].title, t
            ));
        }
    }
}

fn check_rule11(root: &Path, f: &mut impl FnMut(String)) {
    let event = util::read(&root.join("crates/iris-core/src/event.rs"));
    let md = util::read(&root.join("docs/commands.md"));
    let mut variants = Vec::new();
    if let Some(c) = Regex::new(r"(?s)enum\s+KernelEvent\s*\{(.*?)\n\}")
        .unwrap()
        .captures(&event)
    {
        let body = c.get(1).unwrap().as_str();
        for vm in Regex::new(r"(?m)^\s+(\w+)\s*(?:\{|\(|,|\n)")
            .unwrap()
            .captures_iter(body)
        {
            variants.push(vm[1].to_string());
        }
    }
    let snake = |name: &str| -> String {
        let mut out = String::new();
        for ch in name.chars() {
            if ch.is_uppercase() {
                out.push('_');
                out.push(ch.to_lowercase().next().unwrap());
            } else {
                out.push(ch);
            }
        }
        out.trim_start_matches('_').to_string()
    };
    let kernel: BTreeSet<String> = variants.iter().map(|v| snake(v)).collect();
    let mut doc_events = Vec::new();
    let mut in_section = false;
    let event_row = Regex::new(r"\|\s*`(\w+\.\w+)`\s*\|").unwrap();
    for line in md.lines() {
        if line.contains("## 事件") {
            in_section = true;
            continue;
        }
        if in_section && line.starts_with("## ") {
            break;
        }
        if in_section
            && line.starts_with('|')
            && let Some(c) = event_row.captures(line)
        {
            doc_events.push(c[1].to_string());
        }
    }
    let doc_snake: BTreeSet<String> = doc_events.iter().map(|e| e.replace('.', "_")).collect();
    let missing: Vec<_> = kernel.difference(&doc_snake).cloned().collect();
    let extra: Vec<_> = doc_snake.difference(&kernel).cloned().collect();
    if !missing.is_empty() {
        f(format!(
            "规则 11 · event.rs 有变体未登记 commands.md：{missing:?}"
        ));
    }
    if !extra.is_empty() {
        f(format!(
            "规则 11 · commands.md 有事件不在 event.rs：{extra:?}"
        ));
    }
}

fn git_tags(root: &Path) -> BTreeSet<String> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["tag", "--list"])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn check_rule27(root: &Path, f: &mut impl FnMut(String)) {
    let roadmap = util::read(&root.join("docs/roadmap.md"));
    let Some(body) = section_after(&roadmap, "### 1.3", "\n## ") else {
        return;
    };
    let tags = git_tags(root);
    let mut checked = 0usize;
    let row_re = Regex::new(r"^\|\s*(\S+)\s*\|(.*)$").unwrap();
    let branch_re = Regex::new(r"^`(branch-)?(v\d+\.\d+\.\d+)`(.*)$").unwrap();
    for line in body.lines() {
        if !line.starts_with('|') {
            continue;
        }
        let cols: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(|s| s.trim())
            .collect();
        if cols.len() < 3 {
            continue;
        }
        let ver = cols[0];
        let branch_col = cols[2];
        let m = branch_re.captures(branch_col);
        let Some(m) = m else { continue };
        let ver2 = &m[2];
        if ver2 != ver {
            f(format!(
                "规则 27 · §1.3 行首版本 {ver} 与分支名 {ver2} 不一致"
            ));
            continue;
        }
        let status = &m[3];
        checked += 1;
        let has_tag = tags.contains(ver);
        if (status.contains("tag 保留") || status.contains("已打 tag")) && !has_tag {
            f(format!(
                "规则 27 · {ver} 标为「已打 tag / tag 保留」但仓库里没有 tag {ver}"
            ));
        } else if status.contains("未打 tag") && has_tag {
            f(format!(
                "规则 27 · {ver} 标为「未打 tag」但仓库里已有 tag {ver}"
            ));
        } else if status.contains("进行中") && has_tag {
            f(format!(
                "规则 27 · {ver} 标为「进行中」但仓库里已有 tag {ver}"
            ));
        }
    }
    let _ = row_re;
    eprintln!("  roadmap §1.3 分支状态 ↔ git tag：{checked} 行已核对（规则 27）");
}

fn check_spec_version_pointer(root: &Path, f: &mut impl FnMut(String)) {
    // 合并 1/1b/6a/6b：spec 头部版本指针必须存在于 docs/README / README / architecture 等入口，
    // 且指针行等于当前 spec 版本。
    let spec = util::read(&root.join("docs/spec.md"));
    let head: String = spec.lines().take(12).collect::<Vec<_>>().join("\n");
    let Some(cap) = Regex::new(r"v0\.\d+").unwrap().captures(&head) else {
        f("规则 1 · docs/spec.md 头部找不到 spec 版本（v0.XX）".into());
        return;
    };
    let ver = cap[0].to_string();
    for name in ["docs/README.md", "README.md"] {
        let text = util::read(&root.join(name));
        if !text.contains(&ver) {
            f(format!("规则 1 · {name} 未出现当前 spec 版本 {ver}"));
        }
    }
}

fn check_rule28a(root: &Path, f: &mut impl FnMut(String)) {
    let main_rs = util::read(&root.join("src-tauri/src/main.rs"));
    let doc = util::read(&root.join("docs/commands.md"));
    let mut handlers: BTreeSet<String> = BTreeSet::new();
    if let Some(m) = Regex::new(r"generate_handler!\s*\[")
        .unwrap()
        .find(&main_rs)
    {
        let start = m.end();
        let bytes: Vec<char> = main_rs[start..].chars().collect();
        let mut depth = 1i32;
        let mut j = 0usize;
        while j < bytes.len() && depth > 0 {
            if bytes[j] == '[' {
                depth += 1;
            } else if bytes[j] == ']' {
                depth -= 1;
            }
            j += 1;
        }
        let body: String = bytes[..j.saturating_sub(1)].iter().collect();
        let body = strip_rust_comments(&body);
        let attr_re = Regex::new(r"#\s*\[[^\]]*\]").unwrap();
        let ident_re = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").unwrap();
        for item in split_top_level(&body) {
            let item = attr_re.replace_all(&item, " ");
            let ids: Vec<&str> = ident_re.find_iter(&item).map(|m| m.as_str()).collect();
            if let Some(last) = ids.last() {
                handlers.insert(last.to_string());
            }
        }
    }
    // table ids
    let tick_ident = Regex::new(r"`([A-Za-z_][A-Za-z0-9_]*)`").unwrap();
    let ident_re = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").unwrap();
    let mut doc_ids: BTreeSet<String> = BTreeSet::new();
    for title in [
        "只读 IPC（不注册为命令）",
        "测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）",
    ] {
        let Some(sec) = section_after(&doc, &format!("## {title}"), "\n## ") else {
            continue;
        };
        let mut lines = sec.lines().peekable();
        while let Some(line) = lines.next() {
            if !line.trim_start().starts_with('|') {
                continue;
            }
            let mut block = vec![line.to_string()];
            while let Some(next) = lines.peek() {
                if next.trim_start().starts_with('|') {
                    block.push(lines.next().unwrap().to_string());
                } else {
                    break;
                }
            }
            for row in block.iter().skip(1) {
                let cells: Vec<&str> = row
                    .trim()
                    .trim_matches('|')
                    .split('|')
                    .map(|s| s.trim())
                    .collect();
                let Some(first) = cells.first() else { continue };
                if first.is_empty() || first.chars().all(|c| c == '-' || c == ':' || c == ' ') {
                    continue;
                }
                if first.contains('`') {
                    for c in tick_ident.captures_iter(first) {
                        doc_ids.insert(c[1].to_string());
                    }
                } else {
                    for c in ident_re.find_iter(first) {
                        doc_ids.insert(c.as_str().to_string());
                    }
                }
            }
        }
    }
    if handlers.is_empty() {
        f("规则 28a · main.rs 的 generate_handler! 列表为空或无法解析".into());
    }
    for n in handlers.difference(&doc_ids) {
        f(format!(
            "规则 28a · main.rs 注册了 handler `{n}`，但 docs/commands.md 的只读 IPC / 测试专用 IPC 表没有它"
        ));
    }
    for n in doc_ids.difference(&handlers) {
        f(format!(
            "规则 28a · docs/commands.md 登记了 `{n}`，但 main.rs 的 generate_handler! 没有它"
        ));
    }
    eprintln!(
        "  只读 IPC ↔ handler：{} 个 handler / {} 条文档登记已核对（规则 28a）",
        handlers.len(),
        doc_ids.len()
    );
}

fn check_rule28b(root: &Path, f: &mut impl FnMut(String)) {
    let ipc_rs = util::read(&root.join("src-tauri/src/ipc.rs"));
    let doc = util::read(&root.join("docs/commands.md"));
    let body = Regex::new(r"(?s)pub fn attach_event_bridge\(.*?\n\}\n")
        .unwrap()
        .find(&ipc_rs)
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();
    let mut code: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let re = Regex::new(
        r#"\(\s*"([a-z0-9_]+(?:\.[a-z0-9_]+)+)",\s*(?:serde_json::)?json!\(\{(.*?)\}\)"#,
    )
    .unwrap();
    let quoted_key = Regex::new(r#"^"([A-Za-z_][A-Za-z0-9_]*)"\s*:"#).unwrap();
    let bare_key = Regex::new(r"^([A-Za-z_][A-Za-z0-9_]*)\s*(?::|$)").unwrap();
    for c in re.captures_iter(&body) {
        let name = c[1].to_string();
        let payload = &c[2];
        let mut keys = BTreeSet::new();
        for item in split_top_level(payload) {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let k = quoted_key
                .captures(item)
                .map(|m| m[1].to_string())
                .or_else(|| bare_key.captures(item).map(|m| m[1].to_string()));
            if let Some(k) = k {
                keys.insert(k);
            }
        }
        code.insert(name, keys);
    }
    let mut docs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let tick_any = Regex::new(r"`([^`]+)`").unwrap();
    if let Some(sec) = section_after(&doc, "## 事件（初版）", "\n## ") {
        for line in sec.lines() {
            if !line.trim_start().starts_with("| `") {
                continue;
            }
            let cells: Vec<&str> = line
                .trim()
                .trim_matches('|')
                .split('|')
                .map(|s| s.trim())
                .collect();
            let names: Vec<String> = tick_any
                .find_iter(cells[0])
                .map(|m| m.as_str().trim_matches('`').to_string())
                .collect();
            if names.is_empty() {
                continue;
            }
            let payload = cells.get(1).copied().unwrap_or("");
            let keys: BTreeSet<String> = if payload.is_empty() || payload == "—" || payload == "-"
            {
                BTreeSet::new()
            } else {
                payload
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            };
            docs.insert(names[0].clone(), keys);
        }
    }
    let mut frontend: BTreeSet<String> = BTreeSet::new();
    let listen_re =
        Regex::new(r#"listenKernel(?:<[^>]*>)?\(\s*(?:"([^"]+)"|'([^']+)'|`([^`]+)`)"#).unwrap();
    for p in util::walk_ext(
        &root.join("src"),
        &["ts", "tsx"],
        &["__tests__", "node_modules"],
    ) {
        let text = util::read(&p);
        let re = &listen_re;
        for c in re.captures_iter(&text) {
            let name = c
                .get(1)
                .or(c.get(2))
                .or(c.get(3))
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            if !name.is_empty() && !name.contains("${") {
                frontend.insert(name);
            }
        }
    }
    if code.is_empty() {
        f("规则 28b · ipc.rs 的 attach_event_bridge 未解析出任何逻辑事件名".into());
    }
    for n in code.keys().filter(|k| !docs.contains_key(*k)) {
        f(format!(
            "规则 28b · 事件桥发射 `{n}`，但 docs/commands.md 事件表没有它"
        ));
    }
    for n in docs.keys().filter(|k| !code.contains_key(*k)) {
        f(format!(
            "规则 28b · docs/commands.md 登记了事件 `{n}`，但事件桥没有发射它"
        ));
    }
    for (n, keys) in &code {
        if let Some(dk) = docs.get(n)
            && dk != keys
        {
            f(format!(
                "规则 28b · 事件 `{n}` 的 payload 键不一致：事件桥 {keys:?} / 文档 {dk:?}"
            ));
        }
    }
    for n in frontend.difference(&docs.keys().cloned().collect()) {
        f(format!(
            "规则 28b · 前端订阅了 `{n}`（listenKernel），但它不在 docs/commands.md 事件表里"
        ));
    }
    eprintln!(
        "  事件桥 ↔ 文档 ↔ 前端：{} 个事件 / {} 个前端订阅已核对（规则 28b）",
        code.len(),
        frontend.len()
    );
}

fn check_rule28c(root: &Path, f: &mut impl FnMut(String)) {
    let rs = util::read(&root.join("crates/iris-core/src/commands.rs"));
    let registry = parse_registry(&rs);
    let code = strip_rust_comments(&rs);
    let mut arms: BTreeSet<String> = BTreeSet::new();
    if let Some(start) = code.find("match id {") {
        let rest = &code[start + "match id {".len()..];
        let chars: Vec<char> = rest.chars().collect();
        let mut depth = 1i32;
        let mut j = 0usize;
        while j < chars.len() && depth > 0 {
            if chars[j] == '{' {
                depth += 1;
            } else if chars[j] == '}' {
                depth -= 1;
            }
            j += 1;
        }
        let block: String = chars[..j.saturating_sub(1)].iter().collect();
        let string_alt =
            Regex::new(r#"(?s)((?:"(?:\\.|[^"\\])*"\s*(?:\|\s*"(?:\\.|[^"\\])*"\s*)*))\s*$"#)
                .unwrap();
        let quoted = Regex::new(r#""([^"]+)""#).unwrap();
        // top-level => positions
        let bc: Vec<char> = block.chars().collect();
        let mut depth = 0i32;
        let mut k = 0usize;
        let mut arrows = Vec::new();
        while k < bc.len() {
            match bc[k] {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                '=' if depth == 0 && k + 1 < bc.len() && bc[k + 1] == '>' => {
                    arrows.push(k);
                    k += 2;
                    continue;
                }
                _ => {}
            }
            k += 1;
        }
        for pos in arrows {
            let before: String = bc[..pos].iter().collect();
            if let Some(c) = string_alt.captures(&before) {
                for m in quoted.find_iter(&c[1]) {
                    arms.insert(m.as_str().trim_matches('"').to_string());
                }
            }
        }
    }
    if registry.is_empty() {
        f("规则 28c · commands.rs 的 registry() 未解析出任何 CommandDescriptor id".into());
    }
    if arms.is_empty() {
        f("规则 28c · commands.rs 的 execute 未解析出任何 match id 臂".into());
    }
    for cid in registry.keys().filter(|k| !arms.contains(*k)) {
        f(format!(
            "规则 28c · 注册表登记了 `{cid}`，但 execute 的 match id 没有对应臂（会落到 NotImplemented）"
        ));
    }
    for cid in arms.iter().filter(|k| !registry.contains_key(*k)) {
        f(format!(
            "规则 28c · execute 有 `{cid}` 臂，但注册表没有登记它"
        ));
    }
    eprintln!(
        "  registry ↔ execute：{} 条注册 / {} 个臂已核对（规则 28c）",
        registry.len(),
        arms.len()
    );
}

/// 取 YAML frontmatter 的字段（首个 `---` 到下一个 `---` 之间）。没有 frontmatter 返回 None。
fn frontmatter_fields(text: &str) -> Option<Vec<(String, String)>> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let mut fields = Vec::new();
    for line in lines {
        let l = line.trim_end();
        if l == "---" {
            return Some(fields);
        }
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        if let Some((k, v)) = l.split_once(':') {
            fields.push((
                k.trim().to_string(),
                v.trim().trim_matches('"').trim_matches('\'').to_string(),
            ));
        }
    }
    None
}

fn fm_get<'a>(fields: &'a [(String, String)], key: &str) -> &'a str {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .unwrap_or("")
}

/// D1 · 文档生命周期：每篇 docs/**/*.md 有 frontmatter，三个字段齐备，kind 合法。
fn check_d1_lifecycle(root: &Path, f: &mut impl FnMut(String)) {
    let mut checked = 0usize;
    for p in util::walk_ext(&root.join("docs"), &["md"], &[]) {
        let rel = util::rel_posix(root, &p);
        let text = util::read(&p);
        let Some(fields) = frontmatter_fields(&text) else {
            f(format!(
                "D1 · {rel} 缺少 frontmatter（首行须是 ---，三个字段 kind / owner / review_when）"
            ));
            continue;
        };
        let kind = fm_get(&fields, "kind");
        if !["contract", "record", "transient"].contains(&kind) {
            f(format!(
                "D1 · {rel} 的 kind 非法：{kind:?}（只允许 contract / record / transient）"
            ));
        }
        if fm_get(&fields, "owner").is_empty() {
            f(format!("D1 · {rel} 缺 owner"));
        }
        if fm_get(&fields, "review_when").is_empty() {
            f(format!("D1 · {rel} 缺 review_when"));
        }
        checked += 1;
    }
    eprintln!("  D1 文档生命周期：{checked} 篇文档已核对");
}

/// D2 · ADR 完整性：决定非空且无省略号、状态只四种、已被取代必须有取代目标、断号须声明。
fn check_d2_adr(root: &Path, f: &mut impl FnMut(String)) {
    let text = util::read(&root.join("docs/decisions.md"));
    let lines: Vec<&str> = text.lines().collect();
    let head_re = Regex::new(r"^### ADR-(\d{4}) · (.+)$").unwrap();
    let mut starts: Vec<(usize, String)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(c) = head_re.captures(line) {
            starts.push((i, c[1].to_string()));
        }
    }
    if starts.is_empty() {
        f("D2 · decisions.md 找不到任何 ADR 条目（### ADR-xxxx · 标题）".into());
        return;
    }
    let mut present: BTreeSet<u32> = BTreeSet::new();
    let sup_re = Regex::new(r"^ADR-\d{4}$").unwrap();
    let adr_id_re = Regex::new(r"ADR-(\d{4})").unwrap();
    let mut checked = 0usize;
    for (idx, (start, num)) in starts.iter().enumerate() {
        present.insert(num.parse().unwrap_or(0));
        let next_adr = starts.get(idx + 1).map(|(i, _)| *i).unwrap_or(lines.len());
        let next_h2 = lines
            .iter()
            .enumerate()
            .skip(*start + 1)
            .find(|(_, l)| l.starts_with("## "))
            .map(|(i, _)| i)
            .unwrap_or(lines.len());
        let end = next_adr.min(next_h2);
        let body = lines[*start..end].join("\n");
        checked += 1;
        let decision = body
            .lines()
            .find(|l| l.trim_start().starts_with("- 决定："))
            .map(|l| l.trim_start().trim_start_matches("- 决定：").trim());
        match decision {
            None => f(format!("D2 · ADR-{num} 缺「决定」行")),
            Some("") => f(format!("D2 · ADR-{num} 的「决定」为空")),
            Some(d) if d.contains('…') || d.contains("...") => {
                f(format!("D2 · ADR-{num} 的「决定」含省略号（截断存根）"))
            }
            _ => {}
        }
        let status = body
            .lines()
            .find(|l| l.trim_start().starts_with("- 状态："))
            .map(|l| l.trim_start().trim_start_matches("- 状态：").trim());
        match status {
            None => f(format!("D2 · ADR-{num} 缺「状态」行")),
            Some(s) if !["接受", "已兑现", "已被取代", "撤回"].contains(&s) => f(
                format!("D2 · ADR-{num} 的状态 {s:?} 不在四态（接受 / 已兑现 / 已被取代 / 撤回）"),
            ),
            Some("已被取代") => {
                let sup = body
                    .lines()
                    .find(|l| l.trim_start().starts_with("- 取代："))
                    .map(|l| l.trim_start().trim_start_matches("- 取代：").trim());
                match sup {
                    None | Some("") => f(format!("D2 · ADR-{num} 已被取代但没有「取代：」行")),
                    Some(s) if !sup_re.is_match(s) => f(format!(
                        "D2 · ADR-{num} 的「取代：」必须是 ADR-xxxx，实际 {s:?}"
                    )),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    // 断号声明：索引里带「已删除」或「已折叠」的行所列 ADR 编号视为已声明。
    let mut declared: BTreeSet<u32> = BTreeSet::new();
    for line in &lines {
        if line.contains("已删除") || line.contains("已折叠") {
            for c in adr_id_re.captures_iter(line) {
                declared.insert(c[1].parse().unwrap_or(0));
            }
        }
    }
    let max = *present.iter().max().unwrap_or(&0);
    for n in 1..=max {
        if !present.contains(&n) && !declared.contains(&n) {
            f(format!(
                "D2 · 编号断号未在索引声明：ADR-{n:04}（索引须有「已删除」或「已折叠」行列出它）"
            ));
        }
        if present.contains(&n) && declared.contains(&n) {
            f(format!(
                "D2 · ADR-{n:04} 已在索引声明（已删除 / 已折叠），但条目仍然存在"
            ));
        }
    }
    eprintln!(
        "  D2 ADR 完整性：{checked} 条 ADR 已核对（断号已声明 {} 个）",
        declared.len()
    );
}

/// D4 · 文档规模：契约类 ≤600 行、阶段类 ≤300 行。
fn check_d4_size(root: &Path, f: &mut impl FnMut(String)) {
    let mut checked = 0usize;
    for p in util::walk_ext(&root.join("docs"), &["md"], &[]) {
        let rel = util::rel_posix(root, &p);
        let text = util::read(&p);
        let Some(fields) = frontmatter_fields(&text) else {
            continue;
        };
        let kind = fm_get(&fields, "kind");
        let n = text.lines().count();
        if kind == "contract" && n > 600 {
            f(format!(
                "D4 · {rel} 是 contract，{n} 行超过上限 600（拆篇或压缩）"
            ));
        }
        if kind == "transient" && n > 300 {
            f(format!(
                "D4 · {rel} 是 transient，{n} 行超过上限 300（阶段类必须短命）"
            ));
        }
        checked += 1;
    }
    eprintln!("  D4 文档规模：{checked} 篇文档已核对（contract ≤600 行 / transient ≤300 行）");
}

fn check_dangling_refs(root: &Path, f: &mut impl FnMut(String)) {
    // 收集债务编号与 ADR 编号
    let debt = util::read(&root.join("docs/debt.md"));
    let decisions = util::read(&root.join("docs/decisions.md"));
    // 债务编号从两张表的**第一列**收集：开放表每行一个编号；已了结锚点按状态分组，
    // 一组一行、编号用顿号分隔（`- **已修 · vX**：A1、A2`）。锚点行前缀接受
    // `- **已修` 与 `- **已了结`（判定不做 / 作废等非「已修」归宿同样是有效锚点，
    // 否则 roadmap 与源码注释里对它们的引用会被判成悬空）。两处都只认行首编号，
    // 免得把正文里的 `A100 显卡` 之类当成编号。
    let debt_id_re = Regex::new(r"\b(A\d+|B\d+|C\d+|G\d+[a-z]?)\b").unwrap();
    let known_debt: BTreeSet<String> = debt
        .lines()
        .filter_map(|l| {
            if let Some(rest) = l.strip_prefix('|') {
                rest.split('|').next().map(|s| s.to_string())
            } else if l.starts_with("- **已修") || l.starts_with("- **已了结") {
                l.split_once('：').map(|(_, ids)| ids.to_string())
            } else {
                None
            }
        })
        .flat_map(|cell| {
            debt_id_re
                .find_iter(&cell)
                .map(|m| m.as_str().to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    let mut known_adr: BTreeSet<String> = Regex::new(r"(?m)^#{2,3} ADR-(\d{4})")
        .unwrap()
        .captures_iter(&decisions)
        .map(|c| format!("ADR-{}", &c[1]))
        .collect();
    let adr_re = Regex::new(r"ADR-\d{4}").unwrap();
    let debt_re = Regex::new(r"\b(A\d+|B\d+|C\d+|G\d+[a-z]?)\b").unwrap();
    // 已折叠的编号仍是有效锚点（内容并入索引行），引用必须能解析；已删除的编号不算。
    for line in decisions.lines() {
        if line.contains("已折叠") {
            for c in adr_re.captures_iter(line) {
                known_adr.insert(c[0].to_string());
            }
        }
    }

    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for pat in ["AGENTS.md", "README.md"] {
        let p = root.join(pat);
        if p.is_file() {
            files.push(p);
        }
    }
    files.extend(util::walk_ext(&root.join("docs"), &["md"], &[]));
    files.extend(util::walk_ext(
        &root.join("src"),
        &["ts", "tsx"],
        &["__tests__"],
    ));
    files.extend(util::walk_ext(&root.join("crates"), &["rs"], &["target"]));
    for p in files {
        let rel = util::rel_posix(root, &p);
        let text = util::read(&p);
        for (i, line) in text.lines().enumerate() {
            // 显式豁免：同一行写 `doc-check:ignore`（用于索引里声明「已删除」的编号）。
            if line.contains("doc-check:ignore") {
                continue;
            }
            for c in adr_re.captures_iter(line) {
                let id = c[0].to_string();
                if !known_adr.contains(&id) {
                    f(format!("悬空引用 · {}:{} 引用了不存在的 {id}", rel, i + 1));
                }
            }
            // 债务编号：只在同一行提到 debt 的引用里检查（`debt.md) B43` / `debt G17`），
            // 避免把「A100 显卡」之类普通文本当真。
            if !line.contains("debt") {
                continue;
            }
            for m in debt_re.find_iter(line) {
                let id = m.as_str();
                if !known_debt.contains(id) {
                    let msg = format!("悬空引用 · {}:{} 引用了不存在的债务编号 {id}", rel, i + 1);
                    f(msg);
                }
            }
        }
    }
}

/// 取 `heading` 行之后、下一个 `next_marker` 之前的正文（无 lookahead 的正则替代）。
fn section_after<'a>(text: &'a str, heading: &str, next_marker: &str) -> Option<&'a str> {
    let start = text.find(heading)?;
    let rest = &text[start + heading.len()..];
    let end = rest.find(next_marker).unwrap_or(rest.len());
    Some(&rest[..end])
}

fn strip_rust_comments(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    let n = chars.len();
    while i < n {
        let c = chars[i];
        if c == '/' && i + 1 < n && chars[i + 1] == '/' {
            let mut j = i;
            while j < n && chars[j] != '\n' {
                j += 1;
            }
            for _ in i..j {
                out.push(' ');
            }
            i = j;
            continue;
        }
        if c == '/' && i + 1 < n && chars[i + 1] == '*' {
            let mut depth = 1i32;
            let mut j = i + 2;
            while j < n && depth > 0 {
                if j + 1 < n && chars[j] == '/' && chars[j + 1] == '*' {
                    depth += 1;
                    j += 2;
                } else if j + 1 < n && chars[j] == '*' && chars[j + 1] == '/' {
                    depth -= 1;
                    j += 2;
                } else {
                    j += 1;
                }
            }
            for ch in &chars[i..j] {
                out.push(if *ch == '\n' { '\n' } else { ' ' });
            }
            i = j;
            continue;
        }
        if c == '"' {
            let mut j = i + 1;
            while j < n {
                if chars[j] == '\\' {
                    j += 2;
                    continue;
                }
                if chars[j] == '"' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            out.extend(&chars[i..j]);
            i = j;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn split_top_level(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = Vec::new();
    let mut buf = String::new();
    let mut depth = 0i32;
    let mut i = 0usize;
    let n = chars.len();
    while i < n {
        let c = chars[i];
        if c == '"' {
            let start = i;
            let mut j = i + 1;
            while j < n {
                if chars[j] == '\\' {
                    j += 2;
                    continue;
                }
                if chars[j] == '"' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            buf.extend(&chars[start..j]);
            i = j;
            continue;
        }
        if c == '(' || c == '[' || c == '{' {
            depth += 1;
        } else if c == ')' || c == ']' || c == '}' {
            depth -= 1;
        }
        if c == ',' && depth == 0 {
            parts.push(std::mem::take(&mut buf));
            i += 1;
            continue;
        }
        buf.push(c);
        i += 1;
    }
    if !buf.trim().is_empty() {
        parts.push(buf);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("iris-doccheck-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn section_after_takes_body_until_next_heading() {
        let text = "### 3.5 界面尺度\n\n正文 A\n\n## 4. 其他\n\n别的\n";
        let got = section_after(text, "### 3.5", "\n## ").unwrap();
        assert!(got.contains("正文 A"));
        assert!(!got.contains("别的"));
    }

    #[test]
    fn check_links_reports_missing_target() {
        let root = tmp("links");
        let doc = root.join("a.md");
        std::fs::write(&doc, "见 [存在](b.md) 与 [缺失](c.md)。\n").unwrap();
        std::fs::write(root.join("b.md"), "x").unwrap();
        let bad = check_links(&doc, &root).expect("应有断链");
        assert_eq!(bad.len(), 1);
        assert!(bad[0].contains("c.md"));
        // 行内代码/外链/锚点不算
        std::fs::write(
            &doc,
            "`[不是链接](c.md)` [外](https://example.com) [锚](#x)\n",
        )
        .unwrap();
        assert!(check_links(&doc, &root).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn dangling_adr_is_reported_and_known_adr_is_not() {
        // 在临时根上放最小的 docs/decisions.md、docs/debt.md 与引用文件
        let root = tmp("dangling");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/decisions.md"), "## ADR-0001 · 测试\n").unwrap();
        std::fs::write(root.join("docs/debt.md"), "| G1 | 测试 | x | 已修 |\n").unwrap();
        let bogus = format!("ADR-{:04}", 99);
        std::fs::write(
            root.join("docs/spec.md"),
            format!("见 [ADR-0001](decisions.md) 与 {bogus}。\n"),
        )
        .unwrap();
        let mut msgs = Vec::new();
        check_dangling_refs(&root, &mut |m| msgs.push(m));
        assert!(
            msgs.iter().any(|m| m.contains(&bogus)),
            "应报告悬空 ADR：{msgs:?}"
        );
        assert!(
            !msgs.iter().any(|m| m.contains("ADR-0001")),
            "已知 ADR 不应报告：{msgs:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod rule_fixtures {
    //! 保留规则（7 / 8 / 9 / 10 / 11 / 27 / 28a / 28b / 28c / spec 版本指针 / 悬空债务编号）
    //! 的正/负夹具：每条规则一组「必须报出」与「一致态不得误报」。
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    fn root_with(files: &[(&str, &str)]) -> std::path::PathBuf {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("iris-doccheck-fixture-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (rel, content) in files {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, content).unwrap();
        }
        root
    }

    fn assert_blocked(name: &str, msgs: &[String], want: &str) {
        assert!(
            msgs.iter().any(|m| m.contains(want)),
            "{name}: 应报出含「{want}」的失败，实际：{msgs:#?}"
        );
    }

    fn assert_clean(name: &str, msgs: &[String]) {
        assert!(msgs.is_empty(), "{name}: 一致态不得误报，实际：{msgs:#?}");
    }

    const REGISTRY_ONE: &str = r#"pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于 Iris".into(),
            description: "版本与构建信息".into(),
            visibility: CommandVisibility::Public,
            milestone: "M0".into(),
            params: vec![],
        },
    ]
}
"#;

    const DOC_ROW_OK: &str = "| ID | 参数 | 作用 | 可见性 | 里程碑 |\n|---|---|---|---|---|\n| `app.about` | — | 显示版本与构建信息 | 公共 | M0 |\n";

    #[test]
    fn rule7_registry_vs_commands_doc() {
        let ok = root_with(&[
            ("crates/iris-core/src/commands.rs", REGISTRY_ONE),
            ("docs/commands.md", DOC_ROW_OK),
        ]);
        let mut msgs = Vec::new();
        check_rule7(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 7 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let unregistered = root_with(&[
            ("crates/iris-core/src/commands.rs", REGISTRY_ONE),
            (
                "docs/commands.md",
                "| ID | 参数 | 作用 | 可见性 | 里程碑 |\n|---|---|---|---|---|\n| `app.other` | — | 别的 | 公共 | M0 |\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule7(&unregistered, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 7 未登记",
            &msgs,
            "注册表有命令 app.about 但 commands.md 未登记",
        );
        let _ = std::fs::remove_dir_all(&unregistered);

        let vis = root_with(&[
            ("crates/iris-core/src/commands.rs", REGISTRY_ONE),
            (
                "docs/commands.md",
                "| ID | 参数 | 作用 | 可见性 | 里程碑 |\n|---|---|---|---|---|\n| `app.about` | — | 显示版本与构建信息 | 内部 | M0 |\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule7(&vis, &mut |m| msgs.push(m));
        assert_blocked("规则 7 可见性", &msgs, "可见性不一致");
        let _ = std::fs::remove_dir_all(&vis);

        let reg = REGISTRY_ONE.replace(
            "params: vec![],",
            "params: vec![param(\"path\", \"string\", true)],",
        );
        let params = root_with(&[
            ("crates/iris-core/src/commands.rs", reg.as_str()),
            ("docs/commands.md", DOC_ROW_OK),
        ]);
        let mut msgs = Vec::new();
        check_rule7(&params, &mut |m| msgs.push(m));
        assert_blocked("规则 7 参数", &msgs, "参数不一致");
        let _ = std::fs::remove_dir_all(&params);

        let reg = REGISTRY_ONE.replace("版本与构建信息", "读取 vault 索引");
        let jargon = root_with(&[
            ("crates/iris-core/src/commands.rs", reg.as_str()),
            ("docs/commands.md", DOC_ROW_OK),
        ]);
        let mut msgs = Vec::new();
        check_rule7(&jargon, &mut |m| msgs.push(m));
        assert_blocked("规则 7 内核术语", &msgs, "用户可见文案含内核术语");
        let _ = std::fs::remove_dir_all(&jargon);
    }

    fn spec_fixture(s35: &str, s6: &str) -> String {
        format!(
            "> v0.50 · 2026-12-19 · 状态：冻结\n\n### 3.5 视觉与排版契约「砚」\n\n{s35}\n\n## 4. 性能预算\n\n预算正文。\n\n## 6. 变更记录\n\n{s6}\n"
        )
    }

    #[test]
    fn rule8_spec_35_versions_must_be_registered_in_section6() {
        let spec = spec_fixture(
            "- 区域线相邻性 `--resizer-overlap`；侧栏宽度 `--sidebar-w`（v0.50 修订）。",
            "| 日期 | 版本 | 摘要 |\n|---|---|---|\n| 2026-12-19 | v0.50 | 视觉契约 |",
        );
        let ok = root_with(&[("docs/spec.md", spec.as_str())]);
        let mut msgs = Vec::new();
        check_rule8(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 8 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let spec = spec_fixture(
            "- 区域线相邻性 `--resizer-overlap`；侧栏宽度 `--sidebar-w`（v0.99 修订）。",
            "| 日期 | 版本 | 摘要 |\n|---|---|---|\n| 2026-12-19 | v0.50 | 视觉契约 |",
        );
        let missing_version = root_with(&[("docs/spec.md", spec.as_str())]);
        let mut msgs = Vec::new();
        check_rule8(&missing_version, &mut |m| msgs.push(m));
        assert_blocked("规则 8 版本未登记", &msgs, "但变更记录无对应行");
        let _ = std::fs::remove_dir_all(&missing_version);

        let spec = spec_fixture(
            "- 侧栏宽度 `--sidebar-w`（v0.50 修订）。",
            "| 日期 | 版本 | 摘要 |\n|---|---|---|\n| 2026-12-19 | v0.50 | 视觉契约 |",
        );
        let missing_clause = root_with(&[("docs/spec.md", spec.as_str())]);
        let mut msgs = Vec::new();
        check_rule8(&missing_clause, &mut |m| msgs.push(m));
        assert_blocked("规则 8 缺必须条款", &msgs, "缺少必须条款");
        let _ = std::fs::remove_dir_all(&missing_clause);
    }

    #[test]
    fn rule8_reads_spec_history_when_present() {
        let spec = r#"> v0.50 · 2026-12-19 · 状态：冻结

### 3.5 视觉与排版契约「砚」

- 区域线相邻性 `--resizer-overlap`；侧栏宽度 `--sidebar-w`（v0.50 修订）。

## 4. 性能预算

预算正文。

## 6. 变更记录

> 变更记录已迁出为独立记录类文档 spec-history.md。
"#;
        let ok = root_with(&[
            ("docs/spec.md", spec),
            (
                "docs/spec-history.md",
                r#"| 日期 | 版本 | 摘要 |
|---|---|---|
| 2026-12-19 | v0.50 | 视觉契约 |
"#,
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule8(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 8 读 spec-history", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let bad = root_with(&[
            ("docs/spec.md", spec),
            (
                "docs/spec-history.md",
                r#"| 日期 | 版本 | 摘要 |
|---|---|---|
| 2026-12-01 | v0.49 | 旧 |
"#,
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule8(&bad, &mut |m| msgs.push(m));
        assert_blocked("规则 8 spec-history 缺版本", &msgs, "但变更记录无对应行");
        let _ = std::fs::remove_dir_all(&bad);
    }

    #[test]
    fn rule9_export_pins_three_way() {
        let ok = root_with(&[
            (
                "export-pins.json",
                r#"{"pandoc":{"version":"3.14"},"typst":{"crate":"0.15.1"}}"#,
            ),
            (
                "crates/iris-core/src/export/mod.rs",
                "pub const PANDOC_VERSION_PIN: &str = \"3.14\";\n",
            ),
            ("crates/iris-core/Cargo.toml", "typst = \"=0.15.1\"\n"),
        ]);
        let mut msgs = Vec::new();
        check_rule9(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 9 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let pandoc = root_with(&[
            (
                "export-pins.json",
                r#"{"pandoc":{"version":"3.14"},"typst":{"crate":"0.15.1"}}"#,
            ),
            (
                "crates/iris-core/src/export/mod.rs",
                "pub const PANDOC_VERSION_PIN: &str = \"3.13\";\n",
            ),
            ("crates/iris-core/Cargo.toml", "typst = \"=0.15.1\"\n"),
        ]);
        let mut msgs = Vec::new();
        check_rule9(&pandoc, &mut |m| msgs.push(m));
        assert_blocked("规则 9 Pandoc", &msgs, "Pandoc 版本不一致");
        let _ = std::fs::remove_dir_all(&pandoc);

        let typst = root_with(&[
            (
                "export-pins.json",
                r#"{"pandoc":{"version":"3.14"},"typst":{"crate":"0.15.1"}}"#,
            ),
            (
                "crates/iris-core/src/export/mod.rs",
                "pub const PANDOC_VERSION_PIN: &str = \"3.14\";\n",
            ),
            ("crates/iris-core/Cargo.toml", "typst = \"=0.14.0\"\n"),
        ]);
        let mut msgs = Vec::new();
        check_rule9(&typst, &mut |m| msgs.push(m));
        assert_blocked("规则 9 typst", &msgs, "typst 版本不一致");
        let _ = std::fs::remove_dir_all(&typst);

        let broken = root_with(&[("export-pins.json", "{ not json")]);
        let mut msgs = Vec::new();
        check_rule9(&broken, &mut |m| msgs.push(m));
        assert_blocked("规则 9 无法解析", &msgs, "export-pins.json 无法解析");
        let _ = std::fs::remove_dir_all(&broken);
    }

    #[test]
    fn rule10_mock_ipc_stubs_vs_registry() {
        let ok = root_with(&[
            ("crates/iris-core/src/commands.rs", REGISTRY_ONE),
            (
                "scripts/visual-regression/mock-ipc.mjs",
                "const COMMANDS = [\n  { id: \"app.about\", title: \"关于 Iris\" },\n];\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule10(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 10 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let missing = root_with(&[
            ("crates/iris-core/src/commands.rs", REGISTRY_ONE),
            (
                "scripts/visual-regression/mock-ipc.mjs",
                "const COMMANDS = [\n];\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule10(&missing, &mut |m| msgs.push(m));
        assert_blocked("规则 10 缺桩", &msgs, "mock-ipc.mjs 缺命令桩");
        let _ = std::fs::remove_dir_all(&missing);

        let extra = root_with(&[
            ("crates/iris-core/src/commands.rs", REGISTRY_ONE),
            (
                "scripts/visual-regression/mock-ipc.mjs",
                "const COMMANDS = [\n  { id: \"app.about\", title: \"关于 Iris\" },\n  { id: \"app.ghost\", title: \"幽灵\" },\n];\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule10(&extra, &mut |m| msgs.push(m));
        assert_blocked("规则 10 多桩", &msgs, "有未注册的命令桩");
        let _ = std::fs::remove_dir_all(&extra);

        let title = root_with(&[
            ("crates/iris-core/src/commands.rs", REGISTRY_ONE),
            (
                "scripts/visual-regression/mock-ipc.mjs",
                "const COMMANDS = [\n  { id: \"app.about\", title: \"关于\" },\n];\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule10(&title, &mut |m| msgs.push(m));
        assert_blocked("规则 10 标题", &msgs, "标题不一致");
        let _ = std::fs::remove_dir_all(&title);
    }

    const EVENT_RS: &str = "pub enum KernelEvent {\n    IndexReady { docs: u32 },\n    DocChanged { rel_path: String },\n}\n";
    const EVENT_DOC: &str = "## 事件（初版）\n\n| 事件 | 载荷 | 说明 |\n|---|---|---|\n| `index.ready` | docs, blocks | 索引可用 |\n| `doc.changed` | relPath, change | 文档变更 |\n";

    #[test]
    fn rule11_kernel_events_vs_commands_doc() {
        let ok = root_with(&[
            ("crates/iris-core/src/event.rs", EVENT_RS),
            ("docs/commands.md", EVENT_DOC),
        ]);
        let mut msgs = Vec::new();
        check_rule11(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 11 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let missing = root_with(&[
            ("crates/iris-core/src/event.rs", EVENT_RS),
            (
                "docs/commands.md",
                "## 事件（初版）\n\n| 事件 | 载荷 | 说明 |\n|---|---|---|\n| `index.ready` | docs, blocks | 索引可用 |\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule11(&missing, &mut |m| msgs.push(m));
        assert_blocked("规则 11 未登记", &msgs, "event.rs 有变体未登记 commands.md");
        let _ = std::fs::remove_dir_all(&missing);

        let extra = root_with(&[
            ("crates/iris-core/src/event.rs", EVENT_RS),
            (
                "docs/commands.md",
                "## 事件（初版）\n\n| 事件 | 载荷 | 说明 |\n|---|---|---|\n| `index.ready` | docs, blocks | 索引可用 |\n| `doc.changed` | relPath, change | 文档变更 |\n| `ghost.event` | x | 不存在 |\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule11(&extra, &mut |m| msgs.push(m));
        assert_blocked("规则 11 多登记", &msgs, "commands.md 有事件不在 event.rs");
        let _ = std::fs::remove_dir_all(&extra);
    }

    fn git(root: &std::path::Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .expect("git 可用");
        assert!(
            out.status.success(),
            "git {args:?} 失败：{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn roadmap_fixture(rows: &str) -> String {
        format!(
            "## 1. 里程碑\n\n### 1.3 版本与里程碑映射\n\n| 产品版本 | 阶段 | 分支名 |\n|---|---|---|\n{rows}\n\n## 2. 发布标准\n"
        )
    }

    #[test]
    fn rule27_roadmap_branch_status_vs_git_tag() {
        let roadmap = roadmap_fixture(
            "| v0.1.0 | M0 | `branch-v0.1.0`（已合入，tag 保留） |\n| v0.2.0 | M1a | `v0.2.0`（已合入，未打 tag） |\n",
        );
        let root = root_with(&[("docs/roadmap.md", roadmap.as_str())]);
        git(&root, &["init", "-q"]);
        git(
            &root,
            &[
                "-c",
                "user.email=t@example.com",
                "-c",
                "user.name=t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "x",
            ],
        );
        git(&root, &["tag", "v0.1.0"]);
        let mut msgs = Vec::new();
        check_rule27(&root, &mut |m| msgs.push(m));
        assert_clean("规则 27 正向", &msgs);

        git(&root, &["tag", "v0.2.0"]);
        let mut msgs = Vec::new();
        check_rule27(&root, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 27 未打 tag 却已有",
            &msgs,
            "标为「未打 tag」但仓库里已有 tag v0.2.0",
        );

        git(&root, &["tag", "-d", "v0.1.0"]);
        let mut msgs = Vec::new();
        check_rule27(&root, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 27 tag 保留却无 tag",
            &msgs,
            "标为「已打 tag / tag 保留」但仓库里没有 tag v0.1.0",
        );
        let _ = std::fs::remove_dir_all(&root);

        let roadmap = roadmap_fixture("| v0.3.0 | M1b | `branch-v0.9.9`（已合入，未打 tag） |\n");
        let mismatch = root_with(&[("docs/roadmap.md", roadmap.as_str())]);
        git(&mismatch, &["init", "-q"]);
        git(
            &mismatch,
            &[
                "-c",
                "user.email=t@example.com",
                "-c",
                "user.name=t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "x",
            ],
        );
        let mut msgs = Vec::new();
        check_rule27(&mismatch, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 27 版本与分支名不一致",
            &msgs,
            "与分支名 v0.9.9 不一致",
        );
        let _ = std::fs::remove_dir_all(&mismatch);
    }

    const MAIN_RS: &str = "fn main() {\n    tauri::generate_handler![\n        view_note_model,\n        test_config,\n    ];\n}\n";
    const IPC_DOC: &str = "## 只读 IPC（不注册为命令）\n\n| IPC | 参数 | 作用 |\n|---|---|---|\n| `view_note_model` | viewPath | 视图笔记模型 |\n\n## 测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）\n\n| IPC | 参数 | 作用 |\n|---|---|---|\n| `test_config` | — | 测试配置 |\n";

    #[test]
    fn rule28a_readonly_ipc_table_vs_generate_handler() {
        let ok = root_with(&[
            ("src-tauri/src/main.rs", MAIN_RS),
            ("docs/commands.md", IPC_DOC),
        ]);
        let mut msgs = Vec::new();
        check_rule28a(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 28a 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let missing = root_with(&[
            ("src-tauri/src/main.rs", MAIN_RS),
            (
                "docs/commands.md",
                "## 只读 IPC（不注册为命令）\n\n| IPC | 参数 | 作用 |\n|---|---|---|\n| `view_note_model` | viewPath | 视图笔记模型 |\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule28a(&missing, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 28a handler 未登记",
            &msgs,
            "但 docs/commands.md 的只读 IPC",
        );
        let _ = std::fs::remove_dir_all(&missing);

        let doc = format!("{IPC_DOC}| `ghost_ipc` | — | 不存在 |\n");
        let extra = root_with(&[
            ("src-tauri/src/main.rs", MAIN_RS),
            ("docs/commands.md", doc.as_str()),
        ]);
        let mut msgs = Vec::new();
        check_rule28a(&extra, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 28a 文档多登记",
            &msgs,
            "但 main.rs 的 generate_handler! 没有它",
        );
        let _ = std::fs::remove_dir_all(&extra);

        let empty = root_with(&[
            ("src-tauri/src/main.rs", "fn main() {}\n"),
            ("docs/commands.md", IPC_DOC),
        ]);
        let mut msgs = Vec::new();
        check_rule28a(&empty, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 28a 空列表",
            &msgs,
            "generate_handler! 列表为空或无法解析",
        );
        let _ = std::fs::remove_dir_all(&empty);
    }

    const BRIDGE_RS: &str = "pub fn attach_event_bridge(app: &App) {\n    let _ = (\n        (\"index.ready\", json!({ \"docs\": 1, \"blocks\": 2 })),\n        (\"doc.changed\", serde_json::json!({ \"relPath\": \"a.md\", \"change\": \"modified\" })),\n    );\n}\n";

    #[test]
    fn rule28b_event_bridge_vs_doc_and_frontend() {
        let ok = root_with(&[
            ("src-tauri/src/ipc.rs", BRIDGE_RS),
            ("docs/commands.md", EVENT_DOC),
            (
                "src/ipc/events.ts",
                "listenKernel(\"index.ready\", () => {});\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule28b(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 28b 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let bridge = BRIDGE_RS.replace(
            "\"docs\": 1, \"blocks\": 2",
            "\"docs\": 1, \"blocks\": 2, \"extra\": 3",
        );
        let keys = root_with(&[
            ("src-tauri/src/ipc.rs", bridge.as_str()),
            ("docs/commands.md", EVENT_DOC),
        ]);
        let mut msgs = Vec::new();
        check_rule28b(&keys, &mut |m| msgs.push(m));
        assert_blocked("规则 28b payload 键", &msgs, "payload 键不一致");
        let _ = std::fs::remove_dir_all(&keys);

        let frontend = root_with(&[
            ("src-tauri/src/ipc.rs", BRIDGE_RS),
            ("docs/commands.md", EVENT_DOC),
            (
                "src/ipc/events.ts",
                "listenKernel(\"ghost.event\", () => {});\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_rule28b(&frontend, &mut |m| msgs.push(m));
        assert_blocked(
            "规则 28b 前端订阅",
            &msgs,
            "但它不在 docs/commands.md 事件表里",
        );
        let _ = std::fs::remove_dir_all(&frontend);
    }

    #[test]
    fn rule28c_registry_vs_execute_arms() {
        let execute = "\npub fn execute(id: &str) {\n    match id {\n        \"app.about\" => {},\n        _ => {},\n    }\n}\n";
        let rs = format!("{REGISTRY_ONE}{execute}");
        let ok = root_with(&[("crates/iris-core/src/commands.rs", rs.as_str())]);
        let mut msgs = Vec::new();
        check_rule28c(&ok, &mut |m| msgs.push(m));
        assert_clean("规则 28c 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let rs = format!(
            "{REGISTRY_ONE}\npub fn execute(id: &str) {{\n    match id {{\n        _ => {{}},\n    }}\n}}\n"
        );
        let no_arm = root_with(&[("crates/iris-core/src/commands.rs", rs.as_str())]);
        let mut msgs = Vec::new();
        check_rule28c(&no_arm, &mut |m| msgs.push(m));
        assert_blocked("规则 28c 缺臂", &msgs, "但 execute 的 match id 没有对应臂");
        let _ = std::fs::remove_dir_all(&no_arm);

        let rs = format!(
            "{REGISTRY_ONE}\npub fn execute(id: &str) {{\n    match id {{\n        \"app.about\" => {{}},\n        \"app.ghost\" => {{}},\n        _ => {{}},\n    }}\n}}\n"
        );
        let extra_arm = root_with(&[("crates/iris-core/src/commands.rs", rs.as_str())]);
        let mut msgs = Vec::new();
        check_rule28c(&extra_arm, &mut |m| msgs.push(m));
        assert_blocked("规则 28c 多臂", &msgs, "但注册表没有登记它");
        let _ = std::fs::remove_dir_all(&extra_arm);
    }

    #[test]
    fn spec_version_pointer_must_appear_in_entry_docs() {
        let ok = root_with(&[
            ("docs/spec.md", "> v0.50 · 2026-12-19 · 状态：冻结\n"),
            ("docs/README.md", "当前 spec v0.50\n"),
            ("README.md", "契约见 spec v0.50\n"),
        ]);
        let mut msgs = Vec::new();
        check_spec_version_pointer(&ok, &mut |m| msgs.push(m));
        assert_clean("spec 版本指针正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let missing = root_with(&[
            ("docs/spec.md", "> v0.50 · 2026-12-19 · 状态：冻结\n"),
            ("docs/README.md", "当前 spec v0.50\n"),
            ("README.md", "没有版本指针\n"),
        ]);
        let mut msgs = Vec::new();
        check_spec_version_pointer(&missing, &mut |m| msgs.push(m));
        assert_blocked(
            "spec 版本指针缺失",
            &msgs,
            "README.md 未出现当前 spec 版本 v0.50",
        );
        let _ = std::fs::remove_dir_all(&missing);

        let no_version = root_with(&[
            ("docs/spec.md", "> 状态：冻结\n"),
            ("docs/README.md", "x\n"),
            ("README.md", "x\n"),
        ]);
        let mut msgs = Vec::new();
        check_spec_version_pointer(&no_version, &mut |m| msgs.push(m));
        assert_blocked("spec 头部无版本", &msgs, "头部找不到 spec 版本");
        let _ = std::fs::remove_dir_all(&no_version);
    }

    #[test]
    fn dangling_debt_id_is_reported_and_known_is_not() {
        // 悬空编号动态构造：源码里不能出现字面「debt + 编号」，否则本仓库的
        // doc-check 会把这行当成真引用而误报。
        let base = |ref_line: &str| {
            root_with(&[
                ("docs/debt.md", "| A1 | 测试 | x | 延后 |\n"),
                ("docs/decisions.md", "## ADR-0001 · 测试\n"),
                ("docs/other.md", ref_line),
            ])
        };
        let ok = base("见 debt A1 的处置。\n");
        let mut msgs = Vec::new();
        check_dangling_refs(&ok, &mut |m| msgs.push(m));
        assert_clean("债务编号正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let bogus = format!("A{}", 99);
        let line = format!("见 debt {bogus} 的处置。\n");
        let bad = base(line.as_str());
        let mut msgs = Vec::new();
        check_dangling_refs(&bad, &mut |m| msgs.push(m));
        assert_blocked(
            "债务编号悬空",
            &msgs,
            &format!("引用了不存在的债务编号 {bogus}"),
        );
        let _ = std::fs::remove_dir_all(&bad);
    }

    #[test]
    fn closed_anchor_labels_are_collected() {
        // 非「已修」归宿的锚点行（判定不做 / 作废）同样是有效编号锚点。
        let id = format!("A{}", 77);
        let anchor = format!("- **已了结（判定不做）· v0.13.0**：{id}\n");
        let ref_line = format!("见 debt {id} 的处置。\n");
        let root = root_with(&[
            ("docs/debt.md", anchor.as_str()),
            ("docs/decisions.md", "## ADR-0001 · 测试\n"),
            ("docs/other.md", ref_line.as_str()),
        ]);
        let mut msgs = Vec::new();
        check_dangling_refs(&root, &mut |m| msgs.push(m));
        assert_clean("非已修锚点可解析", &msgs);
        let _ = std::fs::remove_dir_all(&root);
    }

    // ---- v0.13.0 文档治理判据 D1–D4 的正/负夹具 ----

    const FM_OK: &str =
        "---\nkind: contract\nowner: skahanium\nreview_when: 变更时\n---\n\n# 文档\n";

    #[test]
    fn d1_lifecycle_requires_frontmatter_kind_and_fields() {
        let ok = root_with(&[
            ("docs/a.md", FM_OK),
            (
                "docs/b.md",
                "---\nkind: record\nowner: x\nreview_when: 新增时\n---\n\n# B\n",
            ),
        ]);
        let mut msgs = Vec::new();
        check_d1_lifecycle(&ok, &mut |m| msgs.push(m));
        assert_clean("D1 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let no_fm = root_with(&[("docs/a.md", "# 没有 frontmatter\n")]);
        let mut msgs = Vec::new();
        check_d1_lifecycle(&no_fm, &mut |m| msgs.push(m));
        assert_blocked("D1 缺 frontmatter", &msgs, "缺少 frontmatter");
        let _ = std::fs::remove_dir_all(&no_fm);

        let bad_kind = root_with(&[(
            "docs/a.md",
            "---\nkind: note\nowner: x\nreview_when: y\n---\n\n# A\n",
        )]);
        let mut msgs = Vec::new();
        check_d1_lifecycle(&bad_kind, &mut |m| msgs.push(m));
        assert_blocked("D1 kind 非法", &msgs, "kind 非法");
        let _ = std::fs::remove_dir_all(&bad_kind);

        let missing = root_with(&[("docs/a.md", "---\nkind: contract\nowner: x\n---\n\n# A\n")]);
        let mut msgs = Vec::new();
        check_d1_lifecycle(&missing, &mut |m| msgs.push(m));
        assert_blocked("D1 缺 review_when", &msgs, "缺 review_when");
        let _ = std::fs::remove_dir_all(&missing);
    }

    const ADR_OK: &str = "## 索引\n\n- 编号 0001–0002。\n\n### ADR-0001 · 甲\n\n- 决定：做甲。\n- 现行文本：x\n- 重估触发：无（未触发）\n- 状态：接受\n\n### ADR-0002 · 乙\n\n- 决定：做乙。\n- 现行文本：x\n- 重估触发：无（未触发）\n- 状态：已被取代\n- 取代：ADR-0001\n";

    fn d2(text: &str) -> Vec<String> {
        let root = root_with(&[("docs/decisions.md", text)]);
        let mut msgs = Vec::new();
        check_d2_adr(&root, &mut |m| msgs.push(m));
        let _ = std::fs::remove_dir_all(&root);
        msgs
    }

    #[test]
    fn d2_adr_units_must_be_complete_and_status_four_states() {
        assert_clean("D2 正向", &d2(ADR_OK));

        let empty = ADR_OK.replace("- 决定：做甲。", "- 决定：");
        assert_blocked("D2 空决定", &d2(&empty), "的「决定」为空");

        let ellipsis = ADR_OK.replace("- 决定：做甲。", "- 决定：做甲…");
        assert_blocked("D2 截断", &d2(&ellipsis), "含省略号");

        let status = ADR_OK.replace("- 状态：接受", "- 状态：有效");
        assert_blocked("D2 状态非四态", &d2(&status), "不在四态");

        let no_sup = ADR_OK.replace("- 状态：已被取代\n- 取代：ADR-0001\n", "- 状态：已被取代\n");
        assert_blocked("D2 缺取代", &d2(&no_sup), "没有「取代：」行");

        let gap = ADR_OK.replace("### ADR-0002 · 乙", "### ADR-0003 · 乙");
        assert_blocked("D2 断号未声明", &d2(&gap), "编号断号未在索引声明");
    }

    #[test]
    fn d2_declared_gap_is_clean_and_stale_declaration_is_blocked() {
        // 断号：只有 ADR-0001 与 ADR-0003，索引声明 0002 已删除 → 不得误报。
        let gap_only = ADR_OK
            .replace("### ADR-0002 · 乙", "### ADR-0003 · 乙")
            .replace(
                "- 编号 0001–0002。",
                "- 编号 0001–0003。**已删除**：ADR-0002。",
            );
        assert_clean("D2 断号已声明", &d2(&gap_only));

        // 声明已删除但条目仍在 → 必须报出。
        let stale = ADR_OK.replace(
            "- 编号 0001–0002。",
            "- 编号 0001–0002。**已删除**：ADR-0002。",
        );
        assert_blocked("D2 声明与条目并存", &d2(&stale), "条目仍然存在");
    }

    #[test]
    fn d3_self_scan_reports_dangling_refs_and_honors_ignore() {
        let base = |dec: &str, debt: &str| {
            root_with(&[
                ("docs/decisions.md", dec),
                ("docs/debt.md", debt),
                ("docs/other.md", "见 [spec](decisions.md)。\n"),
            ])
        };
        let ok = base("### ADR-0001 · 甲\n\n正文。\n", "| A1 | 项 | x | 延后 |\n");
        let mut msgs = Vec::new();
        check_dangling_refs(&ok, &mut |m| msgs.push(m));
        assert_clean("D3 正向", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        // decisions.md 自身引用了不存在的 ADR：此前被跳过，D3 必须报出。
        let bogus = format!("ADR-{:04}", 99);
        let bad = base(
            &format!("### ADR-0001 · 甲\n\n- 决定：见 {bogus}。\n"),
            "| A1 | 项 | x | 延后 |\n",
        );
        let mut msgs = Vec::new();
        check_dangling_refs(&bad, &mut |m| msgs.push(m));
        assert_blocked(
            "D3 decisions 自身悬空",
            &msgs,
            &format!("引用了不存在的 {bogus}"),
        );
        let _ = std::fs::remove_dir_all(&bad);

        let ignored = base(
            &format!("### ADR-0001 · 甲\n\n- 已删除：{bogus}。`doc-check:ignore`\n"),
            "| A1 | 项 | x | 延后 |\n",
        );
        let mut msgs = Vec::new();
        check_dangling_refs(&ignored, &mut |m| msgs.push(m));
        assert_clean("D3 显式豁免", &msgs);
        let _ = std::fs::remove_dir_all(&ignored);
    }

    #[test]
    fn d3_grouped_closed_anchor_lines_still_count_as_known_ids() {
        // 已了结锚点按状态分组（一组一行、顿号分隔）：组内编号仍是已知编号。
        let root = root_with(&[
            ("docs/decisions.md", "### ADR-0001 · 甲\n"),
            (
                "docs/debt.md",
                "| A1 | 项 | x | 延后 |\n\n## 已了结条目\n\n- **已修 · v0.1**：A2、A3、C4、G5\n",
            ),
            ("docs/other.md", "见 debt.md A2 与 C4。\n"),
        ]);
        let mut msgs = Vec::new();
        check_dangling_refs(&root, &mut |m| msgs.push(m));
        assert_clean("D3 分组锚点", &msgs);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn d2_folded_declaration_is_clean_and_stale_folding_is_blocked() {
        // 已折叠：条目移出正文、编号在索引声明 → 不得误报。
        let folded = r#"## 索引

- 编号 0001–0002。**已折叠**：ADR-0002。

### ADR-0001 · 甲

- 决定：做甲。
- 现行文本：x
- 重估触发：无（未触发）
- 状态：接受
"#;
        assert_clean("D2 已折叠声明", &d2(folded));

        // 声明已折叠但条目仍在 → 必须报出。
        let stale = r#"## 索引

- 编号 0001–0002。**已折叠**：ADR-0002。

### ADR-0001 · 甲

- 决定：做甲。
- 现行文本：x
- 重估触发：无（未触发）
- 状态：接受

### ADR-0002 · 乙

- 决定：做乙。
- 现行文本：x
- 重估触发：无（未触发）
- 状态：已被取代
- 取代：ADR-0001
"#;
        assert_blocked("D2 折叠声明与条目并存", &d2(stale), "条目仍然存在");
    }

    #[test]
    fn d3_folded_id_is_known_and_deleted_id_is_not() {
        // 编号用 format! 构造：夹具源码本身也在 D3 扫描面内，写死已删除编号会自触发悬空。
        let folded_id = format!("ADR-{:04}", 8);
        let deleted_id = format!("ADR-{:04}", 13);
        let dec = r#"## 索引

- 编号 0001–0013。**已删除**：__DELETED__。`doc-check:ignore`
- **已折叠**：__FOLDED__。

### ADR-0001 · 甲

- 决定：做甲。
- 状态：接受
"#
        .replace("__DELETED__", &deleted_id)
        .replace("__FOLDED__", &folded_id);

        let ok_doc = format!("见 {folded_id}（已折叠）与 ADR-0001。");
        let ok = root_with(&[
            ("docs/decisions.md", dec.as_str()),
            ("docs/debt.md", r#"| A1 | 项 | x | 延后 |"#),
            ("docs/other.md", ok_doc.as_str()),
        ]);
        let mut msgs = Vec::new();
        check_dangling_refs(&ok, &mut |m| msgs.push(m));
        assert_clean("D3 已折叠编号可解析", &msgs);
        let _ = std::fs::remove_dir_all(&ok);

        let bad_doc = format!("见 {deleted_id}（已删除）。");
        let bad = root_with(&[
            ("docs/decisions.md", dec.as_str()),
            ("docs/debt.md", r#"| A1 | 项 | x | 延后 |"#),
            ("docs/other.md", bad_doc.as_str()),
        ]);
        let mut msgs = Vec::new();
        check_dangling_refs(&bad, &mut |m| msgs.push(m));
        assert_blocked(
            "D3 已删除编号仍悬空",
            &msgs,
            &format!("引用了不存在的 {deleted_id}"),
        );
        let _ = std::fs::remove_dir_all(&bad);
    }

    #[test]
    fn d4_size_limits_contract_and_transient() {
        let big_contract = format!(
            "---\nkind: contract\nowner: x\nreview_when: y\n---\n\n{}",
            "# 行\n".repeat(600)
        );
        let root = root_with(&[("docs/a.md", &big_contract)]);
        let mut msgs = Vec::new();
        check_d4_size(&root, &mut |m| msgs.push(m));
        assert_blocked("D4 contract 超限", &msgs, "超过上限 600");
        let _ = std::fs::remove_dir_all(&root);

        let ok_contract = format!(
            "---\nkind: contract\nowner: x\nreview_when: y\n---\n\n{}",
            "# 行\n".repeat(594)
        );
        let root = root_with(&[("docs/a.md", &ok_contract)]);
        let mut msgs = Vec::new();
        check_d4_size(&root, &mut |m| msgs.push(m));
        assert_clean("D4 contract 边界", &msgs);
        let _ = std::fs::remove_dir_all(&root);

        let big_transient = format!(
            "---\nkind: transient\nowner: x\nreview_when: y\n---\n\n{}",
            "# 行\n".repeat(300)
        );
        let root = root_with(&[("docs/a.md", &big_transient)]);
        let mut msgs = Vec::new();
        check_d4_size(&root, &mut |m| msgs.push(m));
        assert_blocked("D4 transient 超限", &msgs, "超过上限 300");
        let _ = std::fs::remove_dir_all(&root);
    }
}
