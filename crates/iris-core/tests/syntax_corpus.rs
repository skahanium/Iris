//! 逐构造语料门禁（v0.12.0 S4；spec §2.7.2 / I12）。
//!
//! `tests/corpus/syntax-constructs.json` 是注册表与语料的连接点：
//! - 每个注册表 id 至少一条语料；
//! - 语料 `name` 必须等于注册表 `corpus` 声明的 case 名；
//! - 每条语料解析后，IR 必须真的产出该构造（不是"登记了但从没识别过"）。

use std::collections::BTreeSet;
use std::path::PathBuf;

use iris_core::syntax::SyntaxModel;
use iris_core::syntax::build::parse_document;
use iris_core::syntax::registry::{self, ConstructId};

/// 本文件全部断言都需要语法模型。
fn parse_doc(src: &str) -> iris_core::parser::ParsedDoc {
    parse_document(src, true)
}
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Corpus {
    version: u32,
    syntax_version: u32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    construct: String,
    source: String,
    /// 导出断言（S5 生成；Typst 目标的过滤产物）。缺省表示尚未生成。
    #[serde(default)]
    expect_filtered: Option<String>,
}

fn corpus_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/syntax-constructs.json")
}

fn load() -> Corpus {
    let raw =
        std::fs::read_to_string(corpus_path()).expect("读 tests/corpus/syntax-constructs.json");
    serde_json::from_str(&raw).expect("语法语料 JSON 解析失败")
}

#[test]
fn syntax_corpus_covers_every_registered_construct() {
    let corpus = load();
    assert_eq!(corpus.version, 3);
    assert_eq!(corpus.syntax_version, 3);
    // 「每个构造至少一条」（spec §2.7.2）而不是「恰好一条」：回归 case 复用既有构造 id，
    // 锁死总数会让「补一条语料」变成必须改断言的事。
    assert!(
        corpus.cases.len() >= registry::ALL.len(),
        "语料条数不得少于注册表构造数（{}）：实测 {}",
        registry::ALL.len(),
        corpus.cases.len()
    );

    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for case in &corpus.cases {
        assert!(
            names.insert(case.name.clone()),
            "语料 case 名重复：{}",
            case.name
        );
        ids.insert(case.construct.clone());
    }
    let registered: BTreeSet<String> = registry::ALL.iter().map(|d| d.key.to_string()).collect();
    assert_eq!(ids, registered, "语料 construct 集合必须等于注册表 id 集合");

    // 注册表声明的 corpus slug 必须真实存在，且挂在同一构造上。
    for def in &registry::ALL {
        for slug in def.corpus {
            let case = corpus
                .cases
                .iter()
                .find(|c| c.name == *slug)
                .unwrap_or_else(|| panic!("注册表 {} 声明的语料 {slug} 不存在", def.key));
            assert_eq!(
                case.construct, def.key,
                "语料 {slug} 的 construct 与注册表 {} 不符",
                def.key
            );
        }
    }
}

#[test]
fn every_construct_case_actually_emits_the_construct() {
    let corpus = load();
    for case in &corpus.cases {
        let doc = parse_doc(&case.source);
        let id: ConstructId =
            serde_json::from_value(serde_json::Value::String(case.construct.clone()))
                .unwrap_or_else(|_| panic!("未知 construct id：{}", case.construct));
        let spans: Vec<_> = doc
            .syntax
            .as_ref()
            .unwrap()
            .constructs
            .iter()
            .filter(|c| c.id == id)
            .collect();
        assert!(
            !spans.is_empty(),
            "语料 {} 未产出构造 {}，源码：{:?}",
            case.name,
            case.construct,
            case.source
        );
        for span in spans {
            assert!(span.start_byte <= span.end_byte);
            assert!(
                span.end_byte <= case.source.len(),
                "{} span 越界",
                case.name
            );
            let utf16 = case.source[..span.start_byte].encode_utf16().count();
            assert_eq!(span.start_utf16, utf16, "{} start_utf16 不符", case.name);
        }
    }
}

#[test]
fn filtered_expectations_are_consistent_when_present() {
    // S5 生成 `expect_filtered` 后由导出测试对拍；此处只做字段形状自检。
    for case in load().cases {
        if let Some(filtered) = &case.expect_filtered {
            assert!(
                !filtered.is_empty(),
                "语料 {} 的 expect_filtered 不得为空串",
                case.name
            );
        }
    }
}

#[test]
fn syntax_corpus_is_deterministic() {
    let corpus = load();
    for case in &corpus.cases {
        let a = parse_doc(&case.source).syntax.unwrap();
        let b = parse_doc(&case.source).syntax.unwrap();
        assert_eq!(a, b, "语料 {} 的 IR 不确定", case.name);
    }
}

/// B1 双侧语料：Rust 侧为同一批 `syntax-constructs` case 落一份完整 IR 快照。
/// TS 侧 `irCorpus.test.ts` 读取同一份快照与源码，断言编辑器 IR 构建器产物；
/// 本测试保证快照不会与 Rust 单侧漂移（`IRIS_UPDATE_SYNTAX_IR=1` 重生成）。
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct IrFixture {
    version: u32,
    syntax_version: u32,
    cases: Vec<IrCase>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct IrCase {
    name: String,
    syntax: SyntaxModel,
}

#[test]
fn syntax_ir_fixture_matches_rust() {
    let corpus = load();
    let path = corpus_path().with_file_name("syntax-constructs.ir.json");
    let fixture = IrFixture {
        version: 1,
        syntax_version: 3,
        cases: corpus
            .cases
            .iter()
            .map(|case| IrCase {
                name: case.name.clone(),
                syntax: parse_doc(&case.source).syntax.unwrap(),
            })
            .collect(),
    };

    if std::env::var("IRIS_UPDATE_SYNTAX_IR").is_ok() {
        let json = serde_json::to_string_pretty(&fixture).unwrap();
        std::fs::write(&path, format!("{json}\n")).unwrap();
        return;
    }

    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("缺少 {}（IRIS_UPDATE_SYNTAX_IR=1 生成）", path.display()));
    let expected: IrFixture =
        serde_json::from_str(&raw).expect("syntax-constructs.ir.json 解析失败");
    assert_eq!(
        fixture, expected,
        "syntax-constructs.ir.json 与 Rust IR 不一致（IRIS_UPDATE_SYNTAX_IR=1 重生成）"
    );
}
