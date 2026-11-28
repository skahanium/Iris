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
    /// 简单上下文谓词；不满足时面板隐藏、后端拒绝（UNAVAILABLE）
    pub when: Option<WhenPredicate>,
    /// 参数 schema（仅描述，M0 不生成表单）
    pub params: Vec<ParamSpec>,
    /// 是否可取消（M0 全部 false；S11 起 API 全异步可取消）
    pub cancelable: bool,
}

/// 命令可用性谓词（S4 §4.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WhenPredicate {
    HasVault,
    HasIndex,
    HasDoc,
    IsDirty,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ParamSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub required: bool,
}

/// 校验 `when`：`hasVault` 以后端会话为真相；`hasDoc`/`isDirty` 由外壳上下文断言、后端复核。
pub fn when_satisfied(
    when: Option<WhenPredicate>,
    has_vault: bool,
    has_index: bool,
    ctx: &Value,
) -> bool {
    let flag = |key: &str| ctx.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    match when {
        None => true,
        Some(WhenPredicate::HasVault) => has_vault,
        Some(WhenPredicate::HasIndex) => has_vault && has_index,
        Some(WhenPredicate::HasDoc) => has_vault && flag("hasDoc"),
        Some(WhenPredicate::IsDirty) => flag("isDirty"),
    }
}

fn param(name: &str, type_name: &str, required: bool) -> ParamSpec {
    ParamSpec {
        name: name.to_string(),
        type_name: type_name.to_string(),
        required,
    }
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

/// 已注册命令（S4：元数据补全；与 docs/commands.md 的 M0 清单对齐）。
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于 Iris".into(),
            description: "显示版本与构建信息".into(),
            visibility: CommandVisibility::Public,
            milestone: "M0".into(),
            shortcut: None,
            when: None,
            params: vec![],
            cancelable: false,
        },
        CommandDescriptor {
            id: "app.openVault".into(),
            title: "打开文件夹…".into(),
            description: "选择一个文件夹作为 vault".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: Some("Cmd+O".into()),
            when: None,
            params: vec![param("path", "string", true)],
            cancelable: false,
        },
        CommandDescriptor {
            id: "doc.create".into(),
            title: "新建文档".into(),
            description: "新建文档".into(),
            visibility: CommandVisibility::Public,
            milestone: "M0".into(),
            shortcut: Some("Cmd+N".into()),
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("folder", "string", true),
                param("name", "string", true),
                param("content", "string", false),
            ],
            cancelable: false,
        },
        CommandDescriptor {
            id: "doc.openQuickly".into(),
            title: "快速打开".into(),
            description: "宿主 UI：请求打开快速打开面板".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: Some("Cmd+P".into()),
            when: Some(WhenPredicate::HasVault),
            params: vec![param("query", "string", false)],
            cancelable: false,
        },
        CommandDescriptor {
            id: "doc.save".into(),
            title: "保存".into(),
            description: "保存当前文档（hash 必填）".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: Some("Cmd+S".into()),
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("path", "string", true),
                param("content", "string", true),
                param("expectedHash", "string", true),
            ],
            cancelable: false,
        },
        CommandDescriptor {
            id: "doc.reload".into(),
            title: "重新载入".into(),
            description: "从磁盘重载".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![param("path", "string", true)],
            cancelable: false,
        },
        CommandDescriptor {
            id: "editor.toggleSource".into(),
            title: "切换源码模式".into(),
            description: "显示或隐藏块 ID 等源码标记（只改装饰，不改文档）".into(),
            visibility: CommandVisibility::Public,
            milestone: "M1a".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
        },
        CommandDescriptor {
            id: "block.freeze".into(),
            title: "冻结块身份".into(),
            description: "为指定块写入全库唯一的冻结 ID".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M1a".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("doc", "string", true),
                param("address", "string", true),
            ],
            cancelable: false,
        },
        CommandDescriptor {
            id: "index.rebuild".into(),
            title: "重建索引".into(),
            description: "全量重建索引".into(),
            visibility: CommandVisibility::Internal,
            milestone: "M0".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasIndex),
            params: vec![],
            cancelable: false,
        },
    ]
}

