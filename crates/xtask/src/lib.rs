//! Iris 仓库门禁与工具库。
//!
//! 取代 scripts/ 下的 shell/Python 门禁。每个检查是一个函数；对应测试在 `tests/`
//! 下用临时仓库夹具覆盖正/负向（等价于旧 shell 的 `--self-test`）。

pub mod boundaries;
pub mod design;
pub mod doccheck;
pub mod docreport;
pub mod export_deps;
pub mod gates;
pub mod gen_vault;
pub mod perf;
pub mod util;
pub mod version;

pub fn version_check(args: &[String]) -> i32 {
    version::run(args)
}

pub fn gates(args: &[String]) -> i32 {
    gates::run(args)
}

pub fn boundaries(args: &[String]) -> i32 {
    boundaries::run(args)
}

pub fn doc_check(args: &[String]) -> i32 {
    doccheck::run(args)
}

pub fn doc_report(args: &[String]) -> i32 {
    docreport::run(args)
}

pub fn design_check(args: &[String]) -> i32 {
    design::run(args)
}

pub fn export_deps(args: &[String]) -> i32 {
    export_deps::run(args)
}

pub fn perf(args: &[String]) -> i32 {
    perf::run_perf(args)
}

pub fn scale(args: &[String]) -> i32 {
    perf::run_scale(args)
}

pub fn gen_vault(args: &[String]) -> i32 {
    gen_vault::run(args)
}

pub fn verify_merge(args: &[String]) -> i32 {
    gates::verify_merge(args)
}

pub mod ts_scan;
