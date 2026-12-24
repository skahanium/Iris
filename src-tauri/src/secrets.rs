//! secure-storage 网关（M6-8F，`docs/plugins.md` §3「secure-storage」）。
//!
//! 值只存 OS keychain（macOS Keychain / Windows Credential Manager；Linux 不作承诺），
//! service = `iris.vault.<vault 身份>`、account = `<pluginId>/<key>` → **按 vault + plugin
//! 隔离**。**无文件回退**：值永不落文件，keychain 不可用即 `KEYCHAIN_UNAVAILABLE`。
//! 宿主 app data 只存**键名索引**（不含值），用于 `secrets.list` 与卸载清理；索引缺失 /
//! 损坏时 `list` 返回空、清理跳过并告警（fail-closed）。
//!
//! 停用不清密钥；卸载清理走 [`Secrets::purge_plugin`] / [`Secrets::purge_vault`]，只删该
//! 插件 / 该 vault 的条目，**不得**触及他人。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use iris_plugin_host::HostCallError;

/// 网关方法名（与 `docs/plugins.md` §3 方法表逐字一致，大小写敏感）。
pub const METHODS: &[&str] = &[
    "secrets.get",
    "secrets.set",
    "secrets.delete",
    "secrets.list",
];

/// 是否是 secure-storage 网关方法（宿主分派用）。
pub fn is_method(method: &str) -> bool {
    METHODS.contains(&method)
}

/// 键长度上限（字节）。
pub const MAX_KEY_BYTES: usize = 128;
/// 值大小上限（字节）。
pub const MAX_VALUE_BYTES: usize = 64 * 1024;
/// 每插件键数上限。
pub const MAX_KEYS_PER_PLUGIN: usize = 256;

/// 键名索引文件名（位于宿主 app data，与授权存储同目录；**只存键名，不含值**）。
pub const INDEX_FILE: &str = "plugin-secrets-index.json";

/// 网关内部错误（映射为契约错误码）。
#[derive(Debug)]
pub enum SecretError {
    NotFound,
    TooLarge(String),
    InvalidKey(String),
    LimitReached,
    Unavailable(String),
    InvalidParams(String),
}

impl SecretError {
    fn into_host(self) -> HostCallError {
        match self {
            Self::NotFound => HostCallError::new("SECRET_NOT_FOUND", "密钥不存在"),
            Self::TooLarge(detail) => HostCallError::new("SECRET_TOO_LARGE", detail),
            Self::InvalidKey(detail) => HostCallError::new("SECRET_INVALID_KEY", detail),
            Self::LimitReached => HostCallError::new(
                "SECRET_LIMIT_REACHED",
                format!("每插件键数已达上限（{MAX_KEYS_PER_PLUGIN}）"),
            ),
            Self::Unavailable(detail) => HostCallError::new("KEYCHAIN_UNAVAILABLE", detail),
            Self::InvalidParams(detail) => HostCallError::new("INVALID_PARAMS", detail),
        }
    }
}

/// OS keychain 后端（真实实现走 `keyring`；测试用内存实现，**不碰真 keychain**）。
pub trait Keychain: Send + Sync + 'static {
    fn set(&self, service: &str, account: &str, value: &str) -> Result<(), SecretError>;
    fn get(&self, service: &str, account: &str) -> Result<String, SecretError>;
    fn delete(&self, service: &str, account: &str) -> Result<(), SecretError>;
}

/// 真实后端：macOS Keychain / Windows Credential Manager。
pub struct KeyringKeychain;

impl Keychain for KeyringKeychain {
    fn set(&self, service: &str, account: &str, value: &str) -> Result<(), SecretError> {
        let entry = keyring::Entry::new(service, account)
            .map_err(|e| SecretError::Unavailable(format!("keychain 不可用：{e}")))?;
        entry
            .set_password(value)
            .map_err(|e| SecretError::Unavailable(format!("keychain 写入失败：{e}")))
    }

    fn get(&self, service: &str, account: &str) -> Result<String, SecretError> {
        let entry = keyring::Entry::new(service, account)
            .map_err(|e| SecretError::Unavailable(format!("keychain 不可用：{e}")))?;
        entry.get_password().map_err(|e| match e {
            keyring::Error::NoEntry => SecretError::NotFound,
            other => SecretError::Unavailable(format!("keychain 读取失败：{other}")),
        })
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), SecretError> {
        let entry = keyring::Entry::new(service, account)
            .map_err(|e| SecretError::Unavailable(format!("keychain 不可用：{e}")))?;
        entry.delete_password().map_err(|e| match e {
            keyring::Error::NoEntry => SecretError::NotFound,
            other => SecretError::Unavailable(format!("keychain 删除失败：{other}")),
        })
    }
}

