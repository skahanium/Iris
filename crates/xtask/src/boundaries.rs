//! 边界检查（取代 check-boundaries.sh）。
//!
//! R1 IPC 唯一入口 · R2/R3 禁用 API 与网络符号 · R4 平台 API 族白名单
//! R5 内核/外壳零网络（含依赖清单、capabilities、配置 URL、.github）
//! R6 跨层 import 登记表（值/类型两栏） · R7 语法识别单入口（含 @lezer parser 与别名）
//! R8 测试钩子单一出口 · R9 `.iris/` 写入面白名单 · R10 COLUMN_MIN/MAX 值级对拍

use std::path::{Path, PathBuf};

use regex::Regex;

use crate::ts_scan;
use crate::util;

/// R6 跨层**值**依赖白名单（v0.13.1 M6-5 R6 清零）。
///
/// 已全部清零：errorText 下沉 `src/shared/`；其余（断点、motion token、资源解析、
/// `[[` 补全命令、mermaid 渲染器）由 `App.tsx` 根组件注入（architecture §3「外壳模块边界」）。
/// 新增跨层值依赖不得重新登记——先按该节把纯函数下沉 shared 或改由 App 注入。
const R6_ALLOW_VALUE: &[&str] = &[];
const R6_ALLOW_TYPE: &[&str] = &[
    "editor->ipc|editor/linkCompletion.ts|../ipc/bindings/LinkCandidate",
    "editor->ipc|editor/linkViews.ts|../ipc/bindings/LinkKind",
    "editor->ipc|editor/ir.ts|../ipc/bindings/ConstructId",
    "editor->ipc|editor/fenceRenderers.ts|../ipc/bindings/Capability",
    "editor->ipc|editor/fenceRenderers.ts|../ipc/bindings/PluginDenyReason",
    "editor->ipc|editor/fenceRenderers.ts|../ipc/bindings/PluginAdmission",
    "editor->ipc|editor/pluginTree.ts|../ipc/bindings/RenderNode",
    "editor->ipc|editor/pluginFence.ts|../ipc/bindings/RenderNode",
    "shell->editor|shell/navigation.ts|../editor/autosave",
    "shell->editor|shell/useDocumentSession.ts|../editor/autosave",
    "shell->editor|shell/danglingRefresh.ts|../editor/linkViews",
    "shell->editor|shell/linkRefs.ts|../editor/linkViews",
];
const R4_ALLOW: &[&str] = &[
    "App.tsx|api/window",
    "App.tsx|plugin-dialog",
    "shell/appMenu.ts|api/menu",
    "shell/ExportDialog.tsx|plugin-dialog",
    "shell/bundledFonts.ts|api/path",
    "shell/bundledFonts.ts|api/core",
    "ipc/commands.ts|api/core",
    "ipc/testHooks.ts|api/core",
    "ipc/events.ts|api/event",
];
const R7_IR_BUILDER: &str = "editor/ir.ts";
const R7_LEZER_PARSER_ALLOW: &[&str] = &["editor/markdownParser.ts"];
/// R7（v0.15.0 阶段 4）：解析树 `.tree` 只允许唯一 IR 构建器与编辑器模型宿主访问；
/// 其余生产代码一律消费结构投影（`model.projection` / `parsed.projection`）。
const R7_TREE_ACCESS_ALLOW: &[&str] = &["editor/ir.ts", "editor/editorModel.ts"];
const IRIS_WRITE_ALLOW: &[&str] = &[
    "crates/iris-core/src/index/mod.rs",
    "crates/iris-core/src/view_state.rs",
    "crates/iris-core/src/write.rs",
];

/// R5 manifest 扫描的**具名豁免清单**（M6-8F / ADR-0062）：网络客户端依赖只允许出现在
/// `iris-plugin-host` 的能力网关内，因此只有这一个 manifest 免检；`iris-core`、`src-tauri`、
/// 根 manifest 与全部源码符号扫描（`check_core` / src-tauri 扫描）**仍全检**。
const R5_MANIFEST_EXEMPT: &[&str] = &["crates/iris-plugin-host/Cargo.toml"];

const NET_COMMON: &[&str] = &[
    "sendBeacon",
    "EventSource",
    "RTCPeerConnection",
    "RTCDataChannel",
    "RTCSessionDescription",
    "RTCIceCandidate",
    "RTCRtpSender",
    "RTCRtpReceiver",
    "RTCRtpTransceiver",
    "RTCStatsReport",
    "getUserMedia",
    "MediaStream",
    "MediaStreamTrack",
    "webkitRTCPeerConnection",
    "mozRTCPeerConnection",
    "XMLHttpRequest",
    "WebSocket",
    "reqwest",
    "ureq",
    "hyper",
    "isahc",
    "surf",
    "attohttpc",
    "socket2",
    "curl",
    "wget",
    "tauri_plugin_http",
    "tauri_plugin_updater",
    "tauri_plugin_websocket",
    "TcpStream",
    "UdpSocket",
    "TcpListener",
    "TcpSocket",
    "std::net",
    "tokio::net",
];
const NET_GH_EXTRA: &[&str] = &[
    "nc",
    "ncat",
    "netcat",
    "telnet",
    "ssh",
    "scp",
    "rsync",
    "Invoke-WebRequest",
    "Invoke-RestMethod",
    "Start-BitsTransfer",
    "WebClient",
];

pub struct Violations {
    pub items: Vec<(String, String)>, // (标题, 详情)
}

impl Violations {
    fn new() -> Self {
        Violations { items: Vec::new() }
    }
    fn report(&mut self, title: impl Into<String>, detail: impl Into<String>) {
        let t = title.into();
        println!("违规：{t}");
        let d = detail.into();
        if !d.is_empty() {
            for line in d.lines() {
                println!("    {line}");
            }
        }
        self.items.push((t, d));
    }
}

