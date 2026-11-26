//! 命令注册表：一切功能的唯一入口（architecture S2）。
//!
//! 命令先登记在 docs/commands.md 再实现（AGENTS 规则 9）；此处是登记表的代码形态。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::error::CoreError;
use crate::model::CommandVisibility;
use crate::session::Session;

/// 命令描述符。IPC 类型的唯一定义处：ipc 层只 re-export，不另写同名字段。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CommandDescriptor {
    pub id: String,
    pub title: String,
    pub description: String,
    pub visibility: CommandVisibility,
    pub milestone: String,
    pub shortcut: Option<String>,
}

/// 命令 ID 规则：`^[a-z][a-z0-9]*(\.[a-z][a-zA-Z0-9]*)+$`。
pub fn is_valid_command_id(id: &str) -> bool {
    let mut segments = id.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    if !is_first_segment(first) {
        return false;
    }
    let mut rest = 0;
    for segment in segments {
        if !is_dot_segment(segment) {
            return false;
        }
        rest += 1;
    }
    rest > 0
}

fn is_first_segment(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn is_dot_segment(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric())
}

/// 已注册命令（S2：+ doc.create / doc.save / doc.reload，与 docs/commands.md 对齐）。
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于 Iris".into(),
            description: "显示版本与构建信息".into(),
            visibility: CommandVisibility::Public,
            milestone: "M0".into(),
            shortcut: None,
        },
        CommandDescriptor {
            id: "app.openVault".into(),
            title: "打开文件夹…".into(),
            description: "选择一个文件夹作为 vault".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: Some("Cmd+O".into()),
        },
        CommandDescriptor {
            id: "app.openSettings".into(),
            title: "设置".into(),
            description: "打开设置".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: None,
        },
        CommandDescriptor {
            id: "doc.create".into(),
            title: "新建文档".into(),
            description: "新建文档".into(),
            visibility: CommandVisibility::Public,
            milestone: "M0".into(),
            shortcut: Some("Cmd+N".into()),
        },
        CommandDescriptor {
            id: "doc.save".into(),
            title: "保存".into(),
            description: "保存当前文档（hash 必填）".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: Some("Cmd+S".into()),
        },
        CommandDescriptor {
            id: "index.rebuild".into(),
            title: "重建索引".into(),
            description: "全量重建索引".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: None,
        },
        CommandDescriptor {
            id: "doc.reload".into(),
            title: "重新载入".into(),
            description: "从磁盘重载".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: None,
        },
    ]
}

/// 执行命令。未注册的 ID 报 `InvalidCommand`；已注册未实现报 `NotImplemented`。
/// 会话由调用方（外壳）持有，内核不再使用进程全局 vault。
pub fn execute(session: &mut Session, id: &str, params: Value) -> Result<Value, CoreError> {
    let known = registry().into_iter().any(|d| d.id == id);
    if !known {
        return Err(CoreError::InvalidCommand);
    }
    match id {
        "app.about" => {
            let _ = &params;
            Ok(serde_json::json!({
                "name": "Iris",
                "version": env!("CARGO_PKG_VERSION"),
            }))
        }
        "app.openVault" => {
            let path = params
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or(CoreError::InvalidParams)?;
            let info = session.open_vault(path)?;
            serde_json::to_value(&info).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "doc.save" => {
            // expectedHash 必填（commands.md）
            let path = str_param(&params, "path")?;
            let content = params
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or(CoreError::InvalidParams)?;
            let expected = str_param(&params, "expectedHash")?;
            let result = session.save_doc(path, content, expected, &crate::model::Actor::Editor)?;
            Ok(serde_json::json!({ "hash": result.hash, "mtime_ms": result.mtime_ms }))
        }
        "doc.create" => {
            let folder = str_param(&params, "folder")?;
            let name = str_param(&params, "name")?;
            let content = params.get("content").and_then(|v| v.as_str()).unwrap_or("");
            let (rel_path, result) = session.create_doc(folder, name, content)?;
            Ok(serde_json::json!({
                "rel_path": rel_path,
                "hash": result.hash,
                "mtime_ms": result.mtime_ms,
            }))
        }
        "index.rebuild" => {
            let status = session.rebuild_index()?;
            serde_json::to_value(&status).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "doc.reload" => {
            let path = str_param(&params, "path")?;
            let doc = session.vault()?.read_doc(path)?;
            serde_json::to_value(&doc).map_err(|e| CoreError::Internal(e.to_string()))
        }
        _ => Err(CoreError::NotImplemented),
    }
}

fn str_param<'a>(params: &'a Value, key: &str) -> Result<&'a str, CoreError> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or(CoreError::InvalidParams)
}

