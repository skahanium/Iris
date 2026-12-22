//! 插件准入与授权（M6-8B）。契约见 `docs/plugins.md`。
//!
//! 本模块只做**静态准入与授权计算**：不加载插件代码、不执行插件、不注册任何贡献
//! （运行时在 M6-8C，命令开放在 M6-8D，网关在 M6-8E / 08F，UI 在 M6-8G）。

pub mod grants;
pub mod manifest;

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::model::{Capability, PluginAccess};

pub use manifest::{
    API_VERSION, Admission, MANIFEST_FILE, ManifestError, PluginManifest, Refusal, RendererDecl,
    RendererMatch, SlotDecl,
};

/// vault 内插件目录名（**顶层**；`plugins/` 不参与扫描、索引与监听）。
pub const PLUGIN_DIR: &str = "plugins";

/// 宿主命名的插槽集合（`plugins.md` §6；首个 = 状态栏项）。
pub const HOST_SLOTS: &[&str] = &["statusbar"];

/// 全部能力 wire 名（与 `Capability` 的 `#[serde(rename)]` 逐字一致）。
pub const CAPABILITY_WIRES: &[&str] = &[
    "fs-read",
    "fs-write",
    "network",
    "ui:slot",
    "editor:decorate",
    "secure-storage",
];

/// 全部能力（顺序与 `CAPABILITY_WIRES` 一致）。
pub fn all_capabilities() -> Vec<Capability> {
    CAPABILITY_WIRES
        .iter()
        .filter_map(|w| manifest::parse_capability(w).ok())
        .collect()
}

/// 外壳准入快照里的一项授权。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginGrantEntry {
    pub plugin_id: String,
    pub capabilities: Vec<Capability>,
}

/// 外壳围栏加载器的准入快照：**与内核结论同源，外壳不自建**（debt C9 尾句）。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginAdmission {
    pub enabled_plugin_ids: Vec<String>,
    pub grants: Vec<PluginGrantEntry>,
}

/// `app.pluginList` / 设置页的条目：声明、授权与有效授权分列，未准入给原因。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginListEntry {
    pub plugin_id: String,
    pub enabled: bool,
    pub admitted: bool,
    pub declared: Vec<Capability>,
    pub granted: Vec<Capability>,
    pub effective: Vec<Capability>,
    pub refusal: Option<String>,
}

/// 生成外壳准入快照（启用列表来自 `iris.yaml`，授权来自宿主 app data）。
pub fn admission_snapshot(vault_root: &Path, grants_dir: Option<&Path>) -> PluginAdmission {
    let registry = crate::properties::load_registry(vault_root);
    let grants = grants_dir
        .map(|dir| grants::GrantStore::new(dir).all(vault_root))
        .unwrap_or_default();
    PluginAdmission {
        enabled_plugin_ids: registry.plugins_enabled,
        grants: grants
            .into_iter()
            .map(|(plugin_id, caps)| PluginGrantEntry {
                plugin_id,
                capabilities: caps.into_iter().collect(),
            })
            .collect(),
    }
}

/// 列出 vault 内全部候选插件（已准入 + 被拒），供 `app.pluginList` 与设置页使用。
pub fn list_plugins(vault_root: &Path, grants_dir: Option<&Path>) -> Vec<PluginListEntry> {
    let admission = manifest::admit_all(vault_root);
    let registry = crate::properties::load_registry(vault_root);
    let store = grants_dir.map(grants::GrantStore::new);
    let granted = |id: &str| {
        store
            .as_ref()
            .map(|s| s.granted(vault_root, id))
            .unwrap_or_default()
    };
    let enabled = |id: &str| registry.plugins_enabled.iter().any(|e| e == id);

    let mut out: Vec<PluginListEntry> = Vec::new();
    for m in &admission.admitted {
        let g = granted(&m.id);
        out.push(PluginListEntry {
            plugin_id: m.id.clone(),
            enabled: enabled(&m.id),
            admitted: true,
            declared: m.permissions.iter().copied().collect(),
            effective: effective(&m.permissions, &g, enabled(&m.id))
                .into_iter()
                .collect(),
            granted: g.into_iter().collect(),
            refusal: None,
        });
    }
    for r in &admission.refused {
        out.push(PluginListEntry {
            plugin_id: r.plugin_id.clone(),
            enabled: enabled(&r.plugin_id),
            admitted: false,
            declared: Vec::new(),
            granted: granted(&r.plugin_id).into_iter().collect(),
            effective: Vec::new(),
            refusal: Some(r.reason.clone()),
        });
    }
    out.sort_by(|a, b| a.plugin_id.cmp(&b.plugin_id));
    out
}

