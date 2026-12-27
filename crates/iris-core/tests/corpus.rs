//! 一致性语料（AGENTS 规则 6）：`tests/corpus/` 与期望 JSON 的黄金对比。
//!
//! M1 起编辑器侧共用同一语料。更新期望：`IRIS_UPDATE_CORPUS=1 cargo test -p iris-core --test corpus`。

use std::fs;
use std::path::PathBuf;

use iris_core::parser::{Block, BlockIdSpan, BlockKind, parse_doc};
use iris_core::syntax::build::parse_document;
use serde::{Deserialize, Serialize};

/// v3 语料：块模型（原样）+ 语法模型（IR：构造 span、掩码）。
/// 字段顺序保持 `blocks` 在前，重生成时新字段追加在文件尾（diff 只增不改）。
#[derive(Serialize, Deserialize)]
struct Expected {
    blocks: Vec<ExpectedBlock>,
    /// 语料 schema 版本（v0.12.0 起 = 3）。
    syntax_version: u32,
    /// 语法模型的构造 span。**只写 UTF-16 坐标**：字节区间不入双侧语料（spec §2.7.2），
    /// 其内部一致性由 `tests/syntax_shadow.rs` 读 md 现算覆盖。
    constructs: Vec<ExpectedConstruct>,
    /// 语法模型的掩码（同上，只写 UTF-16 坐标）。
    masks: Vec<ExpectedMask>,
    /// 语法模型的诊断（同上，只写 UTF-16 坐标；v0.15.0 阶段 4 纳入双侧对拍）。
    diagnostics: Vec<ExpectedDiagnostic>,
}

/// 语料里的构造（跨侧断言口径：id + UTF-16 半开区间 + 归属 + 载荷）。
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct ExpectedConstruct {
    id: iris_core::syntax::registry::ConstructId,
    start_utf16: usize,
    end_utf16: usize,
    owner: Option<u32>,
    payload: iris_core::syntax::model::ConstructPayload,
}

/// 语料里的掩码（kind + UTF-16 半开区间）。
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct ExpectedMask {
    kind: iris_core::syntax::model::MaskKind,
    start_utf16: usize,
    end_utf16: usize,
}

/// 语料里的诊断（severity + code + message + UTF-16 半开区间）。
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct ExpectedDiagnostic {
    severity: iris_core::syntax::model::Severity,
    code: String,
    message: String,
    start_utf16: usize,
    end_utf16: usize,
}

#[derive(Serialize, Deserialize)]
struct ExpectedBlock {
    heading_index: u32,
    ordinal: u32,
    kind: String,
    level: Option<u8>,
    start_byte: usize,
    end_byte: usize,
    start_utf16: usize,
    end_utf16: usize,
    text: String,
    #[serde(default)]
    block_id: Option<BlockIdSpan>,
}

fn kind_str(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading => "heading",
        BlockKind::Paragraph => "paragraph",
        BlockKind::QuoteParagraph => "quote_paragraph",
        BlockKind::ListItem => "list_item",
        BlockKind::Code => "code",
        BlockKind::Math => "math",
        BlockKind::Table => "table",
        BlockKind::Html => "html",
        BlockKind::Footnote => "footnote",
    }
}

fn to_expected(doc: &iris_core::parser::ParsedDoc) -> Expected {
    let blocks: &[Block] = &doc.blocks;
    Expected {
        blocks: blocks
            .iter()
            .map(|b| ExpectedBlock {
                heading_index: b.heading_index,
                ordinal: b.ordinal,
                kind: kind_str(b.kind).to_string(),
                level: b.level,
                start_byte: b.start_byte,
                end_byte: b.end_byte,
                start_utf16: b.start_utf16,
                end_utf16: b.end_utf16,
                text: b.text.clone(),
                block_id: b.block_id.clone(),
            })
            .collect(),
        syntax_version: CORPUS_SCHEMA_VERSION,
        constructs: doc
            .syntax
            .as_ref()
            .unwrap()
            .constructs
            .iter()
            .map(|c| ExpectedConstruct {
                id: c.id,
                start_utf16: c.start_utf16,
                end_utf16: c.end_utf16,
                owner: c.owner,
                payload: c.payload.clone(),
            })
            .collect(),
        masks: doc
            .syntax
            .as_ref()
            .unwrap()
            .masks
            .iter()
            .map(|m| ExpectedMask {
                kind: m.kind,
                start_utf16: m.start_utf16,
                end_utf16: m.end_utf16,
            })
            .collect(),
        diagnostics: doc
            .syntax
            .as_ref()
            .unwrap()
            .diagnostics
            .iter()
            .map(|d| ExpectedDiagnostic {
                severity: d.severity,
                code: d.code.clone(),
                message: d.message.clone(),
                start_utf16: d.start_utf16,
                end_utf16: d.end_utf16,
            })
            .collect(),
    }
}

