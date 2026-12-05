#![cfg(feature = "export-pdf")]
//! M3 S2 Typst 进程内 PDF 编译单测（tests/typst_pdf.rs）。
//!
//! 锁：
//! - 编译通路（preamble + 中文/标题/表格/脚注片段 → 合法 PDF）；
//! - **告警即失败**（缺 CJK 字形 / 未知字体族 / 未解析 label 必须显式失败，
//!   不允许悄悄落一份豆腐块 PDF——spec §2.8「失败必须显式」）；
//! - 失败路径（非法源 → Err，诊断含位置/描述）。
//!
//! 依赖随包字体：`bash scripts/fetch-export-deps.sh`。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iris_core::export::pdf::compile_pdf;

fn font_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("deps/fonts")
}

fn require_fonts() -> PathBuf {
    let dir = font_dir();
    assert!(
        dir.join("NotoSansCJKsc-Regular.otf").is_file(),
        "缺少随包字体（先运行 bash scripts/fetch-export-deps.sh）：{}",
        dir.display()
    );
    dir
}

/// pandoc 风格 typst 片段：中文、三级标题、表格、脚注、代码块。
const FRAGMENT: &str = r#"
= 第一章 标题

这是一段*中文*测试文本，含脚注#footnote[这是脚注内容。]。

== 小节标题

#table(
  columns: (1fr, 1fr),
  [列甲], [列乙],
  [中文单元格], [数值 42],
)

=== 三级标题

```python
print("hello")
```
"#;

#[test]
fn compile_chinese_fragment_to_pdf() {
    let resources = BTreeMap::new();
    let pdf = compile_pdf(FRAGMENT, &resources, &[require_fonts()]).expect("compile");
    assert!(pdf.starts_with(b"%PDF"), "missing PDF header");
    assert!(pdf.len() > 1000, "PDF too small: {} bytes", pdf.len());
}

#[test]
fn footnote_repeat_marker_compiles() {
    // 过滤器对重复脚注引用写入的同号上标标记（filter::typst_footnote_marker）
    let src = "正文#footnote[乙——重复引用同号。]再引#text(size: 0.7em, baseline: -0.35em)[1]。\n";
    let pdf = compile_pdf(src, &BTreeMap::new(), &[require_fonts()]).expect("compile");
    assert!(pdf.starts_with(b"%PDF"));
}

#[test]
fn warnings_are_errors() {
    // 未知字体族：typst 只发 warning，但导出必须显式失败（否则静默降级）
    let src = "#set text(font: \"No Such Font Family\")\n\n正文。\n";
    let err = compile_pdf(src, &BTreeMap::new(), &[require_fonts()]).expect_err("必须失败");
    assert!(
        err.contains("告警") || err.contains("warning") || err.contains("font"),
        "{err}"
    );
}

#[test]
fn missing_cjk_font_fails_instead_of_tofu() {
    // 无随包字体时中文片段必须失败，而不是产出一份全是 .notdef 的「成功」PDF
    let err = compile_pdf(FRAGMENT, &BTreeMap::new(), &[]).expect_err("缺 CJK 字体必须失败");
    assert!(
        err.contains("告警") || err.contains("font") || err.contains("字体"),
        "{err}"
    );
}

#[test]
fn illegal_source_returns_err_with_location() {
    let err = compile_pdf(
        "正常段落。\n#boom()\n",
        &BTreeMap::new(),
        &[require_fonts()],
    )
    .expect_err("must fail");
    let msg = err.to_string();
    assert!(
        msg.contains("boom") || msg.contains("未知") || msg.contains("unknown"),
        "missing description: {msg}"
    );
    // 位置信息必须是 `main.typ:行:列`（不能只靠 "error" 前缀恒真）
    assert!(
        msg.contains("main.typ:")
            && msg
                .split("main.typ:")
                .nth(1)
                .is_some_and(|s| s.chars().next().is_some_and(|c| c.is_ascii_digit())),
        "missing location: {msg}"
    );
}

#[test]
fn empty_fragment_still_compiles() {
    let pdf = compile_pdf("", &BTreeMap::new(), &[require_fonts()]).expect("compile empty");
    assert!(pdf.starts_with(b"%PDF"), "missing PDF header");
}
