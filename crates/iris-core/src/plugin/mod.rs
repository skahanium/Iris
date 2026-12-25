//! 插件准入与授权（M6-8B）。契约见 `docs/plugins.md`。
//!
//! 本模块只做**静态准入与授权计算**：不加载插件代码、不执行插件、不注册任何贡献
//! （运行时在 M6-8C，命令开放在 M6-8D，网关在 M6-8E / 08F，UI 在 M6-8G）。
//! [`gateway`] 是 M6-8E 的文件网关：固定方法面、现场准入、宿主代理 IO。

pub mod gateway;
pub mod grants;
pub mod manifest;

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::error::CoreError;
use crate::model::{Capability, PluginAccess};

pub use manifest::{
    API_VERSION, Admission, MANIFEST_FILE, ManifestError, PluginManifest, Refusal, RendererDecl,
    RendererMatch, SlotDecl,
};

/// vault 内插件目录名（**顶层**；`plugins/` 不参与扫描、索引与监听）。
pub const PLUGIN_DIR: &str = "plugins";

/// 目录名是否是插件目录：**不分大小写**（macOS / Windows 默认大小写不敏感，
/// `Plugins/` 与 `plugins/` 是同一目录；扫描、监听与写入闸门共用这一口径）。
pub fn is_plugin_dir_name(name: &str) -> bool {
    name.eq_ignore_ascii_case(PLUGIN_DIR)
}

/// vault 相对路径是否落在顶层插件目录 `plugins/` 之下（按 [`is_plugin_dir_name`]）。
pub fn is_plugin_data_path(rel: &str) -> bool {
    rel.split('/').next().is_some_and(is_plugin_dir_name)
}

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
    /// 通过静态准入（manifest 有效且未与已准入插件冲突）的插件——与网关现场准入同源；
    /// 外壳据此产出 `not_admitted`，不再只看「启用 + 授权」。
    pub admitted_plugin_ids: Vec<String>,
    pub grants: Vec<PluginGrantEntry>,
    /// M6-8G：已准入插件的渲染器声明（`id/info/match/caseSensitive/requires/pluginId`），
    /// 外壳围栏注册表据此走 `loadFenceRendererRegistry` 的同一条准入路径。
    pub renderers: Vec<PluginRendererDecl>,
    /// M6-8G：已准入插件的插槽贡献声明（`pluginId/contributionId/slot/label/icon`），
    /// 状态栏按 `pluginId` 再 `contributionId` 升序渲染。
    pub slots: Vec<PluginSlotDecl>,
}

/// 准入快照里的一条渲染器声明（M6-8G；`match` 是 wire 名 `exact` / `prefix`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginRendererDecl {
    pub plugin_id: String,
    pub id: String,
    pub info: String,
    #[serde(rename = "match")]
    pub match_: String,
    pub case_sensitive: bool,
    pub requires: Vec<Capability>,
}

/// 准入快照里的一条插槽贡献声明（M6-8G）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginSlotDecl {
    pub plugin_id: String,
    pub contribution_id: String,
    pub slot: String,
    pub label: String,
    pub icon: Option<String>,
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

