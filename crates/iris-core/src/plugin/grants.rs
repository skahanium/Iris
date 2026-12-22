//! 授权存储（`docs/plugins.md` §2）。
//!
//! 授权存**宿主 app data**：不进 vault、不进 `.iris`、不随文件同步。
//! 键 = vault 身份 + pluginId + 能力；vault 身份取 canonical vault root 的 blake3 摘要
//! （移动 vault 即失效、需重新授权）。损坏或缺失一律按**无授权**处理（fail-closed）。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::error::CoreError;
use crate::model::Capability;
use crate::plugin::manifest::{capability_wire, parse_capability};

/// 授权文件名（位于宿主 app data 目录）。
pub const GRANTS_FILE: &str = "plugin-grants.json";

static APP_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 由宿主在启动时注入 app data 目录（只允许一次）。
pub fn init_app_data_dir(dir: impl Into<PathBuf>) -> Result<(), String> {
    APP_DATA_DIR
        .set(dir.into())
        .map_err(|_| "app data 目录已初始化".to_string())
}

/// 宿主 app data 目录（未初始化时为 `None`，管理命令返回 `UNAVAILABLE`）。
pub fn app_data_dir() -> Option<&'static Path> {
    APP_DATA_DIR.get().map(|p| p.as_path())
}

/// vault 身份：canonical root 的 blake3 十六进制摘要。
pub fn vault_id(root: &Path) -> String {
    let canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    blake3::hash(canon.to_string_lossy().as_bytes())
        .to_hex()
        .to_string()
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct GrantsFile {
    #[serde(default)]
    version: u32,
    /// vault 身份 → pluginId → 能力 wire 名列表。
    #[serde(default)]
    vaults: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

/// 授权存储：读写一个 JSON 文件，写入走 tmp + fsync + rename。
#[derive(Debug, Clone)]
pub struct GrantStore {
    dir: PathBuf,
}

impl GrantStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self) -> PathBuf {
        self.dir.join(GRANTS_FILE)
    }

    /// 读盘；缺失或损坏一律返回空（fail-closed），损坏时告警。
    fn load(&self) -> GrantsFile {
        let Ok(text) = std::fs::read_to_string(self.path()) else {
            return GrantsFile::default();
        };
        match serde_json::from_str::<GrantsFile>(&text) {
            Ok(file) => file,
            Err(e) => {
                tracing::warn!("插件授权文件损坏，按无授权处理：{e}");
                GrantsFile::default()
            }
        }
    }

    fn save(&self, file: &GrantsFile) -> Result<(), CoreError> {
        std::fs::create_dir_all(&self.dir)?;
        let text = serde_json::to_string_pretty(file)
            .map_err(|e| CoreError::Internal(format!("授权序列化失败：{e}")))?;
        let tmp = self
            .dir
            .join(format!("{GRANTS_FILE}.tmp-{}", std::process::id()));
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, self.path())?;
        Ok(())
    }

    fn entry(&self, vault_root: &Path, plugin_id: &str) -> BTreeSet<Capability> {
        self.load()
            .vaults
            .get(&vault_id(vault_root))
            .and_then(|plugins| plugins.get(plugin_id))
            .map(|wires| {
                wires
                    .iter()
                    .filter_map(|w| parse_capability(w).ok())
                    .collect::<BTreeSet<Capability>>()
            })
            .unwrap_or_default()
    }

    /// 某插件在该 vault 下**宿主已授予**的能力（不含 manifest 声明与启用状态）。
    pub fn granted(&self, vault_root: &Path, plugin_id: &str) -> BTreeSet<Capability> {
        self.entry(vault_root, plugin_id)
    }

    /// 该 vault 下全部插件的授权（外壳准入快照用）。
    pub fn all(&self, vault_root: &Path) -> Vec<(String, BTreeSet<Capability>)> {
        self.load()
            .vaults
            .get(&vault_id(vault_root))
            .map(|plugins| {
                plugins
                    .iter()
                    .map(|(id, wires)| {
                        (
                            id.clone(),
                            wires
                                .iter()
                                .filter_map(|w| parse_capability(w).ok())
                                .collect::<BTreeSet<Capability>>(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 授予一项能力（幂等）。
    pub fn grant(
        &self,
        vault_root: &Path,
        plugin_id: &str,
        capability: Capability,
    ) -> Result<(), CoreError> {
        let mut file = self.load();
        file.version = 1;
        let plugins = file.vaults.entry(vault_id(vault_root)).or_default();
        let wires = plugins.entry(plugin_id.to_string()).or_default();
        let wire = capability_wire(capability).to_string();
        if !wires.contains(&wire) {
            wires.push(wire);
            wires.sort();
        }
        self.save(&file)
    }

    /// 撤销一项能力（幂等；撤销后下一次网关调用即生效）。
    pub fn revoke(
        &self,
        vault_root: &Path,
        plugin_id: &str,
        capability: Capability,
    ) -> Result<(), CoreError> {
        let mut file = self.load();
        let wire = capability_wire(capability);
        if let Some(plugins) = file.vaults.get_mut(&vault_id(vault_root)) {
            if let Some(wires) = plugins.get_mut(plugin_id) {
                wires.retain(|w| w != wire);
                if wires.is_empty() {
                    plugins.remove(plugin_id);
                }
            }
            if plugins.is_empty() {
                file.vaults.remove(&vault_id(vault_root));
            }
        }
        self.save(&file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "iris-grants-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn temp_vault(tag: &str) -> PathBuf {
        let dir = temp_dir(tag);
        std::fs::write(dir.join("a.md"), "# a\n").unwrap();
        dir
    }

    #[test]
    fn missing_store_grants_nothing() {
        let vault = temp_vault("missing");
        let store = GrantStore::new(temp_dir("missing-appdata"));
        assert!(store.granted(&vault, "com.example.alpha").is_empty());
        let _ = std::fs::remove_dir_all(&vault);
    }

    #[test]
    fn grant_and_revoke_round_trip() {
        let vault = temp_vault("roundtrip");
        let app_data = temp_dir("roundtrip-appdata");
        let store = GrantStore::new(&app_data);
        store
            .grant(&vault, "com.example.alpha", Capability::FsRead)
            .unwrap();
        store
            .grant(&vault, "com.example.alpha", Capability::FsWrite)
            .unwrap();
        assert_eq!(
            store.granted(&vault, "com.example.alpha"),
            [Capability::FsRead, Capability::FsWrite].into()
        );
        // 幂等
        store
            .grant(&vault, "com.example.alpha", Capability::FsRead)
            .unwrap();
        assert_eq!(store.granted(&vault, "com.example.alpha").len(), 2);

        store
            .revoke(&vault, "com.example.alpha", Capability::FsWrite)
            .unwrap();
        assert_eq!(
            store.granted(&vault, "com.example.alpha"),
            [Capability::FsRead].into()
        );
        store
            .revoke(&vault, "com.example.alpha", Capability::FsRead)
            .unwrap();
        assert!(store.granted(&vault, "com.example.alpha").is_empty());
        let _ = std::fs::remove_dir_all(&vault);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    #[test]
    fn grants_never_land_in_the_vault() {
        let vault = temp_vault("isolation");
        let app_data = temp_dir("isolation-appdata");
        let store = GrantStore::new(&app_data);
        store
            .grant(&vault, "com.example.alpha", Capability::Network)
            .unwrap();
        assert!(app_data.join(GRANTS_FILE).exists());
        assert!(!vault.join(GRANTS_FILE).exists(), "授权不得写进 vault");
        assert!(!vault.join(".iris").join(GRANTS_FILE).exists());
        let _ = std::fs::remove_dir_all(&vault);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    #[test]
    fn corrupted_file_is_fail_closed() {
        let vault = temp_vault("corrupt");
        let app_data = temp_dir("corrupt-appdata");
        std::fs::write(app_data.join(GRANTS_FILE), "{ not json").unwrap();
        let store = GrantStore::new(&app_data);
        assert!(store.granted(&vault, "com.example.alpha").is_empty());
        let _ = std::fs::remove_dir_all(&vault);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    #[test]
    fn vaults_are_isolated() {
        let vault_a = temp_vault("vault-a");
        let vault_b = temp_vault("vault-b");
        let app_data = temp_dir("vaults-appdata");
        let store = GrantStore::new(&app_data);
        store
            .grant(&vault_a, "com.example.alpha", Capability::FsRead)
            .unwrap();
        assert!(store.granted(&vault_b, "com.example.alpha").is_empty());
        let _ = std::fs::remove_dir_all(&vault_a);
        let _ = std::fs::remove_dir_all(&vault_b);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    #[test]
    fn write_leaves_no_temp_file() {
        let vault = temp_vault("tmp");
        let app_data = temp_dir("tmp-appdata");
        let store = GrantStore::new(&app_data);
        store
            .grant(&vault, "com.example.alpha", Capability::FsRead)
            .unwrap();
        let leftovers: Vec<String> = std::fs::read_dir(&app_data)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "临时文件必须清理：{leftovers:?}");
        let _ = std::fs::remove_dir_all(&vault);
        let _ = std::fs::remove_dir_all(&app_data);
    }
}