pub fn run(args: &[String]) -> i32 {
    let root = util::root();
    if args.iter().any(|a| a == "--self-test") {
        return self_test(&root);
    }
    let mut bad = 0usize;
    let mut v = Violations::new();
    check_dir(&root, &root.join("src"), &mut v);
    if !v.items.is_empty() {
        bad += v.items.len();
        println!(
            "边界检查失败：{} 处违规（{}）",
            v.items.len(),
            root.join("src").display()
        );
    }
    let mut v2 = Violations::new();
    check_core(&root, &mut v2);
    bad += v2.items.len();
    let mut v3 = Violations::new();
    check_network_surface(&root, &mut v3);
    bad += v3.items.len();
    let mut v4 = Violations::new();
    check_iris_writes(&root, &mut v4);
    bad += v4.items.len();
    let mut v5 = Violations::new();
    check_column_bounds(&root, &mut v5);
    bad += v5.items.len();
    if bad > 0 { 1 } else { 0 }
}

fn ts_files(dir: &Path) -> Vec<PathBuf> {
    util::walk_ext(
        dir,
        &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"],
        &["__tests__", "node_modules", "target", "dist"],
    )
}

fn check_dir(_root: &Path, dir: &Path, v: &mut Violations) {
    if !dir.is_dir() {
        println!("边界检查：目录不存在 {}", dir.display());
        v.report(format!("目录不存在 {}", dir.display()), "");
        return;
    }
    let files = ts_files(dir);
    let ipc_dir = dir.join("ipc");
    let word_re = Regex::new(&format!(
        r"\b({})\b",
        NET_COMMON
            .iter()
            .map(|s| regex::escape(s))
            .collect::<Vec<_>>()
            .join("|")
    ))
    .unwrap();
    let node_re = Regex::new(r#"from ['\"]node:|require\(['\"]node:|import ['\"]node:"#).unwrap();
    for f in &files {
        let rel = util::rel_posix(dir, f);
        let text = util::read(f);
        let is_test = rel.contains("__tests__/");
        // R1 invoke( outside src/ipc
        if !f.starts_with(&ipc_dir) && text.contains("invoke(") {
            let hits: Vec<String> = text
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains("invoke("))
                .map(|(i, l)| format!("{}:{}", i + 1, l))
                .collect();
            v.report(
                format!("R1 invoke 只能经 src/ipc/：{}", f.display()),
                hits.join("\n"),
            );
        }
        if is_test {
            continue;
        }
        // R2/R3
        for pat in ["@tauri-apps/plugin-fs", "@tauri-apps/plugin-http", "fetch("] {
            if let Some(idx) = text.find(pat) {
                let line = util::line_of(&text, idx);
                v.report(
                    format!("R2/R3 禁用 API {pat}：{}", f.display()),
                    format!("{}:{}: {pat}", f.display(), line),
                );
            }
        }
        for m in word_re.find_iter(&text) {
            let line = util::line_of(&text, m.start());
            let l = text.lines().nth(line - 1).unwrap_or("");
            v.report(
                format!(
                    "R3 禁用网络/遥测 API（网络客户端 / sendBeacon / EventSource / WebRTC）：{}",
                    f.display()
                ),
                format!("{}:{}: {}", f.display(), line, l),
            );
        }
        for m in node_re.find_iter(&text) {
            let line = util::line_of(&text, m.start());
            let l = text.lines().nth(line - 1).unwrap_or("");
            v.report(
                format!("R2 禁止 node:* 导入：{}", f.display()),
                format!("{}:{}: {}", f.display(), line, l),
            );
        }
    }
    // TS scans for R4/R6/R7
    let scans = scan_dir(dir);
    let r8_test_hook = Regex::new(r#"['"\x60]test_(marker|config)['"\x60]"#).unwrap();
    for s in &scans {
        for imp in &s.imports {
            if imp.spec.starts_with("@tauri-apps/") {
                let fam = imp.spec.trim_start_matches("@tauri-apps/");
                let key = format!("{}|{}", s.rel, fam);
                if !R4_ALLOW.contains(&key.as_str()) {
                    v.report(
                        format!("R4 平台 API 族未登记：{}（{}）", s.abs, imp.spec),
                        format!("{}:{}: {}", s.abs, imp.line, imp.spec),
                    );
                }
            }
            // R6
            let (from, to) = layer_pair(&s.rel, &imp.resolved);
            if let Some((from, to)) = from.zip(to) {
                let key = format!("{from}->{to}|{}|{}", s.rel, imp.spec);
                let key_lc = key.to_lowercase();
                if imp.type_only {
                    if !R6_ALLOW_TYPE.iter().any(|a| a.to_lowercase() == key_lc) {
                        v.report(
                            format!("R6 未登记的跨层**类型** import（{from} → {to}）：{}", s.abs),
                            format!("{}:{}: {}", s.abs, imp.line, imp.spec),
                        );
                    }
                } else if !R6_ALLOW_VALUE.iter().any(|a| a.to_lowercase() == key_lc) {
                    v.report(
                        format!("R6 未登记的跨层**值** import（{from} → {to}）：{}", s.abs),
                        format!("{}:{}: {}", s.abs, imp.line, imp.spec),
                    );
                }
            }
        }
        for u in &s.unknown_dynamic {
            v.report(
                format!(
                    "R4/R6/R7 依赖不可解析（动态 import/require 必须使用字面量，fail-closed）：{}",
                    s.abs
                ),
                format!("{}:{}: {}", s.abs, u.0, u.1),
            );
        }
        for p in &s.parsecalls {
            if s.rel != R7_IR_BUILDER {
                v.report(format!("R7 语法识别入口未登记（应消费 IR；唯一允许解析原文的是 IR 构建器 {R7_IR_BUILDER}）：{}", s.abs), format!("{}:{}: {}", s.abs, p.line, p.call));
            }
        }
        for g in &s.gfmrefs {
            if s.rel != R7_IR_BUILDER && s.rel != "editor/markdownParser.ts" {
                v.report(
                    format!(
                        "R7 gfmParser 标识符只允许出现在唯一 IR 构建器与定义处（别名绕过）：{}",
                        s.abs
                    ),
                    format!("{}:{}: gfmParser", s.abs, g.line),
                );
            }
        }
        for l in &s.lezer {
            if s.rel != R7_IR_BUILDER && !R7_LEZER_PARSER_ALLOW.contains(&s.rel.as_str()) {
                v.report(format!("R7 @lezer/* 建 parser 只允许唯一 IR 构建器与具名登记的定义处（editor/markdownParser.ts）：{}", s.abs), format!("{}:{}: {}", s.abs, l.line, l.call));
            }
        }
        for t in &s.tree_access {
            if !R7_TREE_ACCESS_ALLOW.contains(&s.rel.as_str()) {
                v.report(
                    format!(
                        "R7 直接访问解析树 `.tree` 未登记（只有 {} / {} 可访问；消费层应读结构投影）：{}",
                        R7_TREE_ACCESS_ALLOW[0], R7_TREE_ACCESS_ALLOW[1], s.abs
                    ),
                    format!("{}:{}: .tree", s.abs, t.line),
                );
            }
        }
        for imp in &s.imports {
            if imp.spec.contains("markdownParser")
                && s.rel != R7_IR_BUILDER
                && s.rel != "editor/markdownParser.ts"
            {
                v.report(format!("R7 markdownParser 导入点未登记（只有唯一 IR 构建器 {R7_IR_BUILDER} 可导入）：{}", s.abs), format!("{}:{}: {}", s.abs, imp.line, imp.spec));
            }
        }
        // R8 test hooks
        for m in r8_test_hook.find_iter(&s.original) {
            let line = util::line_of(&s.original, m.start());
            if s.rel != "ipc/testHooks.ts" {
                v.report(
                    format!("R8 测试钩子命令只能经 ipc/testHooks.ts：{}", s.abs),
                    format!(
                        "{}:{}: {}",
                        s.abs,
                        line,
                        s.original.lines().nth(line - 1).unwrap_or("")
                    ),
                );
            }
        }
    }
    // R7 parser exports (X records) - skip simplified
}

struct FileScan {
    abs: String,
    rel: String,
    original: String,
    imports: Vec<ts_scan::ImportRec>,
    unknown_dynamic: Vec<(usize, String)>,
    parsecalls: Vec<ts_scan::ParseCall>,
    gfmrefs: Vec<ts_scan::GfmRef>,
    lezer: Vec<ts_scan::ParseCall>,
    tree_access: Vec<ts_scan::TreeAccess>,
}

fn scan_dir(dir: &Path) -> Vec<FileScan> {
    let mut out = Vec::new();
    for f in ts_files(dir) {
        let rel = util::rel_posix(dir, &f);
        let text = util::read(&f);
        let r = ts_scan::scan_file(&rel, &text);
        out.push(FileScan {
            abs: f.to_string_lossy().to_string(),
            rel,
            original: text,
            imports: r.imports,
            unknown_dynamic: r.unknown_dynamic,
            parsecalls: r.parse_calls,
            gfmrefs: r.gfm_refs,
            lezer: r.lezer_parser_calls,
            tree_access: r.tree_access,
        });
    }
    out
}

fn layer_pair(rel: &str, resolved: &str) -> (Option<&'static str>, Option<&'static str>) {
    let rel_lc = rel.to_lowercase();
    let res_lc = resolved.to_lowercase();
    let from = ["editor", "shell", "ipc"]
        .into_iter()
        .find(|f| rel_lc.starts_with(&format!("{f}/")));
    let Some(from) = from else {
        return (None, None);
    };
    let to = ["editor", "shell", "ipc"]
        .into_iter()
        .find(|t| res_lc == *t || res_lc.starts_with(&format!("{t}/")));
    let Some(to) = to else { return (None, None) };
    if from == to || (from == "shell" && to == "ipc") {
        return (None, None);
    }
    (Some(from), Some(to))
}

fn check_core(root: &Path, v: &mut Violations) {
    let dir = root.join("crates/iris-core/src");
    let re =
        Regex::new(r"\b(reqwest|ureq|hyper|TcpStream|UdpSocket|TcpListener|std::net)\b").unwrap();
    for f in util::walk_ext(&dir, &["rs"], &[]) {
        let text = util::read(&f);
        for m in re.find_iter(&text) {
            let line = util::line_of(&text, m.start());
            v.report(
                format!("R5 内核零网络（铁律 2）：{}", dir.display()),
                format!(
                    "{}:{}: {}",
                    f.display(),
                    line,
                    text.lines().nth(line - 1).unwrap_or("")
                ),
            );
        }
    }
}

fn check_network_surface(root: &Path, v: &mut Violations) {
    let net_crates = [
        "reqwest",
        "ureq",
        "hyper",
        "isahc",
        "surf",
        "attohttpc",
        "curl",
        "socket2",
        "tokio-tungstenite",
        "tungstenite",
        "tauri-plugin-http",
        "tauri_plugin_http",
        "tauri-plugin-updater",
        "tauri_plugin_updater",
        "tauri-plugin-websocket",
        "tauri_plugin_websocket",
        "tauri-plugin-shell",
        "tauri_plugin_shell",
    ];
    let dep_re = Regex::new(&format!(
        r#"^\s*"?({})"?\s*(\.workspace|=)"#,
        net_crates.join("|")
    ))
    .unwrap();
    let pkg_re = Regex::new(&format!(
        r#"package\s*=\s*['"]({})['"]"#,
        net_crates.join("|")
    ))
    .unwrap();
    let table_re = Regex::new(&format!(
        r#"^\s*\[[^]]*dependencies\.({})\]\s*$"#,
        net_crates.join("|")
    ))
    .unwrap();
    let mut manifests = vec![root.join("Cargo.toml"), root.join("src-tauri/Cargo.toml")];
    if let Ok(rd) = std::fs::read_dir(root.join("crates")) {
        for e in rd.flatten() {
            let p = e.path().join("Cargo.toml");
            if p.is_file() {
                manifests.push(p);
            }
        }
    }
    for f in manifests {
        // 具名豁免（ADR-0062）：只跳过清单里的 manifest，其余成员照常全检。
        let rel = util::rel_posix(root, &f);
        if R5_MANIFEST_EXEMPT.contains(&rel.as_str()) {
            continue;
        }
        let text = util::read(&f);
        for (i, line) in text.lines().enumerate() {
            let stripped = line.split('#').next().unwrap_or(line);
            if dep_re.is_match(line) || pkg_re.is_match(stripped) || table_re.is_match(line) {
                v.report(
                    format!(
                        "R5 生产 manifest 不得直接登记网络客户端依赖（铁律 2）：{}",
                        f.display()
                    ),
                    format!("{}:{}: {}", f.display(), i + 1, line),
                );
            }
        }
    }
    let net_re = Regex::new(&format!(
        r"\b({})\b",
        NET_COMMON
            .iter()
            .map(|s| regex::escape(s))
            .collect::<Vec<_>>()
            .join("|")
    ))
    .unwrap();
    let tauri = root.join("src-tauri");
    if tauri.is_dir() {
        for f in util::walk_ext(&tauri, &["rs"], &["gen", "target"]) {
            let text = util::read(&f);
            for m in net_re.find_iter(&text) {
                let line = util::line_of(&text, m.start());
                v.report(
                    format!(
                        "R5 src-tauri 不得出现网络客户端符号/命令（铁律 2）：{}",
                        f.display()
                    ),
                    format!(
                        "{}:{}: {}",
                        f.display(),
                        line,
                        text.lines().nth(line - 1).unwrap_or("")
                    ),
                );
            }
        }
        let cap_re =
            Regex::new(r#""(fs|http|updater|websocket|shell|network):|"remote"\s*:|"network""#)
                .unwrap();
        if let Ok(rd) = std::fs::read_dir(tauri.join("capabilities")) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let text = util::read(&p);
                for m in cap_re.find_iter(&text) {
                    let line = util::line_of(&text, m.start());
                    v.report(format!("R5 src-tauri capabilities 不得授予文件/网络/命令执行权限或 remote 能力：{}", p.display()), format!("{}:{}: {}", p.display(), line, text.lines().nth(line - 1).unwrap_or("")));
                }
            }
        }
        let url_re = Regex::new(r#"(https?|wss?)://[^"\s;]+"#).unwrap();
        let url_ok = Regex::new(r"^(https://schema\.tauri\.app/config/2|(http|https|ws|wss)://(localhost|127\.0\.0\.1)(:[0-9]+)?(/.*)?|(http|https)://(ipc|asset)\.localhost(:[0-9]+)?(/.*)?)$").unwrap();
        let mut cfgs: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&tauri) {
            for e in rd.flatten() {
                let p = e.path();
                let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if n.starts_with("tauri") && n.ends_with(".json") {
                    cfgs.push(p);
                }
            }
        }
        if let Ok(rd) = std::fs::read_dir(tauri.join("capabilities")) {
            for e in rd.flatten() {
                if e.path().extension().and_then(|s| s.to_str()) == Some("json") {
                    cfgs.push(e.path());
                }
            }
        }
        for f in cfgs {
            let text = util::read(&f);
            for m in url_re.find_iter(&text) {
                if !url_ok.is_match(m.as_str()) {
                    let line = util::line_of(&text, m.start());
                    v.report(
                        format!("R5 src-tauri 配置出现未登记的远程网络端点：{}", f.display()),
                        format!("{}:{}: {}", f.display(), line, m.as_str()),
                    );
                }
            }
        }
    }
    let gh = root.join(".github");
    if gh.is_dir() {
        let mut gh_syms = NET_COMMON.to_vec();
        gh_syms.extend_from_slice(NET_GH_EXTRA);
        let gh_re = Regex::new(&format!(
            r"\b({})\b|fetch\(|git\s+(clone|fetch|pull|push)",
            gh_syms
                .iter()
                .map(|s| regex::escape(s))
                .collect::<Vec<_>>()
                .join("|")
        ))
        .unwrap();
        let url_re = Regex::new(r#"(https?|wss?)://"#).unwrap();
        for f in util::walk_ext(&gh, &["yml", "yaml"], &[]) {
            let text = util::read(&f);
            for (i, raw) in text.lines().enumerate() {
                let line = raw.trim_start();
                if line.starts_with('#') {
                    continue;
                }
                let code = line.split('#').next().unwrap_or(line).trim();
                if code.is_empty() {
                    continue;
                }
                if gh_re.is_match(code) || url_re.is_match(code) {
                    v.report(
                        format!(
                            "R5 .github 不得直连网络客户端/符号（依赖获取走钉住脚本/包管理器）：{}",
                            f.display()
                        ),
                        format!("{}:{}: {}", f.display(), i + 1, raw),
                    );
                }
            }
        }
    }
}

fn check_iris_writes(root: &Path, v: &mut Violations) {
    let mut paths: Vec<PathBuf> = Vec::new();
    for base in ["src", "crates", "src-tauri"] {
        let b = root.join(base);
        if !b.is_dir() {
            continue;
        }
        for f in util::walk_ext(
            &b,
            &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "rs"],
            &["target", "node_modules", ".git", "dist", "gen"],
        ) {
            let rel = util::rel_posix(root, &f);
            let is_rust = rel.ends_with(".rs");
            if rel.starts_with("src/") {
                if is_rust
                    || rel.contains("/__tests__/")
                    || is_test_file(&rel)
                    || rel.contains("testSetup.")
                {
                    continue;
                }
                paths.push(f);
            } else if rel.starts_with("src-tauri/") {
                if is_test_file(&rel) || rel.contains("/__tests__/") {
                    continue;
                }
                if is_rust
                    || rel.ends_with(".ts")
                    || rel.ends_with(".tsx")
                    || rel.ends_with(".js")
                    || rel.ends_with(".mjs")
                {
                    paths.push(f);
                }
            } else if rel.starts_with("crates/") {
                // xtask 是仓库门禁工具（不随产品发布），其自身的 ".iris" 字面量是待检判据文本。
                if rel.starts_with("crates/xtask/") {
                    continue;
                }
                if is_rust && (rel.contains("/src/") || rel.ends_with("build.rs")) {
                    paths.push(f);
                }
            }
        }
    }
    for f in paths {
        let rel = util::rel_posix(root, &f);
        let text = util::read(&f);
        let strings = if rel.ends_with(".rs") {
            rust_string_literals(&text)
        } else {
            ts_string_literals(&text)
        };
        for (line, val) in strings {
            if is_iris_path(&val) && !IRIS_WRITE_ALLOW.contains(&rel.as_str()) {
                v.report(format!("R9 .iris/ 写入面未登记（生产代码只有白名单入口可构造/写入 .iris 路径）：{}/{}", root.display(), rel), format!("{}:{}: {}", rel, line, val));
            }
        }
    }
}

