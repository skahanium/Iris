//! 写入闸门（spec I7–I9）：内核中唯一的文件写入路径。
//!
//! 算法：条件校验 → `.iris/tmp/` 临时文件 + fsync → rename →（尽力）fsync 目标父目录。
//! hash 约定与 `vault::read_doc` 一致：blake3 对磁盘原始字节。
//! `expected_hash` 语义：`Some(h)` = 当前必须等于 h；`None` = 目标必须不存在（仅供新建）。

use std::fs::OpenOptions;
use std::hash::BuildHasher;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::CoreError;
use crate::model::Actor;
use crate::path::{
    is_md, mtime_ms, normalize_nfc, reject_symlink, resolve_dir_in_root, resolve_read_target,
    resolve_rel, resolve_write_target, validate_rel_path,
};

/// 临时文件保留上限：超过即在 open_vault 时清理。
const TEMP_MAX_AGE: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone)]
pub struct WriteResult {
    /// blake3（写入后的磁盘原始字节）
    pub hash: String,
    pub mtime_ms: i64,
    /// 实际落盘字节（已按既有行尾规则编码：全 CRLF 文件写回 CRLF）。
    ///
    /// v0.12.10 / A68：`after_write` 用它建索引，保证 `documents.size` / `hash`
    /// 与磁盘原始字节一致；此前调用方传的是编辑器 LF 文本，CRLF 保存后 size 偏小，
    /// 下次开库会被误判为已变更而重索引。
    pub bytes: Vec<u8>,
}

// 测试专用：模拟 rename 失败，验证临时文件清理。
#[cfg(test)]
thread_local! {
    static FAIL_RENAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FAIL_WRITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub fn set_fail_write(fail: bool) {
    FAIL_WRITE.with(|f| f.set(fail));
}

#[cfg(test)]
pub fn set_fail_rename(fail: bool) {
    FAIL_RENAME.with(|f| f.set(fail));
}

fn do_rename(temp: &Path, target: &Path) -> std::io::Result<()> {
    #[cfg(test)]
    if FAIL_RENAME.with(|f| f.get()) {
        return Err(std::io::Error::other("模拟 rename 失败"));
    }
    std::fs::rename(temp, target)
}

/// 写入文档。所有写入必经此闸门。
pub fn write_doc(
    root: &str,
    rel_path: &str,
    content: &str,
    expected_hash: Option<&str>,
    actor: &Actor,
) -> Result<WriteResult, CoreError> {
    tracing::debug!(
        actor = %actor.label(),
        vault = %root,
        path = %rel_path,
        pid = std::process::id(),
        op = "begin",
        "write begin"
    );
    // 验收专用：把保存拉长到可被 kill -9 命中的窗口。仅 debug + IRIS_TEST_HOOK=1
    // 且显式设置 IRIS_TEST_SAVE_DELAY_MS 时生效，正常构建/运行零影响。
    if cfg!(debug_assertions)
        && std::env::var("IRIS_TEST_HOOK").ok().as_deref() == Some("1")
        && let Some(ms) = std::env::var("IRIS_TEST_SAVE_DELAY_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .map(|v| v.min(10_000))
    {
        std::thread::sleep(Duration::from_millis(ms));
    }
    validate_doc_rel(rel_path)?;
    let target = resolve_write_target(root, rel_path)?;
    let target_meta = std::fs::metadata(&target).ok();

    // 1. 条件校验
    let current_raw = match std::fs::read(&target) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let current_hash = current_raw
        .as_ref()
        .map(|b| blake3::hash(b).to_hex().to_string());
    match expected_hash {
        Some(h) => {
            if current_hash.as_deref() != Some(h) {
                return Err(CoreError::WriteConflict {
                    current: current_hash,
                });
            }
        }
        None => {
            if current_hash.is_some() {
                return Err(CoreError::DocExists);
            }
        }
    }

    // 2. 行尾：写回既有文件的原始行尾；新建/混合为 LF
    let bytes = encode_content(content, current_raw.as_deref());

    // 3. 临时文件 + fsync；提交前再次校验外部修改；rename
    let hash = write_bytes_atomic(root, &target, &bytes, expected_hash, target_meta.as_ref())?;
    let mtime_ms = std::fs::metadata(&target)
        .map(|m| mtime_ms(&m))
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => CoreError::DocNotFound,
            std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
            _ => CoreError::Io(e),
        })?;
    let result = WriteResult {
        hash,
        mtime_ms,
        bytes,
    };
    tracing::debug!(
        actor = %actor.label(),
        vault = %root,
        path = %rel_path,
        hash = %result.hash,
        pid = std::process::id(),
        op = "commit",
        "write commit"
    );
    Ok(result)
}

/// 写 vault 根的 `iris.yaml`（M6-8B）：**唯一**允许的非 `.md` 写入面。
///
/// 与 [`write_doc`] 同一套算法（条件校验 → `.iris/tmp/` 临时文件 + fsync → rename），
/// 只是路径固定为 vault 根的 `iris.yaml`；其余非 `.md` 路径与嵌套路径一律拒绝。
pub fn write_registry_file(
    root: &str,
    content: &str,
    expected_hash: Option<&str>,
    actor: &Actor,
) -> Result<WriteResult, CoreError> {
    const REL: &str = "iris.yaml";
    let target = resolve_write_target(root, REL)?;
    let target_meta = std::fs::metadata(&target).ok();
    let current_raw = match std::fs::read(&target) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let current_hash = current_raw
        .as_ref()
        .map(|b| blake3::hash(b).to_hex().to_string());
    match expected_hash {
        Some(h) => {
            if current_hash.as_deref() != Some(h) {
                return Err(CoreError::WriteConflict {
                    current: current_hash,
                });
            }
        }
        None => {
            if current_hash.is_some() {
                return Err(CoreError::DocExists);
            }
        }
    }
    let bytes = encode_content(content, current_raw.as_deref());
    let hash = write_bytes_atomic(root, &target, &bytes, expected_hash, target_meta.as_ref())?;
    let mtime_ms = std::fs::metadata(&target)
        .map(|m| mtime_ms(&m))
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => CoreError::DocNotFound,
            std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
            _ => CoreError::Io(e),
        })?;
    let result = WriteResult {
        hash,
        mtime_ms,
        bytes,
    };
    tracing::debug!(
        actor = %actor.label(),
        vault = %root,
        path = REL,
        hash = %result.hash,
        pid = std::process::id(),
        op = "commit",
        "registry write commit"
    );
    Ok(result)
}

/// 重命名/移动文档路径（S5）。文件已改名即成功；调用方负责随后改链。
///
/// - 源必须存在且是普通 `.md`；目标父目录必须已存在且在 vault 内；
/// - 目标已存在且不是源自身（大小写/归一化别名）→ `DOC_EXISTS`；
/// - 大小写/归一化-only 改名在平台拒绝覆盖时用隐藏非 md 临时名两步完成；
/// - `fs::rename` 保留 mode/xattr；不做内容写入。
pub fn rename_doc_path(root: &str, old_rel: &str, new_rel: &str) -> Result<(), CoreError> {
    validate_doc_rel(old_rel)?;
    validate_doc_rel(new_rel)?;
    if old_rel == new_rel {
        return Ok(());
    }
    let old_real = resolve_read_target(root, old_rel)?.ok_or(CoreError::DocNotFound)?;
    let target = resolve_write_target(root, new_rel)?;
    let same_file = match std::fs::symlink_metadata(&target) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(CoreError::InvalidPath);
        }
        Ok(_) => std::fs::canonicalize(&target)
            .map(|p| p == old_real)
            .unwrap_or(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(map_rename_error(e)),
    };
    if !same_file && std::fs::symlink_metadata(&target).is_ok() {
        return Err(CoreError::DocExists);
    }

    let first = std::fs::rename(&old_real, &target);
    if let Err(e) = first {
        if !crate::rename::is_same_identity(old_rel, new_rel) {
            return Err(map_rename_error(e));
        }
        two_step_rename(&old_real, &target)?;
    }
    if let Some(parent) = target.parent() {
        sync_dir(parent);
    }
    if let Some(parent) = old_real.parent()
        && Some(parent) != target.parent()
    {
        sync_dir(parent);
    }
    tracing::debug!(
        vault = %root,
        from = %old_rel,
        to = %new_rel,
        pid = std::process::id(),
        op = "rename",
        "doc path rename"
    );
    Ok(())
}

