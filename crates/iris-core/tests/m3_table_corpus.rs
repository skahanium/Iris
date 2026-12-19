//! M3 S5 表格网格语义语料（AGENTS 铁律 6）。
//!
//! `tests/corpus/m3-table-roundtrip.json`：HTML table 子集 → 网格形态（压缩行）
//! 与升格/降格产物的共享期望。内核侧以 `html_table_grid` 对拍（导出边界与
//! 组件同语义）；升格/降格变换本身是组件（TS）职责，内核只共检其产物。

use std::fs;
use std::path::{Path, PathBuf};

use iris_core::export::filter::html_table_grid;

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn m3_table_corpus_dual_side() {
    let raw = read_json(&repo_file("tests/corpus/m3-table-roundtrip.json"));
    assert_eq!(raw["version"], 1, "语料版本");
    let cases = raw["cases"].as_array().unwrap();
    let expected = raw["case_count"].as_u64().expect("语料必须声明 case_count");
    assert_eq!(cases.len() as u64, expected, "表格语料例数（缩水必须被拦）");

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let kind = case["kind"].as_str().unwrap();
        match kind {
            "grid" => {
                let html = case["html"].as_str().unwrap();
                let got = html_table_grid(html).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(got, case["expect_grid"], "{name}: 网格形态");
            }
            "upgrade" => {
                // 合并保持经导出边界：组件产出的 HTML 由内核解析出同一网格
                let html = case["expect_html"].as_str().unwrap();
                let got = html_table_grid(html).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(got, case["expect_grid"], "{name}: 升格产物网格");
            }
            "downgrade" => {
                // 降格源（HTML）内核可解析（组件变换本身 TS 侧对拍）
                let html = case["source"].as_str().unwrap();
                html_table_grid(html).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(case["expect_gfm"].as_str().unwrap().contains('|'), "{name}");
            }
            "error" => {
                let html = case["html"].as_str().unwrap();
                let err = html_table_grid(html).unwrap_err();
                let msg = err.to_string();
                let want = case["expect_error"].as_str().unwrap();
                assert!(msg.contains(want), "{name}: 错误口径 {msg:?} 应含 {want:?}");
            }
            other => panic!("{name}: 未知语料类型 {other}"),
        }
    }
}