fn is_test_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    Regex::new(r"\.(test|spec)\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$")
        .unwrap()
        .is_match(name)
}

fn is_iris_path(text: &str) -> bool {
    if text.is_empty() || text.contains(' ') || text.contains('\n') || text.contains('\t') {
        return false;
    }
    if !text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "_./\\{}$-".contains(c))
    {
        return false;
    }
    text.split(['/', '\\']).any(|p| p == ".iris")
}

/// Rust 字符串字面量：跳过注释与测试模块（#[cfg(test)]）。
/// 移除 `#[cfg(test)]` 之后的项（`mod tests { ... }` 或紧邻的函数）：这些是测试代码，
/// 不属生产写入面（旧 python 扫描器的 `strip_rust_test_items` 等价物）。
fn strip_rust_test_blocks(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0usize;
    while i < n {
        // detect "#[cfg(test)]"
        let tail: String = chars[i..n.min(i + 40)].iter().collect();
        if tail.starts_with("#[cfg(test)]") {
            // skip attribute then balanced braces of following item
            let mut j = i + "#[cfg(test)]".len();
            // skip attrs whitespace
            while j < n && chars[j].is_whitespace() {
                j += 1;
            }
            let mut depth = 0i32;
            let mut seen_brace = false;
            while j < n {
                match chars[j] {
                    '{' => {
                        depth += 1;
                        seen_brace = true;
                    }
                    '}' => {
                        depth -= 1;
                        if depth <= 0 && seen_brace {
                            j += 1;
                            break;
                        }
                    }
                    ';' if !seen_brace && depth == 0 => {
                        j += 1;
                        break;
                    }
                    '[' => {
                        depth += 1;
                    }
                    ']' => {
                        depth -= 1;
                    }
                    _ => {}
                }
                j += 1;
            }
            for ch in &chars[i..j] {
                if *ch == '\n' {
                    out.push('\n');
                }
            }
            i = j;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn rust_string_literals(src: &str) -> Vec<(usize, String)> {
    let src = &strip_rust_test_blocks(src);
    // First strip #[cfg(test)] items crudely: remove `mod tests { ... }` blocks and #[cfg(test)] fn
    let mut out = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut line = 1usize;
    while i < n {
        let c = chars[i];
        if c == '/' && i + 1 < n && chars[i + 1] == '/' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < n && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < n {
                if chars[i] == '*' && chars[i + 1] == '/' {
                    i += 2;
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            continue;
        }
        if c == '"' {
            let start_line = line;
            i += 1;
            let mut buf = String::new();
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    buf.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                }
                buf.push(chars[i]);
                i += 1;
            }
            out.push((start_line, buf));
            continue;
        }
        if c == '\'' {
            // char literal (simple)
            if i + 2 < n
                && (chars[i + 2] == '\''
                    || (chars[i + 1] == '\\' && i + 3 < n && chars[i + 3] == '\''))
            {
                let skip = if chars[i + 1] == '\\' { 4 } else { 3 };
                i += skip;
                continue;
            }
            i += 1;
            continue;
        }
        if c == '\n' {
            line += 1;
        }
        i += 1;
    }
    out
}

fn ts_string_literals(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut line = 1usize;
    while i < n {
        let c = chars[i];
        if c == '/' && i + 1 < n && chars[i + 1] == '/' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < n && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < n {
                if chars[i] == '*' && chars[i + 1] == '/' {
                    i += 2;
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            continue;
        }
        if c == '"' || c == '\'' || c == '`' {
            let q = c;
            let start_line = line;
            i += 1;
            let mut buf = String::new();
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    buf.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if chars[i] == q {
                    i += 1;
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                }
                buf.push(chars[i]);
                i += 1;
            }
            out.push((start_line, buf));
            continue;
        }
        if c == '\n' {
            line += 1;
        }
        i += 1;
    }
    out
}

fn check_column_bounds(root: &Path, v: &mut Violations) {
    let ts = util::read(&root.join("src/shell/ViewPane.tsx"));
    let rs = util::read(&root.join("crates/iris-core/src/view_state.rs"));
    let ts_min = Regex::new(
        r"(?m)(?:^|;)\s*(?:export\s+)?const\s+COLUMN_MIN(?:\s*:\s*[A-Za-z0-9_]+)?\s*=\s*([0-9]+)",
    )
    .unwrap()
    .captures_iter(&ts)
    .count();
    let ts_max = Regex::new(
        r"(?m)(?:^|;)\s*(?:export\s+)?const\s+COLUMN_MAX(?:\s*:\s*[A-Za-z0-9_]+)?\s*=\s*([0-9]+)",
    )
    .unwrap()
    .captures_iter(&ts)
    .count();
    let rs_min = Regex::new(r"(?m)(?:^|;)\s*(?:pub(?:\s*\([^)]*\))?\s+)?const\s+COLUMN_MIN\s*:\s*[A-Za-z0-9_]+\s*=\s*([0-9]+)").unwrap().captures_iter(&rs).count();
    let rs_max = Regex::new(r"(?m)(?:^|;)\s*(?:pub(?:\s*\([^)]*\))?\s+)?const\s+COLUMN_MAX\s*:\s*[A-Za-z0-9_]+\s*=\s*([0-9]+)").unwrap().captures_iter(&rs).count();
    let mut bad = false;
    for (n, count, who) in [
        ("COLUMN_MIN", ts_min, "TS"),
        ("COLUMN_MAX", ts_max, "TS"),
        ("COLUMN_MIN", rs_min, "Rust"),
        ("COLUMN_MAX", rs_max, "Rust"),
    ] {
        if count != 1 {
            v.report(
                format!("R10/C16 未找到唯一的 {n}（{who} 侧）"),
                format!("期望 1 处定义，实际 {count} 处"),
            );
            bad = true;
        }
    }
    if !bad {
        let get = |text: &str, re: &str| -> u64 {
            let c = Regex::new(&format!("(?m){}", re))
                .unwrap()
                .captures(text)
                .unwrap();
            c[1].parse().unwrap_or(0)
        };
        let a = get(
            &ts,
            r"(?:^|;)\s*(?:export\s+)?const\s+COLUMN_MIN(?:\s*:\s*[A-Za-z0-9_]+)?\s*=\s*([0-9]+)",
        );
        let b = get(
            &ts,
            r"(?:^|;)\s*(?:export\s+)?const\s+COLUMN_MAX(?:\s*:\s*[A-Za-z0-9_]+)?\s*=\s*([0-9]+)",
        );
        let c = get(
            &rs,
            r"(?:^|;)\s*(?:pub(?:\s*\([^)]*\))?\s+)?const\s+COLUMN_MIN\s*:\s*[A-Za-z0-9_]+\s*=\s*([0-9]+)",
        );
        let d = get(
            &rs,
            r"(?:^|;)\s*(?:pub(?:\s*\([^)]*\))?\s+)?const\s+COLUMN_MAX\s*:\s*[A-Za-z0-9_]+\s*=\s*([0-9]+)",
        );
        if a != c {
            v.report("R10/C16 COLUMN_MIN 两侧漂移", format!("TS={a} vs Rust={c}"));
        }
        if b != d {
            v.report("R10/C16 COLUMN_MAX 两侧漂移", format!("TS={b} vs Rust={d}"));
        }
        if a >= b {
            v.report(
                "R10/C16 COLUMN_MIN 必须小于 COLUMN_MAX（TS 侧）",
                format!("MIN={a}, MAX={b}"),
            );
        }
        if c >= d {
            v.report(
                "R10/C16 COLUMN_MIN 必须小于 COLUMN_MAX（Rust 侧）",
                format!("MIN={c}, MAX={d}"),
            );
        }
    }
}

fn self_test(root: &Path) -> i32 {
    let _ = root;
    let tmp = std::env::temp_dir().join(format!("iris-xtask-boundaries-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let mut fails = 0usize;
    let mut expect = |label: &str, got: bool, want_bad: bool| {
        if got == want_bad {
            println!(
                "自检通过：{label} 被正确{}",
                if want_bad { "拦截" } else { "放行" }
            );
        } else {
            eprintln!(
                "自检失败：{label}（期望{}）",
                if want_bad { "违规" } else { "放行" }
            );
            fails += 1;
        }
    };
    // clean
    let clean = tmp.join("clean");
    std::fs::create_dir_all(clean.join("shell")).unwrap();
    std::fs::write(clean.join("shell/a.ts"), "export const a = 1;").unwrap();
    let mut v = Violations::new();
    check_dir(&tmp, &clean, &mut v);
    expect("干净目录", !v.items.is_empty(), false);
    // invoke outside ipc
    let bad = tmp.join("badinvoke");
    std::fs::create_dir_all(bad.join("shell")).unwrap();
    std::fs::write(bad.join("shell/a.ts"), "invoke(\"x\");").unwrap();
    let mut v = Violations::new();
    check_dir(&tmp, &bad, &mut v);
    expect("R1 invoke 违规", !v.items.is_empty(), true);
    // R2 node import
    let n = tmp.join("nodeimp");
    std::fs::create_dir_all(n.join("shell")).unwrap();
    std::fs::write(n.join("shell/a.ts"), "import fs from \"node:fs\";").unwrap();
    let mut v = Violations::new();
    check_dir(&tmp, &n, &mut v);
    expect("R2 node:* 导入", !v.items.is_empty(), true);
    // no invoke in ipc
    let ipc = tmp.join("ipcok");
    std::fs::create_dir_all(ipc.join("ipc")).unwrap();
    std::fs::write(ipc.join("ipc/a.ts"), "invoke(\"x\");").unwrap();
    let mut v = Violations::new();
    check_dir(&tmp, &ipc, &mut v);
    expect("ipc 内 invoke 放行", !v.items.is_empty(), false);
    let _ = std::fs::remove_dir_all(&tmp);
    if fails == 0 {
        println!("边界脚本自检全部通过");
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 旧 shell 的 `--self-test` 夹具（R1/R2/R3 正负向）以单测形式跑。
    #[test]
    fn self_test_passes() {
        let root = util::root();
        assert_eq!(self_test(&root), 0, "边界检查自检失败");
    }
}

#[cfg(test)]
mod rule_fixtures {
    //! R1–R10 的正/负夹具（每条保留规则一组）：现场构造最小目录树，
    //! 负向断言「必须报出该规则」，正向断言「一致态不得误报」。
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    fn root_with(files: &[(&str, &str)]) -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "iris-boundaries-fixture-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        for (rel, content) in files {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, content).unwrap();
        }
        root
    }

    fn titles(v: &Violations) -> Vec<String> {
        v.items.iter().map(|(t, _)| t.clone()).collect()
    }

    fn dir_titles(root: &Path) -> Vec<String> {
        let mut v = Violations::new();
        check_dir(root, &root.join("src"), &mut v);
        titles(&v)
    }

    fn assert_blocked(name: &str, got: &[String], want: &str) {
        assert!(
            got.iter().any(|t| t.contains(want)),
            "{name}: 应报出含「{want}」的违规，实际：{got:#?}"
        );
    }

    fn assert_clean(name: &str, got: &[String]) {
        assert!(got.is_empty(), "{name}: 一致态不得误报，实际：{got:#?}");
    }

    const CLEAN_TS: &str = "export const ok = 1;\n";

    #[test]
    fn r1_invoke_only_via_ipc_dir() {
        let bad = root_with(&[("src/shell/a.ts", "invoke(\"doc.save\");\n")]);
        assert_blocked("R1 负向", &dir_titles(&bad), "R1 invoke 只能经 src/ipc/");
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[("src/ipc/a.ts", "invoke(\"doc.save\");\n")]);
        assert_clean("R1 正向（ipc/ 内放行）", &dir_titles(&ok));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r2_forbidden_apis_and_node_imports() {
        let bad = root_with(&[(
            "src/shell/a.ts",
            "import fs from \"@tauri-apps/plugin-fs\";\nimport net from \"node:net\";\n",
        )]);
        let got = dir_titles(&bad);
        assert_blocked("R2 负向（plugin-fs）", &got, "R2/R3 禁用 API");
        assert_blocked("R2 负向（node:*）", &got, "R2 禁止 node:* 导入");
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[("src/shell/a.ts", CLEAN_TS)]);
        assert_clean("R2 正向", &dir_titles(&ok));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r3_network_and_telemetry_symbols() {
        let bad = root_with(&[("src/shell/a.ts", "navigator.sendBeacon(\"/x\", \"\");\n")]);
        assert_blocked("R3 负向", &dir_titles(&bad), "R3 禁用网络/遥测 API");
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[("src/shell/a.ts", CLEAN_TS)]);
        assert_clean("R3 正向", &dir_titles(&ok));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r4_platform_api_allowlist() {
        let bad = root_with(&[(
            "src/shell/bad.ts",
            "import { getCurrentWindow } from \"@tauri-apps/api/window\";\n",
        )]);
        assert_blocked("R4 负向", &dir_titles(&bad), "R4 平台 API 族未登记");
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[(
            "src/App.tsx",
            "import { getCurrentWindow } from \"@tauri-apps/api/window\";\n",
        )]);
        assert_clean("R4 正向（白名单入口）", &dir_titles(&ok));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r5_core_zero_network() {
        let bad = root_with(&[("crates/iris-core/src/bad.rs", "use std::net::TcpStream;\n")]);
        let mut v = Violations::new();
        check_core(&bad, &mut v);
        assert_blocked("R5 内核负向", &titles(&v), "R5 内核零网络");
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[("crates/iris-core/src/ok.rs", "pub fn ok() {}\n")]);
        let mut v = Violations::new();
        check_core(&ok, &mut v);
        assert_clean("R5 内核正向", &titles(&v));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r5_manifest_must_not_register_network_client() {
        let bad = root_with(&[("Cargo.toml", "[dependencies]\nreqwest = \"0.11\"\n")]);
        let mut v = Violations::new();
        check_network_surface(&bad, &mut v);
        assert_blocked("R5 manifest 负向", &titles(&v), "R5 生产 manifest");
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[("Cargo.toml", "[dependencies]\nserde = \"1\"\n")]);
        let mut v = Violations::new();
        check_network_surface(&ok, &mut v);
        assert_clean("R5 manifest 正向", &titles(&v));
        let _ = std::fs::remove_dir_all(&ok);
    }

    /// M6-8F / ADR-0062：具名豁免**只**覆盖 `crates/iris-plugin-host/Cargo.toml`。
    #[test]
    fn r5_manifest_exemption_is_limited_to_the_plugin_host() {
        // 豁免内：网络客户端依赖不再报。
        let ok = root_with(&[(
            "crates/iris-plugin-host/Cargo.toml",
            "[dependencies]\nreqwest = { version = \"0.13\", default-features = false }\nhyper = \"1\"\n",
        )]);
        let mut v = Violations::new();
        check_network_surface(&ok, &mut v);
        assert_clean("R5 豁免（iris-plugin-host）", &titles(&v));
        let _ = std::fs::remove_dir_all(&ok);

        // 豁免外：内核 / 宿主 / 根 / 名字相近的 crate 一律仍报。
        for rel in [
            "Cargo.toml",
            "src-tauri/Cargo.toml",
            "crates/iris-core/Cargo.toml",
            "crates/xtask/Cargo.toml",
            "crates/iris-plugin-host-extra/Cargo.toml",
        ] {
            let bad = root_with(&[(rel, "[dependencies]\nreqwest = \"0.13\"\n")]);
            let mut v = Violations::new();
            check_network_surface(&bad, &mut v);
            assert_blocked(
                &format!("R5 豁免外仍全检（{rel}）"),
                &titles(&v),
                "R5 生产 manifest",
            );
            let _ = std::fs::remove_dir_all(&bad);
        }

        // 豁免只作用于 manifest 扫描：内核源码符号扫描不受影响。
        let bad = root_with(&[(
            "crates/iris-core/src/bad.rs",
            "pub fn f() { let _ = std::net::TcpStream::connect(\"x\"); }\n",
        )]);
        let mut v = Violations::new();
        check_core(&bad, &mut v);
        assert_blocked("R5 豁免不覆盖内核源码", &titles(&v), "R5 内核零网络");
        let _ = std::fs::remove_dir_all(&bad);
    }

    #[test]
    fn r6_cross_layer_import_registry() {
        let bad = root_with(&[(
            "src/editor/bad.ts",
            "import { NARROW_MAX } from \"../shell/breakpoints\";\n",
        )]);
        assert_blocked(
            "R6 值依赖负向",
            &dir_titles(&bad),
            "R6 未登记的跨层**值** import",
        );
        let _ = std::fs::remove_dir_all(&bad);

        // 值依赖白名单已清零（v0.13.1 M6-5）：editor → shared 不构成跨层；shell → ipc
        // 本就豁免（layer_pair）。二者都不得触发 R6。
        let ok = root_with(&[
            (
                "src/editor/ok.ts",
                "import { errorText } from \"../shared/errorText\";\n",
            ),
            (
                "src/shell/ok.ts",
                "import { executeCommand } from \"../ipc/commands\";\n",
            ),
        ]);
        assert_clean(
            "R6 值依赖正向（shared 非层 / shell→ipc 豁免）",
            &dir_titles(&ok),
        );
        let _ = std::fs::remove_dir_all(&ok);

        let bad_type = root_with(&[(
            "src/editor/other.ts",
            "import type { LinkKind } from \"../ipc/bindings/LinkKind\";\n",
        )]);
        assert_blocked(
            "R6 类型依赖负向",
            &dir_titles(&bad_type),
            "R6 未登记的跨层**类型** import",
        );
        let _ = std::fs::remove_dir_all(&bad_type);

        let ok_type = root_with(&[(
            "src/editor/linkViews.ts",
            "import type { LinkKind } from \"../ipc/bindings/LinkKind\";\n",
        )]);
        assert_clean("R6 类型依赖正向（已登记）", &dir_titles(&ok_type));
        let _ = std::fs::remove_dir_all(&ok_type);
    }

    #[test]
    fn r7_single_parser_entry() {
        let bad = root_with(&[("src/editor/bad.ts", "const tree = gfmParser.parse(doc);\n")]);
        let got = dir_titles(&bad);
        assert_blocked("R7 解析调用负向", &got, "R7 语法识别入口未登记");
        assert_blocked("R7 gfmParser 负向", &got, "R7 gfmParser 标识符");
        let _ = std::fs::remove_dir_all(&bad);

        let bad_lezer = root_with(&[(
            "src/editor/bad2.ts",
            "import { parser } from \"@lezer/markdown\";\n",
        )]);
        assert_blocked(
            "R7 @lezer 负向",
            &dir_titles(&bad_lezer),
            "R7 @lezer/* 建 parser 只允许",
        );
        let _ = std::fs::remove_dir_all(&bad_lezer);

        let bad_import = root_with(&[(
            "src/editor/bad3.ts",
            "import { x } from \"./markdownParser\";\n",
        )]);
        assert_blocked(
            "R7 markdownParser 导入负向",
            &dir_titles(&bad_import),
            "R7 markdownParser 导入点未登记",
        );
        let _ = std::fs::remove_dir_all(&bad_import);

        let ok = root_with(&[("src/editor/ir.ts", "const tree = gfmParser.parse(doc);\n")]);
        assert_clean("R7 正向（唯一 IR 构建器）", &dir_titles(&ok));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r7_tree_access_only_in_ir_and_model() {
        let bad = root_with(&[(
            "src/editor/bad_tree.ts",
            "const a = model.tree.resolveInner(0, 1);\nconst b = model?.tree;\nconst c = model[\"tree\"];\n",
        )]);
        let got = dir_titles(&bad);
        assert_blocked(
            "R7 .tree 访问负向",
            &got,
            "R7 直接访问解析树 `.tree` 未登记",
        );
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[
            ("src/editor/ir.ts", "const t = tree.topNode;\n"),
            ("src/editor/editorModel.ts", "const t = model.tree;\n"),
        ]);
        assert_clean(
            "R7 .tree 访问正向（ir.ts / editorModel.ts）",
            &dir_titles(&ok),
        );
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r8_test_hooks_single_exit() {
        let bad = root_with(&[("src/shell/bad.ts", "const k = \"test_marker\";\n")]);
        assert_blocked(
            "R8 负向",
            &dir_titles(&bad),
            "R8 测试钩子命令只能经 ipc/testHooks.ts",
        );
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[("src/ipc/testHooks.ts", "const k = \"test_marker\";\n")]);
        assert_clean("R8 正向（唯一出口）", &dir_titles(&ok));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r9_iris_write_surface_allowlist() {
        let bad = root_with(&[("src/shell/bad.ts", "const p = \".iris/index.sqlite3\";\n")]);
        let mut v = Violations::new();
        check_iris_writes(&bad, &mut v);
        assert_blocked("R9 负向", &titles(&v), "R9 .iris/ 写入面未登记");
        let _ = std::fs::remove_dir_all(&bad);

        let ok = root_with(&[(
            "crates/iris-core/src/index/mod.rs",
            "let p = \".iris/index.sqlite3\";\n",
        )]);
        let mut v = Violations::new();
        check_iris_writes(&ok, &mut v);
        assert_clean("R9 正向（白名单入口）", &titles(&v));
        let _ = std::fs::remove_dir_all(&ok);
    }

    #[test]
    fn r10_column_bounds_must_match_both_sides() {
        let ts = "export const COLUMN_MIN = 120;\nexport const COLUMN_MAX = 480;\n";
        let rs = "pub const COLUMN_MIN: u32 = 120;\npub const COLUMN_MAX: u32 = 480;\n";

        let ok = root_with(&[
            ("src/shell/ViewPane.tsx", ts),
            ("crates/iris-core/src/view_state.rs", rs),
        ]);
        let mut v = Violations::new();
        check_column_bounds(&ok, &mut v);
        assert_clean("R10 正向", &titles(&v));
        let _ = std::fs::remove_dir_all(&ok);

        let drift = root_with(&[
            ("src/shell/ViewPane.tsx", ts),
            (
                "crates/iris-core/src/view_state.rs",
                "pub const COLUMN_MIN: u32 = 100;\npub const COLUMN_MAX: u32 = 480;\n",
            ),
        ]);
        let mut v = Violations::new();
        check_column_bounds(&drift, &mut v);
        assert_blocked("R10 漂移负向", &titles(&v), "R10/C16 COLUMN_MIN 两侧漂移");
        let _ = std::fs::remove_dir_all(&drift);

        let missing = root_with(&[
            ("src/shell/ViewPane.tsx", "export const other = 1;\n"),
            ("crates/iris-core/src/view_state.rs", rs),
        ]);
        let mut v = Violations::new();
        check_column_bounds(&missing, &mut v);
        assert_blocked(
            "R10 缺定义负向",
            &titles(&v),
            "R10/C16 未找到唯一的 COLUMN_MIN（TS 侧）",
        );
        let _ = std::fs::remove_dir_all(&missing);
    }
}
