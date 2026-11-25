//! 内核错误。`code()` 是 IPC 错误码的唯一来源，ipc 层不得另行手写字符串。

use std::fmt;

#[derive(Debug)]
pub enum CoreError {
    NotFound,
    InvalidPath,
    WriteConflict,
    NotImplemented,
    InvalidCommand,
    Io(std::io::Error),
    Internal(String),
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::NotFound => "NOT_FOUND",
            CoreError::InvalidPath => "INVALID_PATH",
            CoreError::WriteConflict => "WRITE_CONFLICT",
            CoreError::NotImplemented => "NOT_IMPLEMENTED",
            CoreError::InvalidCommand => "INVALID_COMMAND",
            CoreError::Io(_) => "IO",
            CoreError::Internal(_) => "INTERNAL",
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::NotFound => write!(f, "目标不存在"),
            CoreError::InvalidPath => write!(f, "路径非法"),
            CoreError::WriteConflict => write!(f, "写入冲突：文件已在外部修改"),
            CoreError::NotImplemented => write!(f, "命令尚未实现"),
            CoreError::InvalidCommand => write!(f, "未知命令"),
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
        CoreError::Io(value)
    }
}

#[cfg(test)]
mod tests {
    use super::CoreError;

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(CoreError::NotFound.code(), "NOT_FOUND");
        assert_eq!(CoreError::InvalidPath.code(), "INVALID_PATH");
        assert_eq!(CoreError::WriteConflict.code(), "WRITE_CONFLICT");
        assert_eq!(CoreError::NotImplemented.code(), "NOT_IMPLEMENTED");
        assert_eq!(CoreError::InvalidCommand.code(), "INVALID_COMMAND");
        assert_eq!(CoreError::Io(std::io::Error::other("x")).code(), "IO");
        assert_eq!(CoreError::Internal("x".into()).code(), "INTERNAL");
    }
}