/// 平台不支持直接改大小写时：old → 隐藏 .tmp（非 md，扫描/监听忽略）→ target。
/// 第二步失败会尝试撤回原名；若撤回也失败，文件仍在同目录隐藏临时名，不丢字节。
fn two_step_rename(old: &Path, target: &Path) -> Result<(), CoreError> {
    let parent = target.parent().ok_or(CoreError::InvalidPath)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp = parent.join(format!(".iris-rename-{}-{nonce}.tmp", std::process::id()));
    std::fs::rename(old, &temp).map_err(map_rename_error)?;
    if let Err(e) = std::fs::rename(&temp, target) {
        let _ = std::fs::rename(&temp, old);
        return Err(map_rename_error(e));
    }
    Ok(())
}

fn map_rename_error(e: std::io::Error) -> CoreError {
    match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::DocNotFound,
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        std::io::ErrorKind::AlreadyExists => CoreError::DocExists,
        _ => CoreError::Io(e),
    }
}

/// 目录 fsync：rename 之后调用，保证目录项（新文件名）也落到稳定存储。
/// 插件授权存储（`plugin/grants.rs`）复用它，与文档写入同一个耐久口径。
#[cfg(unix)]
pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(file) = std::fs::File::open(dir) {
        let _ = file.sync_all();
    }
}

/// 非 Unix 平台没有目录 fsync 语义（spec §2.9 只承诺权限位语义）。
#[cfg(not(unix))]
pub(crate) fn sync_dir(_dir: &Path) {}

/// 文档写入范围：只允许 `.md`，且中间目录不得是 dot 缓存或 node_modules。
/// 附件/未来 `iris.yaml` 需要独立 API，不能复用文档闸门。
///
/// 顶层 `plugins/` 是插件数据目录（`plugins.md` §4）：文档命令不得在其中建、改、删 `.md`
/// ——否则写后立即索引会把插件数据带进搜索与反链，而扫描重建时又把它排除。
/// 插件自有数据走后续的能力网关，不经文档闸门。
fn validate_doc_rel(rel: &str) -> Result<(), CoreError> {
    validate_rel_path(rel)?;
    if !is_md(rel) {
        return Err(CoreError::InvalidPath);
    }
    if crate::plugin::is_plugin_data_path(rel) {
        return Err(CoreError::InvalidPath);
    }
    let parts: Vec<&str> = rel.split('/').collect();
    for comp in &parts[..parts.len().saturating_sub(1)] {
        if comp.starts_with('.') || *comp == "node_modules" {
            return Err(CoreError::InvalidPath);
        }
    }
    Ok(())
}

fn validate_writable_parent(rel: &str) -> Result<(), CoreError> {
    if rel.is_empty() {
        return Ok(());
    }
    validate_rel_path(rel)?;
    if crate::plugin::is_plugin_data_path(rel)
        || rel
            .split('/')
            .any(|comp| comp.starts_with('.') || comp == "node_modules")
    {
        return Err(CoreError::InvalidPath);
    }
    Ok(())
}

/// 新建文档：名称校验 + must-not-exist 语义。返回 (rel_path, WriteResult).
pub fn create_doc(
    root: &str,
    folder: &str,
    name: &str,
    content: &str,
) -> Result<(String, WriteResult), CoreError> {
    create_doc_with_actor(root, folder, name, content, &Actor::User)
}

/// 同 [`create_doc`]，但写入者由调用方给出（M6-8D：插件创建文档记 `Actor::Plugin`）。
/// 前置条件仍是 must-not-exist：不可能覆盖既有内容。
pub fn create_doc_with_actor(
    root: &str,
    folder: &str,
    name: &str,
    content: &str,
    actor: &Actor,
) -> Result<(String, WriteResult), CoreError> {
    let file_name = validate_new_name(name)?;
    let folder = folder.trim_end_matches('/');
    if !folder.is_empty() {
        validate_writable_parent(folder)?;
        // 目录 canonicalize 后仍在 vault 内；拒绝经符号链接目录写出 vault
        let dir = resolve_dir_in_root(root, folder)?;
        if !dir.is_dir() {
            return Err(CoreError::NotFound);
        }
    }
    let rel_path = if folder.is_empty() {
        file_name.clone()
    } else {
        format!("{folder}/{file_name}")
    };
    check_no_case_duplicate(root, folder, &file_name)?;
    let result = write_doc(root, &rel_path, content, None, actor)?;
    Ok((rel_path, result))
}

/// 新建文件夹：单层 must-not-exist；父目录必须存在且在 vault 内。
/// 文件夹没有内容 hash，因此没有 expectedHash 语义。
pub fn create_folder(
    root: &str,
    parent: &str,
    name: &str,
    actor: &Actor,
) -> Result<String, CoreError> {
    let folder_name = validate_new_folder_name(name)?;
    let parent = parent.trim_end_matches('/');
    if !parent.is_empty() {
        validate_writable_parent(parent)?;
        let dir = resolve_dir_in_root(root, parent)?;
        if !dir.is_dir() {
            return Err(CoreError::NotFound);
        }
    }
    let rel_path = if parent.is_empty() {
        folder_name.clone()
    } else {
        format!("{parent}/{folder_name}")
    };
    check_no_case_duplicate(root, parent, &folder_name)?;
    let target = if parent.is_empty() {
        PathBuf::from(root).join(&folder_name)
    } else {
        resolve_rel(root, &rel_path)?
    };
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(CoreError::DocExists);
    }
    std::fs::create_dir(&target)?;
    tracing::debug!(
        actor = %actor.label(),
        vault = %root,
        path = %rel_path,
        pid = std::process::id(),
        op = "mkdir",
        "folder create"
    );
    Ok(rel_path)
}

/// 新建文件夹名称规则：单段、非隐藏、非 node_modules、NFC、严格路径校验。
fn validate_new_folder_name(name: &str) -> Result<String, CoreError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.starts_with('.')
        || name == "node_modules"
        || name.contains('/')
        || name.contains('\\')
    {
        return Err(CoreError::InvalidName);
    }
    let normalized = normalize_nfc(name);
    validate_rel_path(&normalized).map_err(|_| CoreError::InvalidName)?;
    Ok(normalized)
}

/// 新建名称规则（spec §2.9 + 不以 `.` 开头、自动补 `.md`）。
fn validate_new_name(name: &str) -> Result<String, CoreError> {
    if name.is_empty() {
        return Err(CoreError::InvalidName);
    }
    if name.starts_with('.') {
        return Err(CoreError::InvalidName);
    }
    if name.contains('/') || name.contains('\\') {
        return Err(CoreError::InvalidName);
    }
    let normalized = normalize_nfc(name);
    let with_ext = if normalized.ends_with(".md") {
        normalized
    } else {
        format!("{normalized}.md")
    };
    // 非法字符与 Windows 保留名沿用严格校验
    validate_rel_path(&with_ext).map_err(|_| CoreError::InvalidName)?;
    Ok(with_ext)
}

