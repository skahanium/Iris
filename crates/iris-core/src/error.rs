//! 内核错误。`code()` 是 IPC 错误码的唯一来源，ipc 层不得另行手写字符串。

use std::fmt;

use crate::model::{Capability, PluginDenyReason};

#[derive(Debug)]
pub enum CoreError {
    // S1：vault 与文档访问
    VaultNotFound,
    NotADirectory,
    PermissionDenied,
    DocNotFound,
    UnsupportedEncoding,
    // S2：写入闸门
    /// 冲突显式失败；`current` 为当前文件 hash（文件已删除时为 None）
    WriteConflict {
        current: Option<String>,
    },
    InvalidName,
    DocExists,
    /// `iris.yaml` malformed（spec §2.5）：类型化写入禁用，vault 照常打开
    InvalidRegistry,
    /// 属性值非法/未声明属性/未知类型的类型化写入（S2，commands 冻结）
    InvalidProperty,
    /// frontmatter 坏 YAML/未闭合/目标键为 unsupported 结构（S2，commands 冻结）
    InvalidFrontmatter,
    /// 改链部分失败（S5 `links.rewrite`）：文件已逐篇写入，failed 可幂等重试
    PartialRewrite {
        rewritten: Vec<String>,
        failed: Vec<String>,
    },
    /// dialect 只读模式（spec §2.7 / M3 S1）：vault 高于应用支持的 dialect，
    /// 只读打开、全部 vault 写命令显式拒绝；`String` 为可展示原因
    ReadOnly(String),
    /// 导出失败（spec §2.8 / M3 S2）：过滤器/编译/资源渲染失败；`String` 为可展示原因
    ExportFailed(String),
    /// 导出依赖不可用（Pandoc 缺失/版本不符、typst 依赖异常）；`String` 为可执行修复指引
    ExportDependency(String),
    /// 插件入口准入拒绝（M6-6）：身份、可见性或能力不足；详情由 IPC details 给出
    PluginAccessDenied {
        reason: PluginDenyReason,
        command: String,
        capabilities: Vec<Capability>,
    },
    /// 长任务被调用方取消，且取消在提交前赢得终态。
    RunCancelled,
    /// 长任务超过宿主声明的上限，且超时在提交前赢得终态。
    RunTimedOut,
    // 通用
    InvalidPath,
    InvalidParams,
    NotFound,
    NotImplemented,
    Unavailable,
    InvalidCommand,
    /// 索引因只读 vault / `.iris` 不可用而降级；vault 本身仍可打开
    IndexUnavailable(String),
    // M6-8G：声明式 UI（渲染器 / 插槽）的错误码；契约见 plugins.md §6。
    /// 渲染器返回的声明式树未通过校验：`path` 指向首个问题节点、`reason` 是短词。
    RenderTreeInvalid {
        path: String,
        reason: String,
    },
    /// 渲染树超过契约上限（不截断）。
    RenderTooLarge {
        path: String,
        reason: String,
    },
    /// 渲染调用超过 3 s。
    RenderTimeout,
    /// 渲染器抛错 / 返回值不可用。
    RenderError(String),
    /// 每插件并发渲染超过 2。
    RenderBusy,
    /// 插件未激活 / 渲染器未注册。
    RenderUnavailable(String),
    // M6-8G：插槽激活错误码（plugins.md §6「插槽调用面」）。
    /// 插槽激活超过 5 s。
    SlotActivateTimeout,
    /// 插件 `slot.activate` 抛错 / 返回值不可用。
    SlotActivateError(String),
    /// 插件未激活或插槽贡献未注册。
    SlotUnavailable(String),
    Io(std::io::Error),
    Internal(String),
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::VaultNotFound => "VAULT_NOT_FOUND",
            CoreError::NotADirectory => "NOT_A_DIRECTORY",
            CoreError::PermissionDenied => "PERMISSION_DENIED",
            CoreError::DocNotFound => "DOC_NOT_FOUND",
            CoreError::UnsupportedEncoding => "UNSUPPORTED_ENCODING",
            CoreError::WriteConflict { .. } => "WRITE_CONFLICT",
            CoreError::InvalidName => "INVALID_NAME",
            CoreError::DocExists => "DOC_EXISTS",
            CoreError::InvalidRegistry => "INVALID_REGISTRY",
            CoreError::InvalidProperty => "INVALID_PROPERTY",
            CoreError::InvalidFrontmatter => "INVALID_FRONTMATTER",
            CoreError::PartialRewrite { .. } => "PARTIAL_REWRITE",
            CoreError::ReadOnly(_) => "READ_ONLY",
            CoreError::ExportFailed(_) => "EXPORT_FAILED",
            CoreError::ExportDependency(_) => "EXPORT_DEPENDENCY",
            CoreError::PluginAccessDenied { .. } => "PLUGIN_ACCESS_DENIED",
            CoreError::RunCancelled => "CANCELLED",
            CoreError::RunTimedOut => "TIMED_OUT",
            CoreError::InvalidPath => "INVALID_PATH",
            CoreError::InvalidParams => "INVALID_PARAMS",
            CoreError::NotFound => "NOT_FOUND",
            CoreError::NotImplemented => "NOT_IMPLEMENTED",
            CoreError::Unavailable => "UNAVAILABLE",
            CoreError::InvalidCommand => "INVALID_COMMAND",
            CoreError::IndexUnavailable(_) => "INDEX_UNAVAILABLE",
            CoreError::RenderTreeInvalid { .. } => "RENDER_TREE_INVALID",
            CoreError::RenderTooLarge { .. } => "RENDER_TOO_LARGE",
            CoreError::RenderTimeout => "RENDER_TIMEOUT",
            CoreError::RenderError(_) => "RENDER_ERROR",
            CoreError::RenderBusy => "RENDER_BUSY",
            CoreError::RenderUnavailable(_) => "RENDER_UNAVAILABLE",
            CoreError::SlotActivateTimeout => "SLOT_ACTIVATE_TIMEOUT",
            CoreError::SlotActivateError(_) => "SLOT_ACTIVATE_ERROR",
            CoreError::SlotUnavailable(_) => "SLOT_UNAVAILABLE",
            CoreError::Io(_) => "IO",
            CoreError::Internal(_) => "INTERNAL",
        }
    }

    /// 索引是缓存：这些错误允许 vault 以“索引不可用”降级打开。
    pub fn is_index_unavailable(&self) -> bool {
        matches!(
            self,
            CoreError::IndexUnavailable(_)
                | CoreError::PermissionDenied
                | CoreError::InvalidPath
                | CoreError::Io(_)
        )
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::VaultNotFound => write!(f, "vault 不存在或未打开"),
            CoreError::NotADirectory => write!(f, "路径不是文件夹"),
            CoreError::PermissionDenied => write!(f, "没有访问权限"),
            CoreError::DocNotFound => write!(f, "文档不存在"),
            CoreError::UnsupportedEncoding => write!(f, "文档不是 UTF-8 编码"),
            CoreError::InvalidPath => write!(f, "路径非法"),
            CoreError::InvalidParams => write!(f, "命令参数非法"),
            CoreError::NotFound => write!(f, "目标不存在"),
            CoreError::WriteConflict { current } => {
                if current.is_some() {
                    write!(f, "写入冲突：文件已在外部修改")
                } else {
                    write!(f, "写入冲突：文件已不存在")
                }
            }
            CoreError::InvalidName => write!(f, "名称非法"),
            CoreError::DocExists => write!(f, "目标已存在"),
            CoreError::InvalidRegistry => write!(f, "iris.yaml 无法解析，类型化写入禁用"),
            CoreError::InvalidProperty => write!(f, "属性值非法或属性未声明"),
            CoreError::InvalidFrontmatter => write!(f, "frontmatter 不可安全写回"),
            CoreError::ReadOnly(reason) => write!(f, "vault 只读：{reason}"),
            CoreError::ExportFailed(reason) => write!(f, "导出失败：{reason}"),
            CoreError::ExportDependency(reason) => write!(f, "导出依赖不可用：{reason}"),
            CoreError::PluginAccessDenied {
                reason, command, ..
            } => {
                write!(f, "插件无权调用命令 `{command}`（{}）", reason.as_str())
            }
            CoreError::RunCancelled => write!(f, "操作已取消"),
            CoreError::RunTimedOut => write!(f, "操作超时"),
            CoreError::PartialRewrite { rewritten, failed } => write!(
                f,
                "改链部分失败：已改写 {} 篇，失败 {} 篇",
                rewritten.len(),
                failed.len()
            ),
            CoreError::NotImplemented => write!(f, "命令尚未实现"),
            CoreError::Unavailable => write!(f, "命令当前不可用"),
            CoreError::InvalidCommand => write!(f, "未知命令"),
            CoreError::IndexUnavailable(reason) => write!(f, "索引不可用：{reason}"),
            CoreError::RenderTreeInvalid { path, reason } => {
                write!(f, "渲染树非法（{path}）：{reason}")
            }
            CoreError::RenderTooLarge { path, reason } => {
                write!(f, "渲染树超过上限（{path}）：{reason}")
            }
            CoreError::RenderTimeout => write!(f, "渲染超时"),
            CoreError::RenderError(msg) => write!(f, "渲染器出错：{msg}"),
            CoreError::RenderBusy => write!(f, "该插件的渲染调用过多（并发上限 2）"),
            CoreError::RenderUnavailable(msg) => write!(f, "渲染器不可用：{msg}"),
            CoreError::SlotActivateTimeout => write!(f, "插槽激活超时"),
            CoreError::SlotActivateError(msg) => write!(f, "插槽激活失败：{msg}"),
            CoreError::SlotUnavailable(msg) => write!(f, "插槽不可用：{msg}"),
            CoreError::Io(e) => write!(f, "IO 错误：{e}"),
            CoreError::Internal(msg) => write!(f, "内部错误：{msg}"),
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CoreError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        match value.kind() {
            std::io::ErrorKind::PermissionDenied => CoreError::PermissionDenied,
            std::io::ErrorKind::NotFound => CoreError::NotFound,
            _ => CoreError::Io(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CoreError;

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(CoreError::VaultNotFound.code(), "VAULT_NOT_FOUND");
        assert_eq!(CoreError::NotADirectory.code(), "NOT_A_DIRECTORY");
        assert_eq!(CoreError::PermissionDenied.code(), "PERMISSION_DENIED");
        assert_eq!(CoreError::DocNotFound.code(), "DOC_NOT_FOUND");
        assert_eq!(
            CoreError::UnsupportedEncoding.code(),
            "UNSUPPORTED_ENCODING"
        );
        assert_eq!(CoreError::InvalidPath.code(), "INVALID_PATH");
        assert_eq!(CoreError::InvalidParams.code(), "INVALID_PARAMS");
        assert_eq!(CoreError::NotFound.code(), "NOT_FOUND");
        assert_eq!(
            CoreError::WriteConflict { current: None }.code(),
            "WRITE_CONFLICT"
        );
        assert_eq!(
            CoreError::WriteConflict {
                current: Some("h".into())
            }
            .code(),
            "WRITE_CONFLICT"
        );
        assert_eq!(CoreError::InvalidName.code(), "INVALID_NAME");
        assert_eq!(CoreError::DocExists.code(), "DOC_EXISTS");
        assert_eq!(CoreError::InvalidRegistry.code(), "INVALID_REGISTRY");
        assert_eq!(CoreError::InvalidProperty.code(), "INVALID_PROPERTY");
        assert_eq!(CoreError::InvalidFrontmatter.code(), "INVALID_FRONTMATTER");
        assert_eq!(
            CoreError::PartialRewrite {
                rewritten: vec![],
                failed: vec!["a.md".into()]
            }
            .code(),
            "PARTIAL_REWRITE"
        );
        assert_eq!(CoreError::NotImplemented.code(), "NOT_IMPLEMENTED");
        assert_eq!(CoreError::Unavailable.code(), "UNAVAILABLE");
        assert_eq!(CoreError::InvalidCommand.code(), "INVALID_COMMAND");
        assert_eq!(
            CoreError::IndexUnavailable("只读".into()).code(),
            "INDEX_UNAVAILABLE"
        );
        assert_eq!(CoreError::Io(std::io::Error::other("x")).code(), "IO");
        assert_eq!(CoreError::Internal("x".into()).code(), "INTERNAL");
        // M6-8G：渲染器 / 插槽错误码（contract 固定词）。
        assert_eq!(
            CoreError::RenderTreeInvalid {
                path: "$".into(),
                reason: "tag_not_allowed".into()
            }
            .code(),
            "RENDER_TREE_INVALID"
        );
        assert_eq!(
            CoreError::RenderTooLarge {
                path: "$".into(),
                reason: "too_many_nodes".into()
            }
            .code(),
            "RENDER_TOO_LARGE"
        );
        assert_eq!(CoreError::RenderTimeout.code(), "RENDER_TIMEOUT");
        assert_eq!(CoreError::RenderError("x".into()).code(), "RENDER_ERROR");
        assert_eq!(CoreError::RenderBusy.code(), "RENDER_BUSY");
        assert_eq!(
            CoreError::RenderUnavailable("x".into()).code(),
            "RENDER_UNAVAILABLE"
        );
        // M6-8G：插槽激活错误码（plugins.md §6）。
        assert_eq!(
            CoreError::SlotActivateTimeout.code(),
            "SLOT_ACTIVATE_TIMEOUT"
        );
        assert_eq!(
            CoreError::SlotActivateError("x".into()).code(),
            "SLOT_ACTIVATE_ERROR"
        );
        assert_eq!(
            CoreError::SlotUnavailable("x".into()).code(),
            "SLOT_UNAVAILABLE"
        );
    }

    #[test]
    fn io_error_kind_maps_to_permission_denied() {
        let err: CoreError = std::io::Error::from(std::io::ErrorKind::PermissionDenied).into();
        assert_eq!(err.code(), "PERMISSION_DENIED");
    }
}
