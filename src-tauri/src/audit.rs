//! 审计落盘（S5 §4.7）：write 事件以 JSONL 按天轮转写入应用日志目录。
//!
//! - 位置：`app_log_dir`（Tauri 提供），绝不写 vault 或 `.iris/`
//! - 字段：ts / actor / vault / path / hash / op（不记录正文）
//! - 级别：`iris_core::write=debug` 进审计文件；stderr 默认 warn
//! - 崩溃语义：阻塞低丢失写入（lossy=false）；kill -9 可丢未 flush 尾行，
//!   已落盘行必完整可解析——审计是诊断记录，不是真相层
//! - 保留：启动时清理超过 30 天的轮转文件

use std::path::Path;
use std::time::{Duration, SystemTime};

use tracing_subscriber::layer::Layer as _;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

// RAII 守卫：持有 WorkerGuard 至进程退出（字段无需读取）
#[allow(dead_code)]
pub struct AuditGuard(tracing_appender::non_blocking::WorkerGuard);

const RETENTION: Duration = Duration::from_secs(30 * 24 * 3600);

/// 初始化审计与 stderr 双层订阅。返回守卫（持有至进程退出）。
pub fn init_tracing(app_log_dir: &Path) -> Option<AuditGuard> {
    cleanup_expired(app_log_dir);

    let file_appender = tracing_appender::rolling::daily(app_log_dir, "audit.jsonl");
    let (writer, guard) = tracing_appender::non_blocking::NonBlockingBuilder::default()
        .lossy(false) // 阻塞低丢失
        .finish(file_appender);

    let audit_layer = tracing_subscriber::fmt::layer()
        .json()
        .with_writer(writer)
        .with_filter(tracing_subscriber::filter::filter_fn(|meta| {
            meta.target().starts_with("iris_core::write") && *meta.level() == tracing::Level::DEBUG
        }));

    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("iris_core=warn")),
        );

    tracing_subscriber::registry()
        .with(stderr_layer)
        .with(audit_layer)
        .try_init()
        .ok()?;
    Some(AuditGuard(guard))
}

/// 清理超过保留期的审计文件（按修改时间）。
fn cleanup_expired(app_log_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(app_log_dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("audit.jsonl") {
            continue;
        }
        let expired = entry
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| now.duration_since(t).unwrap_or_default() > RETENTION)
            .unwrap_or(false);
        if expired {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::init_tracing;
    use iris_core::model::Actor;
    use std::fs;
    use std::path::PathBuf;

    fn temp_log_dir() -> PathBuf {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "iris-audit-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cleanup_expired_removes_only_old_audit_files() {
        use super::cleanup_expired;
        use std::time::SystemTime;

        let dir = temp_log_dir();
        let old = dir.join("audit.jsonl.old");
        let fresh = dir.join("audit.jsonl.fresh");
        let other = dir.join("keep.txt");
        fs::write(&old, b"{}\n").unwrap();
        fs::write(&fresh, b"{}\n").unwrap();
        fs::write(&other, b"x").unwrap();
        let times = fs::FileTimes::new()
            .set_modified(SystemTime::now() - std::time::Duration::from_secs(31 * 24 * 3600));
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_times(times)
            .unwrap();

        cleanup_expired(&dir);
        assert!(!old.exists(), "31 天前的轮转文件应删除");
        assert!(fresh.exists(), "新文件必须保留");
        assert!(other.exists(), "非审计文件不得删除");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn audit_records_write_actor_hash_and_keeps_vault_clean() {
        let log_dir = temp_log_dir();
        let guard = init_tracing(&log_dir).expect("测试进程不应已有全局 tracing 订阅");

        // 一次真实保存
        let vault = temp_log_dir();
        let root = vault.to_string_lossy().to_string();
        let result =
            iris_core::write::write_doc(&root, "笔记.md", "内容", None, &Actor::Editor).unwrap();

        // non_blocking writer：drop guard 触发 flush，再读审计文件（消除竞态 flaky）。
        drop(guard);

        // 审计文件中能查到 actor / hash / path / op
        let mut found = false;
        for entry in fs::read_dir(&log_dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("audit.jsonl") {
                continue;
            }
            let content = fs::read_to_string(entry.path()).unwrap();
            for line in content.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                // 每行必须是完整可解析 JSON（kill -9 无半行的静态保证）
                let v: serde_json::Value =
                    serde_json::from_str(line).expect("审计行必须是完整 JSON");
                let fields = &v["fields"];
                if fields["op"] == "commit"
                    && fields["hash"] == result.hash.as_str()
                    && fields["path"] == "笔记.md"
                {
                    assert_eq!(fields["actor"], "editor");
                    found = true;
                }
            }
        }
        assert!(found, "审计中未找到 actor/hash");
        // vault 只有写入的 .md 与可再生的 .iris/；审计文件绝不在 vault
        let visible: Vec<String> = fs::read_dir(&vault)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n != ".iris")
            .collect();
        assert_eq!(
            visible,
            vec!["笔记.md".to_string()],
            "vault 不应出现审计/临时文件"
        );
        let _ = fs::remove_dir_all(&vault);
        let _ = fs::remove_dir_all(&log_dir);
    }
}
