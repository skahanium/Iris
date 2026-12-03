//! 视图本地状态（M2 S3，ADR-0014）：列宽/排序落 `<vault>/.iris/view_state.json`。
//!
//! 这是**可丢弃的本地状态**（铁律 1）：文件缺失/坏 JSON/schema 不符一律回默认，
//! 下一次写入重建为合法 JSON；绝不写 vault 文档或视图笔记。
//! `.iris` 是应用缓存目录：不跟随符号链接，写入走临时文件 + rename。

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;
use crate::path::{is_md, validate_link_rel};

pub const STATE_VERSION: u32 = 1;
pub const COLUMN_MIN: u32 = 60;
pub const COLUMN_MAX: u32 = 800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ViewSort {
    pub field: String,
    pub dir: SortDir,
}

/// 折叠态（spec v0.29）：查询摘要折叠。`query: true` = 折叠（屏 7 默认）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ViewCollapse {
    pub query: bool,
}

impl Default for ViewCollapse {
    fn default() -> Self {
        Self { query: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
pub struct ViewLocalState {
    /// 列名 → 宽度（px）。
    pub columns: BTreeMap<String, u32>,
    /// 本地排序；`null` = 回到文件 `sort` 子句顺序。
    pub sort: Option<ViewSort>,
    /// 查询摘要折叠态；缺省 = 默认（折叠）。
    #[serde(default)]
    pub collapse: ViewCollapse,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ViewStateStore {
    pub version: u32,
    pub views: BTreeMap<String, ViewLocalState>,
}

impl Default for ViewStateStore {
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            views: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ViewStatePatch {
    pub columns: Option<BTreeMap<String, u32>>,
    pub sort: Option<ViewSort>,
    /// 清除本地排序（回到文件 sort）；与 `sort` 同时出现时 clear 优先，视为非法
    /// 由命令层拒绝。
    pub clear_sort: bool,
    /// 查询摘要折叠态（整对象替换）。
    pub collapse: Option<ViewCollapse>,
}

fn valid_field(field: &str) -> bool {
    let mut chars = field.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    // 与 DSL `parse_field` 同宽：Unicode 字母/`_` 开头，其余 Unicode 字母/数字/`_`/`.`（spec v0.29）
    field.chars().count() <= 128
        && (first.is_alphabetic() || first == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '.')
}

fn valid_view_path(path: &str) -> bool {
    !path.is_empty() && is_md(path) && validate_link_rel(path).is_ok()
}

fn clamp_width(width: u32) -> u32 {
    width.clamp(COLUMN_MIN, COLUMN_MAX)
}

fn sanitize(mut store: ViewStateStore) -> ViewStateStore {
    store.version = STATE_VERSION;
    store.views.retain(|path, _| valid_view_path(path));
    for state in store.views.values_mut() {
        state.columns.retain(|field, _| valid_field(field));
        for width in state.columns.values_mut() {
            *width = clamp_width(*width);
        }
        if let Some(sort) = &state.sort
            && !valid_field(&sort.field)
        {
            state.sort = None;
        }
    }
    store.views.retain(|_, state| {
        !state.columns.is_empty()
            || state.sort.is_some()
            || state.collapse != ViewCollapse::default()
    });
    store
}

fn state_path(root: &Path) -> PathBuf {
    root.join(".iris").join("view_state.json")
}

/// 读本地状态：文件缺失、坏 JSON、版本不符都回默认（可丢弃）。
/// `.iris` 或其状态文件是符号链接时不跟随，按默认处理。
pub fn read_store(root: &Path) -> ViewStateStore {
    let dir = root.join(".iris");
    if fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return ViewStateStore::default();
    }
    let file = state_path(root);
    if fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_symlink()) {
        return ViewStateStore::default();
    }
    let Ok(text) = fs::read_to_string(file) else {
        return ViewStateStore::default();
    };
    let Ok(store) = serde_json::from_str::<ViewStateStore>(&text) else {
        return ViewStateStore::default();
    };
    if store.version != STATE_VERSION {
        return ViewStateStore::default();
    }
    sanitize(store)
}

/// 确保 `.iris` 是可写目录且不是符号链接；缺失时创建。
fn ensure_iris_dir(root: &Path) -> Result<PathBuf, CoreError> {
    let dir = root.join(".iris");
    match fs::symlink_metadata(&dir) {
        Ok(meta) if meta.file_type().is_symlink() => return Err(CoreError::PermissionDenied),
        Ok(meta) if !meta.is_dir() => {
            return Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                "`.iris` 不是目录",
            )));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(&dir)?;
        }
        Err(e) => return Err(CoreError::Io(e)),
    }
    Ok(dir)
}

