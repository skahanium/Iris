//! M3 S2 导出管线集成（黄金样例 + 失败注入；E2/E3）。
//!
//! 依赖随包物：`bash scripts/fetch-export-deps.sh`（Pandoc 3.14 + OFL 字体）。
//! 黄金三件套再生成：`IRIS_UPDATE_GOLDEN=1 cargo test -p iris-core --test export_pipeline`
//! （生成后人工复核再提交；升级 Pandoc/typst 必须重跑，铁律 8）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use iris_core::export::{
    ExportAsset, check_pandoc, export_docx_to, export_pdf_to, export_typst_to, resolve_pandoc,
};
use iris_core::session::Session;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pandoc() -> PathBuf {
    if let Ok(p) = std::env::var("IRIS_PANDOC") {
        return PathBuf::from(p);
    }
    repo_root().join("deps/pandoc/pandoc-3.14-arm64/bin/pandoc")
}

fn require_deps() -> PathBuf {
    let p = pandoc();
    assert!(
        p.is_file(),
        "缺少随包 Pandoc：{}（先运行 bash scripts/fetch-export-deps.sh）",
        p.display()
    );
    check_pandoc(&p).expect("Pandoc 版本校验");
    assert!(
        repo_root()
            .join("deps/fonts/NotoSansCJKsc-Regular.otf")
            .is_file(),
        "缺少随包字体（先运行 bash scripts/fetch-export-deps.sh）"
    );
    p
}

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s2-export-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(root.join("res")).unwrap();
    root
}

fn svg_asset(key: &str) -> ExportAsset {
    ExportAsset {
        key: key.to_string(),
        svg: r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10"/></svg>"#.to_string(),
    }
}

#[test]
fn docx_and_typst_pipeline_smoke() {
    require_deps();
    let root = temp_dir("smoke");
    fs::write(root.join("a.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    let src = "# 标题\n\n![图](a.png){#fig:a}\n\n见 [@fig:a]。\n";
    fs::write(root.join("main.md"), src).unwrap();
    let before = fs::read(root.join("main.md")).unwrap();

    let dest = root.join("out.docx");
    export_docx_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        &[],
        &root.join("res"),
    )
    .unwrap();
    assert!(dest.is_file());
    let head = fs::read(&dest).unwrap();
    assert_eq!(&head[..2], b"PK", "docx = zip 容器");

    let dest = root.join("out.typst");
    export_typst_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        &[],
        &root.join("res"),
    )
    .unwrap();
    let typst = fs::read_to_string(&dest).unwrap();
    assert!(typst.contains("图 1"), "{typst}");
    assert!(typst.contains("<fig:a>"), "{typst}");

    // vault 零写入
    assert_eq!(before, fs::read(root.join("main.md")).unwrap());
}

