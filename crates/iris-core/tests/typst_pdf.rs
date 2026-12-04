//! M3 S2 Typst 进程内 PDF 编译单测（tests/typst_pdf.rs）。
//!
//! 中文排版与字体抽取由外部脚本做视觉/文本对拍；此处只锁：
//! - 编译通路（preamble + 中文/标题/表格/脚注片段 → 合法 PDF）
//! - 失败路径（非法源 → Err，诊断含位置/描述）

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iris_core::export::pdf::compile_pdf;

fn font_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("deps/fonts")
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
    let pdf = compile_pdf(FRAGMENT, &resources, &[font_dir()]).expect("compile");
    assert!(pdf.starts_with(b"%PDF"), "missing PDF header");
    assert!(pdf.len() > 1000, "PDF too small: {} bytes", pdf.len());
}

#[test]
fn illegal_source_returns_err_with_location() {
    let resources = BTreeMap::new();
    let err =
        compile_pdf("正常段落。\n#boom()\n", &resources, &[font_dir()]).expect_err("must fail");
    let msg = err.to_string();
    // 诊断须含描述与位置（preamble 拼接后 boom 行在模板之后）
    assert!(
        msg.contains("boom") || msg.contains("未知") || msg.contains("unknown"),
        "missing description: {msg}"
    );
    assert!(
        msg.contains("main.typ") || msg.contains("error"),
        "missing location/severity: {msg}"
    );
}

#[test]
fn empty_fragment_still_compiles() {
    let resources = BTreeMap::new();
    let pdf = compile_pdf("", &resources, &[font_dir()]).expect("compile empty");
    assert!(pdf.starts_with(b"%PDF"), "missing PDF header");
}
