//! 插件文件网关（M6-8E，`docs/plugins.md` §3「方法面」）。
//!
//! 固定方法面：`fs.read / fs.list / fs.links / fs.backlinks`、`ext.get / ext.set / ext.remove`、
//! `data.list|read|write|delete`、`cache.list|read|write|delete`。这些方法**不是公共命令**：
//! 不进 `commands::registry`、`command_list` 不含；宿主在注册表查找之前按 [`is_method`]
//! 分派，未知方法仍按 `INVALID_COMMAND` 拒绝。
//!
//! 每次调用现场准入（`plugin::admit`），缺能力在路径校验与 IO 之前拒绝。读方法只在
//! session 锁内取 `read_parts()`，准入与 IO 在锁外；写方法在锁内完成（与公共写命令同构），
//! 另过 `ensure_writable`（只读 vault → `ReadOnly`）。不成长任务、不进 RunRegistry / 预算。

use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{Value, json};

use crate::error::CoreError;
use crate::model::{Capability, PluginAccess, PluginDenyReason};
use crate::path::{is_ignored_file_name, is_md, validate_rel_path};
use crate::session::Session;

/// 网关方法名（与 `docs/plugins.md` §3 方法表逐字一致，大小写敏感）。
pub const METHODS: &[&str] = &[
    "fs.read",
    "fs.list",
    "fs.links",
    "fs.backlinks",
    "ext.get",
    "ext.set",
    "ext.remove",
    "data.list",
    "data.read",
    "data.write",
    "data.delete",
    "cache.list",
    "cache.read",
    "cache.write",
    "cache.delete",
];

/// 是否是网关方法（宿主分派用）。
pub fn is_method(method: &str) -> bool {
    METHODS.contains(&method)
}

/// 方法所需能力：写面 `fs-write`，其余 `fs-read`。
fn required_capability(method: &str) -> Capability {
    match method {
        "ext.set" | "ext.remove" | "data.write" | "data.delete" | "cache.write"
        | "cache.delete" => Capability::FsWrite,
        _ => Capability::FsRead,
    }
}

/// `data.list` / `cache.list` 的条目（camelCase，plugins.md §3）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginFileEntry {
    pub path: String,
    pub size: u64,
    pub mtime_ms: i64,
}

/// 执行一次网关调用：准入 → 能力 → 分派。
pub fn call(
    session: &Mutex<Session>,
    plugin_id: &str,
    grants_dir: Option<&Path>,
    method: &str,
    params: &Value,
) -> Result<Value, CoreError> {
    if !is_method(method) {
        return Err(CoreError::InvalidCommand);
    }
    let capability = required_capability(method);
    if capability == Capability::FsRead {
        // 读：锁内只取 (索引句柄, vault 根)；准入与 IO 在锁外（冷开库期间读命令可用）。
        let (index, root) = {
            let session = crate::coord::lock_session(session)?;
            match session.read_parts() {
                Ok(parts) => parts,
                Err(CoreError::VaultNotFound) => {
                    return Err(denied(PluginDenyReason::PluginDisabled, method, Vec::new()));
                }
                Err(e) => return Err(e),
            }
        };
        let access = admit(&root, plugin_id, grants_dir, method)?;
        require(&access, capability, method)?;
        read_method(session, &index, &root, &access, method, params)
    } else {
        // 写：锁内完成（与公共写命令同构）。
        let session = crate::coord::lock_session(session)?;
        let root = match session.vault() {
            Ok(vault) => vault.root_string(),
            Err(_) => return Err(denied(PluginDenyReason::PluginDisabled, method, Vec::new())),
        };
        let access = admit(&root, plugin_id, grants_dir, method)?;
        require(&access, capability, method)?;
        session.ensure_writable()?;
        write_method(&session, &root, &access, method, params)
    }
}

fn denied(reason: PluginDenyReason, method: &str, capabilities: Vec<Capability>) -> CoreError {
    CoreError::PluginAccessDenied {
        reason,
        command: method.to_string(),
        capabilities,
    }
}

/// 现场准入；拒绝原因映射与 `commands::execute_for_plugin_id` 同一套。
fn admit(
    root: &str,
    plugin_id: &str,
    grants_dir: Option<&Path>,
    method: &str,
) -> Result<PluginAccess, CoreError> {
    match crate::plugin::admit(Path::new(root), plugin_id, grants_dir) {
        Ok(access) => Ok(access),
        Err(crate::plugin::AdmitError::Disabled) => {
            Err(denied(PluginDenyReason::PluginDisabled, method, Vec::new()))
        }
        Err(crate::plugin::AdmitError::NotAdmitted(reason)) => {
            tracing::warn!(plugin = plugin_id, %reason, "插件未通过准入");
            Err(denied(PluginDenyReason::NotAdmitted, method, Vec::new()))
        }
        Err(crate::plugin::AdmitError::GrantsUnavailable) => Err(CoreError::Unavailable),
    }
}

/// 能力检查：`capabilities` 只列缺的能力（与 `commands::authorize_plugin` 同口径）。
fn require(access: &PluginAccess, capability: Capability, method: &str) -> Result<(), CoreError> {
    if access.has(capability) {
        Ok(())
    } else {
        Err(denied(
            PluginDenyReason::CapabilityNotGranted,
            method,
            vec![capability],
        ))
    }
}

fn read_method(
    session: &Mutex<Session>,
    index: &Option<crate::coord::IndexHandle>,
    root: &str,
    access: &PluginAccess,
    method: &str,
    params: &Value,
) -> Result<Value, CoreError> {
    match method {
        "fs.read" => {
            let path = str_param(params, "path")?;
            visible_doc_path(path)?;
            let doc = crate::vault::read_doc(root, path)?;
            Ok(json!({ "text": doc.text, "hash": doc.hash }))
        }
        "fs.list" => {
            // 与 `file_list` 逐字同口径：省略 / null = 全库（含子目录）；`""` = 根层；其余按
            // `validate_rel_path` 校验后只列该目录的直接子项。
            let folder = optional_str(params, "folder")?;
            let list = crate::session::file_list_with(root, index.as_ref(), folder)?;
            serde_json::to_value(&list).map_err(internal)
        }
        "fs.links" => {
            let doc = str_param(params, "doc")?;
            visible_doc_path(doc)?;
            let index = index_handle(session, index)?;
            let links = crate::session::links_for_source_with(&index, doc)?;
            serde_json::to_value(&links).map_err(internal)
        }
        "fs.backlinks" => {
            let doc = str_param(params, "doc")?;
            visible_doc_path(doc)?;
            let block_id = optional_str(params, "blockId")?;
            let index = index_handle(session, index)?;
            let links = crate::session::backlinks_for_with(&index, doc, block_id)?;
            serde_json::to_value(&links).map_err(internal)
        }
        "ext.get" => {
            let doc = str_param(params, "doc")?;
            visible_doc_path(doc)?;
            let key = format!("ext.{}", access.plugin_id());
            let (value, hash) = ext_read(root, doc, &key)?;
            Ok(json!({ "value": value, "hash": hash }))
        }
        "data.list" | "cache.list" => {
            let files = crate::write::list_plugin_files(
                root,
                access.plugin_id(),
                method.starts_with("cache"),
            )?;
            let entries: Vec<PluginFileEntry> = files
                .into_iter()
                .map(|(path, size, mtime_ms)| PluginFileEntry {
                    path,
                    size,
                    mtime_ms,
                })
                .collect();
            Ok(json!({ "entries": entries }))
        }
        "data.read" | "cache.read" => {
            let path = str_param(params, "path")?;
            let (bytes, hash) = crate::write::read_plugin_blob(
                root,
                access.plugin_id(),
                method.starts_with("cache"),
                path,
            )?
            .ok_or(CoreError::NotFound)?;
            let text = String::from_utf8(bytes).map_err(|_| CoreError::UnsupportedEncoding)?;
            Ok(json!({ "text": text, "hash": hash }))
        }
        _ => Err(CoreError::InvalidCommand),
    }
}

