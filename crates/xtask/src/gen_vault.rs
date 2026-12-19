//! 生成性能基线 vault（取代 scripts/gen-vault.mjs）。
//!
//! 用法：xtask gen-vault [输出目录] [--notes N] [--long N] [--long-chars N] [--links sparse|dense]
//! 确定性：全部由下标推导，无随机数——两次生成逐字节相同。

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::util;

const ALNUM: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const ID_STRIDE: i64 = 128;
const ID_INTRO: i64 = 127;
const TOPICS: &[&str] = &[
    "文献", "实验", "会议", "review", "draft", "notes", "读书", "idea",
];
const STATUS: &[&str] = &["待读", "在读", "已读"];

const PARA: &str = "本篇梳理该方向的关键结论与证据链，中英混合 mixed content with emoji 😀。关键句：把文件夹当数据库使用。Keyword: local-first, plain-text, block-addressable。";

const TABLE: &str = "| 设计 | 每头 K/V | 复杂度 |\n|---|---|---|\n| MHA | 各头独立 | $O(n^2 d)$ |\n| MQA | 全部共享 | $O(n^2 d)$ |\n| GQA | 组内共享 | $O(n^2 d)$ |\n";
const MERMAID: &str = "```mermaid\nflowchart LR\n  A[输入] --> B[编码] --> C[输出]\n```\n";

struct Cfg {
    out: PathBuf,
    notes: i64,
    long_docs: i64,
    long_chars: i64,
    dense: bool,
}

fn block_id(mut n: i64) -> String {
    let mut s = String::new();
    for _ in 0..5 {
        let c = ALNUM[(n % 36) as usize] as char;
        s.insert(0, c);
        n /= 36;
    }
    s
}

fn id_of(i: i64, k: i64) -> String {
    block_id(i * ID_STRIDE + k)
}

fn rel_path_of(i: i64, long_docs: i64) -> String {
    if i < long_docs {
        format!("长文/note-{i:04}.md")
    } else {
        let d = format!("分类{:02}", i % 20);
        format!("{d}/{}/note-{i:04}.md", i % 3)
    }
}

fn other(i: i64, salt: i64, span: i64, notes: i64) -> i64 {
    let n = span.min(notes).max(1);
    let mut j = (i * 7 + salt * 13 + 5) % n;
    if j == i {
        j = (j + 1) % n;
    }
    j
}

fn relative_link(from_rel: &str, to_rel: &str) -> String {
    let from_dir: Vec<&str> = from_rel.split('/').collect();
    let from_dir = &from_dir[..from_dir.len() - 1];
    let to_parts: Vec<&str> = to_rel.split('/').collect();
    let mut common = 0;
    while common < from_dir.len()
        && common < to_parts.len() - 1
        && from_dir[common] == to_parts[common]
    {
        common += 1;
    }
    let ups = from_dir.len() - common;
    let mut segs: Vec<&str> = Vec::new();
    for _ in 0..ups {
        segs.push("..");
    }
    segs.extend_from_slice(&to_parts[common..]);
    segs.join("/")
}

struct Links {
    inline: String,
    embeds: Vec<String>,
}

fn link_lines(cfg: &Cfg, i: i64, k: i64) -> Links {
    let span = cfg.notes.min(2000);
    let from = rel_path_of(i, cfg.long_docs);
    let at = |n: i64| -> (String, String) {
        let t = other(i, k * 5 + n, span, cfg.notes);
        let slot = if n % 2 == 0 { ID_INTRO } else { 0 };
        (
            relative_link(&from, &rel_path_of(t, cfg.long_docs)),
            id_of(t, slot),
        )
    };
    let dense = cfg.dense;
    let want_doc = dense || (i + k) % 3 == 0;
    let want_block = if dense {
        (i + k) % 2 == 0
    } else {
        (i + k) % 6 == 0
    };
    let want_embed = if dense {
        (i + k) % 4 == 0
    } else {
        (i + k) % 8 == 0
    };
    let want_block_embed = if dense {
        (i + k) % 8 == 0
    } else {
        (i + k) % 16 == 0
    };

    let mut inline = String::new();
    if want_doc {
        let _ = write!(inline, "参见 [相邻条目]({})。", at(0).0);
    }
    if want_block {
        let b = at(1);
        let _ = write!(inline, "块引用 [第 1 块]({}#^{})。", b.0, b.1);
    }
    if i % 10 == 0 && k == 0 {
        let _ = write!(
            inline,
            "悬空引用 [不存在]({})。",
            relative_link(&from, "分类99/9/note-9999.md")
        );
    }
    let mut embeds = Vec::new();
    if want_embed {
        embeds.push(format!("[摘录 {k}]({}){{.embed}}", at(2).0));
    }
    if want_block_embed {
        let e = at(3);
        embeds.push(format!("[块摘录 {k}]({}#^{}){{.embed}}", e.0, e.1));
    }
    Links { inline, embeds }
}

