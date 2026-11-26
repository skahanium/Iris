//! 路径工具（spec §2.9 跨平台路径与文件名规范）。
//!
//! IO 使用原始字符串（可能是 NFD）；显示与冲突检测使用 NFC。
//! `validate_rel_path` 为严格校验（创建/写入用）；`resolve_rel` 只做安全校验（读取既有文件用）。

use std::path::PathBuf;

use unicode_normalization::UnicodeNormalization;

use crate::error::CoreError;

/// NFC 归一化（显示与冲突检测用）。
pub fn normalize_nfc(s: &str) -> String {
    s.nfc().collect()
}

/// 只收小写扩展名 `.md`（`.markdown` 与 `.MD` 留到后续）。
pub fn is_md(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.ends_with(".md")
}

/// Windows 保留名（不含扩展名部分），即使在 macOS 上创建也拒绝。
fn is_windows_reserved(component: &str) -> bool {
    let base = component.split('.').next().unwrap_or(component);
    let upper = base.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// 安全子集：拒绝绝对路径、`..` 逃逸、反斜杠与控制字符。
fn check_path_safety(rel: &str) -> Result<(), CoreError> {
    if rel.is_empty() {
        return Err(CoreError::InvalidPath);
    }
    if rel.starts_with('/') || rel.starts_with('\\') {
        return Err(CoreError::InvalidPath);
    }
    if rel.len() >= 2 && rel.as_bytes()[1] == b':' {
        // 盘符形式（C:...）
        return Err(CoreError::InvalidPath);
    }
    if rel.contains('\\') || rel.contains('\0') {
        return Err(CoreError::InvalidPath);
    }
    for comp in rel.split('/') {
        if comp.is_empty() || comp == "." || comp == ".." {
            return Err(CoreError::InvalidPath);
        }
    }
    Ok(())
}

/// 严格校验 vault 相对路径（创建、重命名、导入扫描用）。
pub fn validate_rel_path(rel: &str) -> Result<(), CoreError> {
    check_path_safety(rel)?;
    for comp in rel.split('/') {
        if comp
            .chars()
            .any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control())
        {
            return Err(CoreError::InvalidPath);
        }
        if is_windows_reserved(comp) {
            return Err(CoreError::InvalidPath);
        }
    }
    Ok(())
}

/// 读取既有文件：安全校验 + 拼接，不因命名瑕疵拒绝（瑕疵由扫描警告报告）。
pub fn resolve_rel(root: &str, rel: &str) -> Result<PathBuf, CoreError> {
    check_path_safety(rel)?;
    let mut p = PathBuf::from(root);
    for comp in rel.split('/') {
        p.push(comp);
    }
    Ok(p)
}

fn canonical_root(root: &str) -> Result<PathBuf, CoreError> {
    std::path::Path::new(root)
        .canonicalize()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => CoreError::VaultNotFound,
            std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
            _ => CoreError::Io(e),
        })
}

fn map_lookup_error(e: std::io::Error) -> CoreError {
    match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::NotFound,
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    }
}

/// 写入用的目录解析：目录必须真实存在，且 canonicalize 后仍在 vault 内。
pub fn resolve_dir_in_root(root: &str, rel: &str) -> Result<PathBuf, CoreError> {
    let dir = resolve_rel(root, rel)?;
    let root_canon = canonical_root(root)?;
    let dir_canon = dir.canonicalize().map_err(map_lookup_error)?;
    if !dir_canon.starts_with(&root_canon) {
        return Err(CoreError::InvalidPath);
    }
    Ok(dir_canon)
}

/// 写入目标解析：父目录 canonicalize 后必须位于 vault 内；目标本身不得是符号链接。
/// 与 `read_doc` 的 canonicalize + starts_with 防线对齐，避免写路径绕过路径边界。
pub fn resolve_write_target(root: &str, rel: &str) -> Result<PathBuf, CoreError> {
    let target = resolve_rel(root, rel)?;
    let root_canon = canonical_root(root)?;
    let parent = target.parent().ok_or(CoreError::InvalidPath)?;
    let parent_canon = parent.canonicalize().map_err(map_lookup_error)?;
    if !parent_canon.starts_with(&root_canon) {
        return Err(CoreError::InvalidPath);
    }
    match std::fs::symlink_metadata(&target) {
        Ok(meta) if meta.file_type().is_symlink() => return Err(CoreError::InvalidPath),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::{is_md, normalize_nfc, resolve_rel, validate_rel_path};
    use crate::error::CoreError;

    #[test]
    fn normalize_nfc_composes() {
        // "é" = e + 组合重音 → 应归一为单码位
        let decomposed = "e\u{0301}";
        assert_eq!(normalize_nfc(decomposed), "\u{e9}");
    }

    #[test]
    fn is_md_only_lowercase_md() {
        assert!(is_md("a.md"));
        assert!(is_md("dir/x.md"));
        assert!(!is_md("a.MD"));
        assert!(!is_md("a.markdown"));
        assert!(!is_md("a.md.bak"));
    }

    #[test]
    fn validate_rejects_escape_and_absolute() {
        for bad in [
            "",
            "/abs.md",
            "\\abs.md",
            "C:/x.md",
            "..",
            "../x.md",
            "a/../../b.md",
            "a/./b.md",
            "a\\b.md",
            "a/b\0c.md",
        ] {
            assert!(
                matches!(validate_rel_path(bad), Err(CoreError::InvalidPath)),
                "应拒绝：{bad:?}"
            );
        }
    }

    #[test]
    fn validate_rejects_illegal_and_reserved_names() {
        for bad in [
            "a<b>.md", "x|y.md", "CON.md", "con", "nul.md", "com1.md", "LPT9.md",
        ] {
            assert!(
                matches!(validate_rel_path(bad), Err(CoreError::InvalidPath)),
                "应拒绝：{bad:?}"
            );
        }
        for ok in [
            "a.md",
            "dir/sub/x.md",
            "console.md",
            "com10.md",
            "a-b_c.md",
            "论文.md",
        ] {
            assert!(validate_rel_path(ok).is_ok(), "应接受：{ok:?}");
        }
    }

    #[test]
    fn resolve_rel_allows_reading_awkward_but_safe_names() {
        // 创建被拒的命名瑕疵（如 a<b>.md）已存在于磁盘时，读取不应被安全校验拒绝
        assert!(resolve_rel("/vault", "a<b>.md").is_ok());
        assert!(matches!(
            resolve_rel("/vault", "../x.md"),
            Err(CoreError::InvalidPath)
        ));
        assert!(matches!(
            resolve_rel("/vault", "/x.md"),
            Err(CoreError::InvalidPath)
        ));
    }
}
