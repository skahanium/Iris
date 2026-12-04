//! M3 S2 导出管线（spec §2.8，ADR-0016 / 铁律 8）。
//!
//! - docx = 过滤后 Markdown → Pandoc → docx；
//! - PDF  = 过滤后 Markdown → Pandoc → Typst 源 → typst crate 进程内编译；
//! - typst = 过滤后 Markdown → Pandoc → Typst 源（调试与黄金样例）。
//!
//! 版本锁定：Pandoc 3.14 / typst 0.15.x（`scripts/export-pins.json` 同源）；
//! 缺失或版本不符 → `EXPORT_DEPENDENCY`，携带可执行修复指引（spec §2.8）。
//! 导出输入永远是磁盘文本；vault 零写入（mermaid SVG 落导出临时目录）。

pub mod filter;
pub mod pdf;

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::CoreError;

pub use filter::{ExportAsset, ExportTarget, filter_document, mermaid_sources};

/// Pandoc 版本 pin（spec §2.8；与 scripts/export-pins.json 同源）。
pub const PANDOC_VERSION_PIN: &str = "3.14";

fn repair_hint(detail: &str) -> String {
    format!(
        "{detail}。需要 Pandoc {PANDOC_VERSION_PIN}：请重新安装 Iris 恢复随包组件，或在开发环境运行 `bash scripts/fetch-export-deps.sh`。"
    )
}

