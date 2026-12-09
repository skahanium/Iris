//! 路径工具（spec §2.9 跨平台路径与文件名规范）。
//!
//! IO 使用原始字符串（可能是 NFD）；显示与冲突检测使用 NFC。
//! `validate_rel_path` 为严格校验（创建/写入用）；`resolve_rel` 只做安全校验（读取既有文件用）。

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use unicode_normalization::UnicodeNormalization;

use crate::error::CoreError;

/// NFC 归一化（显示与冲突检测用）。
pub fn normalize_nfc(s: &str) -> String {
    s.nfc().collect()
}

/// 文件 mtime（毫秒）；读/写/索引共用同一口径。
pub(crate) fn mtime_ms(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 应用缓存/临时路径不得是符号链接（防止临时文件写出 vault）。
pub(crate) fn reject_symlink(path: &Path) -> Result<(), CoreError> {
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(CoreError::InvalidPath);
    }
    Ok(())
}

/// 写路径的中间组件与目标都不得是符号链接。
pub(crate) fn reject_symlink_components(root: &str, rel: &str) -> Result<(), CoreError> {
    check_io_safety(rel)?;
    let mut current = PathBuf::from(root);
    for comp in rel.split('/') {
        current.push(comp);
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(CoreError::InvalidPath),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(map_lookup_error(e)),
        }
    }
    Ok(())
}

/// 按 NFC 键解析磁盘上已存在的文件。
///
/// 先按原始相对路径探测（macOS 常见）；失败时逐组件比较目录项的 NFC 形态，
/// 以支持 NFD 文件名。多匹配视为歧义，返回 `InvalidPath`，不静默选第一个。
pub(crate) fn resolve_existing_nfc(
    root: &str,
    rel_key: &str,
) -> Result<Option<PathBuf>, CoreError> {
    if let Some(path) = resolve_read_target(root, rel_key)? {
        return Ok(Some(path));
    }
    let root_canon = canonical_root(root)?;
    let mut current = PathBuf::from(root);
    for comp in rel_key.split('/') {
        let wanted = normalize_nfc(comp);
        let entries = match std::fs::read_dir(&current) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(map_lookup_error(e)),
        };
        let mut matches = Vec::new();
        for entry in entries {
            let entry = entry.map_err(map_lookup_error)?;
            let name = entry.file_name().to_string_lossy().to_string();
            if normalize_nfc(&name) == wanted {
                matches.push(entry.path());
            }
        }
        match matches.len() {
            0 => return Ok(None),
            1 => current = matches.remove(0),
            _ => return Err(CoreError::InvalidPath),
        }
        if std::fs::symlink_metadata(&current)
            .map_err(map_lookup_error)?
            .file_type()
            .is_symlink()
        {
            return Err(CoreError::InvalidPath);
        }
    }
    let meta = std::fs::symlink_metadata(&current).map_err(map_lookup_error)?;
    if !meta.is_file() {
        return Err(CoreError::InvalidPath);
    }
    let real = current.canonicalize().map_err(map_lookup_error)?;
    if !real.starts_with(&root_canon) {
        return Err(CoreError::InvalidPath);
    }
    Ok(Some(real))
}

