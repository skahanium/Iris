//! M3 S0 方言三形态语料自洽（AGENTS 铁律 4/6，I6 逐项）。
//!
//! - `tests/corpus/m3-dialect.json`：M3 方言项全集的四形态期望（退化/渲染/
//!   Typst 导出/docx 导出）；语义对拍归 S1（解析/渲染）与 S2（过滤器），此处
//!   只保证三形态逐项成对、callout 清单冻结、源码可被解析器无损吃下。
//! - `tests/golden/m3-export/fixture.md`：导出黄金样例基准文档；三件套基线
//!   由 S2 填充，此处校验 feature 覆盖与目录口径在位。
//!
//! S0 不写功能实现：任何「期望渲染/导出结果」的断言都留给对应步骤的对拍。

use std::fs;
use std::path::{Path, PathBuf};

use iris_core::parser::parse_doc;

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// spec §2.7 冻结的 callout 封闭清单（S0 v0.32）。
const CALLOUT_TYPES: [&str; 6] = ["note", "tip", "important", "warning", "caution", "quote"];
const CALLOUT_LABELS: [&str; 6] = ["提示", "技巧", "重要", "警告", "注意", "引言"];

/// M3 方言项全集（I6 逐项测试不得缺项）。
const DIALECT_ITEMS: [&str; 9] = [
    "图题注",
    "表题注",
    "章节编号",
    "交叉引用",
    "Callout",
    "脚注",
    "表格合并",
    "公式",
    "绘图",
];

#[test]
fn m3_dialect_corpus_covers_checklist_with_all_forms() {
    let raw = read_json(&repo_file("tests/corpus/m3-dialect.json"));
    assert_eq!(raw["version"], 1, "语料版本");
    assert_eq!(
        raw["callout_types"],
        serde_json::json!(CALLOUT_TYPES),
        "callout 封闭清单与 spec §2.7 一致"
    );
    assert_eq!(
        raw["callout_labels"],
        serde_json::json!(CALLOUT_LABELS),
        "callout 界面标签"
    );

    let cases = raw["cases"].as_array().unwrap();
    let expected = raw["case_count"].as_u64().expect("语料必须声明 case_count");
    assert_eq!(
        cases.len() as u64,
        expected,
        "三形态语料例数（缩水必须被拦）"
    );

    let mut covered = std::collections::BTreeSet::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let dialect = case["dialect"].as_str().unwrap();
        assert!(
            !case["source"].as_str().unwrap().is_empty(),
            "{name}: source 不得为空"
        );
        assert!(
            !case["desc"].as_str().unwrap().is_empty(),
            "{name}: desc 不得为空"
        );
        covered.insert(dialect.to_string());

        let forms = case["forms"]
            .as_object()
            .unwrap_or_else(|| panic!("{name}: 缺 forms"));
        for key in ["degrade", "render", "export_typst", "export_docx"] {
            assert!(
                forms
                    .get(key)
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.is_empty()),
                "{name}: 三形态缺项 {key}（I6 缺一不进）"
            );
        }
    }

    for item in DIALECT_ITEMS {
        assert!(covered.contains(item), "方言项缺用例: {item}");
    }
}

#[test]
fn m3_dialect_sources_parse_without_panic() {
    // 新语法未实现时按普通文本/块吃下即可；S0 只要求解析器无损、不崩溃。
    let raw = read_json(&repo_file("tests/corpus/m3-dialect.json"));
    for case in raw["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let source = case["source"].as_str().unwrap();
        let doc = parse_doc(source);
        assert!(
            doc.frontmatter_error.is_none(),
            "{name}: 语料源不得携带 frontmatter 解析错误"
        );
    }
}

#[test]
fn export_fixture_covers_dialect_features() {
    let fixture = fs::read_to_string(repo_file("tests/golden/m3-export/fixture.md")).unwrap();

    // feature 覆盖标记（与 fixture.md 的章节一一对应）
    for marker in [
        "{#fig:",       // 图题注
        "Table:",       // 表题注
        "{#sec:",       // 章节编号
        "{-",           // 不编号标题
        "[@fig:",       // 交叉引用
        "> [!warning]", // callout（已知）
        "> [!danger]",  // callout（未知类型）
        "[^a]",         // 脚注（含重复引用）
        "$$",           // 块级公式
        "```mermaid",   // 绘图
        "<table>",      // 表格合并（HTML 升格态）
        "colspan",      // 合并单元格
        "^k7f2a",       // 块 ID（锚点/剥离）
    ] {
        assert!(
            fixture.contains(marker),
            "fixture 缺 feature 标记: {marker}"
        );
    }

    // 目录口径：README 在位且声明三件套；expected/ 占位（S2 填充）
    let readme = fs::read_to_string(repo_file("tests/golden/m3-export/README.md")).unwrap();
    for marker in ["fixture.docx", "fixture.typst", "fixture.pdf", "文本层"] {
        assert!(readme.contains(marker), "黄金样例 README 缺口径: {marker}");
    }
    assert!(
        repo_file("tests/golden/m3-export/expected").is_dir(),
        "expected/ 目录占位必须在位（S2 填基线）"
    );
}

