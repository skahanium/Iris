//! 核心模型：写入者身份与命令可见性。
//!
//! 可见性只约束未来的插件通道，不约束宿主 UI（见 commands.md 约定）。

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

#[cfg(test)]
mod tests {
    use super::{Actor, CommandVisibility};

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
}