/// 原子写本地状态：临时文件 → rename；失败清理临时文件。
pub fn write_store(root: &Path, store: &ViewStateStore) -> Result<(), CoreError> {
    let dir = ensure_iris_dir(root)?;
    let file = dir.join("view_state.json");
    if let Ok(meta) = fs::symlink_metadata(&file)
        && meta.file_type().is_symlink()
    {
        return Err(CoreError::PermissionDenied);
    }
    let clean = sanitize(store.clone());
    let mut json =
        serde_json::to_vec_pretty(&clean).map_err(|e| CoreError::Internal(e.to_string()))?;
    json.push(b'\n');
    let tmp = dir.join(format!("view_state.json.tmp.{}", std::process::id()));
    let write = || -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
        Ok(())
    };
    if let Err(e) = write() {
        let _ = fs::remove_file(&tmp);
        return Err(CoreError::Io(e));
    }
    #[cfg(windows)]
    {
        // Windows rename 不覆盖已存在目标；本地状态是缓存，先删后换。
        if file.exists() {
            if let Err(e) = fs::remove_file(&file) {
                let _ = fs::remove_file(&tmp);
                return Err(CoreError::Io(e));
            }
        }
    }
    if let Err(e) = fs::rename(&tmp, &file) {
        let _ = fs::remove_file(&tmp);
        return Err(CoreError::Io(e));
    }
    Ok(())
}

