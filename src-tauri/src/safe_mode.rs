//! 安全模式的「下次以安全模式启动」标记（M6-8H，`docs/plugins.md` §8）。
//!
//! 标记是**宿主 app data** 里的一个空文件（与授权同一目录）：挂起时原子写入
//! （tmp + rename），启动时**一次性消费**（读到即删）。不进 vault、不进 `.iris`、
//! 不含任何敏感数据——语义只在「文件在不在」。
//!
//! 读不到标记（权限 / IO 错误，非「不存在」）时按**已挂起**处理并告警：用户明确要求过
//! 安全模式，读不到时宁可少加载插件；删除失败也只告警（下次启动仍会进入安全模式，
//! 用户可在设置页取消）。安全模式的兜底入口始终是 `--safe-mode` / `IRIS_SAFE_MODE=1`。

use std::path::{Path, PathBuf};

/// 标记文件名（位于宿主 app data 目录）。
pub const FLAG_FILE: &str = "plugin-safe-mode-next-launch";

/// 标记文件路径。
pub fn flag_path(dir: &Path) -> PathBuf {
    dir.join(FLAG_FILE)
}

/// 标记是否已挂起。除「不存在」外的 IO 错误按已挂起处理（fail-closed 到安全模式）。
pub fn is_armed(dir: &Path) -> bool {
    match std::fs::symlink_metadata(flag_path(dir)) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => {
            tracing::warn!("安全模式标记不可读（按已挂起处理）：{e}");
            true
        }
    }
}

/// 挂起标记（tmp + rename 原子写；内容为空）。
pub fn arm(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = flag_path(dir);
    let tmp = dir.join(format!("{FLAG_FILE}.tmp-{}", std::process::id()));
    std::fs::write(&tmp, b"")?;
    std::fs::rename(&tmp, &path)
}

/// 取消挂起（标记不存在视为成功）。
pub fn disarm(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(flag_path(dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// 启动时一次性消费：已挂起则返回 `true`（调用方进入安全模式）并删除标记。
pub fn consume(dir: &Path) -> bool {
    if !is_armed(dir) {
        return false;
    }
    if let Err(e) = disarm(dir) {
        tracing::warn!("安全模式标记未能删除（下次启动仍会进入安全模式）：{e}");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "iris-safe-mode-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn arm_consume_disarm_round_trip() {
        let dir = temp_dir("round-trip");
        assert!(!is_armed(&dir));
        assert!(!consume(&dir), "未挂起时消费不得进入安全模式");
        arm(&dir).unwrap();
        assert!(is_armed(&dir));
        assert!(consume(&dir), "挂起后消费应进入安全模式");
        assert!(!is_armed(&dir), "消费必须一次性删除标记");
        assert!(!consume(&dir), "第二次消费不得再次进入安全模式");
        // 取消挂起是幂等的。
        disarm(&dir).unwrap();
        disarm(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arm_creates_the_directory_and_leaves_no_tmp() {
        let dir = temp_dir("nested").join("app-data");
        arm(&dir).unwrap();
        assert!(flag_path(&dir).is_file());
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|name| name.contains(".tmp-"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "原子写不得留下临时文件：{leftovers:?}"
        );
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}
