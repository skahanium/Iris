//! 核心模型：写入者身份与命令可见性。
//!
//! 可见性只约束未来的插件通道，不约束宿主 UI（见 commands.md 约定）。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 写入者身份（spec I9 的 `actor`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Actor {
    Editor,
    User,
    Plugin(String),
}

impl Actor {
    /// 审计标签：editor / user / plugin:<id>。
    pub fn label(&self) -> String {
        match self {
            Actor::Editor => "editor".to_string(),
            Actor::User => "user".to_string(),
            Actor::Plugin(id) => format!("plugin:{id}"),
        }
    }
}

/// 命令可见性：`Public` 自 v1 起 semver 兼容，`Internal` 不承诺兼容。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum CommandVisibility {
    Public,
    Internal,
}

/// 插件能力词汇（architecture §7.1 S4）。这里只定义名字，不实现对应能力。
///
/// 只序列化、不反序列化：能力由宿主认定，不能从命令请求或插件声明里读回来。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
pub enum Capability {
    #[serde(rename = "fs-read")]
    FsRead,
    #[serde(rename = "fs-write")]
    FsWrite,
    #[serde(rename = "network")]
    Network,
    #[serde(rename = "ui:slot")]
    UiSlot,
    #[serde(rename = "editor:decorate")]
    EditorDecorate,
    #[serde(rename = "secure-storage")]
    SecureStorage,
}

/// 宿主持有的插件调用身份与授权。
///
/// 故意不实现反序列化：它不是 `CommandRequest` 的一部分，不能由插件参数或前端声称。
/// 启用状态也不在这里：调用时仍须核对当前 vault 的 `plugins.enabled`。
#[derive(Debug, Clone)]
pub struct PluginAccess {
    plugin_id: String,
    capabilities: BTreeSet<Capability>,
    /// manifest `networkAllow`（M6-8F）：`network` 能力的域名上限，已去重；
    /// 空 = 没有任何可访问域名（fail-closed）。由 `plugin::admit` 从已准入的 manifest 带入，
    /// 不得由宿主或插件伪造。
    network_allow: Vec<String>,
    /// manifest 声明的围栏渲染器（M6-8G）：渲染器调用的现场准入要核对
    /// 「rendererId 属它声明的渲染器」与「该渲染器的 requires 全部已授权」。
    renderers: Vec<crate::plugin::manifest::RendererDecl>,
    /// manifest 声明的插槽贡献（M6-8G）：插槽点击的现场准入要核对贡献归属。
    slots: Vec<crate::plugin::manifest::SlotDecl>,
}

impl PluginAccess {
    /// 测试便捷构造：白名单为空。生产途径只有 `crate::plugin::admit`（现场计算
    /// `effective = manifest ∩ grant ∩ enabled` 并带入 manifest 的 `networkAllow`），
    /// 能力集合与域名上限都不得由宿主或插件伪造。
    #[cfg(test)]
    pub(crate) fn from_admitted(
        plugin_id: impl Into<String>,
        capabilities: impl IntoIterator<Item = Capability>,
    ) -> Self {
        Self::from_admitted_with_decls(plugin_id, capabilities, Vec::new(), Vec::new(), Vec::new())
    }

    /// 生产构造（M6-8F / M6-8G）：带上 manifest 声明的域名上限、渲染器与插槽贡献。
    pub(crate) fn from_admitted_with_decls(
        plugin_id: impl Into<String>,
        capabilities: impl IntoIterator<Item = Capability>,
        network_allow: Vec<String>,
        renderers: Vec<crate::plugin::manifest::RendererDecl>,
        slots: Vec<crate::plugin::manifest::SlotDecl>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            capabilities: capabilities.into_iter().collect(),
            network_allow,
            renderers,
            slots,
        }
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn has(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// `network` 能力的域名上限（精确主机名，已去重）；空表示无任何可访问域名。
    pub fn network_allow(&self) -> &[String] {
        &self.network_allow
    }

    /// manifest 声明的围栏渲染器（与现场准入同一份 manifest）。
    pub fn renderers(&self) -> &[crate::plugin::manifest::RendererDecl] {
        &self.renderers
    }

    /// manifest 声明的插槽贡献。
    pub fn slots(&self) -> &[crate::plugin::manifest::SlotDecl] {
        &self.slots
    }

    /// 按渲染器 ID 找声明；找不到 = 不属于该插件（渲染器未注册）。
    pub fn renderer(&self, id: &str) -> Option<&crate::plugin::manifest::RendererDecl> {
        self.renderers.iter().find(|r| r.id == id)
    }

    /// 按插槽贡献 ID 找声明。
    pub fn slot(&self, contribution_id: &str) -> Option<&crate::plugin::manifest::SlotDecl> {
        self.slots
            .iter()
            .find(|s| s.contribution_id == contribution_id)
    }
}

/// 插件入口拒绝的结构化原因。命令与渲染器共用能力/启用相关词汇。
/// 同 `Capability`：只出现在错误详情里，不接受外部输入。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PluginDenyReason {
    PluginDisabled,
    /// manifest 缺失 / 无效 / 未通过准入（plugins.md §2）。
    NotAdmitted,
    CommandNotPublic,
    CommandNotExposed,
    CapabilityNotGranted,
}

impl PluginDenyReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PluginDisabled => "plugin_disabled",
            Self::NotAdmitted => "not_admitted",
            Self::CommandNotPublic => "command_not_public",
            Self::CommandNotExposed => "command_not_exposed",
            Self::CapabilityNotGranted => "capability_not_granted",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Actor, Capability, CommandVisibility, PluginDenyReason};

    #[test]
    fn visibility_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&CommandVisibility::Public).unwrap(),
            "\"public\""
        );
        assert_eq!(
            serde_json::to_string(&CommandVisibility::Internal).unwrap(),
            "\"internal\""
        );
    }

    #[test]
    fn actor_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&Actor::Editor).unwrap(), "\"editor\"");
        assert_eq!(
            serde_json::to_string(&Actor::Plugin("com.x".into())).unwrap(),
            "{\"plugin\":\"com.x\"}"
        );
    }

    #[test]
    fn actor_labels_are_auditable() {
        assert_eq!(Actor::Editor.label(), "editor");
        assert_eq!(Actor::User.label(), "user");
        assert_eq!(Actor::Plugin("com.x".into()).label(), "plugin:com.x");
    }

    #[test]
    fn capability_and_deny_reason_have_exact_wire_names() {
        let capabilities = serde_json::to_value([
            Capability::FsRead,
            Capability::FsWrite,
            Capability::Network,
            Capability::UiSlot,
            Capability::EditorDecorate,
            Capability::SecureStorage,
        ])
        .unwrap();
        assert_eq!(
            capabilities,
            serde_json::json!([
                "fs-read",
                "fs-write",
                "network",
                "ui:slot",
                "editor:decorate",
                "secure-storage"
            ])
        );
        assert_eq!(
            serde_json::to_value(PluginDenyReason::CapabilityNotGranted).unwrap(),
            serde_json::json!("capability_not_granted")
        );
        assert_eq!(
            serde_json::to_value(PluginDenyReason::NotAdmitted).unwrap(),
            serde_json::json!("not_admitted")
        );
    }
}