fn frontmatter(cfg: &Cfg, i: i64) -> String {
    let mut lines: Vec<String> = vec![
        "---".into(),
        "type: source".into(),
        format!("title: 文献 {i}"),
        format!("year: 20{:02}", i % 100),
        format!("rating: {}", i % 6),
        format!("status: {}", STATUS[(i % 3) as usize]),
        format!("tags: [t{}, t{}]", i % 10, i % 7),
    ];
    let span = cfg.notes.min(2000);
    if i % 5 == 0 {
        lines.push(format!(
            "related: {}",
            rel_path_of(other(i, 1, span, cfg.notes), cfg.long_docs)
        ));
        let a = rel_path_of(other(i, 2, span, cfg.notes), cfg.long_docs);
        let b = rel_path_of(other(i, 3, span, cfg.notes), cfg.long_docs);
        if i % 10 == 0 {
            lines.push(format!("refs: [\"{a}\", \"{b}\"]"));
        } else {
            lines.push(format!("refs: [\"{a}\"]"));
        }
    }
    lines.push("---".into());
    lines.push(String::new());
    lines.join("\n")
}

fn section(
    _cfg: &Cfg,
    i: i64,
    k: i64,
    links: &Links,
    rich: (bool, bool, bool, bool, bool),
) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!(
        "## {} 小节 {k} {{#sec:{}}}",
        TOPICS[((i + k) % TOPICS.len() as i64) as usize],
        id_of(i, k)
    ));
    parts.push(String::new());
    parts.push(format!(
        "{}{}行内公式 $\\sqrt{{d_k}}$ 与注意力权重 $O(n^2 d)$。  ^{}",
        PARA,
        links.inline,
        id_of(i, k)
    ));
    parts.push(String::new());
    for e in &links.embeds {
        parts.push(e.clone());
        parts.push(String::new());
    }
    if rich.0 {
        parts.push(TABLE.to_string());
    }
    if rich.1 {
        parts.push("$$".into());
        parts.push("\\mathrm{Attention}(Q,K,V)=\\mathrm{softmax}\\left(\\frac{QK^{T}}{\\sqrt{d_k}}\\right)V".into());
        parts.push("$$".into());
        parts.push(String::new());
    }
    if rich.2 {
        parts.push("> [!note] 交叉引用".into());
        parts.push(format!("> 本节与 [@sec:{}] 同源，见上。", id_of(i, k)));
        parts.push(String::new());
    }
    if rich.3 {
        parts.push(format!("正文带脚注[^fn{i}_{k}]。"));
        parts.push(String::new());
    }
    if rich.4 {
        parts.push(MERMAID.to_string());
    }
    parts.join("\n")
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn note_body(cfg: &Cfg, i: i64, long: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push(frontmatter(cfg, i));
    parts.push(format!(
        "# {}-{i}",
        TOPICS[(i % TOPICS.len() as i64) as usize]
    ));
    parts.push(String::new());
    let self_ref = if cfg.dense || i % 2 == 0 {
        format!("自引用 [本块](#^{})。", id_of(i, ID_INTRO))
    } else {
        String::new()
    };
    parts.push(format!(
        "{PARA}本篇 ID 为 ^{}。{self_ref}  ^{}",
        id_of(i, ID_INTRO),
        id_of(i, ID_INTRO)
    ));
    parts.push(String::new());
    let rich0 = (i % 2 == 0, i % 2 == 0, i % 3 == 0, i % 4 == 0, i % 25 == 0);
    let l0 = link_lines(cfg, i, 0);
    parts.push(section(cfg, i, 0, &l0, rich0));
    if long {
        let mut k = 1i64;
        let mut size = utf16_len(&parts.join("\n"));
        while size < cfg.long_chars as usize && k < ID_INTRO {
            let rich = (k % 2 == 0, k % 3 == 0, k % 4 == 0, k % 5 == 0, k % 20 == 0);
            let l = link_lines(cfg, i, k);
            let sec = section(cfg, i, k, &l, rich);
            size += utf16_len(&sec);
            parts.push(sec);
            k += 1;
        }
        if size < cfg.long_chars as usize {
            eprintln!(
                "警告：长文 {i} 在 k={k} 处触及 ID 槽位上限（{ID_INTRO}），实际 {size} 字 < 目标 {} 字",
                cfg.long_chars
            );
        }
    }
    let mut defs = Vec::new();
    for k in 0..(if long { 40 } else { 2 }) {
        // 与 JS 原实现一致：短文只在 k==0 且 i%4==0 时定义；长文每 5 节一条。
        if long {
            if k % 5 == 0 {
                defs.push(format!(
                    "[^fn{i}_{k}]: 第 {k} 节的补充说明，编号按首次引用顺序。"
                ));
            }
        } else if k == 0 && i % 4 == 0 {
            defs.push(format!(
                "[^fn{i}_{k}]: 第 {k} 节的补充说明，编号按首次引用顺序。"
            ));
        }
    }
    if !defs.is_empty() {
        parts.push(String::new());
        parts.extend(defs);
        parts.push(String::new());
    }
    parts.join("\n")
}