/// 同目录大小写不敏感重名拒绝（NFC 归一后比较）。
fn check_no_case_duplicate(root: &str, folder: &str, file_name: &str) -> Result<(), CoreError> {
    let dir = if folder.is_empty() {
        PathBuf::from(root)
    } else {
        resolve_rel(root, folder)?
    };
    let wanted = normalize_nfc(file_name).to_lowercase();
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    for entry in entries.flatten() {
        let existing = entry.file_name().to_string_lossy().to_string();
        if normalize_nfc(&existing).to_lowercase() == wanted {
            return Err(CoreError::DocExists);
        }
    }
    Ok(())
}

/// 行尾编码：既有文件全为 CRLF 则写回 CRLF；其余（含混合）与新建为 LF。
fn encode_content(content: &str, current_raw: Option<&[u8]>) -> Vec<u8> {
    let is_all_crlf = current_raw
        .map(|raw| {
            let text = String::from_utf8_lossy(raw);
            let stripped = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
            !stripped.split("\r\n").any(|part| part.contains('\n')) && stripped.contains("\r\n")
        })
        .unwrap_or(false);
    if is_all_crlf {
        content.replace('\n', "\r\n").into_bytes()
    } else {
        content.as_bytes().to_vec()
    }
}

fn write_bytes_atomic(
    root: &str,
    target: &Path,
    bytes: &[u8],
    expected_hash: Option<&str>,
    target_meta: Option<&std::fs::Metadata>,
) -> Result<String, CoreError> {
    let hash = blake3::hash(bytes).to_hex().to_string();
    let iris_dir = Path::new(root).join(".iris");
    reject_symlink(&iris_dir)?;
    let tmp_dir = iris_dir.join("tmp");
    std::fs::create_dir_all(&tmp_dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    })?;
    reject_symlink(&tmp_dir)?;

    let tmp = create_temp_file(&tmp_dir, "", bytes)?;
    if let Err(e) = apply_metadata(&tmp, target, target_meta) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    // 提交前再校验一次：缩小“检查 → rename”之间的外部修改窗口
    if let Err(e) = check_expected(target, expected_hash) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    match commit_temp(&tmp, target) {
        Ok(()) => Ok(hash),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            if is_cross_device(&e) {
                tracing::warn!(path = ?target, "跨卷，回退同目录临时文件");
                let parent = target.parent().ok_or(CoreError::InvalidPath)?;
                let fallback = create_temp_file(parent, ".iris-tmp-", bytes)?;
                if let Err(e) = apply_metadata(&fallback, target, target_meta) {
                    let _ = std::fs::remove_file(&fallback);
                    return Err(e);
                }
                if let Err(e2) = check_expected(target, expected_hash) {
                    let _ = std::fs::remove_file(&fallback);
                    return Err(e2);
                }
                return commit_temp(&fallback, target).map(|_| hash).map_err(|e2| {
                    let _ = std::fs::remove_file(&fallback);
                    e2.into()
                });
            }
            Err(e.into())
        }
    }
}

/// 保留既有目标文件的权限与 macOS 元数据；mode 复制失败必须中止保存。
#[cfg(unix)]
fn apply_metadata(
    temp: &Path,
    target: &Path,
    meta: Option<&std::fs::Metadata>,
) -> Result<(), CoreError> {
    let Some(meta) = meta else {
        return Ok(());
    };
    std::fs::set_permissions(temp, meta.permissions()).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            CoreError::PermissionDenied
        } else {
            CoreError::Io(e)
        }
    })?;
    #[cfg(target_os = "macos")]
    {
        if let Err(e) = copy_macos_metadata(target, temp) {
            tracing::warn!(path = ?target, error = %e, "ACL/xattr 复制失败，正文仍已保存");
        }
    }
    Ok(())
}

/// 非 Unix 平台只承诺权限位语义（spec §2.9）：无 mode / ACL / xattr 可复制。
#[cfg(not(unix))]
fn apply_metadata(
    _temp: &Path,
    _target: &Path,
    _meta: Option<&std::fs::Metadata>,
) -> Result<(), CoreError> {
    Ok(())
}

