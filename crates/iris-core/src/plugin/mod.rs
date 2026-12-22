//! 插件准入与授权（M6-8B）。契约见 `docs/plugins.md`。
//!
//! 本模块只做**静态准入与授权计算**：不加载插件代码、不执行插件、不注册任何贡献
//! （运行时在 M6-8C，命令开放在 M6-8D，网关在 M6-8E / 08F，UI 在 M6-8G）。

pub mod manifest;

use crate::model::Capability;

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

#[cfg(test)]
mod tests {
    use super::*;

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
