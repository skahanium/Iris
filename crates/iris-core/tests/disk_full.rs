//! 磁盘满（模拟小卷）写入闸门（取代 scripts/disk-full-check.sh + archive/disk-full-inner.sh）。
//!
//!  macOS：8MB HFS+ 小卷 —— 小写入成功 → 16MB 写入失败 → 原文件 hash 不变 →
//!  `.iris/tmp` 无残留。
//!  非 macOS / hdiutil 不可用：打印 SKIP 并返回；`IRIS_REQUIRE_DISK_FULL=1` 时失败。
//!
//! `#[ignore]`：需要可挂载小卷的 macOS 环境；由 `xtask perf` / heavy 显式运行。

use std::process::Command;

#[cfg(target_os = "macos")]
fn write_loop_bin() -> std::path::PathBuf {
    let target = std::env::var("CARGO_TARGET_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            let exe = std::env::current_exe().unwrap();
            exe.parent().and_then(|p| p.parent()).unwrap().to_path_buf()
        });
    target.join("examples").join("write_loop")
}

#[cfg(target_os = "macos")]
fn ensure_write_loop() -> std::path::PathBuf {
    let bin = write_loop_bin();
    if bin.is_file() {
        return bin;
    }
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(manifest);
    let status = Command::new("cargo")
        .current_dir(root)
        .args(["build", "-q", "-p", "iris-core", "--example", "write_loop"])
        .status()
        .expect("cargo build --example write_loop");
    assert!(status.success(), "cargo build --example write_loop 失败");
    assert!(bin.is_file(), "write_loop 不存在：{}", bin.display());
    bin
}

#[cfg(target_os = "macos")]
fn sha256(path: &std::path::Path) -> String {
    let out = Command::new("shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .expect("shasum");
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}

#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "磁盘满检查需要 macOS hdiutil 小卷"]
fn disk_full_requires_macos() {
    eprintln!("SKIP：磁盘满检查只在 macOS 上实现（缺 hdiutil）");
    if std::env::var("IRIS_REQUIRE_DISK_FULL").as_deref() == Ok("1") {
        panic!("IRIS_REQUIRE_DISK_FULL=1：环境不支持磁盘满检查");
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "磁盘满检查需要 macOS hdiutil 小卷（耗时）"]
fn disk_full_write_gate() {
    let bin = ensure_write_loop();
    let tmp = std::env::temp_dir().join(format!("iris-disk-full-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let vol = tmp.join("vol");
    std::fs::create_dir_all(&vol).unwrap();
    let img = tmp.join("small.dmg");
    let cleanup = |vol: &std::path::Path, tmp: &std::path::Path| {
        let _ = Command::new("hdiutil").args(["detach"]).arg(vol).output();
        let _ = std::fs::remove_dir_all(tmp);
    };

    let created = Command::new("hdiutil")
        .args([
            "create",
            "-size",
            "8m",
            "-fs",
            "HFS+",
            "-volname",
            "irissmall",
        ])
        .arg(&img)
        .output();
    if !created.map(|o| o.status.success()).unwrap_or(false) {
        cleanup(&vol, &tmp);
        eprintln!("SKIP：hdiutil create 被环境禁止（需要可挂载小卷的 macOS）");
        if std::env::var("IRIS_REQUIRE_DISK_FULL").as_deref() == Ok("1") {
            panic!("IRIS_REQUIRE_DISK_FULL=1：hdiutil 创建失败");
        }
        return;
    }
    let attached = Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-mountpoint"])
        .arg(&vol)
        .arg(&img)
        .output();
    if !attached.map(|o| o.status.success()).unwrap_or(false) {
        cleanup(&vol, &tmp);
        eprintln!("SKIP：hdiutil 挂载失败（环境受限）");
        if std::env::var("IRIS_REQUIRE_DISK_FULL").as_deref() == Ok("1") {
            panic!("IRIS_REQUIRE_DISK_FULL=1：hdiutil 挂载失败");
        }
        return;
    }

    // 1) 小写入成功
    let small = Command::new(&bin)
        .args(["--write-once"])
        .arg(&vol)
        .args(["small.md", "1024"])
        .output()
        .expect("小写入");
    assert!(
        small.status.success(),
        "小写入失败：{}",
        String::from_utf8_lossy(&small.stderr)
    );
    let small_path = vol.join("small.md");
    let before = sha256(&small_path);

    // 2) 16MB 写入必须失败（小卷未生效即失败）
    let big = Command::new(&bin)
        .args(["--write-once"])
        .arg(&vol)
        .args(["small.md", &(16 * 1024 * 1024).to_string()])
        .output()
        .expect("大写入");
    assert!(!big.status.success(), "16MB 写入竟成功（小卷未生效）");

    // 3) 原文件内容必须完全不变
    let after = sha256(&small_path);
    assert_eq!(before, after, "原文件被破坏（hash 变化）");

    // 4) 临时文件清理
    let purge = Command::new(&bin)
        .args(["--purge"])
        .arg(&vol)
        .output()
        .expect("purge");
    assert!(purge.status.success(), "purge 失败");
    let leftover = std::fs::read_dir(vol.join(".iris/tmp"))
        .map(|rd| rd.filter_map(|e| e.ok()).count())
        .unwrap_or(0);
    assert_eq!(leftover, 0, "临时文件残留 {leftover} 个");

    cleanup(&vol, &tmp);
    println!("磁盘满检查通过：写入失败、原文件内容 hash 不变、临时文件已清理");
}