#[cfg(target_os = "macos")]
fn copy_macos_metadata(source: &Path, dest: &Path) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let src = CString::new(source.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::other("源路径包含 NUL"))?;
    let dst = CString::new(dest.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::other("目标路径包含 NUL"))?;
    // 只复制 ACL/xattr；不得复制 stat/时间戳，否则同长度保存后 mtime 不变，
    // 索引对账会误判为未修改。mode 已由 set_permissions 单独保留。
    let flags = libc::COPYFILE_ACL | libc::COPYFILE_XATTR;
    let rc = unsafe {
        libc::copyfile(
            src.as_ptr(),
            dst.as_ptr(),
            std::ptr::null_mut(),
            flags as libc::copyfile_flags_t,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// 条件校验：`Some(h)` 必须匹配当前内容；`None` 必须不存在。目标不得是符号链接。
fn check_expected(target: &Path, expected_hash: Option<&str>) -> Result<(), CoreError> {
    if let Ok(meta) = std::fs::symlink_metadata(target)
        && meta.file_type().is_symlink()
    {
        return Err(CoreError::InvalidPath);
    }
    let current = match std::fs::read(target) {
        Ok(bytes) => Some(blake3::hash(&bytes).to_hex().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    match expected_hash {
        Some(h) if current.as_deref() != Some(h) => Err(CoreError::WriteConflict { current }),
        None if current.is_some() => Err(CoreError::DocExists),
        _ => Ok(()),
    }
}

/// 创建唯一临时文件（`create_new` 不跟随已存在的符号链接）。
fn create_temp_file(dir: &Path, prefix: &str, bytes: &[u8]) -> Result<PathBuf, CoreError> {
    for _ in 0..16 {
        let path = dir.join(format!("{prefix}{}", temp_name()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                #[cfg(test)]
                if FAIL_WRITE.with(|v| v.get()) {
                    drop(f);
                    let _ = std::fs::remove_file(&path);
                    return Err(std::io::Error::from_raw_os_error(28).into()); // ENOSPC
                }
                if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
                    drop(f);
                    let _ = std::fs::remove_file(&path);
                    return Err(e.into());
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(CoreError::Internal("无法创建唯一临时文件".into()))
}

fn commit_temp(tmp: &Path, target: &Path) -> std::io::Result<()> {
    do_rename(tmp, target)?;
    // 尽力同步目标父目录，保证 rename 落盘
    if let Some(parent) = target.parent()
        && let Ok(dir) = std::fs::File::open(parent)
    {
        let _ = dir.sync_all();
    }
    Ok(())
}

fn temp_name() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let rand = std::collections::hash_map::RandomState::new().hash_one((nanos, seq));
    format!("{}-{nanos}-{seq}-{rand:016x}", std::process::id())
}

fn is_cross_device(e: &std::io::Error) -> bool {
    // EXDEV = 18（Unix），ERROR_NOT_SAME_DEVICE = 17（Windows）
    matches!(e.raw_os_error(), Some(17 | 18))
}

// ── 剪贴板图片附件（v0.15.0，doc.saveAsset）────────────────────────────────
//
// 与文档写入同一套闸门算法：路径校验 → .iris/tmp 临时文件 + fsync → 提交前复检 →
// rename → 失败清理。目标目录固定为文档同级 assets/，文件名由内核生成，外壳只能给
// 扩展名与字节，不能指定路径。

/// 剪贴板图片允许的扩展名白名单（commands.md `doc.saveAsset`）。
pub const ASSET_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp"];

/// 校验附件扩展名是否在白名单内（小写精确匹配）。
pub fn is_valid_asset_ext(ext: &str) -> bool {
    ASSET_EXTS.contains(&ext)
}

/// 附件文件名的时间戳段：Unix 毫秒。
fn asset_timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 附件文件名的随机段：进程 / 时刻 / 计数器经随机种子散列，8 位十六进制。
fn asset_random_hex() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let rand =
        std::collections::hash_map::RandomState::new().hash_one((std::process::id(), nanos, seq));
    format!("{:08x}", rand as u32)
}

/// 把剪贴板图片字节原子落盘到目标文档同级 `assets/`（vault 根文档为 `assets/`），
/// 文件名 `<时间戳>-<随机>.<ext>`。返回 vault 相对路径。
///
/// - 目标文档必须存在（`resolve_read_target`：非 md / 越界 / 符号链接 → `INVALID_PATH`，
///   缺失 → `DOC_NOT_FOUND`）；
/// - `assets/` 不存在时创建（仅一层）；既存 `assets` 或文档目录不得是符号链接；
/// - 目标文件名不复用（极小概率撞名则重新生成），提交后不留临时文件；
/// - 不触碰索引（非 .md），调用方负责发事件。
pub fn write_asset(
    root: &str,
    doc_rel: &str,
    ext: &str,
    bytes: &[u8],
    actor: &Actor,
) -> Result<String, CoreError> {
    validate_doc_rel(doc_rel)?;
    if !is_valid_asset_ext(ext) {
        return Err(CoreError::InvalidParams);
    }
    let doc_real = resolve_read_target(root, doc_rel)?.ok_or(CoreError::DocNotFound)?;
    let doc_dir = doc_real.parent().ok_or(CoreError::InvalidPath)?;
    let assets_dir = doc_dir.join("assets");
    match std::fs::symlink_metadata(&assets_dir) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(CoreError::InvalidPath);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match ensure_dir_once(&assets_dir) {
            Ok(()) => {}
            Err(e) => return Err(e),
        },
        Err(e) => return Err(e.into()),
    }
    // 目录 canonicalize 后仍在 vault 内（防竞态替换为符号链接）
    let root_canon = std::path::Path::new(root)
        .canonicalize()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => CoreError::VaultNotFound,
            std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
            _ => CoreError::Io(e),
        })?;
    let assets_canon = assets_dir.canonicalize().map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    })?;
    if !assets_canon.starts_with(&root_canon) {
        return Err(CoreError::InvalidPath);
    }

    // 文件名：<毫秒时间戳>-<随机>.<ext>；不复用已存在名字。
    let file_name = loop {
        let name = format!("{}-{}.{}", asset_timestamp_ms(), asset_random_hex(), ext);
        match std::fs::symlink_metadata(assets_dir.join(&name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break name,
            Ok(_) => continue,
            Err(e) => return Err(e.into()),
        }
    };
    let target = assets_dir.join(&file_name);
    // 目标本身不得是符号链接（could be raced in）；提交前复检。
    if let Ok(meta) = std::fs::symlink_metadata(&target)
        && (meta.file_type().is_symlink() || !meta.is_file())
    {
        return Err(CoreError::InvalidPath);
    }

    // 临时文件 + fsync（与 document 写入同闸门）；提交前再确认目标不存在。
    let iris_dir = Path::new(root).join(".iris");
    reject_symlink(&iris_dir)?;
    let tmp_dir = iris_dir.join("tmp");
    std::fs::create_dir_all(&tmp_dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    })?;
    reject_symlink(&tmp_dir)?;
    let tmp = create_temp_file(&tmp_dir, "", bytes)?;
    match std::fs::symlink_metadata(&target) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Ok(_) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(CoreError::DocExists);
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
    }
    match commit_temp(&tmp, &target) {
        Ok(()) => {}
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            if is_cross_device(&e) {
                tracing::warn!(path = ?target, "跨卷，回退同目录临时文件");
                let fallback = create_temp_file(&assets_dir, ".iris-tmp-", bytes)?;
                if let Err(e2) = commit_temp(&fallback, &target) {
                    let _ = std::fs::remove_file(&fallback);
                    return Err(e2.into());
                }
            } else {
                return Err(e.into());
            }
        }
    }
    let rel_dir = doc_rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let rel_path = if rel_dir.is_empty() {
        format!("assets/{file_name}")
    } else {
        format!("{rel_dir}/assets/{file_name}")
    };
    tracing::debug!(
        actor = %actor.label(),
        vault = %root,
        path = %rel_path,
        bytes = bytes.len(),
        pid = std::process::id(),
        op = "asset",
        "asset write commit"
    );
    Ok(rel_path)
}

/// 删除文档（v0.11.0 / ADR-0037；v0.11.4 补齐 spec I9 的写入闸门）：物理删除，不可恢复。
///
/// 路径闸门与 `rename_doc_path` 同（`validate_doc_rel` + `resolve_read_target`：拒符号链接 /
/// 非普通文件 / 越界）。`expected_hash` 是**必填前置条件**——调用方必须声明它看到的是哪一版；
/// 磁盘内容已被外部改写时返回 `WriteConflict`，不静默销毁较新内容。`actor` 供审计归因。
pub fn delete_doc(
    root: &str,
    rel: &str,
    expected_hash: &str,
    actor: &Actor,
) -> Result<(), CoreError> {
    validate_doc_rel(rel)?;
    let real = resolve_read_target(root, rel)?.ok_or(CoreError::DocNotFound)?;
    // 删除的语义是「我看到的这一版」，必须 Some(hash)。None 在 check_expected 里表示
    // 「必须不存在」，对删除没有意义，故签名收 &str 而非 Option。
    check_expected(&real, Some(expected_hash))?;
    tracing::debug!(
        actor = %actor.label(),
        vault = %root,
        path = %rel,
        pid = std::process::id(),
        op = "begin",
        "delete begin"
    );
    std::fs::remove_file(&real).map_err(map_rename_error)?;
    if let Some(parent) = real.parent() {
        sync_dir(parent);
    }
    tracing::debug!(actor = %actor.label(), vault = %root, rel = %rel, "文档已删除");
    Ok(())
}

// ── 插件数据位置（M6-8E，plugins.md §4）────────────────────────────────────
//
// 两个位置、同一套路径闸门：data = `plugins/<id>/data/`（随 vault 走），cache =
// `.iris/plugins/<id>/`（可丢弃）。字节原样存取（UTF-8 校验在网关），不经 `after_write`、
// 不触索引与事件；`.iris` 路径只在本文件构造（boundaries R9 白名单）。

/// 插件数据文件的相对路径闸门：严格词法校验（`..` / 绝对 / 空段 / 保留名 / 非法字符）
/// + 中间目录不得以 `.` 开头。
pub(crate) fn validate_plugin_rel(rel: &str) -> Result<(), CoreError> {
    validate_rel_path(rel)?;
    let parts: Vec<&str> = rel.split('/').collect();
    for comp in &parts[..parts.len().saturating_sub(1)] {
        if comp.starts_with('.') {
            return Err(CoreError::InvalidPath);
        }
    }
    Ok(())
}

/// 区根各段（相对 vault 根）：cache = `.iris/plugins/<id>`，data = `plugins/<id>/data`。
fn plugin_area_components(plugin_id: &str, cache: bool) -> Result<Vec<String>, CoreError> {
    if !crate::commands::is_valid_command_id(plugin_id) {
        return Err(CoreError::InvalidParams);
    }
    let mut comps = vec![crate::plugin::PLUGIN_DIR.to_string(), plugin_id.to_string()];
    if cache {
        comps.insert(0, ".iris".to_string());
    } else {
        comps.push("data".to_string());
    }
    Ok(comps)
}