/// 准入失败原因（映射到 `PluginDenyReason` / 宿主错误）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmitError {
    /// manifest 缺失 / 无效 / 未通过准入（`plugins.md` §2 的 `not_admitted`）。
    NotAdmitted(String),
    /// 未在 `iris.yaml` 的 `plugins.enabled` 中启用。
    Disabled,
    /// 宿主未初始化授权存储（app data 目录）。
    GrantsUnavailable,
}

impl std::fmt::Display for AdmitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAdmitted(reason) => write!(f, "插件未通过准入：{reason}"),
            Self::Disabled => write!(f, "插件未启用"),
            Self::GrantsUnavailable => write!(f, "授权存储不可用（宿主未初始化 app data 目录）"),
        }
    }
}

/// 有效授权 = manifest ∩ grant ∩ enabled。
pub fn effective(
    declared: &BTreeSet<Capability>,
    granted: &BTreeSet<Capability>,
    enabled: bool,
) -> BTreeSet<Capability> {
    if !enabled {
        return BTreeSet::new();
    }
    declared.intersection(granted).copied().collect()
}

/// 现场准入：读启用状态、manifest 与授权，产生**不可伪造**的 `PluginAccess`。
///
/// 每一次网关调用都重新读盘，因此撤权 / 禁用在下一次调用前生效（`plugins.md` §2）。
/// `grants_dir` 是宿主 app data 目录（不进 vault、不进 `.iris`）。
pub fn admit(
    vault_root: &Path,
    plugin_id: &str,
    grants_dir: Option<&Path>,
) -> Result<PluginAccess, AdmitError> {
    let enabled = crate::properties::load_registry(vault_root)
        .plugins_enabled
        .iter()
        .any(|id| id == plugin_id);
    if !enabled {
        return Err(AdmitError::Disabled);
    }
    let plugin_dir = vault_root.join(PLUGIN_DIR).join(plugin_id);
    let manifest = manifest::load_manifest(&plugin_dir, plugin_id)
        .map_err(|e| AdmitError::NotAdmitted(e.to_string()))?;
    let Some(dir) = grants_dir else {
        return Err(AdmitError::GrantsUnavailable);
    };
    let granted = grants::GrantStore::new(dir).granted(vault_root, plugin_id);
    let effective = effective(&manifest.permissions, &granted, true);
    Ok(PluginAccess::from_admitted(
        plugin_id.to_string(),
        effective,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_is_intersection_and_requires_enabled() {
        let declared: BTreeSet<Capability> = [Capability::FsRead, Capability::FsWrite].into();
        let granted: BTreeSet<Capability> = [Capability::FsRead].into();
        assert_eq!(
            effective(&declared, &granted, true),
            [Capability::FsRead].into()
        );
        assert!(effective(&declared, &granted, false).is_empty());
    }

    #[test]
    fn capability_wires_match_enum() {
        assert_eq!(all_capabilities().len(), CAPABILITY_WIRES.len());
        for wire in CAPABILITY_WIRES {
            assert!(manifest::parse_capability(wire).is_ok(), "{wire}");
        }
    }

    #[test]
    fn host_slots_start_with_statusbar() {
        assert_eq!(HOST_SLOTS.first(), Some(&"statusbar"));
    }
}
