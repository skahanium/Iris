//! IPC 契约：类型与 Tauri 命令的唯一来源（m0 共用约定）。
//!
//! `CommandDescriptor` 在 iris-core 定义，此处只 re-export。
//! 唯一写入口 `command_execute`；只读接口 `command_list` 直连，不进命令注册表。

use iris_core::commands;
use iris_core::error::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

// 命令描述符的唯一定义在 iris-core；re-export 供本模块签名与前端绑定使用。
pub use iris_core::commands::CommandDescriptor;

/// 命令请求信封。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CommandRequest {
    pub id: String,
    #[ts(type = "unknown")]
    pub params: Value,
}

/// 命令结果信封：成功恒为 `{ ok: true, value }`。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CommandResult {
    pub ok: bool,
    #[ts(type = "unknown")]
    pub value: Option<Value>,
}

/// IPC 错误信封 `{ code, message, details? }`。
/// `code` 一律取自 `CoreError::code()`，不在别处手写字符串。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct IpcError {
    pub code: String,
    pub message: String,
    #[ts(type = "unknown", optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl From<CoreError> for IpcError {
    fn from(value: CoreError) -> Self {
        // 错误码一律取自 CoreError::code()；结构化 details 在此唯一映射
        let details = match &value {
            CoreError::WriteConflict { current } => {
                Some(serde_json::json!({ "currentHash": current }))
            }
            _ => None,
        };
        IpcError {
            code: value.code().to_string(),
            message: value.to_string(),
            details,
        }
    }
}

/// 唯一写命令：执行注册表中的命令。
#[tauri::command]
pub fn command_execute(request: CommandRequest) -> Result<CommandResult, IpcError> {
    let value = commands::execute(&request.id, request.params)?;
    Ok(CommandResult {
        ok: true,
        value: Some(value),
    })
}

/// 只读接口：返回全部命令描述符（宿主视角；可见性只约束未来的插件通道）。
/// `context` 为 S4 的 `when` 谓词预留，S0 不消费。
#[tauri::command]
pub fn command_list(context: Option<Value>) -> Result<Vec<CommandDescriptor>, IpcError> {
    let _ = context;
    Ok(commands::registry())
}

/// 只读接口：读取当前 vault 中的文档（S1）。
/// `rel_path` 为 vault 相对路径（m0 共用约定）。
#[tauri::command]
pub fn doc_read(rel_path: String) -> Result<iris_core::vault::DocContent, IpcError> {
    Ok(iris_core::vault::read_doc_in_current(&rel_path)?)
}

#[cfg(test)]
mod tests {
    use super::{CommandRequest, CommandResult, IpcError};
    use iris_core::error::CoreError;
    use ts_rs::TS;

    #[test]
    fn ipc_error_code_comes_from_core_error() {
        let err: IpcError = CoreError::NotImplemented.into();
        assert_eq!(err.code, "NOT_IMPLEMENTED");
        assert_eq!(err.details, None);

        // 冲突携带 currentHash
        let err: IpcError = CoreError::WriteConflict {
            current: Some("abc".into()),
        }
        .into();
        assert_eq!(err.code, "WRITE_CONFLICT");
        assert_eq!(err.details.unwrap()["currentHash"], "abc");
    }

    #[test]
    fn ipc_envelope_shapes_match_contract() {
        // 成功信封：{ ok: true, value }
        let ok = super::command_execute(CommandRequest {
            id: "app.about".into(),
            params: serde_json::Value::Null,
        })
        .unwrap();
        let json = serde_json::to_value(&ok).unwrap();
        assert_eq!(json["ok"], true);
        assert!(json.get("value").is_some());

        // 错误信封：{ code, message }，details 缺省时不出现
        let err_json = serde_json::to_value(IpcError::from(CoreError::NotImplemented)).unwrap();
        assert_eq!(err_json["code"], "NOT_IMPLEMENTED");
        assert!(err_json["message"].is_string());
        assert!(err_json.get("details").is_none());
    }

    #[test]
    fn command_execute_dispatches() {
        let ok = super::command_execute(CommandRequest {
            id: "app.about".into(),
            params: serde_json::Value::Null,
        })
        .unwrap();
        assert!(ok.ok);

        let err = super::command_execute(CommandRequest {
            id: "app.nope".into(),
            params: serde_json::Value::Null,
        })
        .unwrap_err();
        assert_eq!(err.code, "INVALID_COMMAND");
    }

    #[test]
    fn command_list_returns_registry() {
        let list = super::command_list(None).unwrap();
        assert_eq!(list.len(), 6);
    }

    /// ts-rs 导出 IPC 类型到前端绑定目录。
    #[test]
    fn export_ts_bindings() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        CommandRequest::export_all_to(&dir).unwrap();
        CommandResult::export_all_to(&dir).unwrap();
        IpcError::export_all_to(&dir).unwrap();
    }
}