/// 内存后端（测试用；语义与真实后端一致，含 `NotFound`；**不碰真 keychain**）。
#[cfg(test)]
pub struct MemoryKeychain {
    entries: Mutex<BTreeMap<(String, String), String>>,
}

#[cfg(test)]
impl Default for MemoryKeychain {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl MemoryKeychain {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(BTreeMap::new()),
        }
    }

    /// 当前条目数（测试断言用）。
    pub fn len(&self) -> usize {
        self.entries.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

#[cfg(test)]
impl Keychain for MemoryKeychain {
    fn set(&self, service: &str, account: &str, value: &str) -> Result<(), SecretError> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                (service.to_string(), account.to_string()),
                value.to_string(),
            );
        Ok(())
    }

    fn get(&self, service: &str, account: &str) -> Result<String, SecretError> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&(service.to_string(), account.to_string()))
            .cloned()
            .ok_or(SecretError::NotFound)
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), SecretError> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&(service.to_string(), account.to_string()))
            .map(|_| ())
            .ok_or(SecretError::NotFound)
    }
}

/// 索引里登记一个键名；返回是否已存在（已存在则不动）。键数上限在此裁决。
fn add_key(
    index: &mut IndexFile,
    vault_id: &str,
    plugin_id: &str,
    key: &str,
) -> Result<bool, SecretError> {
    let plugins = index.vaults.entry(vault_id.to_string()).or_default();
    let keys = plugins.entry(plugin_id.to_string()).or_default();
    if keys.iter().any(|k| k == key) {
        return Ok(true);
    }
    if keys.len() >= MAX_KEYS_PER_PLUGIN {
        return Err(SecretError::LimitReached);
    }
    keys.push(key.to_string());
    keys.sort();
    Ok(false)
}

/// 从索引移除一个键名；返回是否真的移除了。空插件 / 空 vault 条目一并清掉。
fn remove_key(index: &mut IndexFile, vault_id: &str, plugin_id: &str, key: &str) -> bool {
    let mut changed = false;
    let mut drop_plugin = false;
    let mut drop_vault = false;
    if let Some(plugins) = index.vaults.get_mut(vault_id) {
        if let Some(keys) = plugins.get_mut(plugin_id) {
            let before = keys.len();
            keys.retain(|k| k != key);
            changed = keys.len() != before;
            drop_plugin = keys.is_empty();
        }
        if drop_plugin {
            plugins.remove(plugin_id);
        }
        drop_vault = plugins.is_empty();
    }
    if drop_vault {
        index.vaults.remove(vault_id);
    }
    changed
}

