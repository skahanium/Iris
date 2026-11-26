//! 会话状态：替代进程级 `CURRENT_ROOT`，让每个窗口/测试拥有独立 vault。
//!
//! 内核保持无 UI 依赖；会话只持有 `VaultSession`，由外壳的 IPC 状态管理。

use crate::error::CoreError;
use crate::vault::{VaultInfo, VaultSession};

#[derive(Default)]
pub struct Session {
    vault: Option<VaultSession>,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// 打开并替换当前 vault；失败保留旧会话。
    pub fn open_vault(&mut self, root: &str) -> Result<VaultInfo, CoreError> {
        let (vault, info) = VaultSession::open(root)?;
        self.vault = Some(vault);
        Ok(info)
    }

    pub fn vault(&self) -> Result<&VaultSession, CoreError> {
        self.vault.as_ref().ok_or(CoreError::VaultNotFound)
    }

    pub fn has_vault(&self) -> bool {
        self.vault.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::Session;
    use std::fs;

    fn temp_vault() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "iris-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), b"# a").unwrap();
        root
    }

    #[test]
    fn no_vault_is_reported() {
        let session = Session::new();
        assert!(!session.has_vault());
        assert_eq!(session.vault().unwrap_err().code(), "VAULT_NOT_FOUND");
    }

    #[test]
    fn open_replaces_vault_and_reads() {
        let root = temp_vault();
        let mut session = Session::new();
        let info = session.open_vault(root.to_str().unwrap()).unwrap();
        assert_eq!(info.docs.len(), 1);
        assert!(session.has_vault());
        assert_eq!(
            session.vault().unwrap().read_doc("a.md").unwrap().text,
            "# a"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