/// case 族语料的 `syntax_version` 也要有人看守（v0.12.0 S4 曾只由 TS 门禁覆盖，
/// 回退任一文件不会有任何 Rust 测试失败）。
#[test]
fn case_family_corpora_declare_syntax_version() {
    let dir = corpus_dir();
    let mut checked = 0usize;
    for entry in fs::read_dir(&dir).expect("tests/corpus 不存在") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if name.ends_with(".expected.json") {
            continue;
        }
        let raw = fs::read_to_string(&path).unwrap();
        let value: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{name} JSON 解析失败：{e}"));
        assert_eq!(
            value.get("syntax_version").and_then(|v| v.as_u64()),
            Some(CORPUS_SCHEMA_VERSION as u64),
            "{name} 必须声明 syntax_version: {CORPUS_SCHEMA_VERSION}"
        );
        checked += 1;
    }
    assert!(checked >= 10, "case 族语料至少 10 份，实测 {checked}");
}

/// 语料 schema 版本（v0.12.0 起：块模型 + IR）。
const CORPUS_SCHEMA_VERSION: u32 = 3;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
}

#[derive(Deserialize)]
struct TransactionCorpus {
    version: u32,
    cases: Vec<TransactionCase>,
}

#[derive(Deserialize)]
struct TransactionCase {
    name: String,
    before: String,
    after: String,
    expected: String,
    expected_ids: Vec<String>,
    /// trailer 段落必须被两侧同时移出块表（v0.11.4 起语料显式声明；缺省 false）。
    #[serde(default)]
    trailer_paragraph_removed: bool,
    /// 块边界对拍（v0.12.15 / C31）：期望输出里的块种类与 0-based 行区间（含首尾）。
    /// 两侧读同一字段——内核 `parse_doc(expected).blocks` 与编辑器 `scanBlocks(expected).blocks`
    /// 必须逐块一致（列表项按内核 `visit_item` 分段口径）。
    #[serde(default)]
    expected_blocks: Vec<BlockSpan>,
}

#[derive(Debug, Deserialize)]
struct BlockSpan {
    kind: String,
    start_line: usize,
    end_line: usize,
}

fn kind_name(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading => "heading",
        BlockKind::Paragraph => "paragraph",
        BlockKind::QuoteParagraph => "quote_paragraph",
        BlockKind::ListItem => "list_item",
        BlockKind::Code => "code",
        BlockKind::Math => "math",
        BlockKind::Table => "table",
        BlockKind::Html => "html",
        BlockKind::Footnote => "footnote",
    }
}

