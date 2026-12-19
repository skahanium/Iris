//! 共享工具：仓库根、文件读取、行号计算。

use std::path::{Path, PathBuf};

/// 仓库根：CARGO_MANIFEST_DIR = crates/xtask → 上两级。
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 显式 `--root` 覆盖（测试夹具用），否则仓库根。
pub fn root() -> PathBuf {
    if let Ok(r) = std::env::var("IRIS_XTASK_ROOT") {
        if !r.is_empty() {
            return PathBuf::from(r);
        }
    }
    repo_root()
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// 返回 (1-based 行号, 该行文本) 对每个匹配位置。同 Python 的 `line of match`。
pub fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())]
        .bytes()
        .filter(|b| *b == b'\n')
        .count()
        + 1
}

/// 把路径规范化为 POSIX 风格（相对仓库根）。
pub fn rel_posix(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// 递归收集文件，按字典序（与 Python sorted(glob) 近似）。
pub fn walk_ext(root: &Path, exts: &[&str], skip_dirs: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in walkdir::WalkDir::new(root).sort_by_file_name() {
        let Ok(e) = entry else { continue };
        if !e.file_type().is_file() {
            continue;
        }
        let path = e.path();
        let skip = path
            .strip_prefix(root)
            .ok()
            .map(|p| {
                p.components()
                    .any(|c| skip_dirs.contains(&c.as_os_str().to_str().unwrap_or("")))
            })
            .unwrap_or(false);
        if skip {
            continue;
        }
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        if exts.contains(&ext) {
            out.push(path.to_path_buf());
        }
    }
    out.sort();
    out
}
