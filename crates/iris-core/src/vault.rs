//! vault 打开、扫描与文档读取。
//!
//! hash 约定（S2 复用）：blake3 对磁盘原始字节计算（BOM/行尾均在内），
//! 任何字节变化都会体现为 hash 变化，冲突检测以此为准。
//! 文本内容另做归一：去 BOM、CRLF→LF（混合行尾归一为 LF）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use walkdir::WalkDir;

use crate::error::CoreError;
use crate::path::{
    is_ignored_file_name, is_md, mtime_ms, normalize_nfc, rel_path_string, resolve_read_target,
    validate_rel_path,
};

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DocMeta {
    /// vault 相对路径（磁盘原始形式，可能为 NFD）
    pub rel_path: String,
    /// 标题 = 文件名去扩展名（NFC）
    pub title: String,
    /// JSON 传输为 number
    #[ts(type = "number")]
    pub size: u64,
    #[ts(type = "number")]
    pub mtime_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScanWarningKind {
    DuplicateNfc,
    CaseConflict,
    InvalidName,
    NonUtf8Path,
    Unreadable,
    SymlinkOutside,
    /// `iris.yaml` 的 dialect 与应用支持不一致（只读模式 / 建议迁移，spec §2.7）
    Dialect,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ScanWarning {
    pub kind: ScanWarningKind,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct VaultInfo {
    pub root: String,
    pub name: String,
    pub docs: Vec<DocMeta>,
    pub warnings: Vec<ScanWarning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum LineEnding {
    Lf,
    Crlf,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DocContent {
    pub rel_path: String,
    pub text: String,
    /// blake3（磁盘原始字节）
    pub hash: String,
    /// JSON 传输为 number
    #[ts(type = "number")]
    pub mtime_ms: i64,
    pub original_line_ending: LineEnding,
}

/// 打开的 vault 会话：读、写、命令共享同一根；不使用进程全局状态。
#[derive(Debug)]
pub struct VaultSession {
    root: PathBuf,
}

impl VaultSession {
    /// 打开并扫描 vault，返回会话与扫描结果。
    pub fn open(root: &str) -> Result<(Self, VaultInfo), CoreError> {
        let info = open_vault(root)?;
        Ok((
            Self {
                root: PathBuf::from(root),
            },
            info,
        ))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn root_string(&self) -> String {
        self.root.to_string_lossy().to_string()
    }

    pub fn read_doc(&self, rel_path: &str) -> Result<DocContent, CoreError> {
        crate::vault::read_doc(&self.root_string(), rel_path)
    }
}

/// 打开文件夹作为 vault：校验、扫描、清理过期临时文件（不写任何 .md）。
pub fn validate_root(root: &str) -> Result<(), CoreError> {
    let root_path = Path::new(root);
    let meta = std::fs::metadata(root_path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::VaultNotFound,
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    })?;
    if !meta.is_dir() {
        return Err(CoreError::NotADirectory);
    }
    Ok(())
}

pub fn open_vault(root: &str) -> Result<VaultInfo, CoreError> {
    validate_root(root)?;
    let root_path = Path::new(root);
    scan_vault(root_path)
}

fn is_skipped_dir_name(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// 扫描 vault：只收小写 `.md`，跳过 dot 目录与 node_modules，不跟随符号链接。
pub fn scan_vault(root: &Path) -> Result<VaultInfo, CoreError> {
    let root_canon = root.canonicalize().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::VaultNotFound,
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    })?;
    // 根目录必须可读；子目录/文件不可读只降级为警告
    std::fs::read_dir(root).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        std::io::ErrorKind::NotFound => CoreError::VaultNotFound,
        _ => CoreError::Io(e),
    })?;
    let mut docs: Vec<DocMeta> = Vec::new();
    let mut warnings: Vec<ScanWarning> = Vec::new();

    let walker = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 || !e.file_type().is_dir() {
                return true;
            }
            let name = e.file_name().to_string_lossy();
            // 顶层 `plugins/` 不进扫描与索引（plugins.md §4）；嵌套同名目录仍是用户内容。
            // 目录名不分大小写：大小写不敏感文件系统上 `Plugins/` 就是同一目录。
            !(is_skipped_dir_name(&name)
                || (e.depth() == 1 && crate::plugin::is_plugin_dir_name(&name)))
        });

    for entry in walker {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                warnings.push(ScanWarning {
                    kind: ScanWarningKind::Unreadable,
                    path: err
                        .path()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                    message: format!("无法访问：{err}"),
                });
                continue;
            }
        };

        if entry.file_type().is_symlink() {
            let display = rel_display(root, entry.path());
            match entry.path().canonicalize() {
                Ok(target) if target.starts_with(&root_canon) => {
                    // 指向 vault 内：不跟随（静默跳过，目标以真实路径收录）
                }
                Ok(_) => warnings.push(ScanWarning {
                    kind: ScanWarningKind::SymlinkOutside,
                    path: display,
                    message: "符号链接指向 vault 外，已跳过".to_string(),
                }),
                Err(e) => warnings.push(ScanWarning {
                    kind: ScanWarningKind::Unreadable,
                    path: display,
                    message: format!("符号链接无法解析：{e}"),
                }),
            }
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }

        let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
        let rel_str = match rel_path_string(rel) {
            Some(s) => s,
            None => {
                warnings.push(ScanWarning {
                    kind: ScanWarningKind::NonUtf8Path,
                    path: rel.display().to_string(),
                    message: "路径不是合法 UTF-8，已跳过".to_string(),
                });
                continue;
            }
        };
        // AppleDouble / `.DS_Store` 伴生文件：不读、不索引、不进清单。必须拦在 `is_md`
        // 之前——否则 `._x.md` 会先落一条 InvalidName 警告再被收走。
        if is_ignored_file_name(rel_str.rsplit('/').next().unwrap_or(&rel_str)) {
            continue;
        }
        if !is_md(&rel_str) {
            continue;
        }
        if validate_rel_path(&rel_str).is_err() {
            warnings.push(ScanWarning {
                kind: ScanWarningKind::InvalidName,
                path: rel_str.clone(),
                message: "文件名含非法字符或 Windows 保留名，Iris 不会改名".to_string(),
            });
        }

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                warnings.push(ScanWarning {
                    kind: ScanWarningKind::Unreadable,
                    path: rel_str,
                    message: format!("无法读取元数据：{e}"),
                });
                continue;
            }
        };
        let title = {
            let name = rel_str.rsplit('/').next().unwrap_or(&rel_str);
            normalize_nfc(name.strip_suffix(".md").unwrap_or(name))
        };
        docs.push(DocMeta {
            rel_path: rel_str,
            title,
            size: meta.len(),
            mtime_ms: mtime_ms(&meta),
        });
    }

    docs.sort_by(|a, b| normalize_nfc(&a.rel_path).cmp(&normalize_nfc(&b.rel_path)));
    warnings.extend(detect_conflicts(&docs));

    let name = root
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| root.display().to_string());

    Ok(VaultInfo {
        root: root.display().to_string(),
        name,
        docs,
        warnings,
    })
}

