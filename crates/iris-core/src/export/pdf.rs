//! Typst 进程内 PDF 编译（M3 S2，ADR-0016 / 铁律 8）。
//!
//! 输入假定为 pandoc 产出的 typst **片段**；本模块负责拼接模板 preamble
//! （`resources/typst-template.typ`）后走 `typst::compile::<PagedDocument>` →
//! `typst_pdf::pdf`。零外部进程；字体 = `typst-assets` 内置 + `font_dirs` 本地文件。
//!
//! 资源表 `resources`：相对路径 → 字节（图片等二进制），`World::file` 按虚拟路径查表；
//! 仅 `main.typ` 作为源文件，其余一律二进制资源。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt};
use typst::{World, WorldExt};
use typst_layout::PagedDocument;

/// 模板 preamble（pandoc typst 片段之前拼接）。
pub const TEMPLATE: &str = include_str!("../../resources/typst-template.typ");

/// 编译 pandoc typst 片段为 PDF 字节。
///
/// - `resources`：相对路径 → 文件字节（图片等），供片段里的 `image(...)` 等引用；
/// - `font_dirs`：额外字体目录，扫描 `.otf`/`.ttf`/`.ttc`（ttc 按 index 逐个尝试）。
///
/// 错误时返回可读诊断字符串（描述 + 位置 + 提示）。
pub fn compile_pdf(
    typst_source: &str,
    resources: &BTreeMap<String, Vec<u8>>,
    font_dirs: &[PathBuf],
) -> Result<Vec<u8>, String> {
    let document_src = format!("{TEMPLATE}\n{typst_source}");
    let world = PdfWorld::new(&document_src, resources, font_dirs);

    let warned = typst::compile::<PagedDocument>(&world);
    let document = match warned.output {
        Ok(doc) => doc,
        Err(diags) => return Err(format_diagnostics(&diags, &world)),
    };
    // typst 告警一律按失败处理（spec §2.8「失败必须显式」）：缺 CJK 字形、未知字体族、
    // 未解析 label 等都会让产物「看起来成功但内容坏了」，必须让导出显式失败而不是
    // 悄悄落一份豆腐块 PDF。
    if !warned.warnings.is_empty() {
        return Err(format!(
            "Typst 编译告警（按失败处理）：\n{}",
            format_diagnostics(&warned.warnings, &world)
        ));
    }

    typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default())
        .map_err(|diags| format_diagnostics(&diags, &world))
}

/// 内存 World：单 main 源 + 资源字节表 + 预载字体。
///
/// `resources` 持引用而非拷贝：`collect_resources` 已经把图片读成自有 `Vec<u8>`，此前
/// `PdfWorld::new` 再 `.clone()` 整个表，等于把全部物化图片字节复制第二份。
struct PdfWorld<'a> {
    main_id: FileId,
    main: Source,
    resources: &'a BTreeMap<String, Vec<u8>>,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

impl<'a> PdfWorld<'a> {
    fn new(src: &str, resources: &'a BTreeMap<String, Vec<u8>>, font_dirs: &[PathBuf]) -> Self {
        let main_id = main_file_id();
        let main = Source::new(main_id, src.to_owned());
        let fonts = load_fonts(font_dirs);
        let book = FontBook::from_fonts(fonts.iter());
        Self {
            main_id,
            main,
            resources,
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
        }
    }
}

impl World for PdfWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main_id
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main_id {
            Ok(self.main.clone())
        } else {
            Err(FileError::NotSource)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main_id {
            return Ok(Bytes::new(self.main.text().to_owned()));
        }
        let key = id.vpath().get_without_slash();
        self.resources
            .get(key)
            .map(|b| Bytes::new(b.clone()))
            .ok_or_else(|| FileError::NotFound(PathBuf::from(key)))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        // 无时区上下文；需要日期的文档应在上游烘焙进片段。
        None
    }
}

/// main 文件 id：项目根下的虚拟 `main.typ`。
fn main_file_id() -> FileId {
    let vpath = VirtualPath::new("main.typ").expect("main.typ is a valid virtual path");
    RootedPath::new(VirtualRoot::Project, vpath).intern()
}

/// 字体装载：`typst-assets` 内置 → `font_dirs` 下 `.otf`/`.ttf`/`.ttc`。
fn load_fonts(font_dirs: &[PathBuf]) -> Vec<Font> {
    let mut fonts = Vec::new();
    for data in typst_assets::fonts() {
        push_font_faces(Bytes::new(data), &mut fonts);
    }
    for dir in font_dirs {
        load_fonts_from_dir(dir, &mut fonts);
    }
    fonts
}

fn load_fonts_from_dir(dir: &Path, fonts: &mut Vec<Font>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "otf" | "ttf" | "ttc") {
            continue;
        }
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        push_font_faces(Bytes::new(data), fonts);
    }
}

/// 按 index 逐面装载（ttc 集合多面；单面字体在 index 1 处停下）。
fn push_font_faces(data: Bytes, out: &mut Vec<Font>) {
    let mut index = 0u32;
    while let Some(font) = Font::new(data.clone(), index) {
        out.push(font);
        index += 1;
    }
}

/// 把 typst 诊断格式化为可读多行字符串（描述 + 位置 + 提示）。
fn format_diagnostics(diags: &[SourceDiagnostic], world: &PdfWorld) -> String {
    diags
        .iter()
        .map(|d| format_diagnostic(d, world))
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_diagnostic(diag: &SourceDiagnostic, world: &PdfWorld) -> String {
    let mut out = match diag.severity {
        Severity::Error => "error: ".to_owned(),
        Severity::Warning => "warning: ".to_owned(),
    };
    out.push_str(&diag.message);
    if let Some(range) = world.range(diag.span)
        && let Some((line, col)) = line_col(world.main.text(), range.start)
    {
        out.push_str(&format!(" (main.typ:{line}:{col})"));
    }
    for hint in &diag.hints {
        out.push_str("\n  hint: ");
        out.push_str(&hint.v);
    }
    out
}

/// 字节偏移 → 1 起始的 (行, 列)。
fn line_col(text: &str, offset: usize) -> Option<(usize, usize)> {
    if offset > text.len() {
        return None;
    }
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in text.char_indices() {
        if i >= offset {
            return Some((line, col));
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    Some((line, col))
}