#[test]
fn golden_fixture_three_outputs() {
    require_deps();
    let golden = repo_root().join("tests/golden/m3-export");
    let fixture = fs::read_to_string(golden.join("fixture.md")).unwrap();
    let root = golden.clone(); // fixture 引用 assets/ 与 notes/（自包含）
    let res = temp_dir("golden").join("res");
    let update = std::env::var("IRIS_UPDATE_GOLDEN").is_ok();
    let expected = golden.join("expected");

    // mermaid 资源：CI 无 WebView，用预生成 SVG 夹具（README 口径）；
    // key 从 fixture 实测取（块地址随结构变化，不猜）。
    let assets: Vec<ExportAsset> = iris_core::export::mermaid_sources(&fixture)
        .into_iter()
        .map(|(key, _)| svg_asset(&key))
        .collect();
    let svg_fixtures = golden.join("fixtures");

    let out_dir = temp_dir("golden-out");
    export_typst_to(
        &pandoc(),
        &root,
        "fixture.md",
        &fixture,
        &out_dir.join("fixture.typst"),
        &assets,
        &res,
    )
    .unwrap();
    export_docx_to(
        &pandoc(),
        &root,
        "fixture.md",
        &fixture,
        &out_dir.join("fixture.docx"),
        &assets,
        &res,
    )
    .unwrap();
    export_pdf_to(
        &pandoc(),
        &root,
        "fixture.md",
        &fixture,
        &out_dir.join("fixture.pdf"),
        &assets,
        &res,
    )
    .unwrap();
    let _ = svg_fixtures;

    if update {
        fs::create_dir_all(&expected).unwrap();
        for f in ["fixture.typst", "fixture.docx", "fixture.pdf"] {
            fs::copy(out_dir.join(f), expected.join(f)).unwrap();
        }
        // 文本层基线（docx：document.xml 去标签；pdf：pypdf 抽取由 accept 脚本做，此处存 docx 层）
        let docx_text = docx_text_layer(&out_dir.join("fixture.docx"));
        fs::write(expected.join("fixture.docx.txt"), docx_text).unwrap();
        eprintln!(
            "黄金三件套已更新：{}（人工复核后再提交）",
            expected.display()
        );
        return;
    }

    assert!(
        expected.join("fixture.typst").is_file(),
        "缺黄金基线（IRIS_UPDATE_GOLDEN=1 生成）"
    );
    // typst 源逐行 diff（规范化行尾后零 diff）
    let want = fs::read_to_string(expected.join("fixture.typst"))
        .unwrap()
        .replace("\r\n", "\n");
    let got = fs::read_to_string(out_dir.join("fixture.typst"))
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(want, got, "Typst 源与黄金样例不一致");

    // docx 文本层 diff
    let want_txt = fs::read_to_string(expected.join("fixture.docx.txt")).unwrap();
    let got_txt = docx_text_layer(&out_dir.join("fixture.docx"));
    assert_eq!(want_txt, got_txt, "docx 文本层与黄金样例不一致");

    // pdf 存在且 %PDF 头（文本层 diff 由 accept-m3-export.sh 用 pypdf 做）
    let pdf = fs::read(out_dir.join("fixture.pdf")).unwrap();
    assert_eq!(&pdf[..4], b"%PDF");
}

/// docx 文本层：document.xml 去标签 + 实体还原（与 accept 脚本同口径）。
fn docx_text_layer(docx: &Path) -> String {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(docx)
        .arg("word/document.xml")
        .output()
        .expect("unzip -p");
    let xml = String::from_utf8_lossy(&out.stdout).to_string();
    let mut text = String::new();
    for piece in xml.split("</w:p>") {
        let mut s = piece.to_string();
        for (a, b) in [
            ("<w:br/>", "\n"),
            ("&lt;", "<"),
            ("&gt;", ">"),
            ("&amp;", "&"),
            ("&quot;", "\""),
            ("&apos;", "'"),
        ] {
            s = s.replace(a, b);
        }
        let mut plain = String::new();
        let mut inside = false;
        let mut tag = String::new();
        for c in s.chars() {
            match c {
                '<' => {
                    inside = true;
                    tag.clear();
                }
                '>' => {
                    inside = false;
                    if tag.starts_with("w:tab") {
                        plain.push('\t');
                    }
                }
                _ if inside => tag.push(c),
                _ => plain.push(c),
            }
        }
        text.push_str(plain.trim());
        text.push('\n');
    }
    text.trim().to_string()
}

