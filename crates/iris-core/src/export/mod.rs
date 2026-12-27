//! M3 S2 导出管线（spec §2.8，ADR-0016 / 铁律 8）。
//!
//! - docx = 过滤后 Markdown → Pandoc → docx；
//! - PDF  = 过滤后 Markdown → Pandoc → Typst 源 → typst crate 进程内编译；
//! - typst = 过滤后 Markdown → Pandoc → Typst 源（调试与黄金样例）。
//!
//! 版本锁定：Pandoc `PANDOC_VERSION_PIN`（= 3.14）/ typst 0.15.x。
//! **版本真相是 `export-pins.json`**；本文件的 `PANDOC_VERSION_PIN` 与
//! `Cargo.toml` 的 typst 版本由 `xtask doc-check` 规则 9 逐处对拍
//! （v0.10.2 订正：原注释写「同源」，但常量是独立字面量、并不读 JSON，属注释失真）；
//! 缺失或版本不符 → `EXPORT_DEPENDENCY`，携带可执行修复指引（spec §2.8）。
//! 导出输入永远是磁盘文本；vault 零写入（图片与 mermaid SVG 全部物化到导出
//! 临时目录，Pandoc 的 `--resource-path` 只指向该目录）。
//!
//! 落盘一律「同目录临时文件 + rename」：失败不留半截产物（spec §2.8）。

pub mod filter;
#[cfg(feature = "export-pdf")]
pub mod pdf;

#[cfg(feature = "export-pdf")]
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::CoreError;

pub use filter::{
    ExportAsset, ExportTarget, expand_embeds_parsed, filter_document, filter_document_with_parsed,
    filter_document_with_pre, mermaid_sources, mermaid_sources_in, mermaid_sources_of,
};

/// Pandoc 版本 pin（spec §2.8；与 export-pins.json 同源）。
pub const PANDOC_VERSION_PIN: &str = "3.14";

/// 导出使用的 Pandoc reader 方言（spec §2.8 v0.50）：**显式声明并锁定**，不依赖
/// Pandoc 的默认 reader。禁用 Iris 方言不含的扩展（上下标 / 智能标点 / 隐式 figure），
/// 开启列表可打断段落（与 CommonMark / comrak 一致）；不启用 bare autolink reader。
///
/// 裸自动链接分工（ADR-0067）：全部裸自动链接由过滤器按 IR 的 `autolink` span 统一窄
/// 重写（reader 的边界不参与，避免 comrak / Lezer / Pandoc 三套边界）；`+hard_line_breaks`
/// 让段内单换行在 Typst / docx 保留真实换行（ADR-0066）。
///
/// 不切 `-f gfm`：filter 输出依赖 fenced_divs / raw_attribute / attributes / REF 域，
/// gfm reader 不支持（ADR-0043）。
pub const EXPORT_READER: &str = "markdown-superscript-subscript-smart-implicit_figures-blank_before_blockquote-blank_before_header-autolink_bare_uris+hard_line_breaks+lists_without_preceding_blankline";

/// 导出进度回调（phase, pct）：只在真实阶段边界发射，供 `export.progress` 用。
pub type Progress<'a> = &'a mut dyn FnMut(&str, u8);

/// `_to` 便捷包装的可选输入（v0.8.0）：把 assets / resource_dir / numbering 收成一处，
/// 避免 `export_*_to` 的签名超过 clippy 的 7 参数上限（完整形态仍是 `ExportJob`）。
pub struct ExportInputs<'a> {
    pub assets: &'a [ExportAsset],
    /// 物化资源（图片 / mermaid SVG）落盘目录（导出临时目录，非 vault）
    pub resource_dir: &'a Path,
    /// 是否写章节编号（spec v0.45 §2.8；缺省语义 = false）
    pub numbering: bool,
}