fn rel_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// 文件清单条目（S5 §4.1）：md 与常见附件；附件不进 documents/blocks。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Md,
    Attachment,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileEntry {
    pub rel_path: String,
    pub kind: FileKind,
    /// JSON 传输为 number
    #[ts(type = "number")]
    pub size: u64,
    #[ts(type = "number")]
    pub mtime_ms: i64,
    /// `tags`（multi_select）成员；附件/无 frontmatter 为空。供 `tag:` 过滤（M2 S4）。
    pub tags: Vec<String>,
}

/// 只读文件清单（S5）：独立于 documents 表；附件只列不算索引。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct FileList {
    pub entries: Vec<FileEntry>,
    /// vault 相对目录（含空目录）；不含根、dot 目录、node_modules、顶层 `plugins/`、symlink。
    pub folders: Vec<String>,
    pub warnings: Vec<ScanWarning>,
}

/// 常见附件扩展名白名单（spec §2.2「图片、PDF 等」，S5 §2）。
pub fn is_attachment(rel_path: &str) -> bool {
    let ext = rel_path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "pdf"
    )
}

/// 扫描规则与 `scan_vault` 同口径：跳过 dot 目录/node_modules、不跟随符号链接；
/// 非 UTF-8/非法名记警告但不中断列表。
pub fn list_files(root: &Path, folder: Option<&str>) -> Result<FileList, CoreError> {
    std::fs::read_dir(root).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        std::io::ErrorKind::NotFound => CoreError::VaultNotFound,
        _ => CoreError::Io(e),
    })?;
    if let Some(folder) = folder {
        // "" = 根层；其余按既有路径规范校验（含 `..`/绝对路径拒绝）。
        if !folder.is_empty() {
            crate::path::validate_rel_path(folder).map_err(|_| CoreError::InvalidPath)?;
        }
    }
    let mut entries: Vec<FileEntry> = Vec::new();
    let mut folders: Vec<String> = Vec::new();
    let mut warnings: Vec<ScanWarning> = Vec::new();

    let walker = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 || !e.file_type().is_dir() {
                return true;
            }
            let name = e.file_name().to_string_lossy();
            // 与 scan_vault 同口径：顶层 `plugins/` 不进清单（plugins.md §4），嵌套同名目录仍是用户内容。
            !(is_skipped_dir_name(&name)
                || (e.depth() == 1 && crate::plugin::is_plugin_dir_name(&name)))
        });

    for entry in walker {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                warnings.push(ScanWarning {
                    kind: ScanWarningKind::Unreadable,
                    path: err
                        .path()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                    message: format!("无法访问：{err}"),
                });
                continue;
            }
        };
        if entry.file_type().is_symlink() {
            continue;
        }
        if entry.file_type().is_dir() {
            if entry.depth() == 0 {
                continue;
            }
            let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
            if let Some(rel_str) = rel_path_string(rel) {
                folders.push(rel_str);
            }
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
        let rel_str = match rel_path_string(rel) {
            Some(s) => s,
            None => {
                warnings.push(ScanWarning {
                    kind: ScanWarningKind::NonUtf8Path,
                    path: rel.display().to_string(),
                    message: "路径不是合法 UTF-8，已跳过".to_string(),
                });
                continue;
            }
        };
        // 与 scan_vault 同口径：伴生文件在 kind 判定之前就跳过（md 与附件都跳）。
        if is_ignored_file_name(rel_str.rsplit('/').next().unwrap_or(&rel_str)) {
            continue;
        }
        let kind = if is_md(&rel_str) {
            FileKind::Md
        } else if is_attachment(&rel_str) {
            FileKind::Attachment
        } else {
            continue;
        };
        if validate_rel_path(&rel_str).is_err() {
            warnings.push(ScanWarning {
                kind: ScanWarningKind::InvalidName,
                path: rel_str.clone(),
                message: "文件名含非法字符或 Windows 保留名，Iris 不会改名".to_string(),
            });
        }
        if let Some(folder) = folder {
            let parent = rel_str.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            if parent != folder {
                continue;
            }
        }
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                warnings.push(ScanWarning {
                    kind: ScanWarningKind::Unreadable,
                    path: rel_str,
                    message: format!("无法读取元数据：{e}"),
                });
                continue;
            }
        };
        entries.push(FileEntry {
            rel_path: rel_str,
            kind,
            size: meta.len(),
            mtime_ms: mtime_ms(&meta),
            tags: Vec::new(),
        });
    }

    entries.sort_by(|a, b| normalize_nfc(&a.rel_path).cmp(&normalize_nfc(&b.rel_path)));
    folders.sort_by_key(|a| normalize_nfc(a));
    folders.dedup();
    Ok(FileList {
        entries,
        folders,
        warnings,
    })
}

