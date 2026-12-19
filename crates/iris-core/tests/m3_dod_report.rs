//! M3 S7 DoD 报告导出（E2）：真实材料报告 `dogfood/m3/report-final.md`
//! 走完整内核管线（含跨文档块嵌入、合并表、块锚点），断言三件套关键内容。
//!
//! 这不是黄金样例的替代：黄金样例锁 format 级回归；本测试锁「真实报告在
//! 发布管线里可无手工修补地导出」这一 DoD 前提。GUI E1 见
//! `xtask gates --tier behavior`，人工抽检见 `docs/m3/evidence/v0.5.0/m3-s7-manual-check.md`。
//!
//! 依赖随包物：`cargo run -p xtask -- export-deps`。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use iris_core::export::{ExportAsset, mermaid_sources};
use iris_core::session::Session;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn require_deps() {
    let pandoc = repo_root().join("deps/pandoc/pandoc-3.14-arm64/bin/pandoc");
    assert!(
        pandoc.is_file(),
        "缺少随包 Pandoc：{}（先运行 cargo run -p xtask -- export-deps）",
        pandoc.display()
    );
    assert!(
        repo_root().join("deps/fonts/NotoSansSC-VF.ttf").is_file(),
        "缺少随包字体（先运行 cargo run -p xtask -- export-deps）"
    );
}

fn temp_out(tag: &str) -> PathBuf {
    let out = std::env::temp_dir().join(format!(
        "iris-s7-dod-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&out).unwrap();
    out
}

fn unzip_entry(docx: &Path, entry: &str) -> String {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(docx)
        .arg(entry)
        .output()
        .expect("unzip -p");
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn strip_xml(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut in_tag = false;
    for c in xml.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

#[test]
#[cfg(feature = "export-pdf")]
fn dod_report_exports_without_manual_repair() {
    require_deps();
    let vault = repo_root().join("dogfood/m3");
    let doc = "report-final.md";
    let report_before = fs::read(vault.join(doc)).unwrap();
    let embed_before = fs::read(vault.join("文献/Bahdanau2015.md")).unwrap();
    let source = std::str::from_utf8(&report_before).unwrap();

    let mut session = Session::new();
    session.open_vault(&vault.to_string_lossy()).unwrap();

    let svg = fs::read_to_string(repo_root().join("tests/golden/m3-export/res/mermaid.svg"))
        .expect("mermaid SVG 夹具");
    let assets: Vec<ExportAsset> = mermaid_sources(source)
        .into_iter()
        .map(|(key, _source)| ExportAsset {
            key,
            svg: svg.clone(),
        })
        .collect();
    assert_eq!(assets.len(), 1, "报告应恰有一处 mermaid 围栏");

    let out = temp_out("e2");

    // docx
    let docx = out.join("report-final.docx");
    session
        .export_doc(doc, &docx.to_string_lossy(), "docx", assets.clone(), true)
        .expect("docx 导出");
    let document_xml = unzip_entry(&docx, "word/document.xml");
    let footnotes_xml = unzip_entry(&docx, "word/footnotes.xml");
    let text = strip_xml(&format!("{document_xml}{footnotes_xml}"));
    for needle in [
        "面向长文档理解的注意力机制",
        "摘要",
        "图 1",
        "表 1",
        "表 2",
        "表 3",
        "实验配置",
        "64k 档端到端延迟",
        "注意力权重由前馈网络",
        "1×A100 80G",
    ] {
        assert!(text.contains(needle), "docx 文本层缺「{needle}」");
    }
    assert!(
        document_xml.contains("w:gridSpan"),
        "合并表头应保留 gridSpan"
    );
    assert!(document_xml.contains("w:vMerge"), "纵向合并应保留 vMerge");
    assert!(
        document_xml.contains("FootnoteReference"),
        "脚注引用应在 docx 中"
    );

    // typst 源
    let typst_path = out.join("report-final.typst");
    session
        .export_doc(
            doc,
            &typst_path.to_string_lossy(),
            "typst",
            assets.clone(),
            true,
        )
        .expect("typst 导出");
    let typst = fs::read_to_string(&typst_path).unwrap();
    for needle in [
        "table.cell(colspan: 2)",
        "table.cell(rowspan: 2)",
        "<tbl:config>",
        "<tbl:results>",
        "<fig:flow>",
        "#link(<fig:flow>)[图 1]",
        "#footnote[",
        "#box(image(\"mm-",
        "注意力权重由前馈网络",
        "#link(<c0ncl>)[工程结论]",
    ] {
        assert!(typst.contains(needle), "typst 源缺「{needle}」");
    }
    assert!(typst.contains("<c0ncl>"), "被引用块应保留锚点");

    // PDF
    let pdf = out.join("report-final.pdf");
    session
        .export_doc(doc, &pdf.to_string_lossy(), "pdf", assets, true)
        .expect("pdf 导出");
    let bytes = fs::read(&pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF"), "PDF 魔数");
    assert!(
        bytes.len() > 40_000,
        "PDF 过小（疑似空文档）：{}",
        bytes.len()
    );

    // vault 零写入
    assert_eq!(report_before, fs::read(vault.join(doc)).unwrap());
    assert_eq!(
        embed_before,
        fs::read(vault.join("文献/Bahdanau2015.md")).unwrap()
    );

    println!("S7_DOD_OUT_DIR={}", out.display());
}