/// 一次导出的全部输入（避免 8 参数签名；`session.export_doc` 与测试共用）。
pub struct ExportJob<'a> {
    pub pandoc: &'a Path,
    pub root: &'a Path,
    pub doc_path: &'a str,
    pub text: &'a str,
    pub dest: &'a Path,
    pub assets: &'a [ExportAsset],
    pub resource_dir: &'a Path,
    /// 是否写章节编号（v0.8.0，spec v0.45 §2.8；缺省语义 = false）。
    pub numbering: bool,
    /// 会话级导出复用的一次解析结果（spec §2.8「单一解析」）；None = 导出自行解析。
    pub pre: Option<ExportPre<'a>>,
    /// M6-7：取消/超时检查点；None = 不可取消的同步调用方。
    pub cancel: Option<&'a crate::run::CancelToken>,
}

fn cancelled(job: &ExportJob<'_>) -> Result<(), CoreError> {
    if let Some(token) = job.cancel {
        token.check()?;
    }
    Ok(())
}

fn commit_export<T>(
    job: &ExportJob<'_>,
    write: impl FnOnce() -> Result<T, CoreError>,
) -> Result<T, CoreError> {
    if let Some(token) = job.cancel {
        token.begin_commit()?;
    }
    let result = write();
    if let Some(token) = job.cancel {
        if result.is_ok() {
            token.commit_done();
        } else {
            token.fail();
        }
    }
    result
}

/// 一次解析的复用载体：嵌入展开后的编译稿 + 无嵌入时的顶层解析结果。
#[derive(Clone, Copy)]
pub struct ExportPre<'a> {
    pub compiled: &'a str,
    pub parsed: Option<&'a crate::parser::ParsedDoc>,
}

fn repair_hint(detail: &str) -> String {
    format!(
        "{detail}。需要 Pandoc {PANDOC_VERSION_PIN}（随安装包捆绑）：请重新安装 Iris 恢复随包组件；开发环境可运行 `cargo run -p xtask -- export-deps`。"
    )
}

/// 当前可执行文件是否位于 macOS `.app` 包内（打包形态不得回退到构建机路径）。
fn in_app_bundle() -> bool {
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS"))
        .unwrap_or(false)
}