/// 解析插件数据文件的目标路径：区根各段与父目录逐段确认——既存段必须是真实目录
/// （符号链接 / 非目录 → `InvalidPath`）；`create_parents` 时缺失段按需创建，否则任一段
/// 缺失即 `Ok(None)`。目标本身存在时必须是普通文件（FIFO / 设备文件会让读取阻塞）。
fn plugin_blob_target(
    vault_root: &str,
    plugin_id: &str,
    cache: bool,
    rel: &str,
    create_parents: bool,
) -> Result<Option<PathBuf>, CoreError> {
    validate_plugin_rel(rel)?;
    let rel_parts: Vec<&str> = rel.split('/').collect();
    let comps = plugin_area_components(plugin_id, cache)?;
    let mut current = Path::new(vault_root).to_path_buf();
    for comp in comps
        .iter()
        .map(String::as_str)
        .chain(rel_parts[..rel_parts.len() - 1].iter().copied())
    {
        current.push(comp);
        match std::fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    return Err(CoreError::InvalidPath);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !create_parents {
                    return Ok(None);
                }
                ensure_dir_once(&current)?;
            }
            Err(e) => return Err(e.into()),
        }
    }
    current.push(rel_parts[rel_parts.len() - 1]);
    if let Ok(meta) = std::fs::symlink_metadata(&current)
        && (meta.file_type().is_symlink() || !meta.is_file())
    {
        return Err(CoreError::InvalidPath);
    }
    Ok(Some(current))
}

/// 创建单段目录；已存在（竞态）时重新校验它仍是真实目录。
fn ensure_dir_once(dir: &Path) -> Result<(), CoreError> {
    match std::fs::create_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let meta = std::fs::symlink_metadata(dir)?;
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(CoreError::InvalidPath);
            }
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