/// 生成外壳准入快照（启用列表来自 `iris.yaml`，准入来自 `admit_all`，授权来自宿主 app data）。
pub fn admission_snapshot(vault_root: &Path, grants_dir: Option<&Path>) -> PluginAdmission {
    let registry = crate::properties::load_registry(vault_root);
    let grants = grants_dir
        .map(|dir| grants::GrantStore::new(dir).all(vault_root))
        .unwrap_or_default();
    let admitted = manifest::admit_all(vault_root).admitted;
    let mut renderers = Vec::new();
    let mut slots = Vec::new();
    for m in &admitted {
        for r in &m.renderers {
            renderers.push(PluginRendererDecl {
                plugin_id: m.id.clone(),
                id: r.id.clone(),
                info: r.info.clone(),
                match_: match r.match_ {
                    RendererMatch::Exact => "exact".to_string(),
                    RendererMatch::Prefix => "prefix".to_string(),
                },
                case_sensitive: r.case_sensitive,
                requires: r.requires.iter().copied().collect(),
            });
        }
        for s in &m.slots {
            slots.push(PluginSlotDecl {
                plugin_id: m.id.clone(),
                contribution_id: s.contribution_id.clone(),
                slot: s.slot.clone(),
                label: s.label.clone(),
                icon: s.icon.clone(),
            });
        }
    }
    renderers.sort_by(|a, b| a.plugin_id.cmp(&b.plugin_id).then_with(|| a.id.cmp(&b.id)));
    slots.sort_by(|a, b| {
        a.slot
            .cmp(&b.slot)
            .then_with(|| a.plugin_id.cmp(&b.plugin_id))
            .then_with(|| a.contribution_id.cmp(&b.contribution_id))
    });
    PluginAdmission {
        enabled_plugin_ids: registry.plugins_enabled,
        admitted_plugin_ids: admitted.iter().map(|m| m.id.clone()).collect(),
        grants: grants
            .into_iter()
            .map(|(plugin_id, caps)| PluginGrantEntry {
                plugin_id,
                capabilities: caps.into_iter().collect(),
            })
            .collect(),
        renderers,
        slots,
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
    // 先验 ID：非法 ID（含路径分隔符 / `..`）不得进入任何路径拼接。
    if !crate::commands::is_valid_command_id(plugin_id) {
        return Err(AdmitError::NotAdmitted(format!(
            "插件 ID 不合法：`{plugin_id}`"
        )));
    }
    let enabled = crate::properties::load_registry(vault_root)
        .plugins_enabled
        .iter()
        .any(|id| id == plugin_id);
    if !enabled {
        return Err(AdmitError::Disabled);
    }
    // 与 `list_plugins` 走同一条准入路径（`admit_all`）：单插件原子校验 + 跨插件冲突
    // 「拒绝加载」必须在这里同样成立——否则被冲突拒绝的插件仍能经网关执行命令。
    // 符号链接的插件目录不在 `discover` 结果里（只认真实目录），因此同样被拒。
    let admission = manifest::admit_all(vault_root);
    let manifest = match admission.admitted.iter().find(|m| m.id == plugin_id) {
        Some(m) => m,
        None => {
            let reason = admission
                .refused
                .iter()
                .find(|r| r.plugin_id == plugin_id)
                .map(|r| r.reason.clone())
                .unwrap_or_else(|| format!("未发现插件目录 `plugins/{plugin_id}/`"));
            return Err(AdmitError::NotAdmitted(reason));
        }
    };
    let Some(dir) = grants_dir else {
        return Err(AdmitError::GrantsUnavailable);
    };
    let granted = grants::GrantStore::new(dir).granted(vault_root, plugin_id);
    let effective = effective(&manifest.permissions, &granted, true);
    Ok(PluginAccess::from_admitted_with_decls(
        plugin_id.to_string(),
        effective,
        manifest.network_allow.clone(),
        manifest.renderers.clone(),
        manifest.slots.clone(),
    ))
}

/// 网关调用的现场准入 + 单能力检查（M6-8E / M6-8F 共用）：拒绝映射与
/// `commands::execute_for_plugin_id` 同一套——`command` 填方法名、`capabilities` 只列缺的能力；
/// 授权存储不可用是 `UNAVAILABLE`（不是拒绝）。
pub fn admit_with_capability(
    vault_root: &Path,
    plugin_id: &str,
    grants_dir: Option<&Path>,
    command: &str,
    capability: Capability,
) -> Result<PluginAccess, CoreError> {
    let access = admit(vault_root, plugin_id, grants_dir).map_err(|e| match e {
        AdmitError::Disabled => CoreError::PluginAccessDenied {
            reason: crate::model::PluginDenyReason::PluginDisabled,
            command: command.to_string(),
            capabilities: Vec::new(),
        },
        AdmitError::NotAdmitted(reason) => {
            tracing::warn!(plugin = plugin_id, %reason, "插件未通过准入");
            CoreError::PluginAccessDenied {
                reason: crate::model::PluginDenyReason::NotAdmitted,
                command: command.to_string(),
                capabilities: Vec::new(),
            }
        }
        AdmitError::GrantsUnavailable => CoreError::Unavailable,
    })?;
    if access.has(capability) {
        Ok(access)
    } else {
        Err(CoreError::PluginAccessDenied {
            reason: crate::model::PluginDenyReason::CapabilityNotGranted,
            command: command.to_string(),
            capabilities: vec![capability],
        })
    }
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

    /// M6-8F：`admit` 把已准入 manifest 的 `networkAllow` 带进 `PluginAccess`；
    /// 未声明时为空（网关侧 fail-closed）。
    #[test]
    fn admit_carries_the_declared_network_allowlist() {
        use std::fs;
        let id = "com.example.alpha";
        let root = std::env::temp_dir().join(format!(
            "iris-admit-network-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir = root.join(PLUGIN_DIR).join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("entry.js"), "// noop\n").unwrap();
        fs::write(
            dir.join(manifest::MANIFEST_FILE),
            format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["network"],"networkAllow":["api.example.com"]}}"#
            ),
        )
        .unwrap();
        // `plugins.enabled` 启用 + 授权 `network`。
        fs::write(
            root.join("iris.yaml"),
            format!("plugins:\n  enabled: [{id}]\n"),
        )
        .unwrap();
        let grants_dir = root.join("grants");
        fs::create_dir_all(&grants_dir).unwrap();
        grants::GrantStore::new(&grants_dir)
            .grant(&root, id, Capability::Network)
            .unwrap();

        let access = admit(&root, id, Some(&grants_dir)).unwrap();
        assert!(access.has(Capability::Network));
        assert_eq!(access.network_allow(), ["api.example.com".to_string()]);
        assert_eq!(access.plugin_id(), id);

        // 未声明白名单的插件：能力可授权，但白名单为空。
        fs::write(
            dir.join(manifest::MANIFEST_FILE),
            format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["network"]}}"#
            ),
        )
        .unwrap();
        let access = admit(&root, id, Some(&grants_dir)).unwrap();
        assert!(access.has(Capability::Network));
        assert!(access.network_allow().is_empty());

        // 旧构造途径（无白名单）保持空列表。
        let blank = PluginAccess::from_admitted(id, [Capability::Network]);
        assert!(blank.network_allow().is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    /// M6-8G：`admission_snapshot` 带出已准入插件的渲染器 / 插槽声明（未准入不带）；
    /// `admit` 的 `PluginAccess` 也带同一份声明。
    #[test]
    fn admission_snapshot_carries_renderer_and_slot_declarations() {
        use std::fs;
        let id = "com.example.alpha";
        let root = std::env::temp_dir().join(format!(
            "iris-admission-decls-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir = root.join(PLUGIN_DIR).join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("entry.js"), "// noop\n").unwrap();
        fs::write(
            dir.join(manifest::MANIFEST_FILE),
            format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["editor:decorate","ui:slot"],"renderers":[{{"id":"{id}.chart","info":"chart","match":"exact","caseSensitive":true,"requires":["editor:decorate"]}}],"slots":[{{"contributionId":"{id}.item","slot":"statusbar","label":"图表","icon":"check"}}]}}"#
            ),
        )
        .unwrap();
        fs::write(
            root.join("iris.yaml"),
            format!("plugins:\n  enabled: [{id}]\n"),
        )
        .unwrap();

        let snapshot = admission_snapshot(&root, None);
        assert_eq!(snapshot.renderers.len(), 1);
        assert_eq!(snapshot.renderers[0].plugin_id, id);
        assert_eq!(snapshot.renderers[0].id, format!("{id}.chart"));
        assert_eq!(snapshot.renderers[0].match_, "exact");
        assert_eq!(
            snapshot.renderers[0].requires,
            vec![Capability::EditorDecorate]
        );
        assert_eq!(snapshot.slots.len(), 1);
        assert_eq!(snapshot.slots[0].contribution_id, format!("{id}.item"));
        assert_eq!(snapshot.slots[0].label, "图表");
        assert_eq!(snapshot.slots[0].icon.as_deref(), Some("check"));

        let grants_dir = root.join("grants");
        fs::create_dir_all(&grants_dir).unwrap();
        for cap in [Capability::EditorDecorate, Capability::UiSlot] {
            grants::GrantStore::new(&grants_dir)
                .grant(&root, id, cap)
                .unwrap();
        }
        let access = admit(&root, id, Some(&grants_dir)).unwrap();
        assert_eq!(access.renderers().len(), 1);
        assert!(access.renderer(&format!("{id}.chart")).is_some());
        assert!(access.renderer("other.chart").is_none());
        assert!(access.slot(&format!("{id}.item")).is_some());
        assert!(access.slot("other.item").is_none());

        // 未准入（manifest 无效）→ 不带任何声明。
        fs::write(
            dir.join(manifest::MANIFEST_FILE),
            format!(r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","bad":1}}"#),
        )
        .unwrap();
        let snapshot = admission_snapshot(&root, None);
        assert!(snapshot.renderers.is_empty());
        assert!(snapshot.slots.is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