/// 把 OS 路径（相对 vault）转成 `/` 分隔的 vault 相对路径。
/// Windows 的 `\` 归一为 `/`；Unix 上字面反斜杠保留在文件名内。
pub fn rel_path_string(path: &std::path::Path) -> Option<String> {
    let mut parts = Vec::new();
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(name) => parts.push(name.to_str()?.to_string()),
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

/// 只收小写扩展名 `.md`（`.markdown` 与 `.MD` 留到后续）。
pub fn is_md(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.ends_with(".md")
}

/// 扫描 / 监听 / 清单都要跳过的伴生文件（按**文件名**判定，不是相对路径）。
///
/// - `._*`：macOS AppleDouble 伴生文件（资源分叉），与同名文件成对出现，内容是二进制而
///   非 UTF-8。收进清单只会得到一个打不开的行 + 一条「解析错误」，故一律无视：既不读、
///   也不进索引、不进 `file_list`。
/// - `.DS_Store`：macOS 目录元数据（`docs/m0/s3-index.md` §4.4 早已声明忽略，此前未实现）。
///
/// **只跳 `._` 前缀，不是所有 `.` 开头的文件**：`.hidden.md` 这类隐藏笔记按既有口径收录
/// （`scan_collects_md_and_skips_others` / `dot_file_md_is_watched_like_scan` 锁定该行为）。
pub fn is_ignored_file_name(name: &str) -> bool {
    name.starts_with("._") || name == ".DS_Store"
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

/// 读取/索引既有路径的词法安全：只阻挡真正会逃逸或破坏 PathBuf 拼接的输入。
///
/// Unix 上反斜杠、冒号、控制字符都是合法文件名字符；Windows 上它们是分隔符/
/// 盘符/非法字符，必须拒绝。写入仍走更严格的 `validate_rel_path`。
fn check_io_safety(rel: &str) -> Result<(), CoreError> {
    if rel.is_empty() || rel.contains('\0') {
        return Err(CoreError::InvalidPath);
    }
    if rel.starts_with('/') || (cfg!(windows) && rel.starts_with('\\')) {
        return Err(CoreError::InvalidPath);
    }
    if cfg!(windows) && (rel.contains('\\') || rel.contains(':')) {
        return Err(CoreError::InvalidPath);
    }
    for comp in rel.split('/') {
        if comp.is_empty() || comp == "." || comp == ".." {
            return Err(CoreError::InvalidPath);
        }
    }
    Ok(())
}

/// 链接目标/来源的 vault 相对路径校验：安全 + 反斜杠（链接一律 `/`）。
pub fn validate_link_rel(rel: &str) -> Result<(), CoreError> {
    check_io_safety(rel)?;
    if rel.contains('\\') {
        return Err(CoreError::InvalidPath);
    }
    Ok(())
}

/// 严格校验 vault 相对路径（创建、重命名、导入扫描用）。
pub fn validate_rel_path(rel: &str) -> Result<(), CoreError> {
    check_io_safety(rel)?;
    for comp in rel.split('/') {
        if comp
            .chars()
            .any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\') || c.is_control())
        {
            return Err(CoreError::InvalidPath);
        }
        if is_windows_reserved(comp) {
            return Err(CoreError::InvalidPath);
        }
    }
    Ok(())
}

/// 读取既有文件：宽松词法校验 + 拼接，不因命名瑕疵拒绝（瑕疵由扫描警告报告）。
pub fn resolve_rel(root: &str, rel: &str) -> Result<PathBuf, CoreError> {
    check_io_safety(rel)?;
    let mut p = PathBuf::from(root);
    for comp in rel.split('/') {
        p.push(comp);
    }
    Ok(p)
}

/// 读取/索引既有文件的统一入口。
///
/// 返回 `Ok(None)` 表示文件不存在；`Err(InvalidPath)` 表示路径逃逸、
/// 中间/最终组件是符号链接或目标不是普通文件。URL 语义见 spec §2.9：
/// 不跟随符号链接，读取也不得越出 vault。
pub fn resolve_read_target(root: &str, rel: &str) -> Result<Option<PathBuf>, CoreError> {
    check_io_safety(rel)?;
    let root_canon = canonical_root(root)?;
    let mut current = PathBuf::from(root);
    for comp in rel.split('/') {
        current.push(comp);
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(CoreError::InvalidPath),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(map_lookup_error(e)),
        }
    }
    let meta = std::fs::symlink_metadata(&current).map_err(map_lookup_error)?;
    if !meta.is_file() {
        return Err(CoreError::InvalidPath);
    }
    let real = current.canonicalize().map_err(map_lookup_error)?;
    if !real.starts_with(&root_canon) {
        return Err(CoreError::InvalidPath);
    }
    Ok(Some(real))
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
    validate_rel_path(rel)?;
    reject_symlink_components(root, rel)?;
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
    validate_rel_path(rel)?;
    reject_symlink_components(root, rel)?;
    let target = resolve_rel(root, rel)?;
    let root_canon = canonical_root(root)?;
    let parent = target.parent().ok_or(CoreError::InvalidPath)?;
    let parent_canon = parent.canonicalize().map_err(map_lookup_error)?;
    if !parent_canon.starts_with(&root_canon) {
        return Err(CoreError::InvalidPath);
    }
    match std::fs::symlink_metadata(&target) {
        Ok(meta) if meta.file_type().is_symlink() => return Err(CoreError::InvalidPath),
        // 目标必须是普通文件：FIFO / socket / 设备文件会让 `write_doc` 读当前内容时
        // 永久阻塞，而它持有进程级 session 锁 → 整个应用所有命令死锁（v0.4.1）。
        // 与 `resolve_read_target` 的 `!meta.is_file()` 判定对齐。
        Ok(meta) if !meta.is_file() => return Err(CoreError::InvalidPath),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::{is_md, normalize_nfc, resolve_existing_nfc, resolve_rel, validate_rel_path};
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

    #[test]
    fn resolve_existing_nfc_finds_disk_form() {
        let root = std::env::temp_dir().join(format!(
            "iris-path-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let name = "cafe\u{301}.md";
        std::fs::write(root.join(name), b"x").unwrap();
        let found = resolve_existing_nfc(root.to_str().unwrap(), "café.md")
            .unwrap()
            .expect("NFD 文件应按 NFC 键解析");
        assert!(found.ends_with(name) || found.ends_with("café.md"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