/// 执行命令。未注册的 ID 报 `InvalidCommand`；`when` 不满足报 `Unavailable`；
/// 已注册未实现报 `NotImplemented`。后端对 `when` 再校验一次（S4 §4.1）。
/// 会话由调用方（外壳）持有，内核不再使用进程全局 vault。
pub fn execute(
    session: &mut Session,
    id: &str,
    params: Value,
    context: &Value,
) -> Result<Value, CoreError> {
    let Some(desc) = registry().into_iter().find(|d| d.id == id) else {
        return Err(CoreError::InvalidCommand);
    };
    if !when_satisfied(desc.when, session.has_vault(), session.has_index(), context) {
        return Err(CoreError::Unavailable);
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
        "doc.openQuickly" => {
            let query = params.get("query").and_then(|v| v.as_str());
            Ok(serde_json::json!({ "action": "quickOpen", "query": query }))
        }
        // 内核无 UI：返回宿主意图，由外壳切换装饰；不触碰文档与保存。
        "editor.toggleSource" => Ok(serde_json::json!({ "action": "toggleSource" })),
        "block.freeze" => {
            let doc = str_param(&params, "doc")?;
            let address = str_param(&params, "address")?;
            let result = session.freeze_block(doc, address)?;
            serde_json::to_value(&result).map_err(|e| CoreError::Internal(e.to_string()))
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
    use super::{
        CommandDescriptor, WhenPredicate, execute, is_valid_command_id, registry, when_satisfied,
    };
    use crate::error::CoreError;
    use crate::model::{Actor, CommandVisibility};
    use crate::session::Session;
    use serde_json::Value;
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
        let err = execute(
            &mut session,
            "app.nope",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidCommand));
        assert_eq!(err.code(), "INVALID_COMMAND");
    }

    #[test]
    fn execute_app_about_returns_version() {
        let mut session = Session::new();
        let value = execute(
            &mut session,
            "app.about",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["name"], "Iris");
        assert!(value["version"].is_string());
    }

    #[test]
    fn open_quickly_is_host_intent_and_no_dead_settings_command() {
        assert!(!registry().iter().any(|d| d.id == "app.openSettings"));

        let mut session = Session::new();
        let err = execute(
            &mut session,
            "doc.openQuickly",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");

        let root = std::env::temp_dir().join(format!(
            "iris-quick-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "doc.openQuickly",
            serde_json::json!({ "query": "文献" }),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["action"], "quickOpen");
        assert_eq!(value["query"], "文献");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_open_vault_dispatches() {
        let mut session = Session::new();
        // 缺参 → INVALID_PARAMS
        let err = execute(
            &mut session,
            "app.openVault",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        // 路径不存在 → VAULT_NOT_FOUND
        let err = execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": "/nonexistent-iris-vault" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "VAULT_NOT_FOUND");
    }

    #[test]
    fn execute_block_freeze_returns_id() {
        let root = std::env::temp_dir().join(format!(
            "iris-freeze-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "# A\n\n段落\n").unwrap();
        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "block.freeze",
            serde_json::json!({ "doc": "a.md", "address": "#1/¶2" }),
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        let id = value["block_id"].as_str().unwrap();
        assert_eq!(id.len(), 5);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn toggle_source_is_registered_public_and_returns_host_intent() {
        let desc = registry()
            .into_iter()
            .find(|d| d.id == "editor.toggleSource")
            .expect("editor.toggleSource 必须登记");
        assert_eq!(desc.visibility, CommandVisibility::Public);
        assert_eq!(desc.milestone, "M1a");
        assert_eq!(desc.when, Some(WhenPredicate::HasDoc));

        let mut session = Session::new();
        // 无文档上下文：后端拒绝
        assert_eq!(
            execute(
                &mut session,
                "editor.toggleSource",
                serde_json::Value::Null,
                &Value::Null,
            )
            .unwrap_err()
            .code(),
            "UNAVAILABLE"
        );

        let root = std::env::temp_dir().join(format!(
            "iris-toggle-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "# A\n").unwrap();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "editor.toggleSource",
            serde_json::Value::Null,
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        assert_eq!(value["action"], "toggleSource");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_doc_save_requires_expected_hash() {
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "iris-cmd-hash-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({ "hasDoc": true });

        // 缺 expectedHash → INVALID_PARAMS（commands.md：hash 必填）
        let err = execute(
            &mut session,
            "doc.save",
            serde_json::json!({ "path": "a.md", "content": "x" }),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_when_unsatisfied_returns_unavailable() {
        let mut session = Session::new();
        // hasDoc 谓词未满足 → UNAVAILABLE（后端再校验）
        let err = execute(
            &mut session,
            "doc.save",
            serde_json::json!({ "path": "a.md", "content": "x", "expectedHash": "h" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");

        // hasVault 谓词：未打开 vault → UNAVAILABLE
        let err = execute(&mut session, "index.rebuild", Value::Null, &Value::Null).unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");
    }

    #[test]
    fn when_predicates_evaluate() {
        assert!(when_satisfied(None, false, false, &Value::Null));
        assert!(!when_satisfied(
            Some(WhenPredicate::HasVault),
            false,
            false,
            &Value::Null
        ));
        assert!(when_satisfied(
            Some(WhenPredicate::HasVault),
            true,
            false,
            &Value::Null
        ));
        assert!(when_satisfied(
            Some(WhenPredicate::HasIndex),
            true,
            true,
            &Value::Null
        ));
        assert!(!when_satisfied(
            Some(WhenPredicate::HasIndex),
            true,
            false,
            &Value::Null
        ));
        let ctx = serde_json::json!({ "hasDoc": true });
        assert!(when_satisfied(
            Some(WhenPredicate::HasDoc),
            true,
            true,
            &ctx
        ));
        assert!(!when_satisfied(
            Some(WhenPredicate::HasDoc),
            true,
            true,
            &Value::Null
        ));
        let dirty = serde_json::json!({ "isDirty": true });
        assert!(when_satisfied(
            Some(WhenPredicate::IsDirty),
            false,
            false,
            &dirty
        ));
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
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["docs"][0]["rel_path"], "a.md");

        let doc = execute(
            &mut session,
            "doc.reload",
            serde_json::json!({ "path": "a.md" }),
            &serde_json::json!({ "hasDoc": true }),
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
        use super::{ParamSpec, WhenPredicate};
        WhenPredicate::export_all_to(&dir).unwrap();
        ParamSpec::export_all_to(&dir).unwrap();
    }
}