/// 读插件数据文件：原样字节 + blake3；文件或所在区不存在 → `Ok(None)`。
pub(crate) fn read_plugin_blob(
    vault_root: &str,
    plugin_id: &str,
    cache: bool,
    rel: &str,
) -> Result<Option<(Vec<u8>, String)>, CoreError> {
    let Some(target) = plugin_blob_target(vault_root, plugin_id, cache, rel, false)? else {
        return Ok(None);
    };
    match std::fs::read(&target) {
        Ok(bytes) => {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            Ok(Some((bytes, hash)))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// 列插件数据文件：递归、只收普通文件、不跟随符号链接；按路径排序。区不存在 → 空。
pub(crate) fn list_plugin_files(
    vault_root: &str,
    plugin_id: &str,
    cache: bool,
) -> Result<Vec<(String, u64, i64)>, CoreError> {
    let mut area = Path::new(vault_root).to_path_buf();
    for comp in plugin_area_components(plugin_id, cache)? {
        area.push(comp);
        match std::fs::symlink_metadata(&area) {
            Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
                return Err(CoreError::InvalidPath);
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        }
    }
    let mut out = Vec::new();
    for entry in walkdir::WalkDir::new(&area).follow_links(false) {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let Some(rel) =
            crate::path::rel_path_string(entry.path().strip_prefix(&area).unwrap_or(entry.path()))
        else {
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        out.push((rel, meta.len(), mtime_ms(&meta)));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// 写插件数据文件：既有原子写（临时文件 + fsync + 提交前复检 + 失败清理）+ 条件校验
/// （与 `check_expected` 同语义：`None` = 必须不存在 → `DocExists`；`Some(h)` 不符或目标
/// 消失 → `WriteConflict`）。内容不变不写盘，直接返回当前 hash。父目录按需逐段创建；
/// 根 / 任一段 / 目标都不得是符号链接。
pub(crate) fn write_plugin_blob(
    vault_root: &str,
    plugin_id: &str,
    cache: bool,
    rel: &str,
    bytes: &[u8],
    expected_hash: Option<&str>,
) -> Result<String, CoreError> {
    let Some(target) = plugin_blob_target(vault_root, plugin_id, cache, rel, true)? else {
        return Err(CoreError::Internal("插件数据目标解析失败".into()));
    };
    let current = match std::fs::read(&target) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let current_hash = current
        .as_deref()
        .map(|b| blake3::hash(b).to_hex().to_string());
    match expected_hash {
        Some(h) if current_hash.as_deref() != Some(h) => {
            return Err(CoreError::WriteConflict {
                current: current_hash,
            });
        }
        None if current_hash.is_some() => return Err(CoreError::DocExists),
        _ => {}
    }
    let new_hash = blake3::hash(bytes).to_hex().to_string();
    if current_hash.as_deref() == Some(new_hash.as_str()) {
        return Ok(new_hash);
    }
    let target_meta = std::fs::metadata(&target).ok();
    write_bytes_atomic(
        vault_root,
        &target,
        bytes,
        expected_hash,
        target_meta.as_ref(),
    )
}

/// 删除插件数据文件：`expected_hash` 必填；文件（或所在区）不存在 → `NotFound`；
/// 不符 → `WriteConflict`（不静默销毁较新内容）。
pub(crate) fn delete_plugin_blob(
    vault_root: &str,
    plugin_id: &str,
    cache: bool,
    rel: &str,
    expected_hash: &str,
) -> Result<(), CoreError> {
    let Some(target) = plugin_blob_target(vault_root, plugin_id, cache, rel, false)? else {
        return Err(CoreError::NotFound);
    };
    let current = match std::fs::read(&target) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(CoreError::NotFound),
        Err(e) => return Err(e.into()),
    };
    let current_hash = blake3::hash(&current).to_hex().to_string();
    if current_hash != expected_hash {
        return Err(CoreError::WriteConflict {
            current: Some(current_hash),
        });
    }
    std::fs::remove_file(&target).map_err(map_rename_error)?;
    if let Some(parent) = target.parent() {
        sync_dir(parent);
    }
    Ok(())
}

/// 清理 `.iris/tmp/` 中超过 1 小时的文件；不触碰任何 `.md`。
pub fn cleanup_temp_files(root: &str) {
    cleanup_temp_files_older_than(root, TEMP_MAX_AGE);
}

/// 测试与崩溃恢复工具：按年龄清理临时文件。
pub fn cleanup_temp_files_older_than(root: &str, max_age: Duration) {
    let iris_dir = Path::new(root).join(".iris");
    if reject_symlink(&iris_dir).is_err() {
        return;
    }
    let dir = iris_dir.join("tmp");
    if reject_symlink(&dir).is_err() {
        return;
    }
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".md") {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| now.duration_since(t).unwrap_or_default() > max_age)
            .unwrap_or(false);
        if old {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    fn unique_suffix() -> String {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        format!(
            "{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        )
    }

    use super::*;
    use std::fs;
    use std::path::PathBuf;

    struct TempVault {
        root: PathBuf,
    }

    impl TempVault {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("iris-s2-{}", unique_suffix()));
            fs::create_dir_all(&root).unwrap();
            TempVault { root }
        }
        fn path(&self) -> String {
            self.root.display().to_string()
        }
    }

    impl Drop for TempVault {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn create_then_conditional_overwrite() {
        let v = TempVault::new();
        let (rel, created) = create_doc(&v.path(), "", "笔记", "第一版").unwrap();
        assert_eq!(rel, "笔记.md");
        assert_eq!(
            created.hash,
            blake3::hash("第一版".as_bytes()).to_hex().to_string()
        );

        // 冲突：错误 hash
        let err = write_doc(&v.path(), &rel, "第二版", Some("wrong"), &Actor::Editor).unwrap_err();
        let current = match err {
            CoreError::WriteConflict { current } => current,
            other => panic!("期望冲突，得到 {other:?}"),
        };
        assert_eq!(current, Some(created.hash.clone()));
        assert_eq!(fs::read_to_string(v.root.join(&rel)).unwrap(), "第一版");

        // 强制覆盖路径：显式用当前 hash 写入成功
        let updated = write_doc(
            &v.path(),
            &rel,
            "第二版",
            Some(&created.hash),
            &Actor::Editor,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(v.root.join(&rel)).unwrap(), "第二版");
        assert_ne!(updated.hash, created.hash);
    }

    #[test]
    fn create_semantics_none_and_exists() {
        let v = TempVault::new();
        create_doc(&v.path(), "", "a", "").unwrap();
        // None 且目标存在 → DOC_EXISTS，不覆盖
        let err = write_doc(&v.path(), "a.md", "x", None, &Actor::User).unwrap_err();
        assert!(matches!(err, CoreError::DocExists));
        assert_eq!(fs::read_to_string(v.root.join("a.md")).unwrap(), "");
        // Some + 文件已删除 → 冲突（current 为 None）
        fs::remove_file(v.root.join("a.md")).unwrap();
        let err = write_doc(&v.path(), "a.md", "x", Some("h"), &Actor::Editor).unwrap_err();
        assert!(matches!(err, CoreError::WriteConflict { current: None }));
    }

    #[test]
    fn name_validation_rules() {
        let v = TempVault::new();
        for bad in ["", ".hidden", "a<b>", "CON", "x/y", "nul.md"] {
            let err = create_doc(&v.path(), "", bad, "").unwrap_err();
            assert!(matches!(err, CoreError::InvalidName), "{bad:?}");
        }
        // 自动补 .md
        let (rel, _) = create_doc(&v.path(), "", "新建文档", "").unwrap();
        assert_eq!(rel, "新建文档.md");
        let (rel, _) = create_doc(&v.path(), "", "已有.md", "").unwrap();
        assert_eq!(rel, "已有.md");
    }

    #[test]
    fn case_insensitive_duplicate_rejected() {
        let v = TempVault::new();
        create_doc(&v.path(), "", "Note", "").unwrap();
        let err = create_doc(&v.path(), "", "note", "").unwrap_err();
        assert!(matches!(err, CoreError::DocExists));
        // 不同目录允许
        fs::create_dir_all(v.root.join("sub")).unwrap();
        create_doc(&v.path(), "sub", "note", "").unwrap();
    }

    #[test]
    fn rename_failure_cleans_temp_keeps_original() {
        let v = TempVault::new();
        let (rel, created) = create_doc(&v.path(), "", "doc", "原文").unwrap();

        set_fail_rename(true);
        let err = write_doc(
            &v.path(),
            &rel,
            "新内容",
            Some(&created.hash),
            &Actor::Editor,
        )
        .unwrap_err();
        set_fail_rename(false);

        assert!(matches!(err, CoreError::Io(_)));
        assert_eq!(fs::read_to_string(v.root.join(&rel)).unwrap(), "原文");
        let tmp_dir = v.root.join(".iris").join("tmp");
        let leftovers: Vec<_> = fs::read_dir(&tmp_dir)
            .map(|rd| rd.flatten().collect())
            .unwrap_or_default();
        assert!(leftovers.is_empty(), "临时文件未清理：{leftovers:?}");
    }

    #[test]
    fn write_failure_cleans_temp_keeps_original() {
        let v = TempVault::new();
        let (rel, created) = create_doc(&v.path(), "", "doc", "原文").unwrap();

        set_fail_write(true);
        let err = write_doc(
            &v.path(),
            &rel,
            "新内容",
            Some(&created.hash),
            &Actor::Editor,
        )
        .unwrap_err();
        set_fail_write(false);

        assert!(matches!(err, CoreError::Io(_)));
        assert_eq!(fs::read_to_string(v.root.join(&rel)).unwrap(), "原文");
        let tmp_dir = v.root.join(".iris").join("tmp");
        let leftovers: Vec<_> = fs::read_dir(&tmp_dir)
            .map(|rd| rd.flatten().collect())
            .unwrap_or_default();
        assert!(
            leftovers.is_empty(),
            "ENOSPC 注入后临时文件未清理：{leftovers:?}"
        );
    }

    #[test]
    fn line_endings_preserved() {
        let v = TempVault::new();
        // CRLF 文件保存后仍为 CRLF
        fs::write(v.root.join("crlf.md"), "a\r\nb\r\n").unwrap();
        write_doc(&v.path(), "crlf.md", "x\ny\n", None, &Actor::Editor) // None 不适用：文件存在
            .err()
            .unwrap(); // DOC_EXISTS
        let h = {
            let bytes = fs::read(v.root.join("crlf.md")).unwrap();
            blake3::hash(&bytes).to_hex().to_string()
        };
        write_doc(&v.path(), "crlf.md", "x\ny\n", Some(&h), &Actor::Editor).unwrap();
        assert_eq!(fs::read(v.root.join("crlf.md")).unwrap(), b"x\r\ny\r\n");

        // 混合行尾归一为 LF
        fs::write(v.root.join("mixed.md"), "a\r\nb\nc").unwrap();
        let h = {
            let bytes = fs::read(v.root.join("mixed.md")).unwrap();
            blake3::hash(&bytes).to_hex().to_string()
        };
        write_doc(&v.path(), "mixed.md", "x\ny\n", Some(&h), &Actor::Editor).unwrap();
        assert_eq!(fs::read(v.root.join("mixed.md")).unwrap(), b"x\ny\n");

        // 新建为 LF
        create_doc(&v.path(), "", "lf", "p\nq").unwrap();
        assert_eq!(fs::read(v.root.join("lf.md")).unwrap(), b"p\nq");
    }

    #[test]
    fn temp_cleanup_age_based() {
        let v = TempVault::new();
        let tmp_dir = v.root.join(".iris").join("tmp");
        fs::create_dir_all(&tmp_dir).unwrap();
        let old = tmp_dir.join("old-temp");
        let fresh = tmp_dir.join("new-temp");
        fs::write(&old, b"x").unwrap();
        fs::write(&fresh, b"x").unwrap();
        // 把 old 的 mtime 调到 2 小时前
        let two_hours_ago = SystemTime::now() - Duration::from_secs(7200);
        let f = fs::File::options().write(true).open(&old).unwrap();
        f.set_modified(two_hours_ago).unwrap();

        cleanup_temp_files(&v.path());
        assert!(!old.exists(), "超过 1 小时的临时文件应被删除");
        assert!(fresh.exists(), "新临时文件应保留");
    }

    #[test]
    fn write_then_read_hash_matches() {
        use crate::vault::read_doc;
        let v = TempVault::new();
        fs::write(v.root.join("crlf.md"), "a\r\n").unwrap();
        let h = {
            let bytes = fs::read(v.root.join("crlf.md")).unwrap();
            blake3::hash(&bytes).to_hex().to_string()
        };
        let written = write_doc(&v.path(), "crlf.md", "内容\n", Some(&h), &Actor::Editor).unwrap();
        // 读写的 hash 均为磁盘原始字节，必须一致（S1/S2 共同约定）
        let read = read_doc(&v.path(), "crlf.md").unwrap();
        assert_eq!(written.hash, read.hash);
        assert_eq!(read.original_line_ending, crate::vault::LineEnding::Crlf);
    }

    #[test]
    fn create_folder_trailing_slash_tolerated() {
        let v = TempVault::new();
        fs::create_dir_all(v.root.join("library")).unwrap();
        let (rel, _) = create_doc(&v.path(), "library/", "x", "").unwrap();
        assert_eq!(rel, "library/x.md");
    }

    #[test]
    fn check_expected_detects_change_after_first_check() {
        let v = TempVault::new();
        let target = v.root.join("a.md");
        fs::write(&target, b"one").unwrap();
        let hash = blake3::hash(b"one").to_hex().to_string();
        check_expected(&target, Some(&hash)).unwrap();

        // 模拟“初次检查之后、提交之前”的外部修改
        fs::write(&target, b"two").unwrap();
        let err = check_expected(&target, Some(&hash)).unwrap_err();
        assert!(matches!(err, CoreError::WriteConflict { current: Some(_) }));
    }

    #[cfg(unix)]
    #[test]
    fn write_rejects_symlink_target() {
        let v = TempVault::new();
        let outside = TempVault::new();
        fs::write(outside.root.join("secret.md"), b"secret").unwrap();
        std::os::unix::fs::symlink(outside.root.join("secret.md"), v.root.join("link.md")).unwrap();

        let err = write_doc(&v.path(), "link.md", "new", None, &Actor::Editor).unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
        assert_eq!(
            fs::read(outside.root.join("secret.md")).unwrap(),
            b"secret",
            "vault 外的目标不得被改写"
        );
    }

    #[cfg(unix)]
    #[test]
    fn write_rejects_symlinked_iris_dir() {
        let v = TempVault::new();
        let outside = TempVault::new();
        std::os::unix::fs::symlink(&outside.root, v.root.join(".iris")).unwrap();

        let err = write_doc(&v.path(), "a.md", "x", None, &Actor::Editor).unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
        assert!(
            !outside.root.join("tmp").exists(),
            "不得在 vault 外建缓存目录"
        );
    }

    #[cfg(unix)]
    #[test]
    fn create_rejects_symlink_dir_escape() {
        let v = TempVault::new();
        let outside = TempVault::new();
        std::os::unix::fs::symlink(&outside.root, v.root.join("ext")).unwrap();

        let err = create_doc(&v.path(), "ext", "x", "").unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
        assert!(!outside.root.join("x.md").exists(), "不得写出 vault");
    }

    #[cfg(unix)]
    #[test]
    fn create_rejects_internal_symlink_dir() {
        let v = TempVault::new();
        fs::create_dir_all(v.root.join("real")).unwrap();
        std::os::unix::fs::symlink("real", v.root.join("alias")).unwrap();

        let err = create_doc(&v.path(), "alias", "x", "").unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
        assert!(!v.root.join("real/x.md").exists());
    }

    #[cfg(unix)]
    #[test]
    fn write_preserves_existing_mode() {
        use std::os::unix::fs::PermissionsExt;

        let v = TempVault::new();
        let target = v.root.join("private.md");
        fs::write(&target, "v1").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        let hash = blake3::hash(b"v1").to_hex().to_string();

        write_doc(&v.path(), "private.md", "v2", Some(&hash), &Actor::Editor).unwrap();
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn write_advances_mtime_on_save() {
        use std::time::{Duration, SystemTime};

        let v = TempVault::new();
        let target = v.root.join("stamp.md");
        fs::write(&target, "v1").unwrap();
        let old = SystemTime::now() - Duration::from_secs(7200);
        fs::File::options()
            .write(true)
            .open(&target)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let before = fs::metadata(&target).unwrap().modified().unwrap();
        let hash = blake3::hash(b"v1").to_hex().to_string();

        let result = write_doc(&v.path(), "stamp.md", "v2", Some(&hash), &Actor::Editor).unwrap();
        let after = fs::metadata(&target).unwrap().modified().unwrap();
        assert!(
            after > before,
            "保存必须推进 mtime，不能复制旧时间戳（before={before:?} after={after:?}）"
        );
        assert!(result.mtime_ms > 0);
    }

    #[test]
    fn write_rejects_non_markdown_and_iris_cache() {
        let v = TempVault::new();
        assert_eq!(
            write_doc(&v.path(), "note.txt", "x", None, &Actor::Editor)
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );
        fs::create_dir_all(v.root.join(".iris")).unwrap();
        assert_eq!(
            write_doc(&v.path(), ".iris/x.md", "x", None, &Actor::Editor)
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn write_preserves_macos_xattr() {
        use std::process::Command;

        let v = TempVault::new();
        let target = v.root.join("tagged.md");
        fs::write(&target, "v1").unwrap();
        let ok = Command::new("xattr")
            .args(["-w", "user.iris-test", "kept", target.to_str().unwrap()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("SKIP：xattr CLI 不可用");
            return;
        }
        let hash = blake3::hash(b"v1").to_hex().to_string();
        write_doc(&v.path(), "tagged.md", "v2", Some(&hash), &Actor::Editor).unwrap();
        let out = Command::new("xattr")
            .args(["-p", "user.iris-test", target.to_str().unwrap()])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "kept");
    }

    #[test]
    fn create_folder_is_single_level_and_must_not_exist() {
        let v = TempVault::new();
        let rel = create_folder(&v.path(), "", "资料", &Actor::User).unwrap();
        assert_eq!(rel, "资料");
        assert!(v.root.join("资料").is_dir());
        assert_eq!(
            create_folder(&v.path(), "", "资料", &Actor::User)
                .unwrap_err()
                .code(),
            "DOC_EXISTS"
        );
        let nested = create_folder(&v.path(), "资料", "子目录", &Actor::User).unwrap();
        assert_eq!(nested, "资料/子目录");
        assert_eq!(
            create_folder(&v.path(), "资料", "子目录", &Actor::User)
                .unwrap_err()
                .code(),
            "DOC_EXISTS"
        );
    }

    #[test]
    fn create_folder_rejects_invalid_and_missing_parent() {
        let v = TempVault::new();
        for bad in [
            "",
            ".",
            "..",
            ".hidden",
            "node_modules",
            "a/b",
            "a\\b",
            "CON",
        ] {
            assert_eq!(
                create_folder(&v.path(), "", bad, &Actor::User)
                    .unwrap_err()
                    .code(),
                "INVALID_NAME",
                "{bad}"
            );
        }
        assert_eq!(
            create_folder(&v.path(), "不存在", "x", &Actor::User)
                .unwrap_err()
                .code(),
            "NOT_FOUND"
        );
    }

    #[test]
    fn create_folder_case_and_nfc_duplicate_rejected() {
        let v = TempVault::new();
        create_folder(&v.path(), "", "Café", &Actor::User).unwrap();
        for bad in ["café", "Cafe\u{301}"] {
            assert_eq!(
                create_folder(&v.path(), "", bad, &Actor::User)
                    .unwrap_err()
                    .code(),
                "DOC_EXISTS",
                "{bad}"
            );
        }
    }

    #[test]
    fn write_1mb_x100_no_corruption() {
        let v = TempVault::new();
        let content = "A".repeat(1024 * 1024);
        let t0 = std::time::Instant::now();
        let (rel, mut result) = create_doc(&v.path(), "", "big", "").unwrap();
        for _ in 0..100 {
            result = write_doc(
                &v.path(),
                &rel,
                &content,
                Some(&result.hash),
                &Actor::Editor,
            )
            .unwrap();
        }
        let elapsed = t0.elapsed();
        let on_disk = fs::read(v.root.join(&rel)).unwrap();
        assert_eq!(blake3::hash(&on_disk).to_hex().to_string(), result.hash);
        assert_eq!(on_disk.len(), content.len());
        println!(
            "1MB × 100 次写入耗时：{elapsed:?}（单次均值 {:?}）",
            elapsed / 100
        );
    }

    // ── doc.delete 写入闸门（v0.11.4，spec I9）─────────────────────────────
    // v0.11.0 引入 delete_doc 时 commands.md / commands.rs 的 description / ADR-0037
    // 三处都声称有 actor/expectedHash 闸门，实现两者皆无——外部改写后删除会静默销毁
    // 较新内容，且删除不可恢复。

    #[test]
    fn delete_removes_file_when_hash_matches() {
        let v = TempVault::new();
        fs::write(v.root.join("a.md"), b"one").unwrap();
        let hash = blake3::hash(b"one").to_hex().to_string();
        delete_doc(&v.path(), "a.md", &hash, &Actor::User).unwrap();
        assert!(!v.root.join("a.md").exists(), "hash 匹配时应物理删除");
    }

    #[test]
    fn delete_rejects_stale_hash_and_keeps_newer_content() {
        let v = TempVault::new();
        fs::write(v.root.join("a.md"), b"one").unwrap();
        let stale = blake3::hash(b"one").to_hex().to_string();
        // 外部改写（同步工具 / 另一个 Iris 窗口）
        fs::write(v.root.join("a.md"), b"two").unwrap();

        let err = delete_doc(&v.path(), "a.md", &stale, &Actor::User).unwrap_err();
        assert_eq!(err.code(), "WRITE_CONFLICT");
        assert_eq!(
            fs::read(v.root.join("a.md")).unwrap(),
            b"two",
            "冲突时不得销毁较新内容"
        );
    }

    #[test]
    fn delete_missing_file_is_doc_not_found() {
        let v = TempVault::new();
        let err = delete_doc(&v.path(), "nope.md", "0", &Actor::User).unwrap_err();
        assert_eq!(err.code(), "DOC_NOT_FOUND");
    }

    #[test]
    fn delete_rejects_non_md_and_dot_directories() {
        let v = TempVault::new();
        fs::write(v.root.join("a.txt"), b"x").unwrap();
        let hash = blake3::hash(b"x").to_hex().to_string();
        assert_eq!(
            delete_doc(&v.path(), "a.txt", &hash, &Actor::User)
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );

        fs::create_dir_all(v.root.join(".iris")).unwrap();
        fs::write(v.root.join(".iris/x.md"), b"x").unwrap();
        assert_eq!(
            delete_doc(&v.path(), ".iris/x.md", &hash, &Actor::User)
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );
    }

    #[cfg(unix)]
    #[test]
    fn delete_rejects_symlink_target() {
        let v = TempVault::new();
        let outside = TempVault::new();
        fs::write(outside.root.join("secret.md"), b"secret").unwrap();
        std::os::unix::fs::symlink(outside.root.join("secret.md"), v.root.join("link.md")).unwrap();
        let hash = blake3::hash(b"secret").to_hex().to_string();

        let err = delete_doc(&v.path(), "link.md", &hash, &Actor::User).unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
        assert_eq!(
            fs::read(outside.root.join("secret.md")).unwrap(),
            b"secret",
            "vault 外的目标不得被删除"
        );
    }

    // ── doc.saveAsset 附件写入闸门（v0.15.0 阶段 3）──────────────────────────

    #[test]
    fn asset_writes_root_doc_sibling_assets_with_generated_name() {
        let v = TempVault::new();
        fs::write(v.root.join("a.md"), "x").unwrap();
        let bytes = b"\x89PNG\r\n\x1a\nfake";
        let rel = write_asset(&v.path(), "a.md", "png", bytes, &Actor::User).unwrap();
        assert!(rel.starts_with("assets/"), "{rel}");
        assert!(rel.ends_with(".png"), "{rel}");
        let name = rel.strip_prefix("assets/").unwrap();
        let stem = name.strip_suffix(".png").unwrap();
        let (ts, rand) = stem.split_once('-').expect("文件名应为 <时间戳>-<随机>");
        assert!(!ts.is_empty() && ts.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(rand.len(), 8);
        assert!(rand.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(fs::read(v.root.join(&rel)).unwrap(), bytes);
        let leftovers: Vec<_> = fs::read_dir(v.root.join(".iris/tmp"))
            .unwrap()
            .flatten()
            .collect();
        assert!(leftovers.is_empty(), "临时文件不得残留：{leftovers:?}");
    }

    #[test]
    fn asset_writes_nested_doc_sibling_assets_and_creates_dir() {
        let v = TempVault::new();
        fs::create_dir_all(v.root.join("sub/深")).unwrap();
        fs::write(v.root.join("sub/深/a.md"), "x").unwrap();
        let rel = write_asset(&v.path(), "sub/深/a.md", "webp", b"RIFF", &Actor::User).unwrap();
        assert!(rel.starts_with("sub/深/assets/"), "{rel}");
        assert!(rel.ends_with(".webp"), "{rel}");
        assert_eq!(fs::read(v.root.join(&rel)).unwrap(), b"RIFF");
        assert!(v.root.join("sub/深/assets").is_dir());
    }

    #[test]
    fn asset_names_unique_across_calls() {
        let v = TempVault::new();
        fs::write(v.root.join("a.md"), "x").unwrap();
        let a = write_asset(&v.path(), "a.md", "png", b"a", &Actor::User).unwrap();
        let b = write_asset(&v.path(), "a.md", "png", b"b", &Actor::User).unwrap();
        assert_ne!(a, b);
        assert_eq!(fs::read(v.root.join(&a)).unwrap(), b"a");
        assert_eq!(fs::read(v.root.join(&b)).unwrap(), b"b");
    }

    #[test]
    fn asset_rejects_missing_doc_bad_ext_and_escape() {
        let v = TempVault::new();
        assert_eq!(
            write_asset(&v.path(), "nope.md", "png", b"x", &Actor::User)
                .unwrap_err()
                .code(),
            "DOC_NOT_FOUND"
        );
        fs::write(v.root.join("a.md"), "x").unwrap();
        for bad in ["exe", "PNG", "", "../png"] {
            assert_eq!(
                write_asset(&v.path(), "a.md", bad, b"x", &Actor::User)
                    .unwrap_err()
                    .code(),
                "INVALID_PARAMS",
                "{bad:?}"
            );
        }
        for bad_doc in [
            "a.txt",
            "../a.md",
            ".iris/a.md",
            "plugins/x/a.md",
            "sub/../a.md",
        ] {
            assert_eq!(
                write_asset(&v.path(), bad_doc, "png", b"x", &Actor::User)
                    .unwrap_err()
                    .code(),
                "INVALID_PATH",
                "{bad_doc}"
            );
        }
        assert!(!v.root.join("assets").exists(), "失败不得创建 assets");
    }

    #[cfg(unix)]
    #[test]
    fn asset_rejects_symlinked_assets_dir_and_doc() {
        let v = TempVault::new();
        let outside = TempVault::new();
        fs::write(v.root.join("a.md"), "x").unwrap();
        std::os::unix::fs::symlink(&outside.root, v.root.join("assets")).unwrap();
        let err = write_asset(&v.path(), "a.md", "png", b"x", &Actor::User).unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
        assert_eq!(
            fs::read_dir(&outside.root).unwrap().count(),
            0,
            "不得写出 vault"
        );

        // 文档本身是符号链接 → INVALID_PATH
        let v2 = TempVault::new();
        fs::write(outside.root.join("real.md"), "x").unwrap();
        std::os::unix::fs::symlink(outside.root.join("real.md"), v2.root.join("link.md")).unwrap();
        let err = write_asset(&v2.path(), "link.md", "png", b"x", &Actor::User).unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
    }

    #[test]
    fn asset_write_failure_leaves_no_half_file_or_temp() {
        let v = TempVault::new();
        fs::write(v.root.join("a.md"), "x").unwrap();
        set_fail_write(true);
        let err = write_asset(&v.path(), "a.md", "png", b"bytes", &Actor::User).unwrap_err();
        set_fail_write(false);
        assert!(matches!(err, CoreError::Io(_)), "{err:?}");
        let asset_count = fs::read_dir(v.root.join("assets"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        assert_eq!(asset_count, 0, "失败不得留下半截附件");
        let tmp_count = fs::read_dir(v.root.join(".iris/tmp"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        assert_eq!(tmp_count, 0, "失败不得留下临时文件");
    }

    #[test]
    fn asset_rename_failure_cleans_temp() {
        let v = TempVault::new();
        fs::write(v.root.join("a.md"), "x").unwrap();
        set_fail_rename(true);
        let err = write_asset(&v.path(), "a.md", "png", b"bytes", &Actor::User).unwrap_err();
        set_fail_rename(false);
        assert!(matches!(err, CoreError::Io(_)), "{err:?}");
        let asset_count = fs::read_dir(v.root.join("assets"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        assert_eq!(asset_count, 0);
        let tmp_count = fs::read_dir(v.root.join(".iris/tmp"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        assert_eq!(tmp_count, 0);
    }
}