/// 解析 Pandoc 可执行文件：`IRIS_PANDOC` → 随包位置（exe 旁 / macOS Resources）
/// → 开发环境 `deps/` → PATH。
pub fn resolve_pandoc() -> Result<PathBuf, CoreError> {
    if let Ok(p) = std::env::var("IRIS_PANDOC") {
        return Ok(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for cand in [
            dir.join("pandoc"),
            dir.join("pandoc/bin/pandoc"),
            dir.join("../Resources/pandoc/bin/pandoc"),
            dir.join("../Resources/pandoc/pandoc-3.14-arm64/bin/pandoc"),
        ] {
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    // 开发/测试：manifest 相对 deps（打包形态下该路径不存在，且不得回退到构建机）
    if !in_app_bundle() {
        let dev = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../deps/pandoc/pandoc-3.14-arm64/bin/pandoc");
        if dev.is_file() {
            return Ok(dev);
        }
    }
    Ok(PathBuf::from("pandoc"))
}

/// 校验随包 Pandoc 版本（`pandoc --version` 首行必须精确等于 `pandoc 3.14`）。
pub fn check_pandoc(pandoc: &Path) -> Result<(), CoreError> {
    check_pandoc_with(pandoc, None)
}

/// M6-7 复核：带取消 / 超时的版本校验。`check_pandoc` 走阻塞的 `Command::output()`，
/// 损坏的 Pandoc 会把整条导出挂到预算之外；这里改走 `run_pandoc`（轮询令牌、到点 kill）。
pub fn check_pandoc_with(
    pandoc: &Path,
    cancel: Option<&crate::run::CancelToken>,
) -> Result<(), CoreError> {
    let out = match run_pandoc(pandoc, &["--version".to_string()], "", cancel) {
        Ok(out) => out,
        Err(e @ (CoreError::RunCancelled | CoreError::RunTimedOut)) => return Err(e),
        Err(e) => {
            return Err(CoreError::ExportDependency(repair_hint(&format!(
                "Pandoc 不可用（{e}）"
            ))));
        }
    };
    let first = String::from_utf8_lossy(&out)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if first != format!("pandoc {PANDOC_VERSION_PIN}") {
        return Err(CoreError::ExportDependency(repair_hint(&format!(
            "Pandoc 版本不符（期望 {PANDOC_VERSION_PIN}，实际「{first}」）"
        ))));
    }
    Ok(())
}

/// 轮询间隔：取消 / 超时的响应上限（正常路径每轮多等这么久，Pandoc 本身以秒计）。
const PANDOC_POLL: std::time::Duration = std::time::Duration::from_millis(20);

/// 跑一次 Pandoc（M6-7B：取消感知）。
///
/// stdin / stdout / stderr 各由独立线程处理（避免管道写满互相死锁），主线程轮询子进程
/// 与取消令牌：取消 / 超时立刻 `kill` 并回收子进程，不留僵尸、不留半截输出。写入 stdin
/// 失败仍按既有口径回收子进程并返回 `IO`。
fn run_pandoc(
    pandoc: &Path,
    args: &[String],
    input: &str,
    cancel: Option<&crate::run::CancelToken>,
) -> Result<Vec<u8>, CoreError> {
    use std::io::{Read, Write};
    if let Some(token) = cancel {
        token.check()?;
    }
    let mut child = Command::new(pandoc)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            CoreError::ExportDependency(repair_hint(&format!("Pandoc 启动失败（{e}）")))
        })?;
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = child.stdout.take().expect("stdout");
    let mut stderr = child.stderr.take().expect("stderr");
    let input = input.to_string();
    // 通道只传「写入是否失败」的早停信号；真正的 io::Error 从 join 拿。
    let (wrote_tx, wrote_rx) = std::sync::mpsc::channel::<bool>();
    let writer = std::thread::spawn(move || {
        let result = stdin.write_all(input.as_bytes());
        let _ = wrote_tx.send(result.is_err());
        result // 闭包结束即 drop(stdin)：子进程读到 EOF
    });
    let out_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });
    let reap = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
    };
    // 异常路径只回收子进程，不 join 读写线程：孙进程若仍握着管道，join 会把「立刻返回」
    // 变成挂起；线程在管道关闭后自行结束。
    let status = loop {
        if let Some(token) = cancel
            && let Err(interruption) = token.check()
        {
            reap(&mut child);
            return Err(interruption.into());
        }
        // 写入失败必须立刻回收子进程，避免僵尸（沿用既有口径）。
        if let Ok(true) = wrote_rx.try_recv() {
            reap(&mut child);
            let e = writer
                .join()
                .ok()
                .and_then(|r| r.err())
                .unwrap_or_else(|| std::io::Error::other("Pandoc stdin 写入失败"));
            return Err(CoreError::Io(e));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(PANDOC_POLL),
            Err(e) => {
                reap(&mut child);
                return Err(CoreError::Io(e));
            }
        }
    };
    let wrote = writer
        .join()
        .map_err(|_| CoreError::Internal("Pandoc stdin 线程异常退出".into()))?;
    let out = out_reader
        .join()
        .map_err(|_| CoreError::Internal("Pandoc stdout 线程异常退出".into()))?;
    let err = err_reader
        .join()
        .map_err(|_| CoreError::Internal("Pandoc stderr 线程异常退出".into()))?;
    if let Err(e) = wrote {
        return Err(CoreError::Io(e));
    }
    if !status.success() {
        return Err(CoreError::ExportFailed(format!(
            "Pandoc 转换失败：{}",
            String::from_utf8_lossy(&err).trim()
        )));
    }
    Ok(out)
}

/// Pandoc 只允许在导出临时目录里找资源（图片与 SVG 已全部物化到那里），
/// 因此它永远看不到 vault 路径，也不会去下载远程图片。
fn resource_path_arg(resource_dir: &Path) -> String {
    resource_dir.display().to_string()
}

fn typst_args(resource_dir: &Path) -> Vec<String> {
    vec![
        "-f".into(),
        EXPORT_READER.into(),
        "-t".into(),
        "typst".into(),
        "--resource-path".into(),
        resource_path_arg(resource_dir),
    ]
}

