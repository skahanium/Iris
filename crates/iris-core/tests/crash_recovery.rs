//! 崩溃注入（取代 scripts/crash-write.sh）。
//!
//! 随机 50–450ms `kill -9` 写入循环，重复 N 轮（默认 10；heavy 用 `IRIS_CRASH_ROUNDS=50`）。
//! 每轮校验：目标文件要么不存在（首轮未写完），要么是完整的固定内容（1MB 全 'A'）；
//! `.iris/tmp/` 清理后无残留；索引能重建。
//!
//! `#[ignore]`：默认测试不跑（耗时且依赖示例二进制）；由 `xtask perf` / `xtask scale`
//! 以及手动 `cargo test --test crash_recovery -- --ignored` 调用。

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

fn target_dir() -> PathBuf {
    // 集成测试可执行文件位于 <target>/debug/deps/crash_recovery-<hash>；
    // 用 CARGO_TARGET_DIR 优先，否则向上两级到 target。
    if let Ok(d) = std::env::var("CARGO_TARGET_DIR")
        && !d.is_empty()
    {
        return PathBuf::from(d);
    }
    let exe = std::env::current_exe().expect("current_exe");
    // .../target/debug/deps/xxx → .../target/debug
    exe.parent()
        .and_then(|p| p.parent())
        .expect("deps 目录")
        .to_path_buf()
}

fn write_loop() -> PathBuf {
    let mut p = target_dir().join("examples").join("write_loop");
    if cfg!(windows) {
        p = p.with_extension("exe");
    }
    p
}

fn ensure_write_loop() -> PathBuf {
    let bin = write_loop();
    if bin.is_file() {
        return bin;
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    // 向上到 workspace 根（iris-core → crates → 根）。
    let root = manifest
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(manifest);
    let status = Command::new("cargo")
        .current_dir(root)
        .args(["build", "-q", "-p", "iris-core", "--example", "write_loop"])
        .status()
        .expect("构建 write_loop");
    assert!(status.success(), "cargo build --example write_loop 失败");
    assert!(bin.is_file(), "write_loop 不存在：{}", bin.display());
    bin
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("iris-crash-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn random_delay(round: u32) -> Duration {
    // 伪随机（SipHash 由系统随机种子，模拟真实随机 kill 时点）：0.05–0.50 秒。
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
        ^ (round as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let x = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let ms = 50 + (x >> 33) % 451;
    Duration::from_millis(ms)
}

fn kill_after(bin: &Path, vault: &Path, delay: Duration) -> i32 {
    let mut child = Command::new(bin)
        .arg(vault)
        .arg("notes.md")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn write_loop");
    std::thread::sleep(delay);
    let _ = child.kill(); // SIGKILL on Unix
    let _ = child.wait();
    0
}

fn verify_index(bin: &Path, vault: &Path) -> bool {
    Command::new(bin)
        .arg("--verify-index")
        .arg(vault)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn purge(bin: &Path, vault: &Path) {
    let _ = Command::new(bin)
        .arg("--purge")
        .arg(vault)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[test]
#[ignore = "崩溃注入耗时；由 xtask perf / heavy 显式运行"]
fn crash_recovery_no_torn_files() {
    let bin = ensure_write_loop();
    let rounds: u32 = std::env::var("IRIS_CRASH_ROUNDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    let tmp = temp_dir("recovery");
    let vault = tmp.join("vault");
    std::fs::create_dir_all(&vault).unwrap();
    let rel = "notes.md";
    let expected: Vec<u8> = vec![b'A'; 1024 * 1024];
    std::fs::write(vault.join(rel), &expected).unwrap();
    let trace = tmp.join("trace.jsonl");
    unsafe {
        std::env::set_var("IRIS_WRITE_TRACE", &trace);
    }

    for i in 1..=rounds {
        kill_after(&bin, &vault, random_delay(i));
        // 目标要么不存在（首轮未写完），要么是完整内容（首轮前预置为 A，后续写 A，所以恒等）。
        // 注：write_loop 默认写入 1MB 全 'A'，与预置一致；半截写入不应留下。
        if vault.join(rel).exists() {
            let got = std::fs::read(vault.join(rel)).unwrap();
            assert_eq!(got, expected, "第 {i} 轮：目标文件损坏（非完整内容）");
        }
        assert!(verify_index(&bin, &vault), "第 {i} 轮：索引重建失败");
        purge(&bin, &vault);
        let leftover = std::fs::read_dir(vault.join(".iris/tmp"))
            .map(|rd| rd.filter_map(|e| e.ok()).count())
            .unwrap_or(0);
        assert_eq!(
            leftover, 0,
            "第 {i} 轮：.iris/tmp 残留 {leftover} 个临时文件"
        );
    }

    let writes = std::fs::read_to_string(&trace)
        .map(|s| s.lines().count())
        .unwrap_or(0);
    assert!(
        writes > 0,
        "失败：{rounds} 轮没有任何一次真实写入（trace 为空）"
    );

    // 生产清理路径（3600s）的哨兵：旧文件删除、fresh 保留。
    std::fs::create_dir_all(vault.join(".iris/tmp")).unwrap();
    let old = vault.join(".iris/tmp/old-sentinel");
    let fresh = vault.join(".iris/tmp/fresh-sentinel");
    std::fs::write(&old, b"x").unwrap();
    std::fs::write(&fresh, b"y").unwrap();
    // 让 old 的 mtime 早于 3600s：用 filetime 不可用（无依赖），改为 touch CLI。
    let _ = Command::new("touch")
        .args(["-t", "202001010000"])
        .arg(&old)
        .status();
    let _ = Command::new(&bin)
        .arg("--cleanup-production")
        .arg(&vault)
        .status();
    let old_removed = !old.exists();
    let fresh_kept = fresh.exists();
    let _ = std::fs::remove_file(&fresh);
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(old_removed, "生产清理未删除过期临时文件");
    assert!(fresh_kept, "生产清理误删未过期临时文件");
}