/// 同目录冲突检测（纯函数）：NFC 归一后同名 → duplicate_nfc；
/// 仅大小写不同 → case_conflict。
pub fn detect_conflicts(docs: &[DocMeta]) -> Vec<ScanWarning> {
    use std::collections::BTreeMap;

    // key: (父目录 NFC, 文件名 NFC) → 成员 rel_path
    let mut nfc_groups: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
    for d in docs {
        let (parent, name) = split_parent_name(&d.rel_path);
        nfc_groups
            .entry((normalize_nfc(&parent), normalize_nfc(&name)))
            .or_default()
            .push(&d.rel_path);
    }

    let mut warnings = Vec::new();
    let mut flagged: Vec<&str> = Vec::new();
    for ((parent, name), members) in &nfc_groups {
        if members.len() > 1 {
            let others = members.join("、");
            for m in members {
                flagged.push(m);
                warnings.push(ScanWarning {
                    kind: ScanWarningKind::DuplicateNfc,
                    path: (*m).to_string(),
                    message: format!("NFC 归一后同名（{parent}/{name}）：{others}"),
                });
            }
        }
    }

    // 大小写冲突：NFC 不同但小写归一后同名
    let mut case_groups: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
    for d in docs {
        let (parent, name) = split_parent_name(&d.rel_path);
        case_groups
            .entry((
                normalize_nfc(&parent).to_lowercase(),
                normalize_nfc(&name).to_lowercase(),
            ))
            .or_default()
            .push(&d.rel_path);
    }
    for ((parent, name), members) in &case_groups {
        if members.len() <= 1 {
            continue;
        }
        // 同组内 NFC 键全同 → 已按 duplicate_nfc 上报
        let mut nfc_keys: Vec<String> = members
            .iter()
            .map(|m| {
                let (p, n) = split_parent_name(m);
                normalize_nfc(&p) + "/" + &normalize_nfc(&n)
            })
            .collect();
        nfc_keys.sort_unstable();
        nfc_keys.dedup();
        if nfc_keys.len() == 1 {
            continue;
        }
        let others = members.join("、");
        for m in members {
            if flagged.contains(m) {
                continue;
            }
            warnings.push(ScanWarning {
                kind: ScanWarningKind::CaseConflict,
                path: (*m).to_string(),
                message: format!("仅大小写不同的同名文件（{parent}/{name}）：{others}"),
            });
        }
    }
    warnings
}

fn split_parent_name(rel: &str) -> (String, String) {
    match rel.rsplit_once('/') {
        Some((p, n)) => (p.to_string(), n.to_string()),
        None => (String::new(), rel.to_string()),
    }
}

