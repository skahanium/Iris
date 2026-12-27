//! 人工冻结断言集（v0.15.0 阶段 4；spec §2.7.2）。
//!
//! `tests/frozen/zh-boundary.json` 记录高风险中文与边界语料的精确 IR
//! （`constructs` / `masks` / `diagnostics`，UTF-16 坐标）。
//! 它**不受任何 `IRIS_UPDATE_*` 覆盖**：`.expected.json` 可被内核重生成，
//! 本文件只能由人工复核差异后更新——两侧（Rust 本测试、TS `frozenCorpus.test.ts`）
//! 读同一份文件，防止语料自生成与「双侧同时漂移」被静默放过。

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use iris_core::parser::ParsedDoc;
use iris_core::syntax::build::parse_document;
use serde_json::{Value, json};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn project(doc: &ParsedDoc) -> Value {
    let syn = doc
        .syntax
        .as_ref()
        .expect("parse_document 必须产出 syntax 模型");
    json!({
        "constructs": syn.constructs.iter().map(|c| json!({
            "id": c.id,
            "start_utf16": c.start_utf16,
            "end_utf16": c.end_utf16,
            "owner": c.owner,
            "payload": c.payload,
        })).collect::<Vec<_>>(),
        "masks": syn.masks.iter().map(|m| json!({
            "kind": m.kind,
            "start_utf16": m.start_utf16,
            "end_utf16": m.end_utf16,
        })).collect::<Vec<_>>(),
        "diagnostics": syn.diagnostics.iter().map(|d| json!({
            "severity": d.severity,
            "code": d.code,
            "message": d.message,
            "start_utf16": d.start_utf16,
            "end_utf16": d.end_utf16,
        })).collect::<Vec<_>>(),
    })
}

const REQUIRED_CASES: &[&str] = &[
    "zh-single-newline-paragraph.md",
    "zh-fullwidth-space-line.md",
    "zh-punct-adjacent-bold.md",
    "zh-punct-adjacent-url.md",
    "zh-standalone-url.md",
    "zh-single-tilde.md",
    "zh-dots-frontmatter.md",
    "zh-four-backtick-fence.md",
    "zh-quote-fence.md",
    "zh-quote-table.md",
    "zh-quote-heading.md",
    "zh-multiline-setext.md",
    "zh-empty-atx-heading.md",
    "zh-link-code-bracket.md",
    "zh-paragraph-then-ordered2.md",
    "zh-frontmatter-unclosed.md",
    "zh-refdef-in-paragraph.md",
];

#[test]
fn frozen_zh_boundary_assertions_match_rust_ir() {
    let path = repo_root().join("tests/frozen/zh-boundary.json");
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读人工冻结断言集 {} 失败：{e}", path.display()));
    let frozen: Value = serde_json::from_str(&raw).expect("人工冻结断言集不是合法 JSON");
    assert_eq!(frozen["version"], 1);
    assert_eq!(frozen["syntax_version"], 3);
    let cases = frozen["cases"].as_array().expect("冻结断言集缺 cases 数组");
    assert!(
        cases.len() >= 20,
        "人工冻结断言集至少 20 条，实测 {}",
        cases.len()
    );

    let mut seen = HashSet::new();
    for case in cases {
        let name = case["name"].as_str().expect("case.name");
        assert!(
            seen.insert(name.to_string()),
            "人工冻结断言 name 重复：{name}"
        );
        let file = case["file"].as_str().expect("case.file");
        let source = fs::read_to_string(repo_root().join("tests/corpus").join(file))
            .unwrap_or_else(|e| panic!("读语料 {file} 失败：{e}"));
        let actual = project(&parse_document(&source, true));
        for key in ["constructs", "masks", "diagnostics"] {
            assert_eq!(
                actual[key], case[key],
                "人工冻结断言不符：{name}（{file}）的 {key}；                 修改 IR 必须人工复核并更新 tests/frozen/zh-boundary.json（IRIS_UPDATE_* 不会覆盖本文件）"
            );
        }
    }

    for required in REQUIRED_CASES {
        assert!(
            cases.iter().any(|c| c["file"] == *required),
            "人工冻结断言集缺少代表用例 {required}"
        );
    }

    // 诊断断言不能空转：至少两条语料必须产出非空 diagnostics。
    let with_diag = cases
        .iter()
        .filter(|c| c["diagnostics"].as_array().is_some_and(|d| !d.is_empty()))
        .count();
    assert!(
        with_diag >= 2,
        "人工冻结断言集至少 2 条含非空 diagnostics，实测 {with_diag}"
    );
}