/// 从索引移除整个插件条目（`purge_plugin` / `purge_vault` 用；宿主侧 08H 入口）。
#[allow(dead_code)]
fn remove_plugin(index: &mut IndexFile, vault_id: &str, plugin_id: &str) {
    let mut drop_vault = false;
    if let Some(plugins) = index.vaults.get_mut(vault_id) {
        plugins.remove(plugin_id);
        drop_vault = plugins.is_empty();
    }
    if drop_vault {
        index.vaults.remove(vault_id);
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct IndexFile {
    #[serde(default)]
    version: u32,
    /// vault 身份 → pluginId → 键名（**不含值**）。
    #[serde(default)]
    vaults: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

/// secure-storage 网关：键名索引 + keychain 后端。
pub struct Secrets {
    /// 索引目录；`None` 时每次调用取宿主 app data（未初始化即 `UNAVAILABLE`）。
    dir: Option<PathBuf>,
    keychain: Arc<dyn Keychain>,
    index: Mutex<Option<IndexFile>>,
}

impl Secrets {
    /// 生产构造：真实 keychain + 宿主 app data 里的键名索引。
    pub fn os() -> Self {
        Self {
            dir: None,
            keychain: Arc::new(KeyringKeychain),
            index: Mutex::new(None),
        }
    }

    /// 注入 keychain 后端与索引目录（测试用；不碰真 keychain）。
    #[cfg(test)]
    pub fn with_keychain(dir: impl Into<PathBuf>, keychain: Arc<dyn Keychain>) -> Self {
        Self {
            dir: Some(dir.into()),
            keychain,
            index: Mutex::new(None),
        }
    }

    fn dir(&self) -> Result<PathBuf, SecretError> {
        match &self.dir {
            Some(dir) => Ok(dir.clone()),
            None => iris_core::plugin::grants::app_data_dir()
                .map(Path::to_path_buf)
                .ok_or_else(|| {
                    SecretError::Unavailable("宿主 app data 未初始化（授权 / 索引不可用）".into())
                }),
        }
    }

    fn service(vault_id: &str) -> String {
        format!("iris.vault.{vault_id}")
    }

    fn account(plugin_id: &str, key: &str) -> String {
        format!("{plugin_id}/{key}")
    }

    /// 取（必要时载入）索引；缺失 / 损坏按空处理并告警（fail-closed）。
    fn with_index<T>(
        &self,
        f: impl FnOnce(&mut IndexFile, &Path) -> Result<T, SecretError>,
    ) -> Result<T, SecretError> {
        let dir = self.dir()?;
        let mut guard = self.index.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            let path = dir.join(INDEX_FILE);
            let loaded = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str::<IndexFile>(&text).ok());
            if loaded.is_none() && path.exists() {
                tracing::warn!("键名索引损坏，按空处理（fail-closed）：{}", path.display());
            }
            *guard = Some(loaded.unwrap_or_default());
        }
        let index = guard.as_mut().expect("索引已载入");
        f(index, &dir)
    }

    fn persist(dir: &Path, index: &IndexFile) -> Result<(), SecretError> {
        std::fs::create_dir_all(dir)
            .map_err(|e| SecretError::Unavailable(format!("无法创建索引目录：{e}")))?;
        let path = dir.join(INDEX_FILE);
        let tmp = dir.join(format!(
            "{INDEX_FILE}.tmp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        let text = serde_json::to_string_pretty(index)
            .map_err(|e| SecretError::Unavailable(format!("索引序列化失败：{e}")))?;
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&tmp)
                .map_err(|e| SecretError::Unavailable(format!("索引写入失败：{e}")))?;
            file.write_all(text.as_bytes())
                .and_then(|_| file.sync_all())
                .map_err(|e| SecretError::Unavailable(format!("索引写入失败：{e}")))?;
        }
        std::fs::rename(&tmp, &path)
            .map_err(|e| SecretError::Unavailable(format!("索引提交失败：{e}")))
    }

    /// 键名列表（只含键名）。
    pub fn list(&self, vault_id: &str, plugin_id: &str) -> Result<Vec<String>, SecretError> {
        self.with_index(|index, _| {
            Ok(index
                .vaults
                .get(vault_id)
                .and_then(|plugins| plugins.get(plugin_id))
                .cloned()
                .unwrap_or_default())
        })
    }

    pub fn get(&self, vault_id: &str, plugin_id: &str, key: &str) -> Result<String, SecretError> {
        validate_key(key)?;
        self.keychain
            .get(&Self::service(vault_id), &Self::account(plugin_id, key))
    }

    /// 写入：先在索引预登记键名，再写 keychain；keychain 失败即回滚索引（不留孤儿键）。
    pub fn set(
        &self,
        vault_id: &str,
        plugin_id: &str,
        key: &str,
        value: &str,
    ) -> Result<(), SecretError> {
        validate_key(key)?;
        validate_value(value)?;
        let service = Self::service(vault_id);
        let account = Self::account(plugin_id, key);
        let existed = self.with_index(|index, dir| {
            let existed = add_key(index, vault_id, plugin_id, key)?;
            if !existed && let Err(err) = Self::persist(dir, index) {
                remove_key(index, vault_id, plugin_id, key);
                return Err(err);
            }
            Ok(existed)
        })?;
        if let Err(err) = self.keychain.set(&service, &account, value) {
            if !existed {
                // keychain 写失败：回滚索引预登记，不留不可清理的孤儿键。
                let _ = self.with_index(|index, dir| {
                    if remove_key(index, vault_id, plugin_id, key) {
                        Self::persist(dir, index)?;
                    }
                    Ok(())
                });
            }
            return Err(err);
        }
        Ok(())
    }

    /// 删除：先删 keychain，再从索引移除键名。
    pub fn delete(&self, vault_id: &str, plugin_id: &str, key: &str) -> Result<(), SecretError> {
        validate_key(key)?;
        self.keychain
            .delete(&Self::service(vault_id), &Self::account(plugin_id, key))?;
        self.with_index(|index, dir| {
            if remove_key(index, vault_id, plugin_id, key) {
                Self::persist(dir, index)?;
            }
            Ok(())
        })
    }

    /// 卸载清理：只删该插件自己的条目（`NoEntry` 视为已清理），返回删除的键数。
    /// 宿主函数，入口在 M6-8H 的「立即卸载全部」；本阶段无调用方。
    #[allow(dead_code)]
    pub fn purge_plugin(&self, vault_id: &str, plugin_id: &str) -> Result<usize, SecretError> {
        let keys = self.list(vault_id, plugin_id)?;
        let service = Self::service(vault_id);
        let mut removed = 0usize;
        for key in &keys {
            match self
                .keychain
                .delete(&service, &Self::account(plugin_id, key))
            {
                Ok(()) | Err(SecretError::NotFound) => removed += 1,
                Err(other) => return Err(other),
            }
        }
        self.with_index(|index, dir| {
            remove_plugin(index, vault_id, plugin_id);
            Self::persist(dir, index)?;
            Ok(())
        })?;
        Ok(removed)
    }

    /// 卸载全部（该 vault 内所有插件）；只触及该 vault 的条目。
    /// 宿主函数，入口在 M6-8H；本阶段无调用方。
    #[allow(dead_code)]
    pub fn purge_vault(&self, vault_id: &str) -> Result<usize, SecretError> {
        let plugin_ids: Vec<String> = self.with_index(|index, _| {
            Ok(index
                .vaults
                .get(vault_id)
                .map(|plugins| plugins.keys().cloned().collect())
                .unwrap_or_default())
        })?;
        let mut removed = 0usize;
        for plugin_id in plugin_ids {
            removed += self.purge_plugin(vault_id, &plugin_id)?;
        }
        Ok(removed)
    }

    /// 执行一次网关调用（准入与 vault 身份由宿主在调用前完成）。
    pub fn call(
        &self,
        vault_id: &str,
        plugin_id: &str,
        method: &str,
        params: &Value,
    ) -> Result<Value, HostCallError> {
        if !is_method(method) {
            return Err(HostCallError::new(
                "INVALID_COMMAND",
                format!("未知网关方法：{method}"),
            ));
        }
        let result: Result<Value, SecretError> = match method {
            "secrets.list" => self
                .list(vault_id, plugin_id)
                .map(|keys| json!({ "keys": keys })),
            "secrets.get" => key_param(params)
                .and_then(|key| self.get(vault_id, plugin_id, &key))
                .map(|value| json!({ "value": value })),
            "secrets.set" => (|| {
                let key = key_param(params)?;
                let value = params
                    .get("value")
                    .and_then(Value::as_str)
                    .ok_or_else(|| SecretError::InvalidParams("value 必须是字符串".into()))?;
                self.set(vault_id, plugin_id, &key, value)
                    .map(|()| json!({ "stored": true }))
            })(),
            "secrets.delete" => key_param(params)
                .and_then(|key| self.delete(vault_id, plugin_id, &key))
                .map(|()| json!({ "deleted": true })),
            _ => Err(SecretError::InvalidParams(format!("未知方法：{method}"))),
        };
        result.map_err(SecretError::into_host)
    }
}

fn key_param(params: &Value) -> Result<String, SecretError> {
    params
        .get("key")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| SecretError::InvalidParams("key 必须是字符串".into()))
}

