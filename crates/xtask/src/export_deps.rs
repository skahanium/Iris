//! 导出依赖获取（取代 scripts/fetch-export-deps.sh）。
//!
//! 版本真相：export-pins.json。deps/ 为随包物（gitignore）。
//! 幂等：已就位必须满足完整性标记（zip sha + exe sha）与 `pandoc --version` 首行精确匹配。
//! 下载走系统 `curl`（带断点续传），解包走系统 `unzip`，SHA-256 用 `sha2` crate。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::util;

pub fn sha256_file(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

struct Pins {
    pandoc_version: String,
    pandoc_url: String,
    pandoc_sha: String,
    pandoc_exe_rel: String,
    fonts: Vec<(String, String, String)>, // name, url, sha
}

fn load_pins(root: &Path) -> Result<Pins, String> {
    let text = std::fs::read_to_string(root.join("export-pins.json"))
        .map_err(|e| format!("读取 export-pins.json 失败：{e}"))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("export-pins.json 非法 JSON：{e}"))?;
    let p = v.get("pandoc").ok_or("export-pins.json 缺 pandoc 对象")?;
    let s = |val: &serde_json::Value, k: &str| -> String {
        val.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let mut fonts = Vec::new();
    if let Some(map) = v.get("fonts").and_then(|f| f.as_object()) {
        for (name, f) in map {
            fonts.push((name.clone(), s(f, "url"), s(f, "sha256")));
        }
    }
    fonts.sort();
    Ok(Pins {
        pandoc_version: s(p, "version"),
        pandoc_url: s(p, "url"),
        pandoc_sha: s(p, "sha256"),
        pandoc_exe_rel: s(p, "exe"),
        fonts,
    })
}

fn pandoc_exe(root: &Path, pins: &Pins) -> PathBuf {
    root.join(&pins.pandoc_exe_rel)
}

fn pandoc_ready(root: &Path, pins: &Pins) -> bool {
    let exe = pandoc_exe(root, pins);
    if !exe.is_file() {
        return false;
    }
    let mark = root.join("deps/pandoc/.iris-integrity");
    let Ok(text) = std::fs::read_to_string(&mark) else {
        return false;
    };
    let get = |k: &str| -> String {
        text.lines()
            .filter_map(|l| l.strip_prefix(&format!("{k}=")))
            .map(|s| s.to_string())
            .next()
            .unwrap_or_default()
    };
    let ver = get("version");
    let zip = get("zip_sha256");
    let exe_sha = get("exe_sha256");
    if ver != pins.pandoc_version || zip != pins.pandoc_sha || exe_sha.is_empty() {
        return false;
    }
    if sha256_file(&exe).as_deref() != Some(exe_sha.as_str()) {
        return false;
    }
    match Command::new(&exe).arg("--version").output() {
        Ok(o) => {
            let first = String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            first == format!("pandoc {}", pins.pandoc_version)
        }
        Err(_) => false,
    }
}

fn fonts_ready(root: &Path, pins: &Pins) -> bool {
    if pins.fonts.is_empty() {
        return false;
    }
    for (name, _, sha) in &pins.fonts {
        let f = root.join("deps/fonts").join(name);
        if !f.is_file() || sha.is_empty() {
            return false;
        }
        if sha256_file(&f).as_deref() != Some(sha.as_str()) {
            return false;
        }
    }
    true
}

fn verify(path: &Path, sha: &str) -> bool {
    let got = sha256_file(path).unwrap_or_default();
    if got != sha {
        eprintln!("SHA 不符：{}（期望 {sha}，实际 {got}）", path.display());
        let _ = std::fs::remove_file(path);
        return false;
    }
    true
}

/// 下载（稳定临时名 + 断点续传 + 镜像重试 + 原子改名）。
fn download(url: &str, dest: &Path) -> bool {
    let tmp = dest.with_extension(format!(
        "{}part",
        dest.extension()
            .and_then(|s| s.to_str())
            .map(|e| format!("{e}."))
            .unwrap_or_default()
    ));
    let _ = tmp.file_name();
    let tmp = PathBuf::from(format!("{}.part", dest.display()));
    for mirror in ["", "https://ghfast.top/"] {
        for attempt in 1..=3 {
            let before = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
            let shown = if mirror.is_empty() {
                url.to_string()
            } else {
                format!("{mirror}{url}")
            };
            println!("  ↓ {shown}（第 {attempt} 次，已落 {before} 字节）");
            let status = Command::new("curl")
                .args([
                    "-fSL",
                    "-C",
                    "-",
                    "--connect-timeout",
                    "30",
                    "--speed-limit",
                    "1024",
                    "--speed-time",
                    "60",
                    "--max-time",
                    "1800",
                    "-o",
                ])
                .arg(&tmp)
                .arg(&shown)
                .status();
            if let Ok(s) = status {
                if s.success() {
                    let _ = std::fs::rename(&tmp, dest);
                    return true;
                }
            }
            let after = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
            if after <= before {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
    eprintln!("下载失败：{url}");
    false
}

fn ensure_cached(url: &str, cache: &Path, sha: &str) -> bool {
    if cache.is_file() && sha256_file(cache).as_deref() == Some(sha) {
        println!("  复用缓存：{}", cache.display());
        return true;
    }
    let _ = std::fs::remove_file(cache);
    if !download(url, cache) {
        return false;
    }
    verify(cache, sha)
}

fn install_pandoc(root: &Path, pins: &Pins) -> bool {
    if pandoc_ready(root, pins) {
        println!(
            "pandoc {} 已就位（完整性标记 + exe SHA + 首行版本校验通过）",
            pins.pandoc_version
        );
        return true;
    }
    println!("获取 pandoc {} …", pins.pandoc_version);
    let cache = root.join("deps/.cache/pandoc.zip");
    if !ensure_cached(&pins.pandoc_url, &cache, &pins.pandoc_sha) {
        return false;
    }
    let stage = root.join(format!("deps/pandoc.stage.{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    if std::fs::create_dir_all(&stage).is_err() {
        return false;
    }
    let st = Command::new("unzip")
        .arg("-q")
        .arg(&cache)
        .arg("-d")
        .arg(&stage)
        .status();
    if !st.map(|s| s.success()).unwrap_or(false) {
        eprintln!("解压失败：{}", cache.display());
        let _ = std::fs::remove_dir_all(&stage);
        return false;
    }
    // PANDOC_EXE_REL 形如 deps/pandoc/pandoc-3.14-arm64/bin/pandoc；stage 是 deps/pandoc 的替身。
    let rel_in_stage = pins
        .pandoc_exe_rel
        .trim_start_matches("deps/pandoc/")
        .to_string();
    let stage_exe = stage.join(&rel_in_stage);
    if !stage_exe.is_file() {
        eprintln!("解包结果缺少可执行文件：{}", stage_exe.display());
        let _ = std::fs::remove_dir_all(&stage);
        return false;
    }
    let first = Command::new(&stage_exe)
        .arg("--version")
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default();
    if first != format!("pandoc {}", pins.pandoc_version) {
        eprintln!(
            "Pandoc 版本不符：期望首行「pandoc {}」，实际「{first}」",
            pins.pandoc_version
        );
        let _ = std::fs::remove_dir_all(&stage);
        return false;
    }
    let exe_sha = sha256_file(&stage_exe).unwrap_or_default();
    let _ = std::fs::write(
        stage.join(".iris-integrity"),
        format!(
            "version={}\nzip_sha256={}\nexe_sha256={exe_sha}\n",
            pins.pandoc_version, pins.pandoc_sha
        ),
    );
    let _ = std::fs::remove_dir_all(root.join("deps/pandoc.old"));
    if root.join("deps/pandoc").exists() {
        let _ = std::fs::rename(root.join("deps/pandoc"), root.join("deps/pandoc.old"));
    }
    if let Err(e) = std::fs::rename(&stage, root.join("deps/pandoc")) {
        eprintln!("换入 deps/pandoc 失败：{e}");
        return false;
    }
    let _ = std::fs::remove_dir_all(root.join("deps/pandoc.old"));
    if !pandoc_ready(root, pins) {
        eprintln!("换入后校验失败：{}", pandoc_exe(root, pins).display());
        return false;
    }
    println!("{first}");
    true
}

fn install_fonts(root: &Path, pins: &Pins) -> bool {
    if fonts_ready(root, pins) {
        println!("字体已就位（SHA 校验通过）");
        return true;
    }
    for (name, url, sha) in &pins.fonts {
        let f = root.join("deps/fonts").join(name);
        if f.is_file() && sha256_file(&f).as_deref() == Some(sha.as_str()) {
            continue;
        }
        println!("获取字体 {name} …");
        let cache = root.join("deps/.cache").join(name);
        if !ensure_cached(url, &cache, sha) {
            return false;
        }
        if let Some(parent) = f.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::rename(&cache, &f).is_err() {
            if std::fs::copy(&cache, &f).is_err() {
                eprintln!("换入字体失败：{}", f.display());
                return false;
            }
            let _ = std::fs::remove_file(&cache);
        }
        if sha256_file(&f).as_deref() != Some(sha.as_str()) {
            eprintln!("字体换入后 SHA 校验失败：{}", f.display());
            return false;
        }
    }
    if !fonts_ready(root, pins) {
        eprintln!("字体就位校验失败");
        return false;
    }
    true
}

pub fn run(args: &[String]) -> i32 {
    let root = util::root();
    let mut mode = "install";
    for a in args {
        match a.as_str() {
            "--force" => mode = "force",
            "--check" => mode = "check",
            "--self-test" => mode = "self-test",
            "-h" | "--help" => {
                println!("用法：xtask export-deps [--force | --check | --self-test]");
                return 0;
            }
            other => {
                eprintln!("未知参数：{other}");
                return 2;
            }
        }
    }
    let pins = match load_pins(&root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if mode == "self-test" {
        return self_test(&root, &pins);
    }
    if mode == "check" {
        let mut rc = 0;
        if pandoc_ready(&root, &pins) {
            println!(
                "pandoc {} 已就位（完整性标记 + exe SHA + 首行版本校验通过）",
                pins.pandoc_version
            );
        } else {
            eprintln!(
                "pandoc 未就位或校验失败：{}",
                pandoc_exe(&root, &pins).display()
            );
            rc = 1;
        }
        if fonts_ready(&root, &pins) {
            println!("字体已就位（SHA 校验通过）");
        } else {
            eprintln!("字体未就位或 SHA 不符：{}/deps/fonts/", root.display());
            rc = 1;
        }
        return rc;
    }
    if mode == "force" {
        let _ = std::fs::remove_dir_all(root.join("deps/pandoc"));
        let _ = std::fs::remove_dir_all(root.join("deps/pandoc.old"));
        let _ = std::fs::remove_dir_all(root.join("deps/fonts"));
        let _ = std::fs::remove_dir_all(root.join("deps/.cache"));
    }
    let _ = std::fs::create_dir_all(root.join("deps/.cache"));
    let _ = std::fs::create_dir_all(root.join("deps/pandoc"));
    let _ = std::fs::create_dir_all(root.join("deps/fonts"));
    let mut ok = install_pandoc(&root, &pins);
    if ok {
        ok = install_fonts(&root, &pins);
    }
    if ok {
        println!("导出依赖就绪（deps/，gitignore；版本真相 = export-pins.json）");
        0
    } else {
        1
    }
}

/// 就位判定自检：只验证 pandoc_ready / fonts_ready 判定本身（不联网、不碰真实 deps/）。
fn self_test(_root: &Path, real_pins: &Pins) -> i32 {
    // 在临时目录构造假仓库；复用真实 pins 需替换 exe 路径与 sha，改走直接构造 Pins。
    let tmp = std::env::temp_dir().join(format!("iris-xtask-export-deps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("deps/fonts")).unwrap();
    let probe = tmp.join("deps/fonts/Probe.ttf");
    std::fs::write(&probe, b"probe").unwrap();
    let sha = sha256_file(&probe).unwrap();
    let pins = Pins {
        pandoc_version: "9.99".into(),
        pandoc_url: "https://example.invalid/probe.zip".into(),
        pandoc_sha: "0".into(),
        pandoc_exe_rel: "deps/pandoc/bin/pandoc".into(),
        fonts: vec![(
            "Probe.ttf".into(),
            "https://example.invalid/Probe.ttf".into(),
            sha.clone(),
        )],
    };
    let mut fails = 0;
    let mut case = |label: &str, got: bool, want: bool| {
        if got == want {
            println!("自检通过：{label}");
        } else {
            eprintln!("自检失败：{label}（期望 {}，实际 {}）", want, got);
            fails += 1;
        }
    };
    // 1. 声明字体但文件缺失 → 未就位
    let _ = std::fs::remove_dir_all(tmp.join("deps/fonts"));
    std::fs::create_dir_all(tmp.join("deps/fonts")).unwrap();
    case(
        "声明字体但文件缺失必须报未就位",
        fonts_ready(&tmp, &pins),
        false,
    );
    // 2. 字体就位且 SHA 相符 → 就位
    std::fs::write(&probe, b"probe").unwrap();
    case("字体就位且 SHA 相符", fonts_ready(&tmp, &pins), true);
    // 3. 篡改 → 未就位
    std::fs::write(&probe, b"tampered").unwrap();
    case(
        "字体被篡改（SHA 不符）必须报未就位",
        fonts_ready(&tmp, &pins),
        false,
    );
    // 4. fonts 为空 → 未就位
    let empty = Pins {
        fonts: vec![],
        ..pins_clone(&pins)
    };
    case("fonts 为空必须报未就位", fonts_ready(&tmp, &empty), false);
    // 5. pandoc 缺失 → 未就位
    case("pandoc 未就位", pandoc_ready(&tmp, &pins), false);
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = real_pins;
    if fails == 0 {
        println!("导出依赖脚本自检全部通过");
        0
    } else {
        1
    }
}

fn pins_clone(p: &Pins) -> Pins {
    Pins {
        pandoc_version: p.pandoc_version.clone(),
        pandoc_url: p.pandoc_url.clone(),
        pandoc_sha: p.pandoc_sha.clone(),
        pandoc_exe_rel: p.pandoc_exe_rel.clone(),
        fonts: p.fonts.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 旧 shell 的 `--self-test` 夹具（就位判定 fail-closed、篡改、空 fonts）以单测形式跑。
    #[test]
    fn self_test_passes() {
        let root = util::root();
        let pins = load_pins(&root).expect("读取 export-pins.json");
        assert_eq!(self_test(&root, &pins), 0, "导出依赖自检失败");
    }
}