/// R1 无头事务语料（AGENTS 规则 6）：编辑器仲裁的期望输出必须能被 Rust
/// parser 以同一组 effective ID 解析。这样两侧共享同一份语料，语义漂移会在这里暴露。
#[test]
fn block_id_transaction_corpus_is_parser_consistent() {
    let path = corpus_dir().join("block-id-transactions.json");
    let raw = fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!("缺少事务语料：{path:?}");
    });
    let corpus: TransactionCorpus = serde_json::from_str(&raw).unwrap();
    assert_eq!(corpus.version, 2);
    assert!(corpus.cases.len() >= 20, "事务语料至少 20 个用例");

    for case in &corpus.cases {
        assert!(!case.name.is_empty());
        assert_ne!(
            case.before, case.after,
            "{}：事务必须真的改变文本",
            case.name
        );
        let parsed = parse_doc(&case.expected);
        let ids: Vec<String> = parsed
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|s| s.id.clone()))
            .collect();
        assert_eq!(
            ids, case.expected_ids,
            "{}：parser 看到的 ID 不符",
            case.name
        );

        let mut seen = std::collections::HashSet::new();
        for id in &ids {
            assert!(
                iris_core::parser::is_valid_block_id(id),
                "{}：非法 ID {id}",
                case.name
            );
            assert!(seen.insert(id.clone()), "{}：ID {id} 重复", case.name);
        }
        if !case.expected.is_empty() {
            assert!(!parsed.blocks.is_empty(), "{}：期望输出无块", case.name);
        }
        // 块边界对拍（v0.12.15 / C31）：种类 + 0-based 行区间（闭区间，按字节→行换算）。
        if !case.expected_blocks.is_empty() {
            let src = &case.expected;
            let starts: Vec<usize> = std::iter::once(0)
                .chain(src.match_indices('\n').map(|(i, _)| i + 1))
                .collect();
            let line_of = |b: usize| starts.iter().rposition(|&s| s <= b).unwrap();
            let got: Vec<(String, usize, usize)> = parsed
                .blocks
                .iter()
                .map(|b| {
                    (
                        kind_name(b.kind).to_string(),
                        line_of(b.start_byte),
                        line_of(b.end_byte.saturating_sub(1).max(b.start_byte)),
                    )
                })
                .collect();
            let want: Vec<(String, usize, usize)> = case
                .expected_blocks
                .iter()
                .map(|e| (e.kind.clone(), e.start_line, e.end_line))
                .collect();
            assert_eq!(got, want, "{}：块边界与语料不符", case.name);
        }

        // 块归属对拍（v0.11.4，AGENTS 铁律 6）：内核把非文本块之后独立成行的 `^id`
        // 视为前一块的 trailer，并把该 Paragraph 移出 blocks。编辑器侧
        // `blockIds.test.ts` 对**同一字段**断言「不计入文本块」——两侧读同一份语料，
        // 归属漂移会在这里暴露。
        //
        // v0.11.4 之前编辑器用扁平变量 `prevSiblingName` 跟踪「前一兄弟」，实际是
        // 「DFS 先序上一个进入的节点」，5 类 trailer 只有 HTML 会触发，而
        // `docs/architecture.md` 已把该缺口记为「已完成」。
        if case.trailer_paragraph_removed {
            for b in &parsed.blocks {
                let t = b.text.trim();
                assert!(
                    !(b.kind == BlockKind::Paragraph
                        && t.starts_with('^')
                        && iris_core::parser::is_valid_block_id(&t[1..])),
                    "{}：trailer 段落不得留在 blocks 里（内核应把它移除）",
                    case.name
                );
            }
        }
    }
}

/// 边界语料自检（v0.4.1）：BOM / CRLF / 空文档 / emoji+ZWJ / NFD 正文 / 坏 frontmatter
/// 必须各至少一例。
///
/// 这些是编辑器↔内核坐标对齐（body_offset / start_byte / start_utf16）与行尾处理的关键
/// 边界；此前语料只有 4 个 .md（共 567 字节）且零覆盖——BOM 残留会让全部偏移错 1，
/// CRLF 与代理对会让 UTF-16 坐标与字节坐标分叉。
#[test]
fn corpus_covers_boundary_cases() {
    let dir = corpus_dir();
    for name in [
        "bom.md",
        "crlf.md",
        "empty.md",
        "emoji-zwj.md",
        "nfd-body.md",
        "malformed-frontmatter.md",
        // v0.15.0 阶段 4：高风险中文与边界共享语料（30+ 条）的代表项。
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
    ] {
        let path = dir.join(name);
        assert!(path.exists(), "缺少边界语料 {name}");
        assert!(
            path.with_extension("expected.json").exists(),
            "缺少 {name} 的期望文件（IRIS_UPDATE_CORPUS=1 生成）"
        );
    }
}