#[test]
fn failure_injection_explicit() {
    let root = temp_dir("fail");
    let src = "# 标题\n\n```mermaid\nflowchart LR\n  A --> B\n```\n";
    fs::write(root.join("main.md"), src).unwrap();

    // 缺 mermaid 资源 → EXPORT_FAILED
    let err = export_docx_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &root.join("out.docx"),
        &[],
        &root.join("res"),
    )
    .unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");

    // Pandoc 缺失/版本不符 → EXPORT_DEPENDENCY + 可执行指引
    let fake = root.join("fake-pandoc");
    fs::write(&fake, "#!/bin/sh\necho 'pandoc 9.99'\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let err = check_pandoc(&fake).unwrap_err();
    assert_eq!(err.code(), "EXPORT_DEPENDENCY");
    assert!(err.to_string().contains("fetch-export-deps.sh"), "{err}");
    let missing = check_pandoc(&root.join("no-such-pandoc")).unwrap_err();
    assert_eq!(missing.code(), "EXPORT_DEPENDENCY");

    // 目标为目录 → INVALID_PARAMS（session 层）；目标只读 → IO
    let mut session = Session::new();
    fs::write(root.join("doc.md"), "# 文档\n").unwrap();
    fs::write(root.join("iris.yaml"), "dialect: 1\n").unwrap();
    session.open_vault(&root.to_string_lossy()).unwrap();
    let err = session
        .export_doc("doc.md", &root.display().to_string(), "docx", vec![])
        .unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS", "dest 为目录应拒绝");

    let ro_dir = root.join("readonly");
    fs::create_dir(&ro_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o555)).unwrap();
    }
    let err = session
        .export_doc(
            "doc.md",
            &ro_dir.join("out.docx").display().to_string(),
            "docx",
            vec![],
        )
        .unwrap_err();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert!(
        matches!(err.code(), "IO" | "EXPORT_FAILED"),
        "只读目标应显式失败：{err:?}"
    );
    assert!(!ro_dir.join("out.docx").exists(), "不得落半截产物");
}

/// E3 导出预算（spec §4.1：3 万字 + 20 图 PDF <10s、docx <5s）。
/// 显式运行：`cargo test --release -p iris-core --test export_pipeline perf_export_budget -- --ignored`。
#[test]
#[ignore = "perf：显式运行（scripts/perf-export.sh）"]
fn perf_export_budget() {
    let root = temp_dir("perf");
    // 20 张微型 PNG（1×1）
    let png = tiny_png();
    for i in 0..20 {
        fs::write(root.join(format!("fig{i}.png")), &png).unwrap();
    }
    let mut src = String::from("---\ntype: report\ntitle: 性能基准\n---\n\n# 性能基准\n\n");
    let para = "这是一段用于导出性能基准的中文正文，包含若干公式 $e=mc^2$ 与引用。";
    let mut i = 0;
    while src.chars().count() < 30_000 {
        src.push_str(&format!("## 小节 {}\n\n{para}\n\n{para}\n\n", i + 1));
        if i < 20 {
            src.push_str(&format!("![图](fig{i}.png){{#fig:f{i}}}\n\n"));
        }
        i += 1;
    }
    fs::write(root.join("perf.md"), &src).unwrap();

    let docx_dest = root.join("perf.docx");
    let t = Instant::now();
    export_docx_to(
        &pandoc(),
        &root,
        "perf.md",
        &src,
        &docx_dest,
        &[],
        &root.join("res"),
    )
    .unwrap();
    let docx_ms = t.elapsed().as_millis();
    let pdf_dest = root.join("perf.pdf");
    let t = Instant::now();
    export_pdf_to(
        &pandoc(),
        &root,
        "perf.md",
        &src,
        &pdf_dest,
        &[],
        &root.join("res"),
    )
    .unwrap();
    let pdf_ms = t.elapsed().as_millis();
    eprintln!("导出预算：docx {docx_ms}ms（预算 5000）/ pdf {pdf_ms}ms（预算 10000）");
    assert!(docx_ms < 5000, "docx 超预算：{docx_ms}ms");
    assert!(pdf_ms < 10_000, "pdf 超预算：{pdf_ms}ms");
}

fn tiny_png() -> Vec<u8> {
    // 1×1 透明 PNG
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

#[allow(unused)]
fn resolve_pandoc_smoke() {
    let _ = resolve_pandoc();
}