fn write_method(
    session: &Session,
    root: &str,
    access: &PluginAccess,
    method: &str,
    params: &Value,
) -> Result<Value, CoreError> {
    let plugin_id = access.plugin_id();
    match method {
        "ext.set" => {
            let doc = str_param(params, "doc")?;
            visible_doc_path(doc)?;
            // 缺 `value` 是参数错误；`null` 由 `set_plugin_ext` 判 `InvalidProperty`（删除走 ext.remove）。
            let value = params.get("value").ok_or(CoreError::InvalidParams)?;
            let expected = str_param(params, "expectedHash")?;
            let result = session.set_plugin_ext(doc, plugin_id, Some(value), expected)?;
            Ok(json!({ "hash": result.hash, "written": result.written }))
        }
        "ext.remove" => {
            let doc = str_param(params, "doc")?;
            visible_doc_path(doc)?;
            let expected = str_param(params, "expectedHash")?;
            let result = session.set_plugin_ext(doc, plugin_id, None, expected)?;
            Ok(json!({ "hash": result.hash, "written": result.written }))
        }
        "data.write" | "cache.write" => {
            let path = str_param(params, "path")?;
            let text = str_param(params, "text")?;
            let expected = optional_str(params, "expectedHash")?;
            let hash = crate::write::write_plugin_blob(
                root,
                plugin_id,
                method.starts_with("cache"),
                path,
                text.as_bytes(),
                expected,
            )?;
            Ok(json!({ "hash": hash }))
        }
        "data.delete" | "cache.delete" => {
            let path = str_param(params, "path")?;
            let expected = str_param(params, "expectedHash")?;
            crate::write::delete_plugin_blob(
                root,
                plugin_id,
                method.starts_with("cache"),
                path,
                expected,
            )?;
            Ok(json!({ "deleted": true }))
        }
        _ => Err(CoreError::InvalidCommand),
    }
}

/// 扫描口径可见的文档路径（plugins.md §3「文档范围」）：小写 `.md`、非顶层 `plugins/`、
/// 中间目录不以 `.` 开头且不是 `node_modules`、文件名不是 `._*` / `.DS_Store`；加上严格
/// 词法校验（`..` / 绝对 / 空段 / 保留名 / 非法字符）。不合规 → `InvalidPath`。
fn visible_doc_path(rel: &str) -> Result<(), CoreError> {
    validate_rel_path(rel)?;
    if !is_md(rel) || crate::plugin::is_plugin_data_path(rel) {
        return Err(CoreError::InvalidPath);
    }
    let parts: Vec<&str> = rel.split('/').collect();
    for comp in &parts[..parts.len() - 1] {
        if comp.starts_with('.') || *comp == "node_modules" {
            return Err(CoreError::InvalidPath);
        }
    }
    if is_ignored_file_name(parts[parts.len() - 1]) {
        return Err(CoreError::InvalidPath);
    }
    Ok(())
}

/// 读 `ext.<pluginId>`：键缺席 → `null`；坏 frontmatter、目标键重复或任一条目 unsupported
/// → `InvalidFrontmatter`（与写回同一套解析与同一套拒绝口径）。
fn ext_read(root: &str, doc_path: &str, key: &str) -> Result<(Value, String), CoreError> {
    let doc = crate::vault::read_doc(root, doc_path)?;
    let parsed = crate::parser::parse_doc(&doc.text);
    if parsed.frontmatter_error.is_some() {
        return Err(CoreError::InvalidFrontmatter);
    }
    let fm = crate::properties::parse(&doc.text, parsed.body_offset);
    if fm.error.is_some() {
        return Err(CoreError::InvalidFrontmatter);
    }
    let own: Vec<_> = fm.entries.iter().filter(|e| e.key == key).collect();
    if own.len() > 1 || own.iter().any(|e| e.unsupported) {
        return Err(CoreError::InvalidFrontmatter);
    }
    let value = match own.first() {
        None => Value::Null,
        Some(e) => e.value.json(),
    };
    Ok((value, doc.hash))
}

/// 索引句柄：不可用时带回 session 记录的降级原因（与 `Session::index` 同口径）。
fn index_handle(
    session: &Mutex<Session>,
    index: &Option<crate::coord::IndexHandle>,
) -> Result<crate::coord::IndexHandle, CoreError> {
    if let Some(index) = index {
        return Ok(index.clone());
    }
    let reason = {
        let session = crate::coord::lock_session(session)?;
        session
            .index_unavailable_reason()
            .unwrap_or("索引不可用")
            .to_string()
    };
    Err(CoreError::IndexUnavailable(reason))
}

fn str_param<'a>(params: &'a Value, key: &str) -> Result<&'a str, CoreError> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or(CoreError::InvalidParams)
}

fn optional_str<'a>(params: &'a Value, key: &str) -> Result<Option<&'a str>, CoreError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_str().map(Some).ok_or(CoreError::InvalidParams),
    }
}