fn docx_args(resource_dir: &Path, out: &Path) -> Vec<String> {
    vec![
        "-f".into(),
        EXPORT_READER.into(),
        "-t".into(),
        "docx".into(),
        "--resource-path".into(),
        resource_path_arg(resource_dir),
        "-o".into(),
        out.display().to_string(),
        "-".into(),
    ]
}

/// 过滤 + Pandoc 生成 Typst 源；返回（Typst 源, 过滤稿, 过滤稿的解析结果）。
///
/// 第三项供 `collect_resources` 复用——它此前把过滤稿再解析一遍，而 `filter_markdown`
/// 的收尾校验已经解析过同一份文本。
#[allow(clippy::too_many_arguments)]
fn typst_source(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    assets: &[ExportAsset],
    resource_dir: &Path,
    numbering: bool,
    pre: Option<ExportPre<'_>>,
    cancel: Option<&crate::run::CancelToken>,
) -> Result<(String, String, crate::parser::ParsedDoc), CoreError> {
    if let Some(token) = cancel {
        token.check()?;
    }
    let (filtered, filtered_parsed) = filter_document_with_pre(
        root,
        doc_path,
        text,
        ExportTarget::Typst,
        assets,
        resource_dir,
        numbering,
        pre.map(|p| (p.compiled, p.parsed)),
    )?;
    if let Some(token) = cancel {
        token.check()?;
    }
    let out = run_pandoc(pandoc, &typst_args(resource_dir), &filtered, cancel)?;
    let source =
        String::from_utf8(out).map_err(|_| CoreError::ExportFailed("Typst 源非 UTF-8".into()))?;
    Ok((source, filtered, filtered_parsed))
}

/// 过滤 + Pandoc 生成 Typst 源（`export.typst` 与 PDF 管线共用）。
#[allow(clippy::too_many_arguments)]
pub fn export_typst_source(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    assets: &[ExportAsset],
    resource_dir: &Path,
    numbering: bool,
    pre: Option<ExportPre<'_>>,
    cancel: Option<&crate::run::CancelToken>,
) -> Result<String, CoreError> {
    typst_source(
        pandoc,
        root,
        doc_path,
        text,
        assets,
        resource_dir,
        numbering,
        pre,
        cancel,
    )
    .map(|(s, ..)| s)
}

/// dest 的同目录临时文件（原子落盘用）。
fn temp_sibling(dest: &Path) -> Result<PathBuf, CoreError> {
    let dir = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or(CoreError::InvalidParams)?;
    let name = dest.file_name().ok_or(CoreError::InvalidParams)?;
    // 进程号之外再加时间与序号：并发导出到同一目标时不得共用临时路径（会互相截断 / 抢 rename）。
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(dir.join(format!(
        ".{}.iris-tmp-{}-{}-{}",
        name.to_string_lossy(),
        std::process::id(),
        nanos,
        seq
    )))
}

fn commit_tmp(tmp: &Path, dest: &Path) -> Result<(), CoreError> {
    if let Err(e) = std::fs::rename(tmp, dest) {
        let _ = std::fs::remove_file(tmp);
        return Err(CoreError::Io(e));
    }
    Ok(())
}

fn atomic_write(dest: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let tmp = temp_sibling(dest)?;
    std::fs::write(&tmp, bytes).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        CoreError::Io(e)
    })?;
    commit_tmp(&tmp, dest)
}

/// `export.docx`：过滤后 Markdown → Pandoc → docx（原子写 `dest`）。
pub fn export_docx_to(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    dest: &Path,
    inputs: ExportInputs<'_>,
) -> Result<(), CoreError> {
    export_docx(
        ExportJob {
            pandoc,
            root,
            doc_path,
            text,
            dest,
            assets: inputs.assets,
            resource_dir: inputs.resource_dir,
            numbering: inputs.numbering,
            pre: None,
            cancel: None,
        },
        &mut |_, _| {},
    )
}