/// 读取文档：去 BOM、CRLF→LF、算 hash（原始字节）。
pub fn read_doc(root: &str, rel_path: &str) -> Result<DocContent, CoreError> {
    let real = resolve_read_target(root, rel_path)?.ok_or(CoreError::DocNotFound)?;

    let bytes = std::fs::read(&real).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::DocNotFound,
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    })?;
    let hash = blake3::hash(&bytes).to_hex().to_string();
    let raw = String::from_utf8(bytes).map_err(|_| CoreError::UnsupportedEncoding)?;
    let stripped = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);

    // 行尾：仅 \r\n → Crlf；其余（含混合）→ 归一 LF
    let lone_lf = stripped.split("\r\n").any(|part| part.contains('\n'));
    let original_line_ending = if stripped.contains("\r\n") && !lone_lf {
        LineEnding::Crlf
    } else {
        LineEnding::Lf
    };
    let text = stripped.replace("\r\n", "\n");

    let meta = std::fs::metadata(&real).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::DocNotFound,
        std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
        _ => CoreError::Io(e),
    })?;
    Ok(DocContent {
        rel_path: rel_path.to_string(),
        text,
        hash,
        mtime_ms: mtime_ms(&meta),
        original_line_ending,
    })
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

    /// 临时 vault：目录唯一，Drop 时清理；结束时恢复权限保证可删。
    struct TempVault {
        root: PathBuf,
    }

    impl TempVault {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("iris-s1-{}", unique_suffix()));
            fs::create_dir_all(&root).unwrap();
            TempVault { root }
        }
        fn path(&self) -> String {
            self.root.display().to_string()
        }
        fn write(&self, rel: &str, content: &[u8]) {
            let p = self.root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, content).unwrap();
        }
        /// 标记文件时间戳：用于 DoD 5「全程无写入」校验
        fn marker(&self) -> std::time::SystemTime {
            std::time::SystemTime::now()
        }
        fn assert_no_write_since(&self, t: std::time::SystemTime) {
            fn walk(dir: &Path, t: std::time::SystemTime, root: &Path) {
                for e in fs::read_dir(dir).unwrap() {
                    let e = e.unwrap();
                    let p = e.path();
                    // 标记物与恢复权限操作会触碰自身，跳过比较之外的都必须 <= t
                    let m = e.metadata().unwrap();
                    if m.modified().unwrap() > t {
                        panic!("扫描/读取产生了写入：{}（晚于标记）", p.display());
                    }
                    if p == root.join("marker") {
                        continue;
                    }
                    if m.is_dir() {
                        walk(&p, t, root);
                    }
                }
            }
            walk(&self.root, t, &self.root);
        }
    }

    impl Drop for TempVault {
        fn drop(&mut self) {
            // 恢复可能被测试收紧的权限，保证可清理
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fn restore(dir: &Path) {
                    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
                    if let Ok(rd) = fs::read_dir(dir) {
                        for e in rd.flatten() {
                            let p = e.path();
                            if p.is_dir() {
                                restore(&p);
                            } else {
                                let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o644));
                            }
                        }
                    }
                }
                restore(&self.root);
            }
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn scan_collects_md_and_skips_others() {
        let v = TempVault::new();
        v.write("a.md", b"# a");
        v.write("sub/b.md", b"# b");
        v.write("c.txt", b"x");
        v.write(".iris/index.sqlite3", b"x");
        v.write(".git/config", b"x");
        v.write(".hidden/x.md", b"x");
        v.write("node_modules/pkg/x.md", b"x");
        v.write(".dot-file.md", b"x"); // dot 文件（非目录）按计划收录

        let info = scan_vault(Path::new(&v.path())).unwrap();
        let rels: Vec<&str> = info.docs.iter().map(|d| d.rel_path.as_str()).collect();
        assert_eq!(rels, vec![".dot-file.md", "a.md", "sub/b.md"]);
    }

    /// AppleDouble（`._*`）与 `.DS_Store` 一律不收；`._` 之外的 dot 文件仍收。
    #[test]
    fn scan_skips_appledouble_and_ds_store() {
        let v = TempVault::new();
        v.write("a.md", b"# a");
        // AppleDouble 文件头（magic 0x00051607），非 UTF-8
        v.write("._a.md", b"\x00\x05\x16\x07");
        v.write("sub/._b.md", b"\x00\x05\x16\x07");
        v.write(".DS_Store", b"x");
        v.write(".dot-file.md", b"x");

        let info = scan_vault(Path::new(&v.path())).unwrap();
        let rels: Vec<&str> = info.docs.iter().map(|d| d.rel_path.as_str()).collect();
        assert_eq!(rels, vec![".dot-file.md", "a.md"]);
    }

    #[test]
    fn list_files_skips_appledouble_and_ds_store() {
        let v = TempVault::new();
        v.write("a.md", b"# a");
        v.write("assets/fig.png", b"png");
        v.write("._a.md", b"\x00\x05\x16\x07");
        v.write("assets/._fig.png", b"\x00\x05\x16\x07");
        v.write(".DS_Store", b"x");

        let list = list_files(Path::new(&v.path()), None).unwrap();
        let paths: Vec<&str> = list.entries.iter().map(|e| e.rel_path.as_str()).collect();
        assert_eq!(paths, vec!["a.md", "assets/fig.png"]);
        // 伴生文件不产生任何警告（它们不是「读取失败」，是按口径无视）
        assert!(list.warnings.is_empty(), "{:?}", list.warnings);
    }

    #[test]
    fn scan_nested_sorts_by_nfc_rel_path() {
        let v = TempVault::new();
        v.write("b/z.md", b"");
        v.write("a.md", b"");
        v.write("a/a.md", b"");
        let info = scan_vault(Path::new(&v.path())).unwrap();
        let rels: Vec<&str> = info.docs.iter().map(|d| d.rel_path.as_str()).collect();
        assert_eq!(rels, vec!["a.md", "a/a.md", "b/z.md"]);
    }

    #[test]
    fn title_strips_only_one_md_suffix() {
        let v = TempVault::new();
        v.write("a.md.md", b"");
        v.write("notes.md", b"");
        let info = scan_vault(Path::new(&v.path())).unwrap();
        let by_rel: std::collections::HashMap<&str, &str> = info
            .docs
            .iter()
            .map(|d| (d.rel_path.as_str(), d.title.as_str()))
            .collect();
        assert_eq!(by_rel["a.md.md"], "a.md");
        assert_eq!(by_rel["notes.md"], "notes");
    }

    #[test]
    fn open_vault_rejects_missing_and_non_dir() {
        let v = TempVault::new();
        v.write("a.md", b"");

        let err = open_vault(&format!("{}/nope", v.path())).unwrap_err();
        assert_eq!(err.code(), "VAULT_NOT_FOUND");

        let err = open_vault(&format!("{}/a.md", v.path())).unwrap_err();
        assert_eq!(err.code(), "NOT_A_DIRECTORY");
    }

    #[test]
    fn empty_vault_is_ok() {
        let v = TempVault::new();
        let info = open_vault(&v.path()).unwrap();
        assert!(info.docs.is_empty());
        assert!(info.warnings.is_empty());
    }

    // 非法名（`a<b>.md` / `CON.md`）在 Windows 上根本无法创建（OS 报 InvalidFilename），
    // 夹具不成立，故只在 Unix 上跑；命令层的非法名拒绝见 tests/paths.rs item8b。
    #[cfg(unix)]
    #[test]
    fn invalid_name_warned_but_collected() {
        let v = TempVault::new();
        v.write("a<b>.md", b"x");
        v.write("CON.md", b"x");
        v.write("ok.md", b"x");
        let info = scan_vault(Path::new(&v.path())).unwrap();
        assert_eq!(info.docs.len(), 3);
        let invalid: Vec<_> = info
            .warnings
            .iter()
            .filter(|w| w.kind == ScanWarningKind::InvalidName)
            .collect();
        assert_eq!(invalid.len(), 2);
    }

    #[test]
    fn detect_conflicts_nfc_and_case() {
        let mk = |rel: &str| DocMeta {
            rel_path: rel.to_string(),
            title: String::new(),
            size: 0,
            mtime_ms: 0,
        };
        // NFC/NFD 同名（同目录）：纯函数检测（APFS 上无法同时创建两者）
        let nfc_name = "caf\u{e9}.md";
        let nfd_name = "cafe\u{301}.md";
        let warnings = detect_conflicts(&[mk(nfc_name), mk(nfd_name)]);
        assert_eq!(warnings.len(), 2);
        assert!(
            warnings
                .iter()
                .all(|w| w.kind == ScanWarningKind::DuplicateNfc)
        );

        // 仅大小写不同
        let warnings = detect_conflicts(&[mk("A.md"), mk("a.md")]);
        assert_eq!(warnings.len(), 2);
        assert!(
            warnings
                .iter()
                .all(|w| w.kind == ScanWarningKind::CaseConflict)
        );

        // 不同目录同名不算冲突
        let warnings = detect_conflicts(&[mk("x/a.md"), mk("y/a.md")]);
        assert!(warnings.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_path_warned_not_fatal() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let v = TempVault::new();
        v.write("ok.md", b"ok");
        let bad = v.root.join(OsStr::from_bytes(b"bad\xff.md"));
        if fs::write(&bad, b"x").is_err() {
            // macOS（APFS）强制文件名为合法 UTF-8，无法构造该场景；
            // 该分支面向可出现非 UTF-8 路径的文件系统（如 Linux），此处仅验证不崩溃。
            let info = scan_vault(Path::new(&v.path())).unwrap();
            assert_eq!(info.docs.len(), 1);
            return;
        }

        let info = scan_vault(Path::new(&v.path())).unwrap();
        assert_eq!(info.docs.len(), 1);
        assert!(
            info.warnings
                .iter()
                .any(|w| w.kind == ScanWarningKind::NonUtf8Path)
        );
    }

    #[test]
    fn file_list_includes_md_and_attachments_skips_hidden() {
        let v = TempVault::new();
        v.write("a.md", b"a");
        v.write("assets/fig.png", b"png");
        v.write("assets/paper.pdf", b"pdf");
        v.write("assets/anim.webp", b"webp");
        v.write("notes.txt", b"txt");
        v.write(".hidden/x.md", b"x");
        v.write("node_modules/y.md", b"y");
        std::fs::create_dir_all(v.root.join("empty")).unwrap();
        let list = list_files(Path::new(&v.path()), None).unwrap();
        let paths: Vec<&str> = list.entries.iter().map(|e| e.rel_path.as_str()).collect();
        assert!(paths.contains(&"a.md"), "{paths:?}");
        assert!(paths.contains(&"assets/fig.png"), "{paths:?}");
        assert!(paths.contains(&"assets/paper.pdf"), "{paths:?}");
        assert!(paths.contains(&"assets/anim.webp"), "{paths:?}");
        assert!(!paths.iter().any(|p| p.ends_with(".txt")), "非白名单不列");
        assert!(!paths.iter().any(|p| p.contains("hidden")), "dot 目录跳过");
        assert!(!paths.iter().any(|p| p.contains("node_modules")));
        let png = list
            .entries
            .iter()
            .find(|e| e.rel_path == "assets/fig.png")
            .unwrap();
        assert_eq!(png.kind, FileKind::Attachment);
        assert_eq!(png.size, 3);
        assert!(png.mtime_ms > 0, "文件 mtime 应可排序");
        assert!(
            list.folders.contains(&"assets".to_string()),
            "{:?}",
            list.folders
        );
        assert!(list.folders.contains(&"empty".to_string()), "空目录可见");
        assert!(!list.folders.iter().any(|p| p.contains("hidden")));
        assert!(!list.folders.iter().any(|p| p.contains("node_modules")));
        // folder 过滤：只列该目录直接文件
        let assets = list_files(Path::new(&v.path()), Some("assets")).unwrap();
        assert_eq!(assets.entries.len(), 3);
        assert!(
            assets
                .entries
                .iter()
                .all(|e| e.rel_path.starts_with("assets/"))
        );
        let root_level = list_files(Path::new(&v.path()), Some("")).unwrap();
        assert_eq!(
            root_level
                .entries
                .iter()
                .map(|e| e.rel_path.as_str())
                .collect::<Vec<_>>(),
            vec!["a.md"]
        );
    }

    #[test]
    fn attachments_do_not_enter_documents_or_blocks() {
        let v = TempVault::new();
        v.write("a.md", "# A\n\n正文\n".as_bytes());
        v.write("assets/fig.png", b"png");
        let info = scan_vault(Path::new(&v.path())).unwrap();
        assert_eq!(info.docs.len(), 1, "附件不进 documents");
        let list = list_files(Path::new(&v.path()), None).unwrap();
        assert_eq!(list.entries.len(), 2);
        let mut idx = crate::index::Indexer::open(Path::new(&v.path())).unwrap();
        let outcome = idx.rebuild(Path::new(&v.path()), &mut |_, _| {}).unwrap();
        assert_eq!(outcome.docs, 1);
        assert_eq!(idx.doc_list().unwrap().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn file_list_skips_symlinks_and_never_escalates() {
        let v = TempVault::new();
        v.write("a.md", b"a");
        v.write("real.png", b"png");
        std::os::unix::fs::symlink(v.root.join("real.png"), v.root.join("alias.png")).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", v.root.join("evil.png")).unwrap();
        let list = list_files(Path::new(&v.path()), None).unwrap();
        let paths: Vec<&str> = list.entries.iter().map(|e| e.rel_path.as_str()).collect();
        assert!(paths.contains(&"real.png"));
        assert!(!paths.contains(&"alias.png"), "symlink 不列出");
        assert!(
            !paths.contains(&"evil.png"),
            "vault 外 symlink 不列出/不越界"
        );
    }

    // `bad:name.png` 在 Windows 上会被 NTFS 当成备用数据流（文件 `bad` + 流 `name.png`），
    // 夹具语义不成立，故只在 Unix 上跑；平台无关的「越界 folder 拒绝」拆到下一个用例。
    #[cfg(unix)]
    #[test]
    fn file_list_warns_on_illegal_names_but_continues() {
        let v = TempVault::new();
        v.write("ok.md", b"ok");
        v.write("bad:name.png", b"png");
        let list = list_files(Path::new(&v.path()), None).unwrap();
        let paths: Vec<&str> = list.entries.iter().map(|e| e.rel_path.as_str()).collect();
        assert!(paths.contains(&"ok.md"));
        assert!(paths.contains(&"bad:name.png"), "非法名仍列出");
        assert!(
            list.warnings
                .iter()
                .any(|w| w.kind == ScanWarningKind::InvalidName && w.path == "bad:name.png")
        );
    }

    /// 越界 folder 参数必须拒绝（平台无关；v0.6.2 从上面用例拆出，Windows 也能跑）。
    #[test]
    fn file_list_rejects_parent_escape_folder() {
        let v = TempVault::new();
        v.write("ok.md", b"ok");
        assert_eq!(
            list_files(Path::new(&v.path()), Some("../x"))
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );
    }

    #[test]
    fn file_list_reflects_directory_rename() {
        let v = TempVault::new();
        v.write("old/a.md", b"a");
        v.write("old/fig.png", b"png");
        let before = list_files(Path::new(&v.path()), None).unwrap();
        assert_eq!(before.entries.len(), 2);
        fs::rename(v.root.join("old"), v.root.join("new")).unwrap();
        let after = list_files(Path::new(&v.path()), None).unwrap();
        let paths: Vec<&str> = after.entries.iter().map(|e| e.rel_path.as_str()).collect();
        assert!(paths.contains(&"new/a.md"), "{paths:?}");
        assert!(paths.contains(&"new/fig.png"), "{paths:?}");
        assert!(!paths.iter().any(|p| p.starts_with("old/")));
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_dir_warned_not_fatal() {
        use std::os::unix::fs::PermissionsExt;

        let v = TempVault::new();
        v.write("ok.md", b"ok");
        v.write("locked/x.md", b"x");
        fs::set_permissions(v.root.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();

        let info = scan_vault(Path::new(&v.path())).unwrap();
        assert!(info.docs.iter().any(|d| d.rel_path == "ok.md"));
        assert!(
            info.warnings
                .iter()
                .any(|w| w.kind == ScanWarningKind::Unreadable)
        );
    }

    #[cfg(unix)]
    #[test]
    fn open_vault_on_unreadable_root_fails_clearly() {
        use std::os::unix::fs::PermissionsExt;

        let v = TempVault::new();
        v.write("ok.md", b"ok");
        fs::set_permissions(&v.root, fs::Permissions::from_mode(0o000)).unwrap();
        let err = open_vault(&v.path()).unwrap_err();
        assert_eq!(err.code(), "PERMISSION_DENIED");
    }

    #[test]
    fn read_doc_normalizes_bom_and_crlf() {
        let v = TempVault::new();
        v.write("bom.md", "\u{FEFF}line1\r\nline2\r\n".as_bytes());
        let doc = read_doc(&v.path(), "bom.md").unwrap();
        assert_eq!(doc.text, "line1\nline2\n");
        assert_eq!(doc.original_line_ending, LineEnding::Crlf);

        v.write("mixed.md", b"a\r\nb\nc");
        let doc = read_doc(&v.path(), "mixed.md").unwrap();
        assert_eq!(doc.text, "a\nb\nc");
        assert_eq!(doc.original_line_ending, LineEnding::Lf);

        v.write("lf.md", b"a\nb");
        let doc = read_doc(&v.path(), "lf.md").unwrap();
        assert_eq!(doc.original_line_ending, LineEnding::Lf);
    }

    #[test]
    fn read_doc_hash_is_over_raw_bytes() {
        let v = TempVault::new();
        v.write("x.md", b"abc");
        let doc = read_doc(&v.path(), "x.md").unwrap();
        assert_eq!(doc.hash, blake3::hash(b"abc").to_hex().to_string());
    }

    #[test]
    fn read_doc_errors_are_specific() {
        let v = TempVault::new();
        v.write("ok.md", b"ok");
        assert_eq!(
            read_doc(&v.path(), "missing.md").unwrap_err().code(),
            "DOC_NOT_FOUND"
        );
        assert_eq!(
            read_doc(&v.path(), "../x.md").unwrap_err().code(),
            "INVALID_PATH"
        );
    }

    #[test]
    fn read_doc_rejects_non_utf8_content() {
        let v = TempVault::new();
        v.write("bin.md", &[0xff, 0xfe, 0x00]);
        assert_eq!(
            read_doc(&v.path(), "bin.md").unwrap_err().code(),
            "UNSUPPORTED_ENCODING"
        );
    }

    #[cfg(unix)]
    #[test]
    fn read_doc_refuses_symlink_escape() {
        let v = TempVault::new();
        v.write("ok.md", b"ok");
        let outside = TempVault::new();
        outside.write("secret.md", b"secret");
        std::os::unix::fs::symlink(outside.root.join("secret.md"), v.root.join("escape.md"))
            .unwrap();

        assert_eq!(
            read_doc(&v.path(), "escape.md").unwrap_err().code(),
            "INVALID_PATH"
        );
        // 扫描时符号链接指向 vault 外 → 警告且不收录
        let info = scan_vault(Path::new(&v.path())).unwrap();
        assert!(!info.docs.iter().any(|d| d.rel_path == "escape.md"));
        assert!(
            info.warnings
                .iter()
                .any(|w| w.kind == ScanWarningKind::SymlinkOutside)
        );
    }

    #[test]
    fn scan_and_read_do_not_write() {
        let v = TempVault::new();
        v.write("a.md", b"# a");
        v.write("sub/b.md", b"# b");
        fs::write(v.root.join("marker"), b"").unwrap();
        let t = v.marker();
        std::thread::sleep(std::time::Duration::from_millis(20));

        let info = scan_vault(Path::new(&v.path())).unwrap();
        for d in &info.docs {
            read_doc(&v.path(), &d.rel_path).unwrap();
        }
        v.assert_no_write_since(t);
    }

    #[test]
    fn session_open_then_read() {
        let v = TempVault::new();
        v.write("a.md", b"hello");
        let (session, info) = VaultSession::open(&v.path()).unwrap();
        assert_eq!(info.docs.len(), 1);
        let doc = session.read_doc("a.md").unwrap();
        assert_eq!(doc.text, "hello");
    }

    /// ts-rs 导出 vault 类型到前端绑定目录。
    #[test]
    fn export_ts_bindings() {
        use ts_rs::TS;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        DocMeta::export_all_to(&dir).unwrap();
        FileEntry::export_all_to(&dir).unwrap();
        FileKind::export_all_to(&dir).unwrap();
        FileList::export_all_to(&dir).unwrap();
        ScanWarningKind::export_all_to(&dir).unwrap();
        ScanWarning::export_all_to(&dir).unwrap();
        VaultInfo::export_all_to(&dir).unwrap();
        LineEnding::export_all_to(&dir).unwrap();
        DocContent::export_all_to(&dir).unwrap();
    }

    #[test]
    #[ignore = "性能预算在 S5 显式测量；并行测试下不作为门禁"]
    fn perf_scan_2k_files() {
        let v = TempVault::new();
        for i in 0..2000 {
            let dir = format!("d{:02}", i % 20);
            v.write(
                &format!("{dir}/note-{i}.md"),
                format!("# note {i}").as_bytes(),
            );
        }
        let t0 = std::time::Instant::now();
        let info = scan_vault(Path::new(&v.path())).unwrap();
        let elapsed = t0.elapsed();
        assert_eq!(info.docs.len(), 2000);
        println!("2k 文件扫描耗时：{elapsed:?}");
        assert!(
            elapsed < std::time::Duration::from_millis(500),
            "2k 扫描超预算（500ms）：{elapsed:?}"
        );
    }
}

#[cfg(test)]
mod plugins_exclusion_tests {
    use super::*;
    use std::fs;

    /// 顶层 `plugins/` 不进扫描（plugins.md §4）；嵌套同名目录仍是用户内容。
    #[test]
    fn scan_skips_top_level_plugins_dir_only() {
        let root = std::env::temp_dir().join(format!(
            "iris-scan-plugins-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("plugins/com.example.alpha")).unwrap();
        fs::write(
            root.join("plugins/com.example.alpha/readme.md"),
            b"# plugin",
        )
        .unwrap();
        fs::create_dir_all(root.join("notes/plugins")).unwrap();
        fs::write(root.join("notes/plugins/keep.md"), b"# keep").unwrap();
        fs::write(root.join("a.md"), b"# a").unwrap();

        let info = scan_vault(&root).unwrap();
        let rels: Vec<&str> = info.docs.iter().map(|d| d.rel_path.as_str()).collect();
        assert!(rels.contains(&"a.md"));
        assert!(rels.contains(&"notes/plugins/keep.md"), "{rels:?}");
        assert!(
            !rels.iter().any(|r| r.starts_with("plugins/")),
            "顶层 plugins/ 不得进扫描：{rels:?}"
        );
        // 目录名不分大小写：大小写不敏感文件系统上 `Plugins/` 就是同一目录。
        let mixed =
            std::env::temp_dir().join(format!("iris-scan-plugins-mixed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&mixed);
        fs::create_dir_all(mixed.join("Plugins/com.example.alpha")).unwrap();
        fs::write(
            mixed.join("Plugins/com.example.alpha/readme.md"),
            b"# readme",
        )
        .unwrap();
        let mixed_info = scan_vault(&mixed).unwrap();
        assert!(
            mixed_info
                .docs
                .iter()
                .all(|d| !d.rel_path.to_ascii_lowercase().starts_with("plugins/")),
            "顶层 Plugins/ 同样不得进扫描：{:?}",
            mixed_info.docs
        );
        let _ = fs::remove_dir_all(&mixed);
        let _ = fs::remove_dir_all(&root);
    }
}