#[cfg(test)]
mod tests {
    use super::{CommandDescriptor, execute, is_valid_command_id, registry};
    use crate::error::CoreError;
    use crate::model::{Actor, CommandVisibility};
    use crate::session::Session;
    use ts_rs::TS;

    #[test]
    fn registry_ids_are_unique() {
        let registry = registry();
        let ids: Vec<&str> = registry.iter().map(|d| d.id.as_str()).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len(), "命令 ID 重复");
    }

    #[test]
    fn registry_ids_match_format_rule() {
        for d in registry() {
            assert!(is_valid_command_id(&d.id), "命令 ID 不符合规则：{}", d.id);
        }
    }

    #[test]
    fn registry_metadata_is_valid() {
        for d in registry() {
            assert!(!d.title.is_empty(), "{} 缺 title", d.id);
            assert!(!d.description.is_empty(), "{} 缺 description", d.id);
            assert!(!d.milestone.is_empty(), "{} 缺 milestone", d.id);
            // 可见性必为两种之一，并能以约定的小写形式序列化
            let s = serde_json::to_string(&d.visibility).unwrap();
            assert!(
                s == "\"public\"" || s == "\"internal\"",
                "{} 可见性非法",
                d.id
            );
        }
    }

    #[test]
    fn command_id_rule_rejects_bad_forms() {
        assert!(is_valid_command_id("app.about"));
        assert!(is_valid_command_id("app.openVault"));
        assert!(is_valid_command_id("com.acme.doThing"));
        assert!(!is_valid_command_id(""));
        assert!(!is_valid_command_id("app"));
        assert!(!is_valid_command_id(".about"));
        assert!(!is_valid_command_id("app."));
        assert!(!is_valid_command_id("App.about"));
        assert!(!is_valid_command_id("app.About"));
        assert!(!is_valid_command_id("app.open_vault"));
        assert!(!is_valid_command_id("app.open.vault2x!"));
    }

    #[test]
    fn execute_unknown_command_fails() {
        let mut session = Session::new();
        let err = execute(&mut session, "app.nope", serde_json::Value::Null).unwrap_err();
        assert!(matches!(err, CoreError::InvalidCommand));
        assert_eq!(err.code(), "INVALID_COMMAND");
    }

    #[test]
    fn execute_app_about_returns_version() {
        let mut session = Session::new();
        let value = execute(&mut session, "app.about", serde_json::Value::Null).unwrap();
        assert_eq!(value["name"], "Iris");
        assert!(value["version"].is_string());
    }

    #[test]
    fn execute_registered_stubs_report_not_implemented() {
        let mut session = Session::new();
        let err = execute(&mut session, "app.openSettings", serde_json::Value::Null).unwrap_err();
        assert!(matches!(err, CoreError::NotImplemented));
        assert_eq!(err.code(), "NOT_IMPLEMENTED");
    }

    #[test]
    fn execute_open_vault_dispatches() {
        let mut session = Session::new();
        // 缺参 → INVALID_PARAMS
        let err = execute(&mut session, "app.openVault", serde_json::Value::Null).unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        // 路径不存在 → VAULT_NOT_FOUND
        let err = execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": "/nonexistent-iris-vault" }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "VAULT_NOT_FOUND");
    }

    #[test]
    fn execute_doc_save_requires_expected_hash() {
        let mut session = Session::new();
        // 未打开 vault → VAULT_NOT_FOUND（会话隔离，不再受其他测试影响）
        let err = execute(
            &mut session,
            "doc.save",
            serde_json::json!({ "path": "a.md", "content": "x", "expectedHash": "h" }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "VAULT_NOT_FOUND");

        // 缺 expectedHash → INVALID_PARAMS（commands.md：hash 必填）
        let err = execute(
            &mut session,
            "doc.save",
            serde_json::json!({ "path": "a.md", "content": "x" }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
    }

    #[test]
    fn execute_uses_session_vault() {
        use std::fs;

        let root = std::env::temp_dir().join(format!(
            "iris-command-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), b"hello").unwrap();

        let mut session = Session::new();
        let value = execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
        )
        .unwrap();
        assert_eq!(value["docs"][0]["rel_path"], "a.md");

        let doc = execute(
            &mut session,
            "doc.reload",
            serde_json::json!({ "path": "a.md" }),
        )
        .unwrap();
        assert_eq!(doc["text"], "hello");
        let _ = fs::remove_dir_all(&root);
    }

    /// ts-rs 导出：`cargo test` 生成 `src/ipc/bindings/`，供前端 typecheck。
    #[test]
    fn export_ts_bindings() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        CommandVisibility::export_all_to(&dir).unwrap();
        Actor::export_all_to(&dir).unwrap();
        CommandDescriptor::export_all_to(&dir).unwrap();
    }
}