/// 合并单视图补丁并写盘；返回更新后的完整 store。
pub fn update_store(
    root: &Path,
    view_path: &str,
    patch: ViewStatePatch,
) -> Result<ViewStateStore, CoreError> {
    if !valid_view_path(view_path) {
        return Err(CoreError::InvalidPath);
    }
    if patch.clear_sort && patch.sort.is_some() {
        return Err(CoreError::InvalidParams);
    }
    let mut store = read_store(root);
    let entry = store.views.entry(view_path.to_string()).or_default();
    if let Some(columns) = patch.columns {
        for (field, width) in columns {
            // 列名非法必须报错，不静默丢弃（commands 冻结 / spec v0.29）。
            if !valid_field(&field) {
                return Err(CoreError::InvalidParams);
            }
            entry.columns.insert(field, clamp_width(width));
        }
    }
    if patch.clear_sort {
        entry.sort = None;
    } else if let Some(sort) = patch.sort {
        if !valid_field(&sort.field) {
            return Err(CoreError::InvalidParams);
        }
        entry.sort = Some(sort);
    }
    if let Some(collapse) = patch.collapse {
        entry.collapse = collapse;
    }
    let is_default = entry.columns.is_empty()
        && entry.sort.is_none()
        && entry.collapse == ViewCollapse::default();
    if is_default {
        store.views.remove(view_path);
    }
    store.version = STATE_VERSION;
    write_store(root, &store)?;
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "iris-view-state-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn sort(field: &str, dir: SortDir) -> ViewSort {
        ViewSort {
            field: field.to_string(),
            dir,
        }
    }

    #[test]
    fn missing_and_corrupt_files_fall_back_to_default() {
        let root = temp_root("default");
        assert_eq!(read_store(&root), ViewStateStore::default());

        fs::create_dir_all(root.join(".iris")).unwrap();
        fs::write(root.join(".iris/view_state.json"), b"{not json").unwrap();
        assert_eq!(read_store(&root), ViewStateStore::default());

        fs::write(
            root.join(".iris/view_state.json"),
            br#"{"version":99,"views":{"a.md":{"columns":{"x":100},"sort":null}}}"#,
        )
        .unwrap();
        assert_eq!(read_store(&root), ViewStateStore::default());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn update_merges_columns_and_sort_then_clear() {
        let root = temp_root("merge");
        let mut columns = BTreeMap::new();
        columns.insert("title".to_string(), 220);
        columns.insert("rating".to_string(), 9999);
        let store = update_store(
            &root,
            "文献库.md",
            ViewStatePatch {
                columns: Some(columns),
                sort: Some(sort("rating", SortDir::Desc)),
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap();
        let state = &store.views["文献库.md"];
        assert_eq!(state.columns["title"], 220);
        assert_eq!(state.columns["rating"], COLUMN_MAX, "宽度钳制");
        assert_eq!(state.sort, Some(sort("rating", SortDir::Desc)));

        // 只改列宽：排序保留。
        let mut columns = BTreeMap::new();
        columns.insert("title".to_string(), 180);
        let store = update_store(
            &root,
            "文献库.md",
            ViewStatePatch {
                columns: Some(columns),
                sort: None,
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap();
        assert_eq!(store.views["文献库.md"].columns["title"], 180);
        assert_eq!(
            store.views["文献库.md"].sort,
            Some(sort("rating", SortDir::Desc))
        );

        // clearSort：回到文件顺序。
        let store = update_store(
            &root,
            "文献库.md",
            ViewStatePatch {
                columns: None,
                sort: None,
                clear_sort: true,
                collapse: None,
            },
        )
        .unwrap();
        assert_eq!(store.views["文献库.md"].sort, None);
        let on_disk = read_store(&root);
        assert_eq!(on_disk, store);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn invalid_paths_fields_and_sort_conflicts_are_rejected_or_filtered() {
        let root = temp_root("invalid");
        assert_eq!(
            update_store(&root, "", ViewStatePatch::default())
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );
        assert_eq!(
            update_store(&root, "../a.md", ViewStatePatch::default())
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );
        assert_eq!(
            update_store(&root, "a.txt", ViewStatePatch::default())
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );

        // 列名非法必须报错，不静默丢弃（spec v0.29 / commands 冻结）。
        let mut columns = BTreeMap::new();
        columns.insert("bad field".to_string(), 100);
        columns.insert("title".to_string(), 10);
        assert_eq!(
            update_store(
                &root,
                "a.md",
                ViewStatePatch {
                    columns: Some(columns),
                    sort: None,
                    clear_sort: false,
                    collapse: None,
                },
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );

        // 合法列名 + 越界宽度：钳制到区间（读盘清理口径）。
        let mut columns = BTreeMap::new();
        columns.insert("title".to_string(), 10);
        columns.insert("作者".to_string(), 2000);
        let store = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: Some(columns),
                sort: None,
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap();
        assert_eq!(store.views["a.md"].columns["title"], COLUMN_MIN);
        assert_eq!(store.views["a.md"].columns["作者"], COLUMN_MAX);

        assert_eq!(
            update_store(
                &root,
                "a.md",
                ViewStatePatch {
                    columns: None,
                    sort: Some(sort("bad field", SortDir::Asc)),
                    clear_sort: false,
                    collapse: None,
                },
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            update_store(
                &root,
                "a.md",
                ViewStatePatch {
                    columns: None,
                    sort: Some(sort("title", SortDir::Asc)),
                    clear_sort: true,
                    collapse: None,
                },
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn empty_entry_is_removed() {
        let root = temp_root("empty");
        let store = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: None,
                sort: Some(sort("title", SortDir::Asc)),
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap();
        assert!(store.views.contains_key("a.md"));
        let store = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: None,
                sort: None,
                clear_sort: true,
                collapse: None,
            },
        )
        .unwrap();
        assert!(!store.views.contains_key("a.md"));
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_iris_dir_is_rejected() {
        use std::os::unix::fs::symlink;
        let root = temp_root("symlink");
        let outside = temp_root("symlink-outside");
        symlink(&outside, root.join(".iris")).unwrap();
        let err = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: None,
                sort: Some(sort("title", SortDir::Asc)),
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap_err();
        assert_eq!(err.code(), "PERMISSION_DENIED");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn deleted_state_rebuilds_from_default() {
        let root = temp_root("rebuild");
        let mut columns = BTreeMap::new();
        columns.insert("title".to_string(), 240);
        update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: Some(columns),
                sort: None,
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap();
        fs::remove_file(root.join(".iris/view_state.json")).unwrap();
        assert_eq!(read_store(&root), ViewStateStore::default());
        let mut columns = BTreeMap::new();
        columns.insert("title".to_string(), 260);
        let store = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: Some(columns),
                sort: None,
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap();
        assert_eq!(read_store(&root), store);
        assert_eq!(store.views["a.md"].columns["title"], 260);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn deleted_iris_dir_rebuilds_from_default() {
        // 铁律 1：删整个 `.iris/` 后本地状态可重建，vault 文档零变化。
        let root = temp_root("iris-dir");
        fs::write(root.join("a.md"), "---\ntype: note\n---\nhi\n").unwrap();
        let before = fs::read(root.join("a.md")).unwrap();
        let mut columns = BTreeMap::new();
        columns.insert("作者".to_string(), 300);
        update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: Some(columns),
                sort: None,
                clear_sort: false,
                collapse: Some(ViewCollapse { query: false }),
            },
        )
        .unwrap();
        assert!(root.join(".iris/view_state.json").exists());
        fs::remove_dir_all(root.join(".iris")).unwrap();
        assert_eq!(read_store(&root), ViewStateStore::default());
        let store = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: Some(BTreeMap::from([("title".to_string(), 200)])),
                sort: None,
                clear_sort: false,
                collapse: None,
            },
        )
        .unwrap();
        assert_eq!(store.views["a.md"].columns["title"], 200);
        assert_eq!(fs::read(root.join("a.md")).unwrap(), before);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn collapse_persists_and_reset_entry_removed() {
        let root = temp_root("collapse");
        // 展开查询摘要（query=false）应持久化为非默认状态。
        let store = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: None,
                sort: None,
                clear_sort: false,
                collapse: Some(ViewCollapse { query: false }),
            },
        )
        .unwrap();
        assert!(!store.views["a.md"].collapse.query);
        assert!(!read_store(&root).views["a.md"].collapse.query);
        // 改回默认折叠且无列宽/排序 → 条目移除。
        let store = update_store(
            &root,
            "a.md",
            ViewStatePatch {
                columns: None,
                sort: None,
                clear_sort: false,
                collapse: Some(ViewCollapse { query: true }),
            },
        )
        .unwrap();
        assert!(store.views.is_empty(), "{store:?}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn read_store_sanitizes_bad_keys_and_clamps_widths() {
        // 读盘清理：坏键丢弃、越界钳制、缺 collapse 回默认（不报错）。
        let root = temp_root("sanitize");
        fs::create_dir_all(root.join(".iris")).unwrap();
        fs::write(
            root.join(".iris/view_state.json"),
            r#"{"version":1,"views":{"a.md":{"columns":{"bad field":100,"title":10,"作者":9000},"sort":{"field":"title","dir":"asc"}}}}"#,
        )
        .unwrap();
        let store = read_store(&root);
        let st = &store.views["a.md"];
        assert!(!st.columns.contains_key("bad field"));
        assert_eq!(st.columns["title"], COLUMN_MIN);
        assert_eq!(st.columns["作者"], COLUMN_MAX);
        assert_eq!(st.collapse, ViewCollapse::default());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn ts_bindings_export() {
        use ts_rs::TS as _;
        let dir =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        SortDir::export_all_to(&dir).unwrap();
        ViewSort::export_all_to(&dir).unwrap();
        ViewLocalState::export_all_to(&dir).unwrap();
        ViewStateStore::export_all_to(&dir).unwrap();
    }
}