/// 解析 Pandoc 可执行文件：`IRIS_PANDOC` → 随包位置（exe 旁 / macOS Resources）→ PATH。
pub fn resolve_pandoc() -> Result<PathBuf, CoreError> {
    if let Ok(p) = std::env::var("IRIS_PANDOC") {
        return Ok(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for cand in [
            dir.join("pandoc"),
            dir.join("pandoc/bin/pandoc"),
            dir.join("../Resources/pandoc/bin/pandoc"),
            dir.join("../Resources/pandoc/pandoc-3.14-arm64/bin/pandoc"),
        ] {
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    // 开发/测试：manifest 相对 deps（打包后该路径不存在，is_file 过滤无害）
    let dev = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../deps/pandoc/pandoc-3.14-arm64/bin/pandoc");
    if dev.is_file() {
        return Ok(dev);
    }
    Ok(PathBuf::from("pandoc"))
}

/// 校验随包 Pandoc 版本（`pandoc --version` 首行必须是 `pandoc 3.14`）。
pub fn check_pandoc(pandoc: &Path) -> Result<(), CoreError> {
    let out = Command::new(pandoc)
        .arg("--version")
        .output()
        .map_err(|e| {
            CoreError::ExportDependency(repair_hint(&format!("Pandoc 不可用（{}）", e)))
        })?;
    let first = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    if !first.starts_with(&format!("pandoc {PANDOC_VERSION_PIN}")) {
        return Err(CoreError::ExportDependency(repair_hint(&format!(
            "Pandoc 版本不符（期望 {PANDOC_VERSION_PIN}，实际「{first}」）"
        ))));
    }
    Ok(())
}

fn run_pandoc(pandoc: &Path, args: &[String], input: &str) -> Result<Vec<u8>, CoreError> {
    use std::io::Write;
    let mut child = Command::new(pandoc)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            CoreError::ExportDependency(repair_hint(&format!("Pandoc 启动失败（{e}）")))
        })?;
    {
        let mut stdin = child.stdin.take().expect("stdin");
        stdin.write_all(input.as_bytes()).map_err(CoreError::Io)?;
    }
    let out = child.wait_with_output().map_err(CoreError::Io)?;
    if !out.status.success() {
        return Err(CoreError::ExportFailed(format!(
            "Pandoc 转换失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(out.stdout)
}

/// 过滤 + Pandoc 生成 Typst 源（`export.typst` 与 PDF 管线共用）。
pub fn export_typst_source(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    assets: &[ExportAsset],
    resource_dir: &Path,
) -> Result<String, CoreError> {
    let filtered = filter_document(
        root,
        doc_path,
        text,
        ExportTarget::Typst,
        assets,
        resource_dir,
    )?;
    let out = run_pandoc(pandoc, &typst_args(root, resource_dir), &filtered)?;
    String::from_utf8(out).map_err(|_| CoreError::ExportFailed("Typst 源非 UTF-8".into()))
}

fn resource_path_arg(root: &Path, resource_dir: &Path) -> String {
    format!(
        "{}{}{}",
        root.display(),
        if cfg!(windows) { ";" } else { ":" },
        resource_dir.display()
    )
}

fn typst_args(root: &Path, resource_dir: &Path) -> Vec<String> {
    vec![
        "-f".into(),
        "markdown".into(),
        "-t".into(),
        "typst".into(),
        "--resource-path".into(),
        resource_path_arg(root, resource_dir),
    ]
}

/// `export.docx`：过滤后 Markdown → Pandoc → docx（写 `dest`）。
pub fn export_docx_to(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    dest: &Path,
    assets: &[ExportAsset],
    resource_dir: &Path,
) -> Result<(), CoreError> {
    let filtered = filter_document(
        root,
        doc_path,
        text,
        ExportTarget::Docx,
        assets,
        resource_dir,
    )?;
    let out = run_pandoc(
        pandoc,
        &[
            "-f".into(),
            "markdown".into(),
            "-t".into(),
            "docx".into(),
            "--resource-path".into(),
            resource_path_arg(root, resource_dir),
            "-o".into(),
            dest.display().to_string(),
            "-".into(),
        ],
        &filtered,
    )?;
    let _ = out;
    if !dest.is_file() {
        return Err(CoreError::ExportFailed("docx 未落盘".into()));
    }
    Ok(())
}

/// `export.typst`：产 Typst 源写 `dest`。
pub fn export_typst_to(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    dest: &Path,
    assets: &[ExportAsset],
    resource_dir: &Path,
) -> Result<(), CoreError> {
    let source = export_typst_source(pandoc, root, doc_path, text, assets, resource_dir)?;
    std::fs::write(dest, source).map_err(CoreError::Io)?;
    Ok(())
}

/// 解析随包字体目录：`IRIS_FONTS` → exe 旁 / macOS Resources → 开发环境 `deps/fonts`。
pub fn resolve_font_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(p) = std::env::var("IRIS_FONTS") {
        out.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for cand in [
            dir.join("fonts"),
            dir.join("../Resources/fonts"),
            dir.join("../Resources/deps/fonts"),
            dir.join("../../deps/fonts"),
        ] {
            if cand.is_dir() {
                out.push(cand);
            }
        }
    }
    // 开发/测试：manifest 相对 deps/fonts（打包后该路径不存在，is_dir 过滤无害）
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deps/fonts");
    if dev.is_dir() {
        out.push(dev);
    }
    out
}

/// `export.pdf`：Typst 源 + 模板 → 进程内编译 PDF（写 `dest`）。
pub fn export_pdf_to(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    dest: &Path,
    assets: &[ExportAsset],
    resource_dir: &Path,
) -> Result<(), CoreError> {
    let source = export_typst_source(pandoc, root, doc_path, text, assets, resource_dir)?;
    // typst 资源表：过滤稿引用的图片（vault 相对 + mermaid bare 名）逐个装载
    let mut resources: std::collections::BTreeMap<String, Vec<u8>> =
        std::collections::BTreeMap::new();
    let filtered_probe = filter_document(
        root,
        doc_path,
        text,
        ExportTarget::Typst,
        assets,
        resource_dir,
    )?;
    let parsed = crate::parser::parse_doc(&filtered_probe);
    for asset in &parsed.assets {
        let p = asset.target.split('#').next().unwrap_or("").to_string();
        if p.is_empty() {
            continue;
        }
        if let Ok(bytes) = std::fs::read(root.join(&p)) {
            resources.insert(p, bytes);
        } else if let Ok(bytes) = std::fs::read(resource_dir.join(&p)) {
            resources.insert(p, bytes);
        }
    }
    let bytes = pdf::compile_pdf(&source, &resources, &resolve_font_dirs())
        .map_err(CoreError::ExportFailed)?;
    std::fs::write(dest, bytes).map_err(CoreError::Io)?;
    Ok(())
}