pub fn export_docx(job: ExportJob<'_>, progress: Progress<'_>) -> Result<(), CoreError> {
    cancelled(&job)?;
    progress("filter", 20);
    let (filtered, _) = filter_document_with_pre(
        job.root,
        job.doc_path,
        job.text,
        ExportTarget::Docx,
        job.assets,
        job.resource_dir,
        job.numbering,
        job.pre.map(|p| (p.compiled, p.parsed)),
    )?;
    cancelled(&job)?;
    progress("pandoc", 60);
    let tmp = temp_sibling(job.dest)?;
    let out = run_pandoc(
        job.pandoc,
        &docx_args(job.resource_dir, &tmp),
        &filtered,
        job.cancel,
    );
    let out = match out {
        Ok(o) => o,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    let _ = out;
    if !tmp.is_file() {
        return Err(CoreError::ExportFailed("docx 未落盘".into()));
    }
    if let Err(e) = cancelled(&job) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    progress("write", 90);
    // 提交点前被取消 / 超时抢占时 `commit_export` 直接返回错误——临时文件必须一并清掉，
    // 否则目标目录会留下半截产物（spec §3.2「取消与超时不留半截产物」）。
    match commit_export(&job, || commit_tmp(&tmp, job.dest)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// `export.typst`：产 Typst 源写 `dest`（原子写）。
pub fn export_typst_to(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    dest: &Path,
    inputs: ExportInputs<'_>,
) -> Result<(), CoreError> {
    export_typst(
        ExportJob {
            pandoc,
            root,
            doc_path,
            text,
            dest,
            assets: inputs.assets,
            resource_dir: inputs.resource_dir,
            numbering: inputs.numbering,
            pre: None,
            cancel: None,
        },
        &mut |_, _| {},
    )
}

pub fn export_typst(job: ExportJob<'_>, progress: Progress<'_>) -> Result<(), CoreError> {
    cancelled(&job)?;
    progress("filter", 20);
    let source = export_typst_source(
        job.pandoc,
        job.root,
        job.doc_path,
        job.text,
        job.assets,
        job.resource_dir,
        job.numbering,
        job.pre,
        job.cancel,
    )?;
    cancelled(&job)?;
    progress("pandoc", 70);
    commit_export(&job, || atomic_write(job.dest, source.as_bytes()))
}

/// 解析随包字体目录：`IRIS_FONTS` → exe 旁 / macOS Resources → 开发环境 `deps/fonts`。
#[cfg(feature = "export-pdf")]
pub fn resolve_font_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(p) = std::env::var("IRIS_FONTS") {
        out.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for cand in [
            dir.join("fonts"),
            dir.join("../Resources/fonts"),
            dir.join("../Resources/deps/fonts"),
            dir.join("../../deps/fonts"),
        ] {
            if cand.is_dir() {
                out.push(cand);
            }
        }
    }
    if !in_app_bundle() {
        let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deps/fonts");
        if dev.is_dir() {
            out.push(dev);
        }
    }
    out
}

/// typst 资源表：过滤稿引用的图片（已全部物化为 bare 名）逐个从临时目录装载。
///
/// 吃过滤稿**已解析**的结果（`filter_markdown_with` 解析一次，收尾校验与本函数共用）。
#[cfg(feature = "export-pdf")]
fn collect_resources(
    parsed: &crate::parser::ParsedDoc,
    resource_dir: &Path,
    filtered: &str,
) -> BTreeMap<String, Vec<u8>> {
    let mut resources = BTreeMap::new();
    for asset in &parsed.assets {
        let p = asset.target.split('#').next().unwrap_or("");
        if p.is_empty() || p.contains('/') || p.contains(':') {
            continue;
        }
        if let Ok(bytes) = std::fs::read(resource_dir.join(p)) {
            resources.insert(p.to_string(), bytes);
        }
    }
    // v0.12.0：图题注在 Typst 侧显式发 `image("…")` raw 块（reader 关闭
    // implicit_figures 后 Pandoc 不再自动包 figure），这类图片不再是 Markdown
    // image 节点，产物解析看不到它——按 raw 里的 `image("…")` 补齐进 Typst world。
    let mut rest = filtered;
    while let Some(i) = rest.find("image(\"") {
        rest = &rest[i + "image(\"".len()..];
        let Some(end) = rest.find('"') else { break };
        let name = &rest[..end];
        if !name.is_empty()
            && !name.contains('/')
            && !name.contains(':')
            && !resources.contains_key(name)
            && let Ok(bytes) = std::fs::read(resource_dir.join(name))
        {
            resources.insert(name.to_string(), bytes);
        }
    }
    resources
}

/// `export.pdf`：Typst 源 + 模板 → 进程内编译 PDF（原子写 `dest`）。
#[cfg(feature = "export-pdf")]
pub fn export_pdf_to(
    pandoc: &Path,
    root: &Path,
    doc_path: &str,
    text: &str,
    dest: &Path,
    inputs: ExportInputs<'_>,
) -> Result<(), CoreError> {
    export_pdf(
        ExportJob {
            pandoc,
            root,
            doc_path,
            text,
            dest,
            assets: inputs.assets,
            resource_dir: inputs.resource_dir,
            numbering: inputs.numbering,
            pre: None,
            cancel: None,
        },
        &mut |_, _| {},
    )
}

#[cfg(feature = "export-pdf")]
pub fn export_pdf(job: ExportJob<'_>, progress: Progress<'_>) -> Result<(), CoreError> {
    cancelled(&job)?;
    progress("filter", 20);
    let (source, filtered, filtered_parsed) = typst_source(
        job.pandoc,
        job.root,
        job.doc_path,
        job.text,
        job.assets,
        job.resource_dir,
        job.numbering,
        job.pre,
        job.cancel,
    )?;
    cancelled(&job)?;
    progress("pandoc", 50);
    let resources = collect_resources(&filtered_parsed, job.resource_dir, &filtered);
    progress("typst", 70);
    let bytes = pdf::compile_pdf(&source, &resources, &resolve_font_dirs())
        .map_err(CoreError::ExportFailed)?;
    cancelled(&job)?;
    progress("write", 90);
    commit_export(&job, || atomic_write(job.dest, &bytes))
}

/// 导出临时目录：Drop 时清理（含失败路径），物化资源只落在这里（vault 零写入）。
pub struct ExportTempDir {
    path: PathBuf,
}

impl ExportTempDir {
    pub fn new(tag: &str) -> Result<Self, CoreError> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(CoreError::Io)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ExportTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::{EXPORT_READER, docx_args, typst_args};
    use std::path::Path;

    #[test]
    fn export_reader_is_explicit_and_pinned() {
        // 逐字 pin：reader 方言变更必须同时改 spec §2.8 与本常量（同一次提交）。
        assert_eq!(
            EXPORT_READER,
            "markdown-superscript-subscript-smart-implicit_figures-blank_before_blockquote-blank_before_header-autolink_bare_uris+hard_line_breaks+lists_without_preceding_blankline"
        );
        // 不得开启 Iris 方言不含的扩展。
        for banned in [
            "+superscript",
            "+subscript",
            "+smart",
            "+implicit_figures",
            "+emoji",
            "+autolink_bare_uris",
        ] {
            assert!(
                !EXPORT_READER.contains(banned),
                "reader 开启了禁用扩展：{banned}"
            );
        }
        // 段内单换行保留真实换行（ADR-0066）；裸自动链接统一由过滤器按 IR 窄重写。
        assert!(
            EXPORT_READER.contains("+hard_line_breaks"),
            "reader 必须启用 hard_line_breaks（段内单换行保留真实换行）"
        );
        // 两种目标都必须使用同一显式 reader。
        let dir = Path::new("/tmp");
        assert!(
            typst_args(dir)
                .windows(2)
                .any(|w| w[0] == "-f" && w[1] == EXPORT_READER)
        );
        assert!(
            docx_args(dir, Path::new("/tmp/x.docx"))
                .windows(2)
                .any(|w| w[0] == "-f" && w[1] == EXPORT_READER)
        );
    }

    /// 假 Pandoc：启动即落标记文件，然后睡 30s（`exec` 让 sh 把自己换成 sleep，
    /// 避免孙进程握着管道）。取消时它必须被 kill。
    #[cfg(unix)]
    fn fake_pandoc(dir: &Path, marker: &Path) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join("fake-pandoc");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ntouch \"{}\"\nexec sleep 30\n", marker.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    #[cfg(unix)]
    fn wait_for(path: &Path) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !path.exists() {
            assert!(
                std::time::Instant::now() < deadline,
                "假 Pandoc 未在 20s 内启动"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[cfg(unix)]
    fn temp_siblings(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| n.contains(".iris-tmp-"))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// M6-7B：docx 导出在 Pandoc 阶段被取消——子进程被终止、无产物、无同目录临时文件。
    #[cfg(unix)]
    #[test]
    fn docx_export_cancel_kills_pandoc_and_leaves_no_product() {
        let dir = std::env::temp_dir().join(format!("iris-export-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("started");
        let script = fake_pandoc(&dir, &marker);
        let res_dir = super::ExportTempDir::new("iris-export-cancel").unwrap();
        let dest = dir.join("out.docx");
        let token = crate::run::CancelToken::new();
        let started = std::time::Instant::now();
        let result = std::thread::scope(|scope| {
            let handle = scope.spawn(|| {
                super::export_docx(
                    super::ExportJob {
                        pandoc: &script,
                        root: &dir,
                        doc_path: "a.md",
                        text: "# a\n\n正文。\n",
                        dest: &dest,
                        assets: &[],
                        resource_dir: res_dir.path(),
                        numbering: false,
                        pre: None,
                        cancel: Some(&token),
                    },
                    &mut |_, _| {},
                )
            });
            wait_for(&marker);
            token.cancel();
            handle.join().unwrap()
        });
        assert_eq!(result.unwrap_err().code(), "CANCELLED");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(20),
            "取消必须立刻终止子进程，不能等它跑完"
        );
        assert!(!dest.exists(), "取消不得留下产物");
        assert!(
            temp_siblings(&dir).is_empty(),
            "取消不得留下同目录临时文件：{:?}",
            temp_siblings(&dir)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M6-7B：Typst 源导出同样接取消（`export_typst_source` 的 cancel 透传到 Pandoc）。
    #[cfg(unix)]
    #[test]
    fn typst_export_cancel_kills_pandoc_and_leaves_no_product() {
        let dir = std::env::temp_dir().join(format!("iris-typst-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("started");
        let script = fake_pandoc(&dir, &marker);
        let res_dir = super::ExportTempDir::new("iris-typst-cancel").unwrap();
        let dest = dir.join("out.typ");
        let token = crate::run::CancelToken::new();
        let result = std::thread::scope(|scope| {
            let handle = scope.spawn(|| {
                super::export_typst(
                    super::ExportJob {
                        pandoc: &script,
                        root: &dir,
                        doc_path: "a.md",
                        text: "# a\n\n正文。\n",
                        dest: &dest,
                        assets: &[],
                        resource_dir: res_dir.path(),
                        numbering: false,
                        pre: None,
                        cancel: Some(&token),
                    },
                    &mut |_, _| {},
                )
            });
            wait_for(&marker);
            token.cancel();
            handle.join().unwrap()
        });
        assert_eq!(result.unwrap_err().code(), "CANCELLED");
        assert!(!dest.exists(), "取消不得留下产物");
        assert!(temp_siblings(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// reader 常量 ↔ spec §2.8 逐字对拍：常量漂移而 spec 未同步时必须红。
    #[test]
    fn export_reader_matches_spec_section() {
        let spec = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec.md"),
        )
        .expect("读 docs/spec.md");
        assert!(
            spec.contains(EXPORT_READER),
            "docs/spec.md §2.8 未登记当前 EXPORT_READER 常量（两者必须同一次提交同步）"
        );
    }
}