fn internal(e: serde_json::Error) -> CoreError {
    CoreError::Internal(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const PLUGIN_ID: &str = "com.example.plugin";
    const OTHER_ID: &str = "com.example.other";

    fn temp_dir(label: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "iris-gateway-{label}-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn enable(root: &Path, ids: &[&str]) {
        fs::write(
            root.join("iris.yaml"),
            format!("plugins:\n  enabled: [{}]\n", ids.join(", ")),
        )
        .unwrap();
    }

    fn write_plugin(root: &Path, id: &str) {
        let dir = root.join("plugins").join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("entry.js"), "export function invoke() {}\n").unwrap();
        fs::write(
            dir.join("manifest.json"),
            format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["fs-read","fs-write"],"commands":[{{"id":"{id}.ping"}}]}}"#
            ),
        )
        .unwrap();
    }

    fn open(root: &Path) -> Mutex<Session> {
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        Mutex::new(session)
    }

    fn call(
        session: &Mutex<Session>,
        grants: &Path,
        plugin_id: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, CoreError> {
        super::call(session, plugin_id, Some(grants), method, &params)
    }

    fn grant(grants: &Path, root: &Path, plugin_id: &str, caps: &[Capability]) {
        let store = crate::plugin::grants::GrantStore::new(grants);
        for cap in caps {
            store.grant(root, plugin_id, *cap).unwrap();
        }
    }

    fn denied_reason(err: &CoreError) -> (PluginDenyReason, String, Vec<Capability>) {
        match err {
            CoreError::PluginAccessDenied {
                reason,
                command,
                capabilities,
            } => (*reason, command.clone(), capabilities.clone()),
            other => panic!("应是 PLUGIN_ACCESS_DENIED，实际 {other:?}"),
        }
    }

    fn doc_size(session: &Mutex<Session>, rel: &str) -> u64 {
        session
            .lock()
            .unwrap()
            .doc_list()
            .unwrap()
            .into_iter()
            .find(|d| d.rel_path == rel)
            .map(|d| d.size)
            .unwrap_or_default()
    }

    #[test]
    fn method_table_is_fixed_and_not_in_the_command_registry() {
        assert!(is_method("fs.read") && is_method("cache.delete"));
        for m in ["fs.write", "search.fullText", "FS.READ", "", "fs.read "] {
            assert!(!is_method(m), "{m}");
        }
        for d in crate::commands::registry() {
            assert!(!is_method(&d.id), "网关方法不得进命令注册表：{}", d.id);
        }
        assert_eq!(
            call(
                &open(&temp_dir("cmd")),
                Path::new("."),
                PLUGIN_ID,
                "fs.write",
                json!({})
            )
            .unwrap_err()
            .code(),
            "INVALID_COMMAND"
        );
    }

    #[test]
    fn fs_read_returns_text_and_hash_and_rejects_invisible_paths() {
        let root = temp_dir("fs-read");
        let grants = temp_dir("fs-read-grants");
        enable(&root, &[PLUGIN_ID]);
        write_plugin(&root, PLUGIN_ID);
        grant(&grants, &root, PLUGIN_ID, &[Capability::FsRead]);
        fs::write(root.join("a.md"), "\u{FEFF}# a\r\nbody\r\n").unwrap();
        fs::create_dir_all(root.join("sub").join("plugins")).unwrap();
        fs::write(root.join("sub/plugins/c.md"), "nested").unwrap();
        fs::write(root.join(".hidden.md"), "dot file").unwrap();
        fs::write(root.join("x.txt"), "txt").unwrap();
        fs::write(root.join("x.MD"), "upper").unwrap();
        fs::write(root.join("._companion.md"), "companion").unwrap();
        fs::create_dir_all(root.join(".cache")).unwrap();
        fs::write(root.join(".cache/d.md"), "dot dir").unwrap();
        fs::create_dir_all(root.join("Plugins").join(PLUGIN_ID)).unwrap();
        fs::write(root.join("Plugins").join(PLUGIN_ID).join("leak.md"), "leak").unwrap();
        fs::write(root.join("bin.md"), [0xFF, 0xFE, b'a']).unwrap();
        fs::write(
            root.join("plugins").join(PLUGIN_ID).join("secret.md"),
            "secret",
        )
        .unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("a.md"), root.join("link.md")).unwrap();
        let session = open(&root);

        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "fs.read",
            json!({ "path": "a.md" }),
        )
        .unwrap();
        assert_eq!(out["text"], "# a\nbody\n", "去 BOM、行尾归一 LF");
        assert_eq!(
            out["hash"],
            blake3::hash(&fs::read(root.join("a.md")).unwrap())
                .to_hex()
                .to_string(),
            "hash 是磁盘原始字节"
        );
        // 扫描口径可见的都读得到：嵌套 plugins/、dot 文件名的 .md
        for visible in ["sub/plugins/c.md", ".hidden.md"] {
            assert!(
                call(
                    &session,
                    &grants,
                    PLUGIN_ID,
                    "fs.read",
                    json!({ "path": visible })
                )
                .is_ok(),
                "{visible}"
            );
        }
        for invisible in [
            "x.txt",
            "x.MD",
            "._companion.md",
            ".cache/d.md",
            "Plugins/com.example.plugin/leak.md",
            "plugins/com.example.plugin/secret.md",
            "plugins/com.example.plugin/manifest.json",
            "../a.md",
            "/etc/passwd",
            "a//b.md",
            "CON.md",
        ] {
            let err = call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": invisible }),
            )
            .unwrap_err();
            assert_eq!(err.code(), "INVALID_PATH", "{invisible}: {err:?}");
        }
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "missing.md" })
            )
            .unwrap_err()
            .code(),
            "DOC_NOT_FOUND"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "bin.md" })
            )
            .unwrap_err()
            .code(),
            "UNSUPPORTED_ENCODING"
        );
        #[cfg(unix)]
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "link.md" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PATH",
            "符号链接一律拒绝"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "doc": "a.md" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }

    #[test]
    fn fs_list_matches_file_list_and_hides_top_level_plugins() {
        let root = temp_dir("fs-list");
        let grants = temp_dir("fs-list-grants");
        enable(&root, &[PLUGIN_ID]);
        write_plugin(&root, PLUGIN_ID);
        grant(&grants, &root, PLUGIN_ID, &[Capability::FsRead]);
        fs::write(root.join("a.md"), "# a").unwrap();
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub/b.md"), "# b").unwrap();
        fs::write(root.join("sub/p.png"), [0u8]).unwrap();
        fs::create_dir_all(root.join("Plugins").join("data")).unwrap();
        fs::write(root.join("Plugins/data/x.md"), "x").unwrap();
        fs::create_dir_all(root.join("sub").join("plugins")).unwrap();
        fs::write(root.join("sub/plugins/nested.md"), "n").unwrap();
        let session = open(&root);

        let out = call(&session, &grants, PLUGIN_ID, "fs.list", json!({})).unwrap();
        let host_list = session.lock().unwrap().file_list(None).unwrap();
        assert_eq!(
            out,
            serde_json::to_value(&host_list).unwrap(),
            "fs.list 与 file_list 同口径"
        );
        let paths: Vec<&str> = out["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["rel_path"].as_str().unwrap())
            .collect();
        assert!(
            paths.contains(&"a.md") && paths.contains(&"sub/b.md") && paths.contains(&"sub/p.png")
        );
        assert!(
            paths.contains(&"sub/plugins/nested.md"),
            "嵌套 plugins/ 是用户内容"
        );
        let folders: Vec<&str> = out["folders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect();
        assert!(
            !folders.iter().any(|f| f.eq_ignore_ascii_case("plugins")),
            "{folders:?}"
        );
        assert!(folders.contains(&"sub/plugins"));
        assert!(
            !paths
                .iter()
                .any(|p| p.starts_with("Plugins") || p.starts_with("plugins"))
        );

        // 省略 / null = 全库（与 `file_list` 缺省同口径）；`""` = 根层；指定目录只列直接子项。
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.list",
                json!({ "folder": null })
            )
            .unwrap(),
            out
        );
        let root_level = call(
            &session,
            &grants,
            PLUGIN_ID,
            "fs.list",
            json!({ "folder": "" }),
        )
        .unwrap();
        let paths: Vec<&str> = root_level["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["rel_path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, vec!["a.md"], "空串是根层，不是全库");
        // 顶层 plugins/（不分大小写）在任何 folder 口径下都不出现：不得经 fs.list 看到插件数据。
        for hidden in ["plugins", "Plugins", "plugins/com.example.plugin"] {
            let out = call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.list",
                json!({ "folder": hidden }),
            )
            .unwrap();
            assert!(
                out["entries"].as_array().unwrap().is_empty(),
                "{hidden}: {out}"
            );
        }
        let sub = call(
            &session,
            &grants,
            PLUGIN_ID,
            "fs.list",
            json!({ "folder": "sub" }),
        )
        .unwrap();
        let paths: Vec<&str> = sub["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["rel_path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, vec!["sub/b.md", "sub/p.png"]);
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.list",
                json!({ "folder": "../x" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PATH"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.list",
                json!({ "folder": 3 })
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }

    #[test]
    fn links_and_backlinks_read_the_index_without_plugin_data() {
        let root = temp_dir("links");
        let grants = temp_dir("links-grants");
        enable(&root, &[PLUGIN_ID]);
        write_plugin(&root, PLUGIN_ID);
        grant(&grants, &root, PLUGIN_ID, &[Capability::FsRead]);
        fs::write(root.join("a.md"), "# a\n\n[b](b.md)\n\nPara {#p1}\n").unwrap();
        fs::write(root.join("b.md"), "# b\n").unwrap();
        fs::create_dir_all(root.join("plugins").join(PLUGIN_ID).join("data")).unwrap();
        fs::write(
            root.join("plugins").join(PLUGIN_ID).join("data/notes.md"),
            "[a](a.md) plugin-secret-token",
        )
        .unwrap();
        let session = open(&root);

        let links = call(
            &session,
            &grants,
            PLUGIN_ID,
            "fs.links",
            json!({ "doc": "a.md" }),
        )
        .unwrap();
        let links = links.as_array().unwrap();
        assert_eq!(links.len(), 1, "{links:?}");
        assert_eq!(links[0]["target_doc"], "b.md");
        assert_eq!(links[0]["source_doc"], "a.md");
        let back = call(
            &session,
            &grants,
            PLUGIN_ID,
            "fs.backlinks",
            json!({ "doc": "b.md" }),
        )
        .unwrap();
        assert_eq!(back.as_array().unwrap().len(), 1);
        // 插件数据不进索引：反链为空、搜索无命中；重建索引后仍如此。
        assert!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.backlinks",
                json!({ "doc": "a.md" })
            )
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty(),
            "插件数据里的 [a](a.md) 不进反链"
        );
        assert!(
            session
                .lock()
                .unwrap()
                .search("plugin-secret-token", 10)
                .unwrap()
                .is_empty()
        );
        session.lock().unwrap().rebuild_index().unwrap();
        assert!(
            session
                .lock()
                .unwrap()
                .search("plugin-secret-token", 10)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.backlinks",
                json!({ "doc": "b.md" })
            )
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
            1,
            "重建后仍只有 a.md 指向 b.md 的链接"
        );
        assert!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.backlinks",
                json!({ "doc": "a.md" })
            )
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
        );
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "fs.backlinks",
            json!({ "doc": "b.md", "blockId": "bad id!" }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.links",
                json!({ "doc": "plugins/com.example.plugin/data/notes.md" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PATH"
        );
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }

    #[test]
    fn admission_and_capability_matrix_has_zero_side_effects() {
        let root = temp_dir("admit");
        let grants = temp_dir("admit-grants");
        enable(&root, &[PLUGIN_ID]);
        write_plugin(&root, PLUGIN_ID);
        fs::write(root.join("a.md"), "# a\n").unwrap();
        let session = open(&root);
        let data_dir = || root.join("plugins").join(PLUGIN_ID).join("data");

        // 未授权：读面也拒；command = 方法名，capabilities 只列缺的。
        let (reason, command, caps) = denied_reason(
            &call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "a.md" }),
            )
            .unwrap_err(),
        );
        assert_eq!(reason, PluginDenyReason::CapabilityNotGranted);
        assert_eq!(command, "fs.read");
        assert_eq!(caps, vec![Capability::FsRead]);
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "x.txt", "text": "x" }),
        )
        .unwrap_err();
        let (reason, command, caps) = denied_reason(&err);
        assert_eq!(reason, PluginDenyReason::CapabilityNotGranted);
        assert_eq!(command, "data.write");
        assert_eq!(caps, vec![Capability::FsWrite]);
        assert!(!data_dir().exists(), "缺能力不得留任何文件");

        // 只有 fs-read：读可用、写被拒且路径校验不先于能力检查。
        grant(&grants, &root, PLUGIN_ID, &[Capability::FsRead]);
        assert!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "a.md" })
            )
            .is_ok()
        );
        let (reason, _, caps) = denied_reason(
            &call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.set",
                json!({ "doc": "a.md", "value": 1, "expectedHash": "x" }),
            )
            .unwrap_err(),
        );
        assert_eq!(reason, PluginDenyReason::CapabilityNotGranted);
        assert_eq!(caps, vec![Capability::FsWrite]);
        let (_, _, _) = denied_reason(
            &call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.write",
                json!({ "path": "../escape", "text": "x" }),
            )
            .unwrap_err(),
        );
        assert!(!data_dir().exists());

        // 补 fs-write：写可用。
        grant(&grants, &root, PLUGIN_ID, &[Capability::FsWrite]);
        call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "x.txt", "text": "x" }),
        )
        .unwrap();
        assert!(data_dir().join("x.txt").is_file());

        // 撤权在下一次调用生效。
        crate::plugin::grants::GrantStore::new(&grants)
            .revoke(&root, PLUGIN_ID, Capability::FsRead)
            .unwrap();
        let (reason, _, caps) = denied_reason(
            &call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "a.md" }),
            )
            .unwrap_err(),
        );
        assert_eq!(reason, PluginDenyReason::CapabilityNotGranted);
        assert_eq!(caps, vec![Capability::FsRead]);
        grant(&grants, &root, PLUGIN_ID, &[Capability::FsRead]);

        // 禁用：plugin_disabled。
        enable(&root, &[]);
        let (reason, _, caps) = denied_reason(
            &call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "a.md" }),
            )
            .unwrap_err(),
        );
        assert_eq!(reason, PluginDenyReason::PluginDisabled);
        assert!(caps.is_empty());
        enable(&root, &[PLUGIN_ID]);

        // manifest 失效：not_admitted。
        fs::write(
            root.join("plugins").join(PLUGIN_ID).join("manifest.json"),
            "{ not json",
        )
        .unwrap();
        let (reason, _, _) = denied_reason(
            &call(&session, &grants, PLUGIN_ID, "cache.list", json!({})).unwrap_err(),
        );
        assert_eq!(reason, PluginDenyReason::NotAdmitted);
        write_plugin(&root, PLUGIN_ID);

        // 宿主未初始化授权存储：UNAVAILABLE（不是拒绝）。
        assert_eq!(
            super::call(
                &session,
                PLUGIN_ID,
                None,
                "fs.read",
                &json!({ "path": "a.md" })
            )
            .unwrap_err()
            .code(),
            "UNAVAILABLE"
        );
        // 未开库：plugin_disabled（与公共命令入口同口径）。
        let empty = Mutex::new(Session::new());
        let (reason, _, _) = denied_reason(
            &super::call(
                &empty,
                PLUGIN_ID,
                Some(&grants),
                "fs.read",
                &json!({ "path": "a.md" }),
            )
            .unwrap_err(),
        );
        assert_eq!(reason, PluginDenyReason::PluginDisabled);
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }

    #[test]
    fn read_only_vault_allows_reads_and_rejects_writes() {
        let root = temp_dir("readonly");
        let grants = temp_dir("readonly-grants");
        fs::write(
            root.join("iris.yaml"),
            "dialect: 999\nplugins:\n  enabled: [com.example.plugin]\n",
        )
        .unwrap();
        write_plugin(&root, PLUGIN_ID);
        grant(
            &grants,
            &root,
            PLUGIN_ID,
            &[Capability::FsRead, Capability::FsWrite],
        );
        fs::write(root.join("a.md"), "---\ntitle: x\n---\n# a\n").unwrap();
        let session = open(&root);
        assert!(
            session.lock().unwrap().ensure_writable().is_err(),
            "夹具应是只读"
        );
        assert!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "fs.read",
                json!({ "path": "a.md" })
            )
            .is_ok()
        );
        assert_eq!(
            call(&session, &grants, PLUGIN_ID, "data.list", json!({})).unwrap()["entries"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        let doc = crate::vault::read_doc(root.to_str().unwrap(), "a.md").unwrap();
        for (method, params) in [
            (
                "ext.set",
                json!({ "doc": "a.md", "value": 1, "expectedHash": doc.hash }),
            ),
            ("data.write", json!({ "path": "x.txt", "text": "x" })),
            ("cache.write", json!({ "path": "x.txt", "text": "x" })),
            (
                "data.delete",
                json!({ "path": "x.txt", "expectedHash": "0" }),
            ),
        ] {
            assert_eq!(
                call(&session, &grants, PLUGIN_ID, method, params)
                    .unwrap_err()
                    .code(),
                "READ_ONLY",
                "{method}"
            );
        }
        assert_eq!(
            fs::read_to_string(root.join("a.md")).unwrap(),
            "---\ntitle: x\n---\n# a\n"
        );
        assert!(!root.join("plugins").join(PLUGIN_ID).join("data").exists());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }

    #[test]
    fn ext_set_get_remove_only_touch_own_key_and_preserves_other_bytes() {
        let root = temp_dir("ext");
        let grants = temp_dir("ext-grants");
        enable(&root, &[PLUGIN_ID]);
        write_plugin(&root, PLUGIN_ID);
        grant(
            &grants,
            &root,
            PLUGIN_ID,
            &[Capability::FsRead, Capability::FsWrite],
        );
        let original =
            "\u{FEFF}---\r\ntitle: x\r\next.other: keep\r\n---\r\n\r\n# A {#a1}\r\n".to_string();
        fs::write(root.join("a.md"), original.as_bytes()).unwrap();
        let session = open(&root);
        let hash_of = |rel: &str| {
            blake3::hash(&fs::read(root.join(rel)).unwrap())
                .to_hex()
                .to_string()
        };

        // 键缺席 → null。
        let got = call(
            &session,
            &grants,
            PLUGIN_ID,
            "ext.get",
            json!({ "doc": "a.md" }),
        )
        .unwrap();
        assert!(got["value"].is_null());
        assert_eq!(got["hash"], hash_of("a.md"));

        // 值形态往返：数 / 布尔 / 字符串数组 / 需引号的字符串 / 含换行的字符串 / 空串 / 浮点。
        let values = [
            json!(42),
            json!(true),
            json!(["a", "b"]),
            json!("true"),
            json!("a\nb"),
            json!(""),
            json!(1.5),
        ];
        let mut hash = hash_of("a.md");
        let size_before = doc_size(&session, "a.md");
        for v in &values {
            let out = call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.set",
                json!({ "doc": "a.md", "value": v, "expectedHash": hash }),
            )
            .unwrap();
            assert_eq!(out["written"], true, "{v}");
            hash = out["hash"].as_str().unwrap().to_string();
            assert_eq!(hash, hash_of("a.md"), "返回 hash 即磁盘原始字节 hash");
            let got = call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.get",
                json!({ "doc": "a.md" }),
            )
            .unwrap();
            assert_eq!(got["value"], *v, "往返一致：{v}");
            assert_eq!(got["hash"], hash);
        }
        assert!(doc_size(&session, "a.md") > size_before, "写后立即索引");
        // 其余字节保持不变：BOM、CRLF、其他 frontmatter 键、正文。
        let raw = fs::read(root.join("a.md")).unwrap();
        assert!(raw.starts_with(&[0xEF, 0xBB, 0xBF]), "BOM 保留");
        let text = String::from_utf8(raw).unwrap();
        assert!(
            !text.contains('\n') || text.split("\r\n").all(|p| !p.contains('\n')),
            "全部 CRLF"
        );
        assert!(text.contains("title: x\r\n"));
        assert!(text.contains("ext.other: keep\r\n"));
        assert!(text.contains(&format!("ext.{PLUGIN_ID}: 1.5\r\n")));
        assert!(text.contains("# A {#a1}"));

        // 无变化不写盘。
        let before = fs::read(root.join("a.md")).unwrap();
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "ext.set",
            json!({ "doc": "a.md", "value": 1.5, "expectedHash": hash }),
        )
        .unwrap();
        assert_eq!(out["written"], false);
        assert_eq!(out["hash"].as_str().unwrap(), hash);
        assert_eq!(fs::read(root.join("a.md")).unwrap(), before);

        // 非法值 / 缺参 / 冲突 / 不存在。
        for bad in [
            json!({ "a": 1 }),
            json!(null),
            json!([1]),
            json!(["a", 2]),
            json!([["a"]]),
        ] {
            assert_eq!(
                call(
                    &session,
                    &grants,
                    PLUGIN_ID,
                    "ext.set",
                    json!({ "doc": "a.md", "value": bad, "expectedHash": hash })
                )
                .unwrap_err()
                .code(),
                "INVALID_PROPERTY",
                "{bad}"
            );
        }
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.set",
                json!({ "doc": "a.md", "expectedHash": hash })
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "ext.set",
            json!({ "doc": "a.md", "value": 1, "expectedHash": "stale" }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "WRITE_CONFLICT");
        assert!(matches!(err, CoreError::WriteConflict { current: Some(ref c) } if c == &hash));
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.set",
                json!({ "doc": "nope.md", "value": 1, "expectedHash": hash })
            )
            .unwrap_err()
            .code(),
            "DOC_NOT_FOUND"
        );
        assert_eq!(hash_of("a.md"), hash, "失败的写不得改动文件");

        // 无法无损读回的值一律拒写（canonical flow 列表对含 `,` / `[` / `{` / `]` / `}` 的元素
        // 没有无损表示：轻则读回被拆成多项，重则把整篇 frontmatter 写成解析错误）。
        let before = fs::read(root.join("a.md")).unwrap();
        for unrepresentable in [
            json!(["a, b"]),
            json!(["x,y", "z"]),
            json!(["[x]"]),
            json!(["a[b"]),
            json!(["a]b"]),
            json!(["a}b"]),
            json!(["{x}"]),
            json!(["a{b"]),
        ] {
            assert_eq!(
                call(
                    &session,
                    &grants,
                    PLUGIN_ID,
                    "ext.set",
                    json!({ "doc": "a.md", "value": unrepresentable, "expectedHash": hash })
                )
                .unwrap_err()
                .code(),
                "INVALID_PROPERTY",
                "{unrepresentable}"
            );
        }
        assert_eq!(fs::read(root.join("a.md")).unwrap(), before, "拒写不得留痕");
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.get",
                json!({ "doc": "a.md" })
            )
            .unwrap()["value"],
            json!(1.5),
            "被拒的值不得影响已落盘的值"
        );

        // 目标键重复：读与写都拒（改写只能落在第一条上，读回口径也不唯一）。
        fs::write(
            root.join("dup.md"),
            format!("---\next.{PLUGIN_ID}: 1\next.{PLUGIN_ID}: 2\n---\n\n# dup\n"),
        )
        .unwrap();
        let dup_hash = hash_of("dup.md");
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.get",
                json!({ "doc": "dup.md" })
            )
            .unwrap_err()
            .code(),
            "INVALID_FRONTMATTER"
        );
        for (method, params) in [
            (
                "ext.set",
                json!({ "doc": "dup.md", "value": 3, "expectedHash": dup_hash }),
            ),
            (
                "ext.remove",
                json!({ "doc": "dup.md", "expectedHash": dup_hash }),
            ),
        ] {
            assert_eq!(
                call(&session, &grants, PLUGIN_ID, method, params)
                    .unwrap_err()
                    .code(),
                "INVALID_FRONTMATTER",
                "{method}"
            );
        }
        assert_eq!(hash_of("dup.md"), dup_hash, "重复键的拒写不得改动文件");

        // 无 frontmatter 的文档：插入自己的块；删除只删自己的键行（留下的空块属于本次写入的
        // 足迹，不去动用户原有字节），正文逐字节不变。
        fs::write(root.join("plain.md"), "# plain\n\nbody\n").unwrap();
        let plain_hash = hash_of("plain.md");
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "ext.set",
            json!({ "doc": "plain.md", "value": "x", "expectedHash": plain_hash }),
        )
        .unwrap();
        assert_eq!(out["written"], true);
        let plain_new = fs::read_to_string(root.join("plain.md")).unwrap();
        assert_eq!(
            plain_new,
            format!("---\next.{PLUGIN_ID}: x\n---\n# plain\n\nbody\n")
        );
        // 写后立即可搜索（plain.md 是开库后新建的，靠网关写入的 after_write 才进索引）。
        assert!(
            session
                .lock()
                .unwrap()
                .search("plain", 10)
                .unwrap()
                .iter()
                .any(|hit| hit.path == "plain.md"),
            "写后立即可搜索"
        );
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "ext.remove",
            json!({ "doc": "plain.md", "expectedHash": out["hash"] }),
        )
        .unwrap();
        assert_eq!(out["written"], true);
        let plain_after = fs::read_to_string(root.join("plain.md")).unwrap();
        assert_eq!(plain_after, "---\n---\n# plain\n\nbody\n");
        assert!(plain_after.ends_with("# plain\n\nbody\n"), "正文逐字节不变");
        assert!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "ext.get",
                json!({ "doc": "plain.md" })
            )
            .unwrap()["value"]
                .is_null()
        );

        // 坏 frontmatter / 目标键 unsupported。
        fs::write(root.join("bad.md"), "---\nfoo bar\n---\n").unwrap();
        fs::write(
            root.join("uns.md"),
            format!("---\next.{PLUGIN_ID}:\n  a: 1\n---\n"),
        )
        .unwrap();
        for (doc, method) in [
            ("bad.md", "ext.get"),
            ("uns.md", "ext.get"),
            ("bad.md", "ext.set"),
        ] {
            let h = hash_of(doc);
            let params = if method == "ext.set" {
                json!({ "doc": doc, "value": 1, "expectedHash": h })
            } else {
                json!({ "doc": doc })
            };
            assert_eq!(
                call(&session, &grants, PLUGIN_ID, method, params)
                    .unwrap_err()
                    .code(),
                "INVALID_FRONTMATTER",
                "{doc} {method}"
            );
        }

        // 删除：只删自己的键；再删为 no-op。
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "ext.remove",
            json!({ "doc": "a.md", "expectedHash": hash }),
        )
        .unwrap();
        assert_eq!(out["written"], true);
        hash = out["hash"].as_str().unwrap().to_string();
        let text = String::from_utf8(fs::read(root.join("a.md")).unwrap()).unwrap();
        assert!(
            text.contains("ext.other: keep\r\n") && !text.contains(&format!("ext.{PLUGIN_ID}:"))
        );
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "ext.remove",
            json!({ "doc": "a.md", "expectedHash": hash }),
        )
        .unwrap();
        assert_eq!(out["written"], false);
        assert_eq!(out["hash"].as_str().unwrap(), hash);
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }

    #[test]
    fn data_and_cache_roundtrip_with_conditions_and_isolation() {
        let root = temp_dir("data");
        let grants = temp_dir("data-grants");
        enable(&root, &[PLUGIN_ID, OTHER_ID]);
        write_plugin(&root, PLUGIN_ID);
        write_plugin(&root, OTHER_ID);
        grant(
            &grants,
            &root,
            PLUGIN_ID,
            &[Capability::FsRead, Capability::FsWrite],
        );
        grant(
            &grants,
            &root,
            OTHER_ID,
            &[Capability::FsRead, Capability::FsWrite],
        );
        fs::write(root.join("a.md"), "# a\n").unwrap();
        let session = open(&root);
        let data_file = |rel: &str| root.join("plugins").join(PLUGIN_ID).join("data").join(rel);
        let cache_file = |rel: &str| root.join(".iris").join("plugins").join(PLUGIN_ID).join(rel);

        // 首次写自动建目录；无 expectedHash = must-not-exist。
        assert_eq!(
            call(&session, &grants, PLUGIN_ID, "data.list", json!({})).unwrap()["entries"],
            json!([])
        );
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "state/a.json", "text": "{\"n\":1}\r\n" }),
        )
        .unwrap();
        let h1 = out["hash"].as_str().unwrap().to_string();
        assert_eq!(
            h1,
            blake3::hash(b"{\"n\":1}\r\n").to_hex().to_string(),
            "原样字节，不做行尾归一"
        );
        assert_eq!(
            fs::read_to_string(data_file("state/a.json")).unwrap(),
            "{\"n\":1}\r\n"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.write",
                json!({ "path": "state/a.json", "text": "x" })
            )
            .unwrap_err()
            .code(),
            "DOC_EXISTS"
        );
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "state/a.json", "text": "x", "expectedHash": "stale" }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "WRITE_CONFLICT");
        assert!(matches!(err, CoreError::WriteConflict { current: Some(ref c) } if c == &h1));
        // 内容不变：返回当前 hash、不写盘。
        let mtime = fs::metadata(data_file("state/a.json"))
            .unwrap()
            .modified()
            .unwrap();
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "state/a.json", "text": "{\"n\":1}\r\n", "expectedHash": h1 }),
        )
        .unwrap();
        assert_eq!(out["hash"], h1);
        assert_eq!(
            fs::metadata(data_file("state/a.json"))
                .unwrap()
                .modified()
                .unwrap(),
            mtime
        );
        // 改写后 hash 变化、读回原样。
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "state/a.json", "text": "{\"n\":2}", "expectedHash": h1 }),
        )
        .unwrap();
        let h2 = out["hash"].as_str().unwrap().to_string();
        assert_ne!(h1, h2);
        let got = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.read",
            json!({ "path": "state/a.json" }),
        )
        .unwrap();
        assert_eq!(got, json!({ "text": "{\"n\":2}", "hash": h2 }));
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.read",
                json!({ "path": "missing" })
            )
            .unwrap_err()
            .code(),
            "NOT_FOUND"
        );
        // 清单：path/size/mtimeMs，递归。
        call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "top.txt", "text": "t" }),
        )
        .unwrap();
        let list = call(&session, &grants, PLUGIN_ID, "data.list", json!({})).unwrap();
        let entries = list["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["path"], "state/a.json");
        assert_eq!(entries[0]["size"], 7);
        assert!(entries[0]["mtimeMs"].is_i64(), "camelCase：{}", entries[0]);
        assert_eq!(entries[1]["path"], "top.txt");
        // 非 UTF-8 读 → UNSUPPORTED_ENCODING。
        fs::write(data_file("bin.dat"), [0xFF, 0x00]).unwrap();
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.read",
                json!({ "path": "bin.dat" })
            )
            .unwrap_err()
            .code(),
            "UNSUPPORTED_ENCODING"
        );
        // 删除：缺 expectedHash 是参数错误；不存在 NOT_FOUND；不符 WRITE_CONFLICT；成功 deleted:true。
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.delete",
                json!({ "path": "top.txt" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.delete",
                json!({ "path": "missing", "expectedHash": "x" })
            )
            .unwrap_err()
            .code(),
            "NOT_FOUND"
        );
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.delete",
            json!({ "path": "top.txt", "expectedHash": "stale" }),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::WriteConflict { current: Some(_) }));
        assert!(data_file("top.txt").exists());
        assert_eq!(call(&session, &grants, PLUGIN_ID, "data.delete", json!({ "path": "top.txt", "expectedHash": &blake3::hash(b"t").to_hex().to_string() })).unwrap(), json!({ "deleted": true }));
        assert!(!data_file("top.txt").exists());
        // 路径闸门。
        for bad in [
            "",
            "../x",
            "a/../b",
            ".hidden/x",
            "a/.b/c",
            "/abs",
            "a//b",
            "CON.txt",
            "a\\b",
        ] {
            assert_eq!(
                call(
                    &session,
                    &grants,
                    PLUGIN_ID,
                    "data.write",
                    json!({ "path": bad, "text": "x" })
                )
                .unwrap_err()
                .code(),
                "INVALID_PATH",
                "{bad}"
            );
            assert_eq!(
                call(
                    &session,
                    &grants,
                    PLUGIN_ID,
                    "data.read",
                    json!({ "path": bad })
                )
                .unwrap_err()
                .code(),
                "INVALID_PATH",
                "{bad}"
            );
        }
        // 参数缺 / 错类型。
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.write",
                json!({ "path": "p" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.write",
                json!({ "path": "p", "text": 1 })
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.write",
                json!({ "path": "p", "text": "t", "expectedHash": 7 })
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        assert!(!data_file("p").exists());
        // data 不进索引：文档清单 / 搜索 / 重建后都不含。
        let docs: Vec<String> = session
            .lock()
            .unwrap()
            .doc_list()
            .unwrap()
            .into_iter()
            .map(|d| d.rel_path)
            .collect();
        assert_eq!(docs, vec!["a.md".to_string()]);
        assert!(session.lock().unwrap().search("n", 10).unwrap().is_empty());
        // cache：另一位置；与 data 互不可见。
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "cache.write",
            json!({ "path": "c/idx.bin", "text": "cache-me" }),
        )
        .unwrap();
        assert_eq!(cache_file("c/idx.bin").file_name().unwrap(), "idx.bin");
        assert_eq!(
            fs::read_to_string(cache_file("c/idx.bin")).unwrap(),
            "cache-me"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "cache.read",
                json!({ "path": "c/idx.bin" })
            )
            .unwrap()["hash"],
            out["hash"]
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.read",
                json!({ "path": "c/idx.bin" })
            )
            .unwrap_err()
            .code(),
            "NOT_FOUND"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "cache.read",
                json!({ "path": "state/a.json" })
            )
            .unwrap_err()
            .code(),
            "NOT_FOUND"
        );
        assert_eq!(
            call(&session, &grants, PLUGIN_ID, "cache.list", json!({})).unwrap()["entries"][0]["path"],
            "c/idx.bin"
        );
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "cache.delete",
                json!({ "path": "c/idx.bin", "expectedHash": out["hash"] })
            )
            .unwrap(),
            json!({ "deleted": true })
        );
        // 另一个插件：自己的空区，读不到本插件的数据。
        assert_eq!(
            call(
                &session,
                &grants,
                OTHER_ID,
                "data.read",
                json!({ "path": "state/a.json" })
            )
            .unwrap_err()
            .code(),
            "NOT_FOUND"
        );
        assert_eq!(
            call(&session, &grants, OTHER_ID, "data.list", json!({})).unwrap()["entries"],
            json!([])
        );

        // 目标消失后仍带旧 expectedHash：WRITE_CONFLICT 且 currentHash 为空（不是 DOC_EXISTS /
        // NOT_FOUND），插件据此重读。
        let out = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "gone.txt", "text": "v" }),
        )
        .unwrap();
        let gone_hash = out["hash"].as_str().unwrap().to_string();
        fs::remove_file(data_file("gone.txt")).unwrap();
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "gone.txt", "text": "w", "expectedHash": gone_hash }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "WRITE_CONFLICT");
        assert!(
            matches!(err, CoreError::WriteConflict { current: None }),
            "目标消失时 currentHash 为空：{err:?}"
        );
        assert!(!data_file("gone.txt").exists());

        // 写只落在两处：`plugins/<id>/data/` 与 `.iris/plugins/<id>/`；别处一个字节都不新增。
        let mut plugin_files: Vec<String> = Vec::new();
        for base in [root.join("plugins"), root.join(".iris").join("plugins")] {
            for entry in walkdir::WalkDir::new(&base).follow_links(false) {
                let entry = entry.unwrap();
                if entry.file_type().is_file() {
                    plugin_files.push(
                        entry
                            .path()
                            .strip_prefix(&root)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
        }
        plugin_files.sort();
        assert_eq!(
            plugin_files,
            vec![
                format!("plugins/{OTHER_ID}/entry.js"),
                format!("plugins/{OTHER_ID}/manifest.json"),
                format!("plugins/{PLUGIN_ID}/data/bin.dat"),
                format!("plugins/{PLUGIN_ID}/data/state/a.json"),
                format!("plugins/{PLUGIN_ID}/entry.js"),
                format!("plugins/{PLUGIN_ID}/manifest.json"),
            ],
            "插件写只落在 data / cache 两处（cache 侧已删除，data 侧只剩已写文件）"
        );
        // vault 根只有夹具与两处插件区。
        let mut top: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        top.sort();
        assert_eq!(top, vec![".iris", "a.md", "iris.yaml", "plugins"]);

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_anywhere_in_the_data_area_are_rejected() {
        let root = temp_dir("symlink");
        let grants = temp_dir("symlink-grants");
        enable(&root, &[PLUGIN_ID]);
        write_plugin(&root, PLUGIN_ID);
        grant(
            &grants,
            &root,
            PLUGIN_ID,
            &[Capability::FsRead, Capability::FsWrite],
        );
        fs::write(root.join("a.md"), "# a\n").unwrap();
        let outside = temp_dir("symlink-outside");
        let session = open(&root);
        let outside_file = outside.join("leaked.txt");

        // 目标本身是符号链接。
        let data = root.join("plugins").join(PLUGIN_ID).join("data");
        fs::create_dir_all(&data).unwrap();
        std::os::unix::fs::symlink(&outside_file, data.join("y.txt")).unwrap();
        for (method, params) in [
            ("data.write", json!({ "path": "y.txt", "text": "x" })),
            ("data.read", json!({ "path": "y.txt" })),
            (
                "data.delete",
                json!({ "path": "y.txt", "expectedHash": "0" }),
            ),
        ] {
            assert_eq!(
                call(&session, &grants, PLUGIN_ID, method, params)
                    .unwrap_err()
                    .code(),
                "INVALID_PATH",
                "{method}"
            );
        }
        assert!(!outside_file.exists());
        // 中间目录是符号链接。
        std::os::unix::fs::symlink(&outside, data.join("sub")).unwrap();
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.write",
                json!({ "path": "sub/z.txt", "text": "x" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PATH"
        );
        assert!(!outside.join("z.txt").exists());
        // 区根（data 目录）是符号链接。
        fs::remove_dir_all(&data).unwrap();
        std::os::unix::fs::symlink(&outside, &data).unwrap();
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "data.write",
                json!({ "path": "z.txt", "text": "x" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PATH"
        );
        assert_eq!(
            call(&session, &grants, PLUGIN_ID, "data.list", json!({}))
                .unwrap_err()
                .code(),
            "INVALID_PATH"
        );
        assert!(!outside.join("z.txt").exists());
        fs::remove_file(&data).unwrap();
        // cache 的区根段（`.iris/plugins`）是符号链接（`.iris` 本身由开库建好）。
        let iris_plugins = root.join(".iris").join("plugins");
        std::os::unix::fs::symlink(&outside, &iris_plugins).unwrap();
        assert_eq!(
            call(
                &session,
                &grants,
                PLUGIN_ID,
                "cache.write",
                json!({ "path": "z.txt", "text": "x" })
            )
            .unwrap_err()
            .code(),
            "INVALID_PATH"
        );
        assert!(!outside.join("z.txt").exists());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn failed_atomic_writes_leave_no_residue() {
        let root = temp_dir("failwrite");
        let grants = temp_dir("failwrite-grants");
        enable(&root, &[PLUGIN_ID]);
        write_plugin(&root, PLUGIN_ID);
        grant(
            &grants,
            &root,
            PLUGIN_ID,
            &[Capability::FsWrite, Capability::FsRead],
        );
        let session = open(&root);
        let target = root
            .join("plugins")
            .join(PLUGIN_ID)
            .join("data")
            .join("x.txt");
        // 残留 = `.iris/tmp/` 或目标目录里的任何文件（目标尚未写成，目录应为空）。
        let leftovers = || -> Vec<String> {
            [
                root.join(".iris").join("tmp"),
                target.parent().unwrap().to_path_buf(),
            ]
            .into_iter()
            .flat_map(|dir| {
                fs::read_dir(&dir)
                    .map(|rd| {
                        rd.flatten()
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            })
            .collect()
        };
        crate::write::set_fail_write(true);
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "x.txt", "text": "x" }),
        )
        .unwrap_err();
        crate::write::set_fail_write(false);
        assert_eq!(err.code(), "IO");
        assert!(!target.exists());
        assert!(leftovers().is_empty(), "{:?}", leftovers());
        crate::write::set_fail_rename(true);
        let err = call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "x.txt", "text": "x" }),
        )
        .unwrap_err();
        crate::write::set_fail_rename(false);
        assert!(matches!(err, CoreError::Io(_)), "{err:?}");
        assert!(!target.exists());
        assert!(leftovers().is_empty(), "{:?}", leftovers());
        // 恢复后可写。
        call(
            &session,
            &grants,
            PLUGIN_ID,
            "data.write",
            json!({ "path": "x.txt", "text": "x" }),
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "x");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&grants);
    }
}