/// 键：1–128 B、字符集 `[A-Za-z0-9._-]`、不以 `.` 开头。
fn validate_key(key: &str) -> Result<(), SecretError> {
    if key.is_empty() || key.len() > MAX_KEY_BYTES {
        return Err(SecretError::InvalidKey(format!(
            "键长度须为 1–{MAX_KEY_BYTES} 字节：{key}"
        )));
    }
    if key.starts_with('.') {
        return Err(SecretError::InvalidKey(format!("键不得以 `.` 开头：{key}")));
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(SecretError::InvalidKey(format!(
            "键只能含 `[A-Za-z0-9._-]`：{key}"
        )));
    }
    Ok(())
}

/// 值：非空 UTF-8、≤64 KiB（空串用 `secrets.delete` 表达）。
fn validate_value(value: &str) -> Result<(), SecretError> {
    if value.is_empty() {
        return Err(SecretError::InvalidParams(
            "值不得为空（删除用 secrets.delete）".into(),
        ));
    }
    if value.len() > MAX_VALUE_BYTES {
        return Err(SecretError::TooLarge(format!(
            "值超过上限（{MAX_VALUE_BYTES} 字节）"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secrets() -> (Secrets, Arc<MemoryKeychain>, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "iris-secrets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let keychain = Arc::new(MemoryKeychain::new());
        (
            Secrets::with_keychain(dir.clone(), keychain.clone()),
            keychain,
            dir,
        )
    }

    #[test]
    fn round_trip_list_and_isolation() {
        let (store, keychain, dir) = secrets();
        store.set("v1", "com.a", "token", "s3cret").unwrap();
        store.set("v1", "com.a", "other", "x").unwrap();
        store.set("v1", "com.b", "token", "b-secret").unwrap();
        store.set("v2", "com.a", "token", "other-vault").unwrap();

        assert_eq!(store.get("v1", "com.a", "token").unwrap(), "s3cret");
        assert_eq!(store.get("v1", "com.b", "token").unwrap(), "b-secret");
        assert_eq!(store.get("v2", "com.a", "token").unwrap(), "other-vault");
        assert_eq!(store.list("v1", "com.a").unwrap(), vec!["other", "token"]);
        assert!(store.list("v1", "com.c").unwrap().is_empty());
        assert!(matches!(
            store.get("v1", "com.a", "missing"),
            Err(SecretError::NotFound)
        ));

        // 值只在 keychain：索引文件里不得出现值。
        let index_text = std::fs::read_to_string(dir.join(INDEX_FILE)).unwrap();
        assert!(!index_text.contains("s3cret") && !index_text.contains("b-secret"));
        assert!(index_text.contains("token"));
        assert_eq!(keychain.len(), 4);

        // 删除后 keychain 与索引都清掉。
        store.delete("v1", "com.a", "token").unwrap();
        assert!(matches!(
            store.get("v1", "com.a", "token"),
            Err(SecretError::NotFound)
        ));
        assert_eq!(store.list("v1", "com.a").unwrap(), vec!["other"]);
        assert!(matches!(
            store.delete("v1", "com.a", "token"),
            Err(SecretError::NotFound)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_value_and_count_limits() {
        let (store, _keychain, dir) = secrets();
        for bad in [
            "",
            ".hidden",
            "a/b",
            "a b",
            "a\nb",
            &"k".repeat(MAX_KEY_BYTES + 1),
        ] {
            assert!(
                matches!(
                    store.set("v", "p", bad, "v"),
                    Err(SecretError::InvalidKey(_))
                ),
                "{bad:?}"
            );
        }
        assert!(matches!(
            store.set("v", "p", "k", ""),
            Err(SecretError::InvalidParams(_))
        ));
        assert!(matches!(
            store.set("v", "p", "k", &"x".repeat(MAX_VALUE_BYTES + 1)),
            Err(SecretError::TooLarge(_))
        ));
        // 键数上限。
        for i in 0..MAX_KEYS_PER_PLUGIN {
            store.set("v", "p", &format!("k{i}"), "v").unwrap();
        }
        assert!(matches!(
            store.set("v", "p", "overflow", "v"),
            Err(SecretError::LimitReached)
        ));
        // 覆盖已有键不受键数上限影响。
        store.set("v", "p", "k0", "v2").unwrap();
        assert_eq!(store.get("v", "p", "k0").unwrap(), "v2");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn purge_only_touches_its_own_entries() {
        let (store, keychain, dir) = secrets();
        store.set("v1", "com.a", "k1", "a1").unwrap();
        store.set("v1", "com.a", "k2", "a2").unwrap();
        store.set("v1", "com.b", "k1", "b1").unwrap();
        store.set("v2", "com.a", "k1", "v2a").unwrap();

        assert_eq!(store.purge_plugin("v1", "com.a").unwrap(), 2);
        assert!(store.list("v1", "com.a").unwrap().is_empty());
        assert_eq!(
            store.get("v1", "com.b", "k1").unwrap(),
            "b1",
            "别的插件不受影响"
        );
        assert_eq!(
            store.get("v2", "com.a", "k1").unwrap(),
            "v2a",
            "别的 vault 不受影响"
        );

        assert_eq!(store.purge_vault("v1").unwrap(), 1);
        assert!(matches!(
            store.get("v1", "com.b", "k1"),
            Err(SecretError::NotFound)
        ));
        assert_eq!(store.get("v2", "com.a", "k1").unwrap(), "v2a");
        assert_eq!(keychain.len(), 1, "只剩另一个 vault 的条目");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_or_missing_index_is_fail_closed() {
        let (store, _keychain, dir) = secrets();
        store.set("v", "p", "k", "v").unwrap();
        // 索引损坏：list 返回空（不报错、不猜），keychain 里的值仍可按 key 读到。
        std::fs::write(dir.join(INDEX_FILE), "{ not json").unwrap();
        let store2 = Secrets::with_keychain(dir.clone(), Arc::new(MemoryKeychain::new()));
        assert!(store2.list("v", "p").unwrap().is_empty());
        // 索引缺失：同样空。
        std::fs::remove_file(dir.join(INDEX_FILE)).unwrap();
        let store3 = Secrets::with_keychain(dir.clone(), Arc::new(MemoryKeychain::new()));
        assert!(store3.list("v", "p").unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keychain_failure_rolls_the_index_back() {
        struct FailingKeychain;
        impl Keychain for FailingKeychain {
            fn set(&self, _: &str, _: &str, _: &str) -> Result<(), SecretError> {
                Err(SecretError::Unavailable("keychain 锁定".into()))
            }
            fn get(&self, _: &str, _: &str) -> Result<String, SecretError> {
                Err(SecretError::Unavailable("keychain 锁定".into()))
            }
            fn delete(&self, _: &str, _: &str) -> Result<(), SecretError> {
                Err(SecretError::Unavailable("keychain 锁定".into()))
            }
        }
        let dir = std::env::temp_dir().join(format!(
            "iris-secrets-fail-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Secrets::with_keychain(dir.clone(), Arc::new(FailingKeychain));
        assert!(matches!(
            store.set("v", "p", "k", "value"),
            Err(SecretError::Unavailable(_))
        ));
        assert!(
            store.list("v", "p").unwrap().is_empty(),
            "keychain 写入失败不得留下索引条目（否则成为不可清理的孤儿键）"
        );
        // 值绝不落文件：目录里只有（可能不存在的）索引，没有任何值文件。
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            assert!(
                !text.contains("value"),
                "值不得落文件：{}",
                entry.path().display()
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn method_table_and_error_codes() {
        let (store, _keychain, dir) = secrets();
        assert!(is_method("secrets.get") && is_method("secrets.list"));
        assert!(!is_method("secrets.write") && !is_method("SECRETS.GET"));
        let err = store
            .call("v", "p", "secrets.write", &json!({}))
            .unwrap_err();
        assert_eq!(err.code, "INVALID_COMMAND");
        assert_eq!(
            store
                .call("v", "p", "secrets.get", &json!({}))
                .unwrap_err()
                .code,
            "INVALID_PARAMS"
        );
        assert_eq!(
            store
                .call("v", "p", "secrets.get", &json!({ "key": "../escape" }))
                .unwrap_err()
                .code,
            "SECRET_INVALID_KEY"
        );
        assert_eq!(
            store
                .call("v", "p", "secrets.get", &json!({ "key": "missing" }))
                .unwrap_err()
                .code,
            "SECRET_NOT_FOUND"
        );
        assert_eq!(
            store
                .call("v", "p", "secrets.set", &json!({ "key": "k", "value": "" }))
                .unwrap_err()
                .code,
            "INVALID_PARAMS"
        );
        assert_eq!(
            store
                .call(
                    "v",
                    "p",
                    "secrets.set",
                    &json!({ "key": "k", "value": "x".repeat(MAX_VALUE_BYTES + 1) })
                )
                .unwrap_err()
                .code,
            "SECRET_TOO_LARGE"
        );
        assert_eq!(
            store
                .call(
                    "v",
                    "p",
                    "secrets.set",
                    &json!({ "key": "k", "value": "v" })
                )
                .unwrap(),
            json!({ "stored": true })
        );
        assert_eq!(
            store
                .call("v", "p", "secrets.get", &json!({ "key": "k" }))
                .unwrap(),
            json!({ "value": "v" })
        );
        assert_eq!(
            store.call("v", "p", "secrets.list", &json!({})).unwrap(),
            json!({ "keys": ["k"] })
        );
        assert_eq!(
            store
                .call("v", "p", "secrets.delete", &json!({ "key": "k" }))
                .unwrap(),
            json!({ "deleted": true })
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