#[test]
fn export_fixture_is_valid_report_frontmatter() {
    let fixture = fs::read_to_string(repo_file("tests/golden/m3-export/fixture.md")).unwrap();
    assert!(fixture.starts_with("---\n"), "fixture 必须带 frontmatter");
    let doc = parse_doc(&fixture);
    assert!(!doc.blocks.is_empty(), "fixture 必须解析出块");
}

#[test]
fn export_fixture_links_are_self_contained() {
    // 黄金样例必须自包含：相对链接（含图片/嵌入目标）在目录内可达，禁止跨目录引用 dogfood。
    let base = repo_file("tests/golden/m3-export");
    let fixture = fs::read_to_string(base.join("fixture.md")).unwrap();
    for (idx, _) in fixture.match_indices("](") {
        let rest = &fixture[idx + 2..];
        let Some(end) = rest.find(')') else { continue };
        let href = &rest[..end];
        if href.starts_with('#') || href.starts_with("http") {
            continue;
        }
        let path = href.split('#').next().unwrap();
        assert!(
            !path.contains(".."),
            "fixture 链接不得逃出黄金样例目录: {href}"
        );
        assert!(base.join(path).exists(), "fixture 相对链接必须可达: {href}");
    }
}

/// 语义形状（与 src/editor/dialect.ts 的 analyzeDialect 对拍；不含字节坐标）。
fn dialect_shape(src: &str) -> serde_json::Value {
    use iris_core::parser::{CrossrefKind, heading_plain_text, parse_doc};
    let doc = parse_doc(src);
    let d = &doc.dialect;
    let kind_str = |k: CrossrefKind| match k {
        CrossrefKind::Fig => "fig",
        CrossrefKind::Tbl => "tbl",
        CrossrefKind::Sec => "sec",
    };
    // 脚注清单顺序是对拍字段（内核与镜像统一为去重 + 按 label 字典序），此处不再排序掩盖差异。
    let footnotes: Vec<_> = d
        .footnotes
        .iter()
        .map(|f| serde_json::json!({ "label": f.label, "number": f.number }))
        .collect();
    serde_json::json!({
        "headings": d.headings.iter().map(|h| serde_json::json!({
            "text": heading_plain_text(&doc.blocks[h.block_index].text),
            "level": doc.blocks[h.block_index].level,
            "sec_id": h.sec_id,
            "unnumbered": h.unnumbered,
            "number": h.number,
        })).collect::<Vec<_>>(),
        "figures": d.figures.iter().map(|f| serde_json::json!({
            "fig_id": f.fig_id, "caption": f.caption, "number": f.number,
        })).collect::<Vec<_>>(),
        "tables": d.tables.iter().map(|t| serde_json::json!({
            "tbl_id": t.tbl_id, "caption": t.caption, "number": t.number,
        })).collect::<Vec<_>>(),
        "callouts": d.callouts.iter().map(|c| serde_json::json!({
            "type": c.callout_type, "title": c.title, "known": c.known,
        })).collect::<Vec<_>>(),
        "footnotes": footnotes,
        "crossrefs": d.crossrefs.iter().map(|r| serde_json::json!({
            "kind": kind_str(r.kind), "target_id": r.target_id,
            "number_label": r.number_label, "dangling": r.dangling,
        })).collect::<Vec<_>>(),
    })
}

/// 方言结构语义语料（铁律 6）：Rust 侧期望与 `src/editor/dialect.ts` 镜像对拍同一 JSON。
/// 更新期望：`IRIS_UPDATE_CORPUS=1 cargo test -p iris-core --test m3_corpus`。
#[test]
fn m3_dialect_structure_corpus_matches() {
    let path = repo_file("tests/corpus/m3-dialect-structure.json");
    let mut raw: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let update = std::env::var("IRIS_UPDATE_CORPUS").is_ok();
    let expected = raw["case_count"].as_u64().expect("语料必须声明 case_count");
    let cases = raw["cases"].as_array_mut().unwrap();
    assert_eq!(cases.len() as u64, expected, "结构语料例数（缩水必须被拦）");
    for case in cases.iter_mut() {
        let name = case["name"].as_str().unwrap().to_string();
        let source = case["source"].as_str().unwrap().to_string();
        assert!(
            case["comment"].as_str().is_some_and(|c| !c.is_empty()),
            "{name}：每条用例必须用 comment 写清它锁的是哪条分叉"
        );
        let shape = dialect_shape(&source);
        if update {
            case["expect"] = shape;
        } else {
            assert_eq!(
                case["expect"], shape,
                "{name}：方言语义不符（IRIS_UPDATE_CORPUS=1 再生成后人工复核）"
            );
        }
    }
    if update {
        fs::write(&path, serde_json::to_string_pretty(&raw).unwrap()).unwrap();
    }
}