#[test]
fn corpus_matches_expected_json() {
    let dir = corpus_dir();
    let update = std::env::var("IRIS_UPDATE_CORPUS").is_ok();
    let mut cases = 0;

    for entry in fs::read_dir(&dir).expect("tests/corpus 不存在") {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        cases += 1;
        let source = fs::read_to_string(&path).unwrap();
        let parsed = parse_document(&source, true);
        let actual = to_expected(&parsed);
        let expected_path = path.with_extension("expected.json");

        if update {
            let json = serde_json::to_string_pretty(&actual).unwrap();
            fs::write(&expected_path, json).unwrap();
            continue;
        }

        let expected_json = fs::read_to_string(&expected_path).unwrap_or_else(|_| {
            panic!("缺少期望文件：{expected_path:?}（IRIS_UPDATE_CORPUS=1 生成）")
        });
        let expected: Expected = serde_json::from_str(&expected_json).unwrap();

        assert_eq!(
            expected.syntax_version,
            CORPUS_SCHEMA_VERSION,
            "{} 语料 schema 版本应为 {CORPUS_SCHEMA_VERSION}（IRIS_UPDATE_CORPUS=1 重生成）",
            path.display()
        );
        assert_eq!(
            actual.constructs,
            expected.constructs,
            "{} 语法模型构造 span 不符",
            path.display()
        );
        assert_eq!(
            actual.masks,
            expected.masks,
            "{} 语法模型掩码不符",
            path.display()
        );
        assert_eq!(
            actual.diagnostics,
            expected.diagnostics,
            "{} 语法模型诊断不符",
            path.display()
        );

        assert_eq!(
            actual.blocks.len(),
            expected.blocks.len(),
            "{} 块数量不符",
            path.display()
        );
        for (i, (a, e)) in actual.blocks.iter().zip(expected.blocks.iter()).enumerate() {
            assert_eq!(a.kind, e.kind, "{} 第 {i} 块 kind", path.display());
            assert_eq!(
                a.heading_index,
                e.heading_index,
                "{} 第 {i} 块 heading_index",
                path.display()
            );
            assert_eq!(a.ordinal, e.ordinal, "{} 第 {i} 块 ordinal", path.display());
            assert_eq!(a.level, e.level, "{} 第 {i} 块 level", path.display());
            assert_eq!(
                a.start_byte,
                e.start_byte,
                "{} 第 {i} 块 start_byte",
                path.display()
            );
            assert_eq!(
                a.end_byte,
                e.end_byte,
                "{} 第 {i} 块 end_byte",
                path.display()
            );
            assert_eq!(
                a.start_utf16,
                e.start_utf16,
                "{} 第 {i} 块 start_utf16",
                path.display()
            );
            assert_eq!(
                a.end_utf16,
                e.end_utf16,
                "{} 第 {i} 块 end_utf16",
                path.display()
            );
            assert_eq!(a.text, e.text, "{} 第 {i} 块 text", path.display());
            match (&a.block_id, &e.block_id) {
                (None, None) => {}
                (Some(actual_id), Some(expected_id)) => {
                    // `is_trailer` 是跨侧 IR 的 placement 来源，不进块快照 JSON；
                    // 这里逐字段对拍 block_id 的序列化契约。
                    assert_eq!(
                        actual_id.id,
                        expected_id.id,
                        "{} 第 {i} 块 block_id.id",
                        path.display()
                    );
                    assert_eq!(actual_id.start_byte, expected_id.start_byte);
                    assert_eq!(actual_id.end_byte, expected_id.end_byte);
                    assert_eq!(actual_id.start_utf16, expected_id.start_utf16);
                    assert_eq!(actual_id.end_utf16, expected_id.end_utf16);
                }
                _ => panic!(
                    "{} 第 {i} 块 block_id 存在性不一致：{:?} vs {:?}",
                    path.display(),
                    a.block_id,
                    e.block_id
                ),
            }
        }
    }
    assert!(
        cases >= 44,
        "语料至少 44 个 .md 用例（含 v0.4.1 边界与 v0.15.0 中文风险用例），实际 {cases}"
    );
}