const REGISTRY: &str = "dialect: 1\ntypes:\n  source:\n    properties:\n      title: { type: text, label: 标题 }\n      year: { type: number, label: 年份 }\n      rating: { type: number, label: 评分 }\n      status: { type: select, label: 状态, options: [待读, 在读, 已读] }\n      tags: { type: multi_select, label: 标签 }\n      related: { type: note_ref, label: 关联 }\n      refs: { type: note_refs, label: 引用 }\nplugins:\n  enabled: []\n";

pub fn run(args: &[String]) -> i32 {
    let mut cfg = Cfg {
        out: PathBuf::from("/tmp/iris-perf-vault"),
        notes: 2000,
        long_docs: 10,
        long_chars: 30000,
        dense: false,
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--notes" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<i64>().ok()) {
                    Some(v) => cfg.notes = v,
                    None => {
                        eprintln!("--notes 需要整数");
                        return 2;
                    }
                }
            }
            "--long" => {
                i += 1;
                cfg.long_docs = args
                    .get(i)
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(10);
            }
            "--long-chars" => {
                i += 1;
                cfg.long_chars = args
                    .get(i)
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(30000);
            }
            "--links" => {
                i += 1;
                match args.get(i).map(|s| s.as_str()) {
                    Some("sparse") => cfg.dense = false,
                    Some("dense") => cfg.dense = true,
                    _ => {
                        eprintln!("--links 只接受 sparse | dense");
                        return 2;
                    }
                }
            }
            s if s.starts_with("--") => {
                eprintln!("未知参数：{s}");
                return 2;
            }
            s => cfg.out = PathBuf::from(s),
        }
        i += 1;
    }
    if cfg.notes < 2 {
        eprintln!("--notes 至少为 2（链接需要目标）");
        return 2;
    }
    cfg.long_docs = cfg.long_docs.min(cfg.notes);
    if cfg.out.is_absolute() {
        run_with_cfg(cfg)
    } else {
        cfg.out = util::root().join(&cfg.out);
        run_with_cfg(cfg)
    }
}

fn run_with_cfg(cfg: Cfg) -> i32 {
    if let Err(e) = std::fs::create_dir_all(&cfg.out) {
        eprintln!("创建输出目录失败：{e}");
        return 1;
    }
    let _ = std::fs::write(cfg.out.join("iris.yaml"), REGISTRY);
    let mut notes = 0i64;
    let mut long = 0i64;
    let mut bytes = 0usize;
    for i in 0..cfg.notes {
        let rel = rel_path_of(i, cfg.long_docs);
        let abs = cfg.out.join(&rel);
        if let Some(parent) = abs.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let is_long = i < cfg.long_docs;
        let text = note_body(&cfg, i, is_long);
        if let Err(e) = std::fs::write(&abs, &text) {
            eprintln!("写入失败 {}：{e}", abs.display());
            return 1;
        }
        notes += 1;
        if is_long {
            long += 1;
        }
        bytes += text.len();
    }
    println!("已生成 {notes} 篇到 {}", cfg.out.display());
    println!("  长文 {long} 篇（各约 {} 字）", cfg.long_chars);
    println!("  总字节 {bytes}");
    0
}
