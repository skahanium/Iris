//! Markdown → 块树（S3 §4.2）。
//!
//! - frontmatter 自管（spec §2.5 定界）：首行 `---` 到下一个 `---` 或 `...`；
//!   无闭合时整篇按正文处理并报 `frontmatter_error`。
//! - comrak 解析（GFM 扩展）；偏移换算为「含 frontmatter 的原文」字节坐标与 UTF-16 坐标。
//! - 瞬时地址 = `#<heading_index>/¶<ordinal>`：标题序号 1 起（标题前为 0），标题自身
//!   开启新段且 ordinal = 1。

use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, Options};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Heading,
    Paragraph,
    QuoteParagraph,
    ListItem,
    Code,
    Math,
    Table,
    Html,
    Footnote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockIdSpan {
    /// 5 位小写 base36，不含 `^`
    pub id: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
    /// 独立 trailer 行（true）还是文本块行尾 inline ID（false）；不进 JSON 快照。
    #[serde(skip)]
    pub is_trailer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub heading_index: u32,
    pub ordinal: u32,
    pub kind: BlockKind,
    pub level: Option<u8>,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
    pub text: String,
    /// 冻结 ID；不改变 text/区间不变量。无效或重复由索引层降级。
    pub block_id: Option<BlockIdSpan>,
}

/// 块内的一条 Markdown 链接（spec §2.4）。`target` 为磁盘原样目标，
/// 路径解析与 target_doc/target_block 拆分由 resolver 负责。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockLink {
    /// 所属块在 `ParsedDoc.blocks` 中的下标
    pub block_index: usize,
    /// 链接目标原样（不含外层 `<>`）
    pub target: String,
    /// 链接显示文本（纯文本，不含 Markdown 标记）
    pub text: String,
    /// 源文件中的原始切片 `[text](target)`
    pub raw: String,
    /// `raw` 的绝对字节区间（导出过滤器改写用）
    pub start_byte: usize,
    pub end_byte: usize,
    /// destination 中 path 段的绝对字节区间（不含 fragment；同文档 `#^id` 为空区间）。
    /// 引用式链接/自动链接无此信息，为 None。
    pub path_start_byte: Option<usize>,
    pub path_end_byte: Option<usize>,
    /// 独占段落的单一链接
    pub embed: bool,
}

/// 图片/附件目标（S4 §4.4 + S5 move rebase）：保留 raw、目标与 path span。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetLink {
    pub raw: String,
    pub target: String,
    pub path_start_byte: Option<usize>,
    pub path_end_byte: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RawLink {
    target: String,
    text: String,
    raw: String,
    start_byte: usize,
    path_start_byte: Option<usize>,
    path_end_byte: Option<usize>,
    /// 图片节点（`![alt](x.png)`）：不进 links 表，供附件缺失判定（S5 rebase）。
    is_image: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedDoc {
    /// frontmatter 之后的字节偏移（无 frontmatter 时为 0）
    pub body_offset: usize,
    /// frontmatter 未闭合等标错（spec §2.5：整篇按正文处理并在索引标错）
    pub frontmatter_error: Option<String>,
    pub blocks: Vec<Block>,
    pub links: Vec<BlockLink>,
    /// 图片/附件目标（Image 节点与非 `.md` 链接）：URL 与存在性由调用方裁决。
    pub assets: Vec<AssetLink>,
    /// M3 S1 方言识别与计数（spec §2.7 / v0.33）
    pub dialect: DialectDoc,
    /// 语法模型（spec §2.7.2，v0.12.0）：构造 span + 掩码 + 诊断。
    /// 只有需要 IR 的路径（渲染、导出）才构建；`parse_doc` 返回 `None`。
    pub syntax: Option<crate::syntax::SyntaxModel>,
}

/// 解析整篇文档（source 为磁盘文本，含 frontmatter；**调用方必须已去 BOM、归一行为 LF**）。
///
/// 坐标永远是**原文**字节坐标：`tests/corpus/crlf.expected.json` 直接用原始 CRLF 文本
/// 对拍偏移，因此这里既不做 CRLF→LF 归一（会改坐标），也不加断言（会拦下该语料）；
/// 依赖 LF 的只有行扫推进偏移一处，已按 `split_inclusive` 逐字节推进，CRLF 下同样精确。
/// BOM 同理：这里**不剥**（剥掉会平移全部坐标），`vault::read_doc` 与 `index` 的读盘
/// 路径已各自剥 BOM / 归一 CRLF（见 `vault.rs::read_doc`、`index.rs` 的 normalized）；
/// 语料也不锁 BOM——那会与原文坐标契约冲突。契约由下方单测固定。
/// 解析统计（spec §2.8「单一解析」与 ADR-0043 性能触发线的机械断言；诊断与测试用）。
///
/// **按线程计数**：测试并行时全局计数会被其它用例污染，线程局部计数才能让
/// 「这一条路径解析了几次 / IR 构建花了多久」的断言稳定。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseStats {
    /// 进入解析骨架的次数（`parse_doc` 与带语法模型的 `parse_document` 各计 1）。
    pub parse_doc_calls: u64,
    /// `syntax::build::build` 累计耗时（纳秒）。
    pub syntax_build_nanos: u64,
}

pub fn parse_stats() -> ParseStats {
    PARSE_STATS.with(|s| s.get())
}

thread_local! {
    static PARSE_STATS: std::cell::Cell<ParseStats> = const {
        std::cell::Cell::new(ParseStats {
            parse_doc_calls: 0,
            syntax_build_nanos: 0,
        })
    };
}

/// 语法模型构建的输入：借用 parser 的中间结果（含 comrak AST 与 frontmatter）。
///
/// 定义在 parser，`syntax::build::build` 消费它——依赖方向单向
/// `parser → properties → syntax::build`，parser 不调用 syntax::build。
pub struct SyntaxCtx<'a, 'n> {
    pub source: &'a str,
    pub body: &'a str,
    pub body_offset: usize,
    pub line_starts: &'a [usize],
    pub root: &'n AstNode<'n>,
    pub blocks: &'a [Block],
    pub links: &'a [BlockLink],
    pub dialect: &'a DialectDoc,
    pub frontmatter_error: Option<&'a str>,
    pub frontmatter: &'a crate::properties::Frontmatter,
}

/// 语法模型构建函数指针：由 `syntax::build::build` 提供。
pub type SyntaxBuilder = for<'a, 'n> fn(&SyntaxCtx<'a, 'n>) -> crate::syntax::SyntaxModel;

/// 解析整篇文档，不构建语法模型（索引、rename、session 等不消费 IR 的路径）。
pub fn parse_doc(source: &str) -> ParsedDoc {
    parse_inner(source, None)
}

/// 带语法模型的解析：唯一调用方是 `syntax::build::parse_document`。
/// builder 由 build 模块传入（parser 不依赖 syntax::build）。
pub fn parse_with_syntax(source: &str, builder: SyntaxBuilder) -> ParsedDoc {
    parse_inner(source, Some(builder))
}

/// 解析骨架：`builder` 为 `Some` 时，在 comrak AST 仍存活期调用它构建语法模型，
/// 结果放 `ParsedDoc.syntax`；为 `None` 时只产出块 / 链接 / 资产 / 方言。
pub(crate) fn parse_inner(source: &str, builder: Option<SyntaxBuilder>) -> ParsedDoc {
    PARSE_STATS.with(|s| {
        let mut v = s.get();
        v.parse_doc_calls += 1;
        s.set(v);
    });
    let (body_offset, frontmatter_error) = split_frontmatter(source);
    let body = &source[body_offset.min(source.len())..];
    // sourcepos 相对正文切片；行首表按切片构建，偏移统一 + body_offset 得原文坐标
    let line_starts = line_start_table(body);

    let mut blocks = Vec::new();
    let mut ctx = Ctx {
        source,
        line_starts: &line_starts,
        body_offset,
        heading_index: 0,
        ordinal: 0,
        in_quote: 0,
        utf16_cursor_byte: 0,
        utf16_cursor_count: 0,
        blocks: &mut blocks,
    };

    let arena = Arena::new();
    let options = comrak_options();
    let root = comrak::parse_document(&arena, body, &options);
    ctx.walk_children(root);
    attach_block_ids(source, &mut blocks);
    let raw_links = collect_links(root, source, &line_starts, body_offset);
    let mut doc_links = Vec::new();
    let mut assets = Vec::new();
    for raw in raw_links {
        let path = raw.target.split('#').next().unwrap_or("").to_string();
        if raw.is_image || !crate::path::is_md(&path) {
            assets.push(AssetLink {
                raw: raw.raw.clone(),
                target: raw.target.clone(),
                path_start_byte: raw.path_start_byte,
                path_end_byte: raw.path_end_byte,
            });
        }
        if !raw.is_image {
            doc_links.push(raw);
        }
    }
    let links = attach_links(&blocks, doc_links);
    let dialect = collect_dialect(source, body_offset, &line_starts, root, &blocks);
    let syntax = builder.map(|build| {
        let frontmatter = crate::properties::parse(source, body_offset);
        let ctx = SyntaxCtx {
            source,
            body,
            body_offset,
            line_starts: &line_starts,
            root,
            blocks: &blocks,
            links: &links,
            dialect: &dialect,
            frontmatter_error: frontmatter_error.as_deref(),
            frontmatter: &frontmatter,
        };
        let ir_started = std::time::Instant::now();
        let syntax = build(&ctx);
        let ir_elapsed = ir_started.elapsed().as_nanos() as u64;
        PARSE_STATS.with(|s| {
            let mut v = s.get();
            v.syntax_build_nanos += ir_elapsed;
            s.set(v);
        });
        syntax
    });

    ParsedDoc {
        body_offset,
        frontmatter_error,
        blocks,
        links,
        assets,
        dialect,
        syntax,
    }
}

/// 独立遍历 AST 收集 Link 节点：块遍历只下钻块级节点，链接在段落/标题等
/// inline 内容里，必须单独扫一遍。
fn collect_links<'n>(
    node: &'n AstNode<'n>,
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
) -> Vec<RawLink> {
    let mut out = Vec::new();
    collect_links_into(node, source, line_starts, body_offset, &mut out);
    out
}

/// 裸自动链接是否为可修剪的 URL 形态（`http://` / `https://` / `www.`）。
pub(crate) fn is_bare_url_form(raw: &str) -> bool {
    raw.starts_with("http://") || raw.starts_with("https://") || raw.starts_with("www.")
}

/// 该源切片是否是自动链接（`<url>` / 裸 URL / `www.` / 邮箱），而不是 `[t](u)` 形式的链接。
fn is_autolink_raw(raw: &str) -> bool {
    raw.starts_with('<') || (!raw.starts_with('[') && !raw.starts_with("!["))
}

fn char_count(s: &str, needle: char) -> usize {
    s.chars().filter(|c| *c == needle).count()
}

/// 裸自动链接是否被 Lezer / GFM 口径拒绝：源切片形似 `http(s)://` / `www.`（含大小写变体），
/// 但前缀不是精确小写，或域名不合法（非 ASCII / 少于两段 / 末两段含 `_` 等）。
/// 用于排除 comrak 会识别、而 Lezer 不认识的自动链接，保持双侧 IR 同形。
pub(crate) fn is_invalid_bare_autolink(raw: &str) -> bool {
    let scheme_like = raw
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
        || raw
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("http://"));
    let www_like = raw.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("www."));
    if !scheme_like && !www_like {
        return false;
    }
    let lower_prefix =
        raw.starts_with("www.") || raw.starts_with("https://") || raw.starts_with("http://");
    !lower_prefix || bare_autolink_end(raw).is_none()
}

/// 把 GFM 裸自动链接（`http(s)://` / `www.`）的源切片裁剪到有效结束位置（字节）。
///
/// 口径对齐 `@lezer/markdown` 的 `autolinkURLEnd`（v1.8.1）：
/// - 前缀只认小写 `www.` / `http://` / `https://`；
/// - 域名段只吃 ASCII `[A-Za-z0-9_-]`，至少两段，末两段不得含 `_`；
/// - 可带 `:端口`；有 `/` 路径时路径内允许 CJK 字符与全角标点，直到空白或 `<`；
/// - 末尾的 `?!.,:*_~`、未配对的 `)` 与完整 HTML 实体按 GFM 规则回退。
///
/// 修复 comrak 把 `见 https://example.com，后面` 的 `，后面` 吃进 URL 的边界差异；
/// 不符合裸 URL 形态（`<…>` 自动链接、邮箱、非法域名、大写协议）返回 `None`。
pub(crate) fn bare_autolink_end(raw: &str) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = if raw.starts_with("www.") {
        4
    } else if raw.starts_with("https://") {
        8
    } else if raw.starts_with("http://") {
        7
    } else {
        return None;
    };
    let first = i;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-')
    {
        i += 1;
    }
    if i == first || i >= bytes.len() || bytes[i] != b'.' {
        return None;
    }
    let mut labels: Vec<&str> = vec![&raw[first..i]];
    while i < bytes.len() && bytes[i] == b'.' {
        let after_dot = i + 1;
        let mut j = after_dot;
        while j < bytes.len()
            && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'-')
        {
            j += 1;
        }
        if j == after_dot {
            break;
        }
        labels.push(&raw[after_dot..j]);
        i = j;
    }
    if labels.len() < 2 {
        return None;
    }
    if labels[labels.len() - 2..].iter().any(|l| l.contains('_')) {
        return None;
    }
    if i < bytes.len() && bytes[i] == b':' {
        let save = i;
        i += 1;
        let digits = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits {
            i = save;
        }
    }
    if i < bytes.len() && bytes[i] == b'/' {
        i += 1;
        while i < bytes.len() {
            let Some(ch) = raw[i..].chars().next() else {
                break;
            };
            if ch.is_whitespace() || ch == '<' {
                break;
            }
            i += ch.len_utf8();
        }
    }
    loop {
        let Some(last) = raw[..i].chars().next_back() else {
            break;
        };
        if matches!(last, '?' | '!' | '.' | ',' | ':' | '*' | '_' | '~') {
            i -= last.len_utf8();
        } else if last == ')' && char_count(&raw[..i], ')') > char_count(&raw[..i], '(') {
            i -= 1;
        } else if last == ';' {
            let Some(amp) = raw[..i].rfind('&') else {
                break;
            };
            let entity = &raw[amp + 1..i - 1];
            let valid = if let Some(hex) = entity.strip_prefix("#x") {
                !hex.is_empty()
                    && hex
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            } else if let Some(dec) = entity.strip_prefix('#') {
                !dec.is_empty() && dec.bytes().all(|b| b.is_ascii_digit())
            } else {
                !entity.is_empty()
                    && entity
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
            };
            if valid {
                i = amp;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    Some(i)
}

fn collect_links_into<'n>(
    node: &'n AstNode<'n>,
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
    out: &mut Vec<RawLink>,
) {
    for child in node.children() {
        // 只在是链接节点时取 URL：**不**对每个节点深拷贝整个 `NodeValue`
        // （`Text` / `CodeBlock` 等变体带 String，逐节点克隆等于把整棵树复制一遍）。
        let link = {
            let data = child.data.borrow();
            match &data.value {
                NodeValue::Link(l) => Some((l.url.clone(), false)),
                NodeValue::Image(l) => Some((l.url.clone(), true)),
                _ => None,
            }
        };
        if let Some((url, is_image)) = link {
            let pos = child.data.borrow().sourcepos;
            let start = to_byte_at(
                source,
                line_starts,
                body_offset,
                pos.start.line,
                pos.start.column,
            );
            let end = (to_byte_at(
                source,
                line_starts,
                body_offset,
                pos.end.line,
                pos.end.column,
            ) + 1)
                .min(source.len());
            let full_raw = &source[start..end];
            let mut raw = full_raw;
            let mut target = url;
            let mut text = child.collect_text().trim().to_string();
            let mut skip = false;
            // comrak 的裸自动链接会把中文标点 / 后续中文吃进 URL，也可能认 Lezer 不认的
            // 形态（大写协议 / 非法域名 / 末两段含 `_`）。按 GFM / Lezer 口径重算：
            // 合法时从原文起点重扫（可补齐 comrak 少吃的尾部），非法时整条丢弃。
            if is_autolink_raw(full_raw)
                && (is_bare_url_form(full_raw) || is_invalid_bare_autolink(full_raw))
            {
                let rest = &source[start..];
                match bare_autolink_end(rest) {
                    Some(cut) if is_bare_url_form(rest) => {
                        raw = &rest[..cut];
                        target = if raw.starts_with("www.") {
                            format!("http://{raw}")
                        } else {
                            raw.to_string()
                        };
                        text = raw.to_string();
                    }
                    _ => skip = true,
                }
            }
            if !skip {
                let path_span = inline_path_span(raw, start);
                out.push(RawLink {
                    target,
                    text,
                    raw: raw.to_string(),
                    start_byte: start,
                    path_start_byte: path_span.map(|s| s.0),
                    path_end_byte: path_span.map(|s| s.1),
                    is_image,
                });
            }
        }
        collect_links_into(child, source, line_starts, body_offset, out);
    }
}

pub(crate) fn to_byte_at(
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
    line: usize,
    column: usize,
) -> usize {
    if line == 0 {
        return body_offset;
    }
    let start = line_starts.get(line - 1).copied().unwrap_or(source.len());
    (start + column.saturating_sub(1) + body_offset).min(source.len())
}

/// 从 `start` 处的反引号串开始，跳过整个行内代码段（CommonMark code span）。
///
/// - 命中等长闭合反引号串时返回闭合串之后的位置；
/// - 找不到闭合串时，开头的反引号串按字面量处理，返回该串之后的位置。
///
/// 字节扫描只比较 ASCII 反引号，UTF-8 续字节不会误命中。
pub(crate) fn skip_backtick_run(raw: &str, start: usize) -> usize {
    let bytes = raw.as_bytes();
    let mut open_end = start;
    while open_end < bytes.len() && bytes[open_end] == b'`' {
        open_end += 1;
    }
    let run = open_end - start;
    let mut i = open_end;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let run_start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            if i - run_start == run {
                return i;
            }
        } else {
            i += 1;
        }
    }
    open_end
}

/// 定位行内链接 destination 的 path 段（不含 fragment），返回绝对字节区间。
///
/// 只处理 `[text](dest)` / `![alt](dest)`（含 `<...>` 与平衡括号）；
/// 引用式/自动链接返回 None。字节扫描只找 ASCII 分隔符，UTF-8 续字节不会误命中。
fn inline_path_span(raw: &str, abs_start: usize) -> Option<(usize, usize)> {
    let b = raw.as_bytes();
    let mut i = 0usize;
    if b.first() == Some(&b'!') {
        i = 1;
    }
    if b.get(i) != Some(&b'[') {
        return None;
    }
    i += 1;
    let mut depth = 1i32;
    while i < b.len() {
        match b[i] {
            b'\\' => i = (i + 2).min(b.len()),
            // ```代码]段``` 里的方括号是字面量，不参与链接标签配对。
            b'`' => i = skip_backtick_run(raw, i),
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    break;
                }
            }
            _ => i += 1,
        }
    }
    if depth != 0 || b.get(i) != Some(&b'(') {
        return None;
    }
    i += 1;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let (dest_start, dest_end) = if b.get(i) == Some(&b'<') {
        i += 1;
        let start = i;
        while i < b.len() && b[i] != b'>' {
            i = if b[i] == b'\\' {
                (i + 2).min(b.len())
            } else {
                i + 1
            };
        }
        if i >= b.len() {
            return None;
        }
        (start, i)
    } else {
        let start = i;
        let mut parens = 0i32;
        while i < b.len() {
            match b[i] {
                b'\\' => i = (i + 2).min(b.len()),
                b'(' => {
                    parens += 1;
                    i += 1;
                }
                b')' => {
                    if parens == 0 {
                        break;
                    }
                    parens -= 1;
                    i += 1;
                }
                c if c.is_ascii_whitespace() && parens == 0 => break,
                _ => i += 1,
            }
        }
        (start, i)
    };
    if dest_end < dest_start {
        return None;
    }
    let mut path_end = dest_end;
    let mut j = dest_start;
    while j < dest_end {
        match b[j] {
            b'\\' => j = (j + 2).min(b.len()),
            b'#' => {
                path_end = j;
                break;
            }
            _ => j += 1,
        }
    }
    Some((abs_start + dest_start, abs_start + path_end))
}

/// 把链接节点归到块，并识别“独占段落的单一链接”为嵌入（spec §2.4）。
///
/// **`blocks` 不保证按 `start_byte` 有序**：comrak 开启脚注扩展后把脚注定义追加到文档根
/// 末尾（`root.extend(footnote_defs)`），所以脚注块的源坐标可以小于它前面的块——实测
/// `引用它[^a]。/ [^a]: 脚注内容。/ 后面的正文段落。` 得到 `[0, 41, 18]`。块**互不重叠**，
/// 所以这里的线性 `position` 仍然正确；但**不能**换成 `partition_point` 二分，除非先建
/// 一份按 `start_byte` 排序的索引。`tests/corpus/` 的 13 个 `.md` 语料脚注定义全在文末，
/// 照不到这个形状。
fn attach_links(blocks: &[Block], raw_links: Vec<RawLink>) -> Vec<BlockLink> {
    let mut by_block: Vec<Vec<RawLink>> = (0..blocks.len()).map(|_| Vec::new()).collect();
    for raw in raw_links {
        let Some(index) = blocks
            .iter()
            .position(|b| raw.start_byte >= b.start_byte && raw.start_byte < b.end_byte)
        else {
            continue;
        };
        by_block[index].push(raw);
    }

    let mut links = Vec::new();
    for (index, mut block_links) in by_block.into_iter().enumerate() {
        let block = &blocks[index];
        block_links.sort_by_key(|l| l.start_byte);
        let standalone = block.kind == BlockKind::Paragraph && block_links.len() == 1;
        // 自动链接（裸 URL / 邮箱 / `<url>` / `www.`）永远不是嵌入（spec §2.4）。
        let is_autolink = block_links.len() == 1 && is_autolink_raw(&block_links[0].raw);
        let embed = standalone && !is_autolink && {
            let raw = &block_links[0].raw;
            // ID 是徽记，不参与“独占段落链接”判断；否则显式/隐式嵌入
            // 只要带冻结 ID 就会退化成普通链接。
            let trimmed = match &block.block_id {
                Some(span) if span.start_byte >= block.start_byte => {
                    let rel = span.start_byte - block.start_byte;
                    block.text[..rel].trim()
                }
                _ => block.text.trim(),
            };
            let embed_suffix = |rest: &str| {
                let rest = rest.trim();
                rest == "{.embed}"
                    || (rest.starts_with('{')
                        && rest.ends_with('}')
                        && rest[1..rest.len() - 1].trim() == ".embed")
            };
            trimmed == raw || trimmed.strip_prefix(raw).is_some_and(embed_suffix)
        };
        for raw in block_links {
            links.push(BlockLink {
                block_index: index,
                target: raw.target,
                text: raw.text,
                raw: raw.raw.clone(),
                start_byte: raw.start_byte,
                end_byte: raw.start_byte + raw.raw.len(),
                path_start_byte: raw.path_start_byte,
                path_end_byte: raw.path_end_byte,
                embed,
            });
        }
    }
    links
}

fn is_text_block(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Heading | BlockKind::Paragraph | BlockKind::QuoteParagraph | BlockKind::ListItem
    )
}

/// 非文本块尾部独立一行 `^id`：从块源切片中剥离，挂到前一块。
/// 只接受行首无缩进的 canonical trailer，避免把代码/脚注内容误当 trailer。
struct TrailerLine {
    content_len: usize,
    id_start: usize,
    id_end: usize,
    id: String,
}

fn split_trailer_line(text: &str) -> Option<TrailerLine> {
    let end = text.trim_end_matches(['\n', '\r']).len();
    let line_start = text[..end].rfind('\n').map(|i| i + 1)?;
    let line = &text[line_start..end];
    if line.starts_with([' ', '\t']) || !line.starts_with('^') {
        return None;
    }
    let token = line.trim_end_matches([' ', '\t']);
    let id = valid_id_token(token)?.to_string();
    let content = text[..line_start].trim_end_matches(['\n', '\r', ' ', '\t']);
    if content.trim().is_empty() {
        return None;
    }
    Some(TrailerLine {
        content_len: content.len(),
        id_start: line_start,
        id_end: line_start + token.len(),
        id,
    })
}

fn is_trailer_block(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Code
            | BlockKind::Math
            | BlockKind::Table
            | BlockKind::Html
            | BlockKind::Footnote
    )
}

/// 冻结 ID 的唯一合法形态：5 位小写 base36，不含 `^`（spec §2.3）。
pub fn is_valid_block_id(id: &str) -> bool {
    id.len() == 5
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn valid_id_token(token: &str) -> Option<&str> {
    let rest = token.strip_prefix('^')?;
    if rest.len() != 5
        || !rest
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return None;
    }
    Some(rest)
}

/// 行尾 ID：必须是最后 token，且 token 前有 ASCII 空格或制表符；不改变 text。
///
/// 与编辑器 `blockIds.ts` 的 `ID_RE` 同语义（AGENTS 规则 6）：换行等其它
/// Unicode 空白不算分隔符，否则 Rust 会接受 `foo\n^abc12` 而编辑器不会。
fn find_inline_id(text: &str) -> Option<(String, usize, usize)> {
    let end = text.trim_end_matches([' ', '\t', '\r', '\n']).len();
    if end == 0 {
        return None;
    }
    let token_start = text[..end].rfind([' ', '\t']).map(|i| i + 1)?;
    let line_start = text[..token_start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    if text[line_start..token_start].trim().is_empty() {
        // `  ^id` 这种独立 ID 行不是文本块的行尾 ID；留给 trailer 规则判定。
        return None;
    }
    let token = &text[token_start..end];
    let id = valid_id_token(token)?;
    // token 前必须有空格/制表符（rfind 已保证）；token 本身必须在末尾。
    Some((id.to_string(), token_start, end))
}

/// 单调 UTF-16 游标（v0.11.11）。
///
/// `attach_block_ids` 给每个带 ID 的块算 2 个 UTF-16 偏移；此前每次都做一次
/// `source[..byte].encode_utf16().count()` 全前缀扫描，整体 O(带 ID 块数 × 文档长度)。
/// 块按文档顺序产出时游标只需增量累计，整体降到 O(文档长度)。
///
/// 口径与 `Ctx::utf16_at` 一致：游标回退（列表分段 / comrak 把脚注定义挪到文档末尾
/// 造成的乱序）时直接重算，保证结果与逐次全前缀扫描逐字节相同。
struct Utf16Cursor<'a> {
    source: &'a str,
    byte: usize,
    count: usize,
}

impl<'a> Utf16Cursor<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            byte: 0,
            count: 0,
        }
    }

    fn at(&mut self, byte: usize) -> usize {
        let byte = byte.min(self.source.len());
        if byte >= self.byte {
            self.count += self.source[self.byte..byte].encode_utf16().count();
            self.byte = byte;
            self.count
        } else {
            self.source[..byte].encode_utf16().count()
        }
    }
}

/// Setext 标题的内容区末端（标题行/多行标题的最后一行，不含下划线行）。
/// 返回相对 `text` 的字节长度；非 setext 标题返回 None。
///
/// 引用块内的 Setext 标题块文本形如 `标题\n> ===`（下划线行带 `>` 前缀），这里识别不了，
/// `heading_plain_text` 会把 `> ===` 留在文本里。方言语义不受影响：引用块内的标题已被
/// `collect_nested_headings` 排除在 `dialect.headings` 之外（语料
/// `quote-setext-not-in-headings` 两侧对拍锁定）。注意 `export/filter.rs` 按
/// `BlockKind::Heading` 找章节标题时会走到这类文本，输出仅是章节名带 `> ===` 的显示
/// 瑕疵，不改语义；不为此改行为。
pub(crate) fn setext_content_end(text: &str) -> Option<usize> {
    let last_newline = text.rfind('\n')?;
    let underline = text[last_newline + 1..].trim();
    if underline.is_empty() || !underline.chars().all(|c| c == '=' || c == '-') {
        return None;
    }
    let content = text[..last_newline].trim_end_matches([' ', '\t']);
    if content.trim().is_empty() {
        return None;
    }
    Some(content.len())
}

fn attach_block_ids(source: &str, blocks: &mut Vec<Block>) {
    let mut utf16 = Utf16Cursor::new(source);
    // 1) 文本块的行尾 ID。Setext 标题的 ID 在内容末行（下划线之前）。
    // 行尾属性块对 ID 判定透明（`标题 {#sec:id} ^id` / `标题 ^id {#sec:id}`
    // 双向容忍，spec v0.33；与编辑器 `blockIds.ts::findTerminalId` 同语义）。
    for b in blocks.iter_mut() {
        if !is_text_block(b.kind) {
            continue;
        }
        let id_target = if b.kind == BlockKind::Heading {
            setext_content_end(&b.text).map_or(b.text.as_str(), |end| &b.text[..end])
        } else {
            &b.text
        };
        let id_target = split_trailing_attrs(id_target).0;
        if let Some((id, local_start, local_end)) = find_inline_id(id_target) {
            let start = b.start_byte + local_start;
            let end = b.start_byte + local_end;
            b.block_id = Some(BlockIdSpan {
                id,
                start_byte: start,
                end_byte: end,
                start_utf16: utf16.at(start),
                end_utf16: utf16.at(end),
                is_trailer: false,
            });
        }
    }

    // 2) 围栏代码/公式/表格/HTML/脚注：块后单独一行的 ID 作为 trailer，
    // 该行不是正文块，移除后重排 ordinal。允许与块之间隔空行：
    // 公式与 HTML 块会吞掉紧邻的下一行，freeze 写入的 canonical 形态是
    // `块\n\n^id\n`，因此这里必须跨空白匹配。
    //
    // 按源坐标找 trailer 而不是按 AST 顺序：comrak 会把脚注定义挪到文档末尾，
    // 脚注 trailer 段落在 AST 中先于脚注出现。
    let mut remove = vec![false; blocks.len()];
    // 每个候选块的行首偏移只算一次：内层循环此前对每个 (trailer 块, 候选段落) 组合
    // 重算一次 `source[..].rfind('\n')`，整体 O(trailer 块数 × 候选数 × 前缀长度)。
    let line_start_of_block: Vec<usize> = blocks
        .iter()
        .map(|b| {
            source[..b.start_byte.min(source.len())]
                .rfind('\n')
                .map(|i| i + 1)
                .unwrap_or(0)
        })
        .collect();
    for i in 0..blocks.len() {
        if !is_trailer_block(blocks[i].kind) || blocks[i].block_id.is_some() {
            continue;
        }
        let mut best: Option<(usize, usize)> = None; // (paragraph index, start_byte)
        for (j, candidate) in blocks.iter().enumerate() {
            if candidate.kind != BlockKind::Paragraph || candidate.start_byte < blocks[i].end_byte {
                continue;
            }
            if candidate.start_byte != line_start_of_block[j] {
                continue; // trailer 必须从行首开始，不接受缩进
            }
            let between = &source
                [blocks[i].end_byte.min(source.len())..candidate.start_byte.min(source.len())];
            if !between.chars().all(char::is_whitespace) {
                continue;
            }
            if !candidate.text.starts_with('^') || valid_id_token(candidate.text.trim()).is_none() {
                continue;
            }
            if best.is_none_or(|(_, start)| candidate.start_byte < start) {
                best = Some((j, candidate.start_byte));
            }
        }
        let Some((j, _)) = best else {
            continue;
        };
        let next = &blocks[j];
        let Some(id) = valid_id_token(next.text.trim()) else {
            continue;
        };
        let Some(local_start) = next.text.find('^') else {
            continue;
        };
        let start = next.start_byte + local_start;
        let end = start + 1 + id.len();
        blocks[i].block_id = Some(BlockIdSpan {
            id: id.to_string(),
            start_byte: start,
            end_byte: end,
            start_utf16: utf16.at(start),
            end_utf16: utf16.at(end),
            is_trailer: true,
        });
        remove[j] = true;
    }
    if remove.iter().any(|x| *x) {
        let mut idx = 0;
        blocks.retain(|_| {
            let keep = !remove[idx];
            idx += 1;
            keep
        });
        renumber_ordinals(blocks);
    }
}

fn renumber_ordinals(blocks: &mut [Block]) {
    let mut heading = u32::MAX;
    let mut ordinal = 0u32;
    for b in blocks.iter_mut() {
        if b.kind == BlockKind::Heading {
            heading = b.heading_index;
            ordinal = 1;
            b.ordinal = 1;
            continue;
        }
        if b.heading_index != heading {
            heading = b.heading_index;
            ordinal = 0;
        }
        ordinal += 1;
        b.ordinal = ordinal;
    }
}

fn comrak_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    // spec §2.7.1（v0.44）：Iris 方言不含上标 / 下标 / emoji 短码——编辑器侧用
    // CommonMark + GFM（src/editor/markdownParser.ts），内核必须同口径，否则同一
    // 文档两侧节点不同（铁律 6）。此前开启 superscript 是无契约的既成事实。
    options.extension.superscript = false;
    options.extension.footnotes = true;
    // v0.11.22（P7）：comrak 原生块级公式。`math_dollars_block` 要求同时开
    // `math_dollars`；单独成行的 `$$` 起止、块内允许空行与 Markdown 构造，
    // 正好替代原先只认“单段落首尾 $$”的 is_math_block。
    options.extension.math_dollars = true;
    options.extension.math_dollars_block = true;
    options.render.sourcepos = true;
    // v0.12.0 S3：为语法模型提供转义 span。只增加 `NodeValue::Escaped` 包装节点，
    // 不改变块文本 / 链接目标 / 任何既有输出（由全量语料与既有测试锁定）。
    options.parse.escaped_char_spans = true;
    options
}

/// spec §2.5：首行必须是 `---`，到下一个 `---` 或 `...` 结束。
fn split_frontmatter(source: &str) -> (usize, Option<String>) {
    let mut lines = source.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return (0, None);
    };
    if first.trim_end() != "---" {
        return (0, None);
    }
    let mut offset = first.len();
    for line in lines {
        let trimmed = line.trim_end();
        if trimmed == "---" || trimmed == "..." {
            return (offset + line.len(), None);
        }
        offset += line.len();
    }
    // 无闭合：整篇按正文处理并标错
    (0, Some("frontmatter 未闭合（缺结束定界符）".to_string()))
}

fn line_start_table(source: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (i, b) in source.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

struct Ctx<'a> {
    source: &'a str,
    line_starts: &'a [usize],
    body_offset: usize,
    heading_index: u32,
    ordinal: u32,
    in_quote: u32,
    utf16_cursor_byte: usize,
    utf16_cursor_count: usize,
    blocks: &'a mut Vec<Block>,
}

impl<'a> Ctx<'a> {
    fn to_byte(&self, line: usize, column: usize) -> usize {
        // comrak sourcepos 为 1 基行/列（列按字节）；正文坐标 + body_offset = 原文坐标
        to_byte_at(
            self.source,
            self.line_starts,
            self.body_offset,
            line,
            column,
        )
    }

    /// 块按文档顺序产出，用单调 cursor 累计 UTF-16 码元，整体 O(n)。
    fn utf16_at(&mut self, byte: usize) -> usize {
        let byte = byte.min(self.source.len());
        if byte >= self.utf16_cursor_byte {
            self.utf16_cursor_count += self.source[self.utf16_cursor_byte..byte]
                .encode_utf16()
                .count();
            self.utf16_cursor_byte = byte;
            self.utf16_cursor_count
        } else {
            // 列表分段/异常顺序时回退到直接计算，保证正确性。
            self.source[..byte].encode_utf16().count()
        }
    }

    fn push(&mut self, kind: BlockKind, level: Option<u8>, start: usize, end: usize) {
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        let start_utf16 = self.utf16_at(start);
        let end_utf16 = start_utf16 + self.source[start..end].encode_utf16().count();
        self.ordinal += 1;
        self.blocks.push(Block {
            heading_index: self.heading_index,
            ordinal: self.ordinal,
            kind,
            level,
            start_byte: start,
            end_byte: end,
            start_utf16,
            end_utf16,
            text: self.source[start..end].to_string(),
            block_id: None,
        });
    }

    /// 非文本块尾部独立 `^id` 直接挂在块上，并从块 text/end 中移除。
    fn push_non_text(&mut self, kind: BlockKind, start: usize, end: usize) {
        let text = &self.source[start..end];
        if let Some(trailer) = split_trailer_line(text) {
            let content_end = start + trailer.content_len;
            self.push(kind, None, start, content_end);
            let index = self.blocks.len() - 1;
            let id_start = start + trailer.id_start;
            let id_end = start + trailer.id_end;
            let start_utf16 = self.utf16_at(id_start);
            let end_utf16 = self.utf16_at(id_end);
            self.blocks[index].block_id = Some(BlockIdSpan {
                id: trailer.id,
                start_byte: id_start,
                end_byte: id_end,
                start_utf16,
                end_utf16,
                is_trailer: true,
            });
            return;
        }
        self.push(kind, None, start, end);
    }

    fn push_paragraph(&mut self, start: usize, end: usize) {
        let text = &self.source[start..end];
        let trailer = split_trailer_line(text);
        if let Some(trailer) = &trailer
            && is_math_block(&text[..trailer.content_len])
        {
            let content_end = start + trailer.content_len;
            self.push(BlockKind::Math, None, start, content_end);
            let index = self.blocks.len() - 1;
            let id_start = start + trailer.id_start;
            let id_end = start + trailer.id_end;
            let start_utf16 = self.utf16_at(id_start);
            let end_utf16 = self.utf16_at(id_end);
            self.blocks[index].block_id = Some(BlockIdSpan {
                id: trailer.id.clone(),
                start_byte: id_start,
                end_byte: id_end,
                start_utf16,
                end_utf16,
                is_trailer: true,
            });
            return;
        }
        let kind = if is_math_block(text) {
            BlockKind::Math
        } else if self.in_quote > 0 {
            BlockKind::QuoteParagraph
        } else {
            BlockKind::Paragraph
        };
        self.push(kind, None, start, end);
    }

    fn push_heading(&mut self, level: u8, start: usize, end: usize) {
        self.heading_index += 1;
        self.ordinal = 1;
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        let start_utf16 = self.utf16_at(start);
        let end_utf16 = start_utf16 + self.source[start..end].encode_utf16().count();
        self.blocks.push(Block {
            heading_index: self.heading_index,
            ordinal: 1,
            kind: BlockKind::Heading,
            level: Some(level),
            start_byte: start,
            end_byte: end,
            start_utf16,
            end_utf16,
            text: self.source[start..end].to_string(),
            block_id: None,
        });
    }

    fn walk_children<'n>(&mut self, node: &'n AstNode<'n>) {
        for child in node.children() {
            self.visit(child);
        }
    }

    fn visit<'n>(&mut self, node: &'n AstNode<'n>) {
        let pos = node.data.borrow().sourcepos;
        let start = self.to_byte(pos.start.line, pos.start.column);
        // comrak end 列为末字节（含）；换算为开区间
        let end_inclusive = self.to_byte(pos.end.line, pos.end.column);
        let end = (end_inclusive + 1).min(self.source.len());

        match &node.data.borrow().value {
            NodeValue::Document => self.walk_children(node),
            NodeValue::FrontMatter(_) => {}
            NodeValue::Heading(h) => {
                self.push_heading(h.level, start, end);
            }
            NodeValue::Paragraph => {
                self.push_paragraph(start, end);
            }
            // 多行块级公式：comrak 已把空行/列表等收进一个 MathBlock。
            // 未闭合块在编辑器侧按源码处理（不产出 widget），内核同样不标
            // Math，避免块 ID trailer 与“屏幕上不是公式块”分叉。
            NodeValue::MathBlock(mb) => {
                if mb.closed {
                    self.push_non_text(BlockKind::Math, start, end);
                } else {
                    self.push(BlockKind::Paragraph, None, start, end);
                }
            }
            NodeValue::CodeBlock(_) => self.push(BlockKind::Code, None, start, end),
            NodeValue::HtmlBlock(_) => self.push_non_text(BlockKind::Html, start, end),
            NodeValue::Table(_) => self.push_non_text(BlockKind::Table, start, end),
            NodeValue::FootnoteDefinition(_) => {
                self.push_non_text(BlockKind::Footnote, start, end);
            }
            NodeValue::BlockQuote => {
                self.in_quote += 1;
                self.walk_children(node);
                self.in_quote -= 1;
            }
            NodeValue::List(_) => self.walk_children(node),
            NodeValue::Item(_) => self.visit_item(node, start, end),
            // comrak 的 tasklist 扩展会把带 `[ ]` / `[x]` 的列表项**就地改写**为
            // TaskItem（保留子节点，见 comrak parser/mod.rs 的 grandparent 改写），
            // 此前无分支且不走 walk_children → 任务列表项**不产生任何 Block**
            // （无块 ID、无 FTS 命中）。与 Item 同处理。
            NodeValue::TaskItem(_) => self.visit_item(node, start, end),
            NodeValue::ThematicBreak(_) => {}
            _ => {}
        }
    }

    /// 列表项按内容段成块：嵌套列表把父项切成若干段，各段与嵌套项都不重叠。
    /// 这样嵌套列表后的尾段不会丢失，同时保持“列表项不重复产出子段落”。
    fn visit_item<'n>(&mut self, node: &'n AstNode<'n>, start: usize, end: usize) {
        let mut cursor = start;
        for child in node.children() {
            if !matches!(&child.data.borrow().value, NodeValue::List(_)) {
                continue;
            }
            let cpos = child.data.borrow().sourcepos;
            let child_start = self.to_byte(cpos.start.line, cpos.start.column);
            let child_end =
                (self.to_byte(cpos.end.line, cpos.end.column) + 1).min(self.source.len());
            self.push_item_segment(cursor, child_start.min(end));
            self.walk_children(child);
            cursor = child_end.max(cursor);
        }
        self.push_item_segment(cursor, end);
    }

    fn push_item_segment(&mut self, start: usize, end: usize) {
        let start = start.min(self.source.len());
        let end = end.clamp(start, self.source.len());
        let slice = &self.source[start..end];
        let leading = slice.len() - slice.trim_start().len();
        let trailing = slice.len() - slice.trim_end().len();
        let start = start + leading;
        let end = end.saturating_sub(trailing);
        if start < end {
            self.push(BlockKind::ListItem, None, start, end);
        }
    }
}

fn is_math_block(text: &str) -> bool {
    let t = text.trim();
    let b = t.as_bytes();
    t.len() >= 4
        && b.starts_with(b"$$")
        && b.ends_with(b"$$")
        // 开 / 闭各恰好两个 `$`：`$$$x$$$` / `$$x$$$` / `$$$x$$` 不是块。
        && b.get(2) != Some(&b'$')
        && b.get(t.len() - 3) != Some(&b'$')
        // 内部不得再出现 `$$`：`$$a$$ text $$b$$` 是段落内两个 display math，
        // 不是“整行一个展示式”的块（v0.11.23 A3）。
        && !b[2..t.len() - 2].windows(2).any(|w| w == b"$$")
}

// ==================== M3 S1 方言识别（spec §2.7，契约 v0.33） ====================
//
// 五扩展（图/表题注、章节编号、交叉引用、callout、脚注）的识别与计数在解析层
// 一次完成（ADR-0016 同源原则）：编辑器（TS 复刻）与导出（内核）共享同一套
// 规则，一致性由 `tests/corpus/m3-dialect-structure.json` 两侧对拍。
// 本层只识别与计数，不渲染（S3/S4）、不导出（S2）；退化形态 = 原语法本身。

/// spec §2.7 callout 封闭类型清单（v0.32 冻结）。
pub const CALLOUT_TYPES: [&str; 6] = ["note", "tip", "important", "warning", "caution", "quote"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadingDialect {
    pub block_index: usize,
    /// `{#sec:id}` 的 id 部分；无锚点为 None（照常计数，但不可被 `[@sec:id]` 引用）
    pub sec_id: Option<String>,
    /// `{-}` 或组合形态中的 `-` 标记：不编号、不占序号
    pub unnumbered: bool,
    /// 自动编号（1 / 1.1 / 1.1.1）；unnumbered 或 level>3 为 None
    pub number: Option<String>,
    /// 属性块 `{…}` 的绝对字节区间（渲染显隐用）
    pub attrs_span: Option<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureDialect {
    pub block_index: usize,
    pub fig_id: String,
    /// 题注 = 图片 alt 文本
    pub caption: String,
    pub number: u32,
    pub number_label: String,
    /// 图片节点 + 尾随属性块的绝对字节区间（导出过滤器改写用）
    pub start_byte: usize,
    pub end_byte: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableDialect {
    /// `Table:` 题注行所在块
    pub caption_block_index: usize,
    /// 表格块（GFM table 或 HTML table）
    pub table_block_index: usize,
    pub tbl_id: String,
    pub caption: String,
    pub number: u32,
    pub number_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalloutDialect {
    pub block_index: usize,
    pub callout_type: String,
    pub title: Option<String>,
    /// false = 未知类型（退化为引用块并在渲染层标注）
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FootnoteDialect {
    pub label: String,
    /// 编号按首次引用出现顺序；从未被引用的定义为 None
    pub number: Option<u32>,
    pub def_block_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FootnoteRefDialect {
    pub block_index: usize,
    pub label: String,
    pub number: Option<u32>,
    pub start_byte: usize,
    pub end_byte: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossrefKind {
    Fig,
    Tbl,
    Sec,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossrefDialect {
    pub block_index: usize,
    pub kind: CrossrefKind,
    pub target_id: String,
    /// 解析后的显示号（「图 1」/「表 1」/「2.3」）；悬空或 `{-}` 标题为 None
    pub number_label: Option<String>,
    /// 目标不存在；`{-}` 标题不算悬空（渲染标题文字）
    pub dangling: bool,
    pub start_byte: usize,
    pub end_byte: usize,
}

/// 一篇文档的方言识别结果。编号是解析层单一来源，不落盘。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DialectDoc {
    pub headings: Vec<HeadingDialect>,
    pub figures: Vec<FigureDialect>,
    pub tables: Vec<TableDialect>,
    pub callouts: Vec<CalloutDialect>,
    pub footnotes: Vec<FootnoteDialect>,
    pub footnote_refs: Vec<FootnoteRefDialect>,
    pub crossrefs: Vec<CrossrefDialect>,
}

/// 方言 ID 字符集：ASCII 字母/数字/`_`/`-`（与语料一致）。
fn valid_dialect_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// 从行尾剥离 `{…}` 属性块（标题用：`{` 前必须是行首或空白，canonical `标题 {#sec:id}`）。
fn split_trailing_attrs(text: &str) -> (&str, Option<&str>) {
    let trimmed = text.trim_end();
    if !trimmed.ends_with('}') {
        return (trimmed, None);
    }
    let Some(open) = trimmed[..trimmed.len() - 1].rfind('{') else {
        return (trimmed, None);
    };
    if open > 0 && !trimmed[..open].ends_with([' ', '\t', '\n']) {
        return (trimmed, None);
    }
    let inner = &trimmed[open + 1..trimmed.len() - 1];
    if inner.contains(['{', '}', '\n']) {
        return (trimmed, None);
    }
    (
        trimmed[..open].trim_end_matches([' ', '\t', '\n']),
        Some(inner),
    )
}

/// 从行尾剥离 ` ^id`（5 位 base36，spec §2.3）；供标题属性块双向顺序解析。
fn strip_trailing_block_id(text: &str) -> &str {
    let trimmed = text.trim_end_matches([' ', '\t', '\r', '\n']);
    if let Some(i) = trimmed.rfind([' ', '\t'])
        && valid_id_token(&trimmed[i + 1..]).is_some()
    {
        return trimmed[..i].trim_end_matches([' ', '\t']);
    }
    trimmed
}

/// 标题显示文本：剥 ATX 级别前缀、行尾属性块与块 ID（双向顺序）；`Block.text` 原文不变。
///
/// Setext 标题的内容行按原样保留（`#tag\n=====` 的显示文本就是 `#tag`）；只有确认是
/// ATX 时才剥 `#{1,6}` 级别前缀，且只剥一级（`## ### x` → `### x`）。
pub fn heading_plain_text(text: &str) -> String {
    let content = match setext_content_end(text) {
        Some(end) => &text[..end],
        None => strip_atx_prefix(text),
    };
    let no_id = strip_trailing_block_id(content);
    let (before, _) = split_trailing_attrs(no_id);
    strip_trailing_block_id(before).trim().to_string()
}

/// 剥 ATX 标题的级别前缀（1–6 个 `#` + 空白，或独占一行的 `#`）；非 ATX 形态原样返回。
fn strip_atx_prefix(text: &str) -> &str {
    let hashes = text.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return text;
    }
    let rest = &text[hashes..];
    if rest.is_empty() || rest.starts_with([' ', '\t']) {
        rest.trim_start_matches([' ', '\t'])
    } else {
        text
    }
}

/// 解析标题属性块内文：`-`（不编号）与 `#sec:<id>`（锚点）；容忍粘连形态 `{#-sec:x}`/`{-#sec:x}`。
fn parse_sec_attrs(inner: &str) -> (bool, Option<String>) {
    let mut unnumbered = false;
    let mut sec_id = None;
    let mut rest = inner.trim();
    if let Some(stripped) = rest.strip_prefix('-') {
        unnumbered = true;
        rest = stripped.trim_start();
    }
    for tok in rest.split_whitespace() {
        let tok = match tok.strip_prefix('-') {
            Some(t) => {
                unnumbered = true;
                t
            }
            None => tok,
        };
        if let Some(id) = tok.strip_prefix("#sec:")
            && valid_dialect_id(id)
        {
            sec_id = Some(id.to_string());
        }
    }
    (unnumbered, sec_id)
}

/// `[^label]: …` 脚注定义的 labels（逐行扫：comrak 会把相邻定义并成惰性续行，
/// 未引用定义也可能落在前一定义块内——与 TS 镜像的行级口径对齐）。
fn footnote_def_labels(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("[^") else {
            continue;
        };
        let Some(close) = rest.find("]:") else {
            continue;
        };
        let label = &rest[..close];
        if label.is_empty() || label.contains(['[', ']']) {
            continue;
        }
        out.push(label.to_string());
    }
    out
}

/// callout 首行：`[!type] 标题`（引用块文本可能带 `> ` 前缀）。
fn parse_callout_head(text: &str) -> Option<(String, Option<String>, bool)> {
    let first = text.lines().next()?.trim_start();
    let first = first
        .strip_prefix('>')
        .map(|s| s.trim_start())
        .unwrap_or(first);
    let rest = first.strip_prefix("[!")?;
    let close = rest.find(']')?;
    let callout_type = &rest[..close];
    if callout_type.is_empty()
        || !callout_type
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return None;
    }
    let title = rest[close + 1..].trim();
    Some((
        callout_type.to_string(),
        if title.is_empty() {
            None
        } else {
            Some(title.to_string())
        },
        CALLOUT_TYPES.contains(&callout_type),
    ))
}

/// `Table: 题注 {#tbl:id}` 题注行（单行形态；多行段落不认——编辑器镜像按行判定）。
fn parse_table_caption(text: &str) -> Option<(String, String)> {
    let line = text.trim();
    if line.contains('\n') {
        return None;
    }
    let rest = line.strip_prefix("Table:")?;
    let (caption_part, attrs) = split_trailing_attrs(rest);
    let inner = attrs?;
    let mut tbl_id = None;
    for tok in inner.split_whitespace() {
        if let Some(id) = tok.strip_prefix("#tbl:")
            && valid_dialect_id(id)
        {
            tbl_id = Some(id.to_string());
        }
    }
    let caption = caption_part.trim();
    if caption.is_empty() {
        return None;
    }
    Some((caption.to_string(), tbl_id?))
}

/// 图片后紧跟的 `{#fig:id}`（canonical 直连，容忍空白）。
fn parse_image_attrs(rest: &str) -> Option<(String, usize)> {
    let trimmed = rest.trim_start_matches([' ', '\t']);
    let after = trimmed.strip_prefix('{')?;
    let close = after.find('}')?;
    let inner = &after[..close];
    let mut fig_id = None;
    for tok in inner.split_whitespace() {
        if let Some(id) = tok.strip_prefix("#fig:")
            && valid_dialect_id(id)
        {
            fig_id = Some(id.to_string());
        }
    }
    let consumed = rest.len() - trimmed.len() + close + 2;
    Some((fig_id?, consumed))
}

/// 图片 alt 的源码原文（`![alt](src)` 的 `alt` 段，支持嵌套方括号与转义）。
fn image_alt_raw(raw: &str) -> Option<&str> {
    let rest = raw.strip_prefix("![")?;
    let mut depth = 0usize;
    let mut chars = rest.char_indices();
    while let Some((i, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '[' => depth += 1,
            ']' => {
                if depth == 0 {
                    return Some(&rest[..i]);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

fn block_index_at(blocks: &[Block], byte: usize) -> Option<usize> {
    blocks
        .iter()
        .enumerate()
        .find(|(_, b)| byte >= b.start_byte && byte < b.end_byte.max(b.start_byte + 1))
        .map(|(i, _)| i)
}

/// 行内方言收集中间态（绝对字节坐标）。
struct InlineDialectRaw {
    figures: Vec<(usize, usize, String, String)>, // (img_start, img_end_incl_attrs, fig_id, caption)
    crossrefs: Vec<(usize, usize, CrossrefKind, String)>, // (start, end, kind, id)
    footnote_refs: Vec<(usize, usize, String)>,   // (start, end, label)
}

fn collect_dialect_inlines<'n>(
    node: &'n AstNode<'n>,
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
    out: &mut InlineDialectRaw,
) {
    for child in node.children() {
        // 借用在 match 期间持有，递归前释放；`sourcepos` 取自同一次借用
        // （此前每个节点深拷贝整个 `NodeValue`）。
        {
            let data = child.data.borrow();
            let pos = data.sourcepos;
            match &data.value {
                NodeValue::Image(_) => {
                    let start = to_byte_at(
                        source,
                        line_starts,
                        body_offset,
                        pos.start.line,
                        pos.start.column,
                    );
                    let end = (to_byte_at(
                        source,
                        line_starts,
                        body_offset,
                        pos.end.line,
                        pos.end.column,
                    ) + 1)
                        .min(source.len());
                    if let Some((fig_id, consumed)) =
                        parse_image_attrs(&source[end.min(source.len())..])
                    {
                        // 题注取源码原文（不解码实体/反斜杠转义、不剥强调标记）——与编辑器
                        // 镜像的行级正则同口径；`collect_text()` 会解码，两者不可对拍。
                        let raw = &source[start.min(source.len())..end.min(source.len())];
                        let caption = image_alt_raw(raw).unwrap_or("").trim().to_string();
                        out.figures.push((start, end + consumed, fig_id, caption));
                    }
                }
                NodeValue::FootnoteReference(fr) => {
                    let start = to_byte_at(
                        source,
                        line_starts,
                        body_offset,
                        pos.start.line,
                        pos.start.column,
                    );
                    let end = (to_byte_at(
                        source,
                        line_starts,
                        body_offset,
                        pos.end.line,
                        pos.end.column,
                    ) + 1)
                        .min(source.len());
                    out.footnote_refs.push((start, end, fr.name.clone()));
                }
                NodeValue::Text(_) => {
                    let start = to_byte_at(
                        source,
                        line_starts,
                        body_offset,
                        pos.start.line,
                        pos.start.column,
                    );
                    // comrak 的 sourcepos.end 为末字节（含）；+1 换开区间。
                    // 必须扫**源切片**：Text 的 value 已解码（`&amp;` → `&`、
                    // `\[` → `[`），用解码文本下标加节点起点会在实体/转义后漂移。
                    let end = (to_byte_at(
                        source,
                        line_starts,
                        body_offset,
                        pos.end.line,
                        pos.end.column,
                    ) + 1)
                        .min(source.len());
                    if end > start {
                        scan_crossrefs(source, start, end, out);
                    }
                }
                _ => {}
            }
        }
        collect_dialect_inlines(child, source, line_starts, body_offset, out);
    }
}

/// 在纯文本节点的**源切片**里扫 `[@fig:id]` / `[@tbl:id]` / `[@sec:id]`。
///
/// 代码节点是独立 `NodeValue::Code`，不会进这里——退化形态下代码内的引用不解析。
/// 转义按 CommonMark 的奇偶规则：`[` 前连续反斜杠为奇数则跳过（`\\[@` 仍解析）。
fn is_escaped_at(source: &str, byte: usize) -> bool {
    let bytes = source.as_bytes();
    let mut i = byte.min(bytes.len());
    let mut n = 0usize;
    while i > 0 && bytes[i - 1] == b'\\' {
        n += 1;
        i -= 1;
    }
    n % 2 == 1
}

fn scan_crossrefs(source: &str, start: usize, end: usize, out: &mut InlineDialectRaw) {
    let end = end.min(source.len());
    if start >= end {
        return;
    }
    let text = &source[start..end];
    let mut i = 0;
    while let Some(rel) = text[i..].find("[@") {
        let local = i + rel;
        let abs = start + local;
        if is_escaped_at(source, abs) {
            i = local + 2;
            continue;
        }
        let rest = &text[local + 2..];
        let kinds: [(&str, CrossrefKind); 3] = [
            ("fig:", CrossrefKind::Fig),
            ("tbl:", CrossrefKind::Tbl),
            ("sec:", CrossrefKind::Sec),
        ];
        let mut hit = None;
        for (prefix, kind) in kinds {
            let Some(after) = rest.strip_prefix(prefix) else {
                continue;
            };
            let id_end = after
                .bytes()
                .position(|b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
                .unwrap_or(after.len());
            let id = &after[..id_end];
            if !id.is_empty() && after[id_end..].starts_with(']') {
                hit = Some((kind, id, local + 2 + prefix.len() + id_end + 1));
                break;
            }
        }
        match hit {
            Some((kind, id, span_end)) => {
                out.crossrefs
                    .push((start + local, start + span_end, kind, id.to_string()));
                i = span_end;
            }
            None => i = local + 2,
        }
    }
}

/// 收集位于引用块/列表项内部的标题起始字节（这些标题不进入章计数与 `{#sec:id}` 锚点）。
fn collect_nested_headings<'n>(
    node: &'n AstNode<'n>,
    source: &str,
    line_starts: &[usize],
    body_offset: usize,
    nested: bool,
    out: &mut std::collections::HashSet<usize>,
) {
    for child in node.children() {
        let child_nested = {
            let data = child.data.borrow();
            let is_nested = nested
                || matches!(
                    &data.value,
                    NodeValue::BlockQuote | NodeValue::Item(_) | NodeValue::List(_)
                );
            if nested && matches!(&data.value, NodeValue::Heading(_)) {
                let pos = data.sourcepos;
                out.insert(to_byte_at(
                    source,
                    line_starts,
                    body_offset,
                    pos.start.line,
                    pos.start.column,
                ));
            }
            is_nested
        };
        collect_nested_headings(child, source, line_starts, body_offset, child_nested, out);
    }
}

fn collect_dialect<'n>(
    source: &str,
    body_offset: usize,
    line_starts: &[usize],
    root: &'n AstNode<'n>,
    blocks: &[Block],
) -> DialectDoc {
    // —— 行内：图题注 / 交叉引用 / 脚注引用 ——
    let mut inline = InlineDialectRaw {
        figures: vec![],
        crossrefs: vec![],
        footnote_refs: vec![],
    };
    collect_dialect_inlines(root, source, line_starts, body_offset, &mut inline);
    // comrak 把脚注定义挪到文档末尾，AST 顺序 ≠ 源文本顺序；统一按源字节起点排序，
    // 与编辑器镜像的行序对拍（spec §2.7「按文档顺序」）。
    inline.figures.sort_by_key(|(start, ..)| *start);
    inline.crossrefs.sort_by_key(|(start, ..)| *start);
    inline.footnote_refs.sort_by_key(|(start, ..)| *start);

    // 引用块/列表项内的标题不进入章计数，也不提供 `{#sec:id}` 锚点（编辑器行级镜像
    // 同样只认行首 ATX / 顶层 Setext）；列表项内的标题本就不产块，这里只需排掉引用块。
    let mut nested_headings = std::collections::HashSet::new();
    collect_nested_headings(
        root,
        source,
        line_starts,
        body_offset,
        false,
        &mut nested_headings,
    );

    // —— 块级：标题属性 / 表题注 / callout / 脚注定义 ——
    let mut headings = Vec::new();
    let mut tables = Vec::new();
    let mut callouts = Vec::new();
    let mut footnote_defs: Vec<(String, Option<usize>)> = Vec::new();

    for (i, b) in blocks.iter().enumerate() {
        match b.kind {
            BlockKind::Heading => {
                if nested_headings.contains(&b.start_byte) {
                    continue;
                }
                let content_end = setext_content_end(&b.text).unwrap_or(b.text.len());
                let content = &b.text[..content_end];
                // 双向顺序（spec v0.33）：先剥行尾块 ID，再剥行尾属性块
                let no_id = strip_trailing_block_id(content);
                let (before, attrs) = split_trailing_attrs(no_id);
                let (unnumbered, sec_id) = attrs.map(parse_sec_attrs).unwrap_or((false, None));
                let attrs_span = attrs.map(|_| {
                    let open_rel = no_id.rfind('{').unwrap_or(0);
                    let close_rel = no_id.trim_end().len();
                    (b.start_byte + open_rel, b.start_byte + close_rel)
                });
                let _ = before;
                headings.push(HeadingDialect {
                    block_index: i,
                    sec_id,
                    unnumbered,
                    number: None,
                    attrs_span,
                });
            }
            BlockKind::QuoteParagraph => {
                if let Some((callout_type, title, known)) = parse_callout_head(&b.text) {
                    callouts.push(CalloutDialect {
                        block_index: i,
                        callout_type,
                        title,
                        known,
                    });
                }
            }
            BlockKind::Paragraph => {
                // 未被引用的脚注定义：comrak 可能不建 FootnoteDefinition 节点，
                // 按 `[^label]:` 行形态补识别（与 TS 镜像同口径）
                for label in footnote_def_labels(&b.text) {
                    footnote_defs.push((label, Some(i)));
                }
                if let Some((caption, tbl_id)) = parse_table_caption(&b.text) {
                    // 题注必须紧邻表格：下一**源序**块（comrak 会把脚注定义挪到文末，
                    // 不能按 blocks 下标取）且两者之间只有空白；表格起始行行首必须是
                    // 空白（引用块/列表项内的表格不算——编辑器镜像同口径）。
                    let next = blocks
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.start_byte >= b.end_byte)
                        .min_by_key(|(_, n)| n.start_byte);
                    let adjacent = next.is_some_and(|(_, n)| {
                        let between =
                            &source[b.end_byte.min(source.len())..n.start_byte.min(source.len())];
                        let line_start = source[..n.start_byte.min(source.len())]
                            .rfind('\n')
                            .map(|k| k + 1)
                            .unwrap_or(0);
                        let prefix_blank = source[line_start..n.start_byte.min(source.len())]
                            .trim()
                            .is_empty();
                        between.chars().all(char::is_whitespace)
                            && prefix_blank
                            && (n.kind == BlockKind::Table
                                || (n.kind == BlockKind::Html
                                    && n.text.trim_start().to_lowercase().starts_with("<table")))
                    });
                    if let Some((table_block_index, _)) = next.filter(|_| adjacent) {
                        tables.push(TableDialect {
                            caption_block_index: i,
                            table_block_index,
                            tbl_id,
                            caption,
                            number: 0,
                            number_label: String::new(),
                        });
                    }
                }
            }
            BlockKind::Footnote => {
                for label in footnote_def_labels(&b.text) {
                    footnote_defs.push((label, Some(i)));
                }
            }
            _ => {}
        }
    }

    // 未被引用的脚注定义会被 comrak 从 AST 丢弃（无块覆盖），按源文本行补扫
    // （与 TS 镜像的行级口径一致；def_block_index 为 None 表示无归属块）。
    // 只补**没有任何块覆盖**的行：代码块（含缩进代码与围栏）、列表项、引用段、表格、
    // HTML 块覆盖的行一律跳过——缩进代码里的 `[^label]:` 不是定义。
    {
        let body = &source[body_offset.min(source.len())..];
        let mut offset = body_offset;
        for part in body.split_inclusive('\n') {
            // 覆盖判定按整行区间重叠（缩进代码块的块起点在行内缩进之后，只比行首会漏）。
            let line_end = offset + part.len();
            let covered = blocks
                .iter()
                .any(|b| b.start_byte < line_end && b.end_byte > offset);
            if !covered {
                for label in footnote_def_labels(part) {
                    if !footnote_defs.iter().any(|(l, _)| *l == label) {
                        footnote_defs.push((label, None));
                    }
                }
            }
            offset = line_end;
        }
    }

    // —— 章计数：H1–H3 默认全部计数，`{-}` 不占序（spec v0.33） ——
    let mut counters = [0u32; 3];
    for h in headings.iter_mut() {
        let level = blocks[h.block_index].level.unwrap_or(0);
        if h.unnumbered || !(1..=3).contains(&level) {
            continue;
        }
        let idx = (level - 1) as usize;
        counters[idx] += 1;
        for c in counters.iter_mut().skip(idx + 1) {
            *c = 0;
        }
        // 前导零分量省略（spec v0.33）：自 H2/H3 起笔的文档首节为 1 而非 0.1
        let start = counters[..=idx].iter().position(|c| *c != 0).unwrap_or(0);
        h.number = Some(
            counters[start..=idx]
                .iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join("."),
        );
    }

    // —— 图/表计数：带 ID 的图题注 / Table: 行（spec v0.33） ——
    let mut figures: Vec<FigureDialect> = Vec::new();
    for (start, end, fig_id, caption) in &inline.figures {
        let number = (figures.len() as u32) + 1;
        figures.push(FigureDialect {
            block_index: block_index_at(blocks, *start).unwrap_or(0),
            fig_id: fig_id.clone(),
            caption: caption.clone(),
            number,
            number_label: format!("图 {number}"),
            start_byte: *start,
            end_byte: *end,
        });
    }
    // 表计数与图同口径：按文档顺序自 1 起，重复 ID 不去重（交叉引用解析仍取首个）。
    for (n, t) in tables.iter_mut().enumerate() {
        let number = n as u32 + 1;
        t.number = number;
        t.number_label = format!("表 {number}");
    }

    // —— 脚注编号：首次引用顺序，重复 label 同号。
    // 脚注定义内部的引用不计号（spec §2.7：脚注套脚注不做；TS 镜像同口径）。
    // 按字节区间判定而非块下标：引用块/列表项里的定义会与外层块区间重叠，按下标会漏判。
    let def_ranges: Vec<(usize, usize)> = footnote_defs
        .iter()
        .filter_map(|(_, i)| *i)
        .map(|i| (blocks[i].start_byte, blocks[i].end_byte))
        .collect();
    let mut footnote_refs = Vec::new();
    let mut label_numbers: std::collections::BTreeMap<String, u32> =
        std::collections::BTreeMap::new();
    let mut next_fn = 1u32;
    for (start, end, label) in &inline.footnote_refs {
        if def_ranges.iter().any(|(s, e)| *start >= *s && *start < *e) {
            continue;
        }
        let number = *label_numbers.entry(label.clone()).or_insert_with(|| {
            let n = next_fn;
            next_fn += 1;
            n
        });
        footnote_refs.push(FootnoteRefDialect {
            block_index: block_index_at(blocks, *start).unwrap_or(0),
            label: label.clone(),
            number: Some(number),
            start_byte: *start,
            end_byte: *end,
        });
    }
    // 脚注清单：去重 + 按 label 字典序（与编辑器镜像同口径；顺序纳入语料比对）。
    // comrak 只为「有定义」的引用建节点，故 label_numbers 的键必是某条定义的 label。
    let mut def_block_of: std::collections::BTreeMap<String, Option<usize>> =
        std::collections::BTreeMap::new();
    for (label, block_index) in &footnote_defs {
        def_block_of.entry(label.clone()).or_insert(*block_index);
    }
    let mut all_labels: std::collections::BTreeSet<String> = def_block_of.keys().cloned().collect();
    all_labels.extend(label_numbers.keys().cloned());
    let footnotes: Vec<FootnoteDialect> = all_labels
        .into_iter()
        .map(|label| FootnoteDialect {
            number: label_numbers.get(&label).copied(),
            def_block_index: def_block_of.get(&label).copied().flatten(),
            label,
        })
        .collect();

    // —— 交叉引用解析：fig/tbl 按 ID，sec 按锚点（`{-}` 标题有号外语义） ——
    let mut fig_map: std::collections::BTreeMap<&str, &FigureDialect> =
        std::collections::BTreeMap::new();
    for f in &figures {
        fig_map.entry(f.fig_id.as_str()).or_insert(f);
    }
    let mut tbl_map: std::collections::BTreeMap<&str, &TableDialect> =
        std::collections::BTreeMap::new();
    for t in &tables {
        tbl_map.entry(t.tbl_id.as_str()).or_insert(t);
    }
    let mut sec_map: std::collections::BTreeMap<&str, &HeadingDialect> =
        std::collections::BTreeMap::new();
    for h in &headings {
        if let Some(id) = &h.sec_id {
            sec_map.entry(id.as_str()).or_insert(h);
        }
    }
    let crossrefs = inline
        .crossrefs
        .iter()
        .map(|(start, end, kind, target_id)| {
            let (number_label, dangling) = match kind {
                CrossrefKind::Fig => match fig_map.get(target_id.as_str()) {
                    Some(f) => (Some(f.number_label.clone()), false),
                    None => (None, true),
                },
                CrossrefKind::Tbl => match tbl_map.get(target_id.as_str()) {
                    Some(t) => (Some(t.number_label.clone()), false),
                    None => (None, true),
                },
                CrossrefKind::Sec => match sec_map.get(target_id.as_str()) {
                    Some(h) => (h.number.clone(), false), // `{-}` 目标 number=None、非悬空
                    None => (None, true),
                },
            };
            CrossrefDialect {
                block_index: block_index_at(blocks, *start).unwrap_or(0),
                kind: *kind,
                target_id: target_id.clone(),
                number_label,
                dangling,
                start_byte: *start,
                end_byte: *end,
            }
        })
        .collect();

    DialectDoc {
        headings,
        figures,
        tables,
        callouts,
        footnotes,
        footnote_refs,
        crossrefs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(doc: &ParsedDoc) -> Vec<&'static str> {
        doc.blocks
            .iter()
            .map(|b| match b.kind {
                BlockKind::Heading => "heading",
                BlockKind::Paragraph => "paragraph",
                BlockKind::QuoteParagraph => "quote_paragraph",
                BlockKind::ListItem => "list_item",
                BlockKind::Code => "code",
                BlockKind::Math => "math",
                BlockKind::Table => "table",
                BlockKind::Html => "html",
                BlockKind::Footnote => "footnote",
            })
            .collect()
    }

    #[test]
    fn frontmatter_skipped_and_body_indexed() {
        let src = "---\ntitle: x\n---\n# 标题\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(doc.body_offset, "---\ntitle: x\n---\n".len());
        assert!(doc.frontmatter_error.is_none());
        assert_eq!(kinds(&doc), vec!["heading", "paragraph"]);
        // 偏移以原文为坐标系
        let h = &doc.blocks[0];
        assert_eq!(&src[h.start_byte..h.end_byte], "# 标题");
    }

    #[test]
    fn unclosed_frontmatter_is_body_and_flagged() {
        let src = "---\ntitle: x\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(doc.body_offset, 0);
        assert!(doc.frontmatter_error.is_some());
    }

    #[test]
    fn task_list_items_produce_list_item_blocks() {
        // comrak 的 tasklist 扩展把带 `[ ]` / `[x]` 的列表项**就地改写**为 TaskItem；
        // 此前 visit 无分支 → 任务列表项不产生任何 Block（无块 ID、无 FTS 命中）。
        let src = "- [ ] 未完成\n- [x] 已完成 ^tk001\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["list_item", "list_item"]);
        assert_eq!(doc.blocks[0].text, "- [ ] 未完成");
        assert_eq!(doc.blocks[1].text, "- [x] 已完成 ^tk001");
    }

    #[test]
    fn heading_index_and_ordinal() {
        let src = "# A\np1\n\np2\n\n## B\np3\n";
        let doc = parse_doc(src);
        let addrs: Vec<(u32, u32)> = doc
            .blocks
            .iter()
            .map(|b| (b.heading_index, b.ordinal))
            .collect();
        assert_eq!(
            addrs,
            vec![(1, 1), (1, 2), (1, 3), (2, 1), (2, 2)],
            "标题前内容与段内序号"
        );
    }

    #[test]
    fn blocks_before_first_heading_use_zero() {
        let doc = parse_doc("前言\n\n# A\n");
        assert_eq!(doc.blocks[0].heading_index, 0);
        assert_eq!(doc.blocks[0].ordinal, 1);
    }

    #[test]
    fn quotes_split_per_paragraph() {
        let doc = parse_doc("> 第一段\n\n> 第二段\n");
        assert_eq!(kinds(&doc), vec!["quote_paragraph", "quote_paragraph"]);
    }

    #[test]
    fn list_items_cover_and_nested_own_blocks() {
        let src = "- 一\n  - 甲\n  - 乙\n- 二\n";
        let doc = parse_doc(src);
        assert_eq!(
            kinds(&doc),
            vec!["list_item", "list_item", "list_item", "list_item"]
        );
        // 区间互不重叠
        let mut ranges: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| (b.start_byte, b.end_byte))
            .collect();
        ranges.sort();
        for w in ranges.windows(2) {
            assert!(w[0].1 <= w[1].0, "区间重叠：{w:?}");
        }
    }

    #[test]
    fn nested_list_tail_paragraph_not_lost() {
        let src = "- a\n  - b\n\n  c\n";
        let doc = parse_doc(src);
        assert!(
            doc.blocks.iter().any(|b| b.text.contains('c')),
            "嵌套列表后的段落不应丢失：{:?}",
            doc.blocks.iter().map(|b| &b.text).collect::<Vec<_>>()
        );
        let mut ranges: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| (b.start_byte, b.end_byte))
            .collect();
        ranges.sort();
        for w in ranges.windows(2) {
            assert!(w[0].1 <= w[1].0, "区间重叠：{w:?}");
        }
        for b in &doc.blocks {
            assert_eq!(b.text, &src[b.start_byte..b.end_byte]);
            assert_eq!(b.start_utf16, src[..b.start_byte].encode_utf16().count());
            assert_eq!(b.end_utf16, src[..b.end_byte].encode_utf16().count());
        }
    }

    #[test]
    fn math_block_detection() {
        let doc = parse_doc("$$\nE=mc^2\n$$\n\n普通段落\n");
        assert_eq!(kinds(&doc), vec!["math", "paragraph"]);
    }

    #[test]
    fn multiline_math_block_allows_blank_line_and_list_syntax() {
        let doc = parse_doc(
            "$$\na\n\nb\n$$\n\n$$
- not a list
$$\n",
        );
        let math: Vec<_> = doc
            .blocks
            .iter()
            .filter(|b| b.kind == BlockKind::Math)
            .map(|b| b.text.as_str())
            .collect();
        assert_eq!(
            math,
            vec![
                "$$\na\n\nb\n$$",
                "$$
- not a list
$$"
            ],
            "空行/列表行属于字面 TeX，不应拆成段落/列表"
        );
    }

    #[test]
    fn math_block_trailer_id_is_attached() {
        let src = "$$\na\n\nb\n$$\n^m4th5\n";
        let doc = parse_doc(src);
        let math = doc
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Math)
            .expect("多行公式应为 Math 块");
        assert_eq!(math.block_id.as_ref().map(|i| i.id.as_str()), Some("m4th5"));
        assert_eq!(math.end_byte, src.find("$$\n^m4th5").unwrap() + 2);
    }

    #[test]
    fn single_line_display_math_still_math_block() {
        let doc = parse_doc("$$x$$\n^a1b2c\n");
        assert_eq!(kinds(&doc), vec!["math"]);
        assert_eq!(
            doc.blocks[0].block_id.as_ref().map(|i| i.id.as_str()),
            Some("a1b2c")
        );
    }

    #[test]
    fn inline_math_rules_match_comrak_1_2() {
        use comrak::Arena;
        use comrak::nodes::NodeValue;
        let counts = |src: &str| -> (usize, usize) {
            let arena = Arena::new();
            let root = comrak::parse_document(&arena, src, &comrak_options());
            let mut inline = 0;
            let mut display = 0;
            for node in root.descendants() {
                if let NodeValue::Math(m) = &node.data.borrow().value {
                    if m.display_math {
                        display += 1;
                    } else {
                        inline += 1;
                    }
                }
            }
            (inline, display)
        };
        assert_eq!(counts("$x$"), (1, 0));
        assert_eq!(counts("$x$5"), (0, 0), "闭 $ 后数字不是公式");
        assert_eq!(counts("a $$ x $$ b"), (0, 1), "双 $ 允许内部空白");
        assert_eq!(counts("$$$x$$$"), (0, 0), "run > 2 是字面量");
        assert_eq!(counts("$ x$"), (0, 0), "开 $ 后空白");
        assert_eq!(counts("$x $"), (0, 0), "闭 $ 前空白");
    }

    #[test]
    fn single_line_math_block_requires_exclusive_paragraph() {
        use comrak::Arena;
        use comrak::nodes::NodeValue;
        let inline_math = |src: &str| -> usize {
            let arena = Arena::new();
            let root = comrak::parse_document(&arena, src, &comrak_options());
            root.descendants()
                .filter(|n| matches!(&n.data.borrow().value, NodeValue::Math(_)))
                .count()
        };
        // 两个 display math 的段落不是“整行一个展示式”的块
        assert_eq!(kinds(&parse_doc("$$a$$ text $$b$$")), vec!["paragraph"]);
        assert_eq!(inline_math("$$a$$ text $$b$$"), 2);
        // 段落中间的 `$$x$$` 是行内 display，不是 Math 块
        assert_eq!(kinds(&parse_doc("foo\n$$x$$\nbar")), vec!["paragraph"]);
        // 独占段落（可带 trailer）才是 Math 块
        assert_eq!(kinds(&parse_doc("$$x$$\n^a1b2c\n")), vec!["math"]);
    }

    #[test]
    fn code_table_footnote() {
        let src =
            "```rs\nfn main() {}\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n正文[^1]\n\n[^1]: 注\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["code", "table", "paragraph", "footnote"]);
    }

    #[test]
    fn text_matches_source_slice() {
        let src = "# 标题\n\n段落**加粗**\n";
        let doc = parse_doc(src);
        for b in &doc.blocks {
            assert_eq!(b.text, &src[b.start_byte..b.end_byte]);
            assert!(b.start_byte <= b.end_byte);
        }
    }

    #[test]
    fn inline_block_id_is_extracted_without_changing_text() {
        let src = "# 标题 ^h3k9m\n\n段落 ^abc12\n\n- 列表 ^x9y8z\n";
        let doc = parse_doc(src);
        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|i| i.id.as_str()))
            .collect();
        assert_eq!(ids, vec!["h3k9m", "abc12", "x9y8z"]);
        for b in &doc.blocks {
            assert_eq!(b.text, &src[b.start_byte..b.end_byte]);
        }
        let p = doc
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Paragraph)
            .unwrap();
        let span = p.block_id.as_ref().unwrap();
        assert_eq!(&src[span.start_byte..span.end_byte], "^abc12");
        assert_eq!(
            span.start_utf16,
            src[..span.start_byte].encode_utf16().count()
        );
    }

    #[test]
    fn invalid_or_unanchored_ids_are_plain_text() {
        let src = "# 标题^h3k9m\n\n段落 ^ABCDE\n\n段落 ^abc1\n";
        let doc = parse_doc(src);
        assert!(doc.blocks.iter().all(|b| b.block_id.is_none()));
    }

    #[test]
    fn non_text_block_trailer_id_is_attached_and_line_removed() {
        let src = "```rs\nfn main() {}\n```\n^c0de5\n\n下一段\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["code", "paragraph"]);
        let code = &doc.blocks[0];
        assert_eq!(code.block_id.as_ref().unwrap().id, "c0de5");
        assert_eq!(code.text, "```rs\nfn main() {}\n```");
        assert_eq!(doc.blocks[1].ordinal, 2);
        assert_eq!(doc.blocks[1].text, "下一段");
    }

    #[test]
    fn duplicate_or_invalid_trailer_is_not_attached() {
        let src = "```\nx\n```\n^bad-id\n\n正文\n";
        let doc = parse_doc(src);
        assert!(doc.blocks.iter().all(|b| b.block_id.is_none()));
        // trailer 不得缩进（避免把代码/脚注内容当 trailer）
        let doc = parse_doc("```\nx\n```\n  ^abc12\n\n正文\n");
        assert!(doc.blocks.iter().all(|b| b.block_id.is_none()));
    }

    #[test]
    fn utf16_offsets_match_cm_semantics() {
        // 中文 1 码元/字；emoji（星平面）2 码元；组合字符各占 1 码元
        let src = "中文😀段落\n";
        let doc = parse_doc(src);
        let p = &doc.blocks[0];
        assert_eq!(p.start_utf16, 0);
        // "中文😀段落" = 2 + 2 + 2 = 6 个 UTF-16 码元
        assert_eq!(p.end_utf16, 6);
        assert_eq!(p.end_byte, src.trim_end().len());
    }

    #[test]
    fn inline_id_offsets_survive_emoji_and_combining_marks() {
        let src = "标题 😀 e\u{0301} ^h3k9m\n";
        let doc = parse_doc(src);
        let block = &doc.blocks[0];
        let span = block.block_id.as_ref().expect("行尾 ID");
        assert_eq!(span.id, "h3k9m");
        assert_eq!(&src[span.start_byte..span.end_byte], "^h3k9m");
        assert_eq!(
            span.start_utf16,
            src[..span.start_byte].encode_utf16().count()
        );
        assert_eq!(span.end_utf16, src[..span.end_byte].encode_utf16().count());
    }

    #[test]
    fn quote_and_list_item_inline_ids_keep_source_offsets() {
        let src = "> 引用 😀 ^q1w2e\n\n- 列表项 ^l3k4j\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["quote_paragraph", "list_item"]);
        let quote = doc.blocks[0].block_id.as_ref().unwrap();
        let list = doc.blocks[1].block_id.as_ref().unwrap();
        assert_eq!(&src[quote.start_byte..quote.end_byte], "^q1w2e");
        assert_eq!(&src[list.start_byte..list.end_byte], "^l3k4j");
        for b in &doc.blocks {
            let span = b.block_id.as_ref().unwrap();
            assert_eq!(
                span.start_utf16,
                src[..span.start_byte].encode_utf16().count()
            );
            assert_eq!(span.end_utf16, src[..span.end_byte].encode_utf16().count());
        }
    }

    #[test]
    fn id_requires_space_or_tab_separator_not_newline() {
        // 软换行后的 `^id` 不是行尾 ID：与编辑器按行判断的口径一致
        let doc = parse_doc("第一行\n^abc12\n");
        assert!(doc.blocks[0].block_id.is_none());
        // 制表符与行尾空白是合法分隔
        let doc = parse_doc("正文\t^abc12  \n");
        assert_eq!(doc.blocks[0].block_id.as_ref().unwrap().id, "abc12");
    }

    #[test]
    fn html_entity_escaped_caret_is_plain_text() {
        let doc = parse_doc("正文 &#94;abc12\n");
        assert!(doc.blocks[0].block_id.is_none());
    }

    #[test]
    fn trailer_id_is_attached_across_all_non_text_kinds() {
        let src = "```\nx\n```\n^c0de5\n\n$$\nE=mc^2\n$$\n\n^m4th5\n\n| a |\n| - |\n| 1 |\n\n^t4b1e\n\n<div>x</div>\n\n^h7tm1\n\n正文[^1]\n\n[^1]: 注\n\n^f00t1\n";
        let doc = parse_doc(src);
        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|s| s.id.as_str()))
            .collect();
        assert_eq!(ids, vec!["c0de5", "m4th5", "t4b1e", "h7tm1", "f00t1"]);
        let kinds: Vec<_> = doc.blocks.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            vec![
                BlockKind::Code,
                BlockKind::Math,
                BlockKind::Table,
                BlockKind::Html,
                BlockKind::Paragraph,
                BlockKind::Footnote,
            ]
        );
    }

    #[test]
    fn non_text_trailer_without_blank_line_is_recognized() {
        let cases = [
            ("$$\nE=mc^2\n$$\n^m4th5\n", BlockKind::Math, "m4th5"),
            ("<div>x</div>\n^h7tm1\n", BlockKind::Html, "h7tm1"),
            (
                "正文[^1]\n\n[^1]: 注\n^f00t1\n",
                BlockKind::Footnote,
                "f00t1",
            ),
            ("| a |\n| - |\n| 1 |\n^t4b1e\n", BlockKind::Table, "t4b1e"),
        ];
        for (src, expected_kind, expected_id) in cases {
            let doc = parse_doc(src);
            let block = doc
                .blocks
                .iter()
                .find(|b| b.kind == expected_kind)
                .unwrap_or_else(|| panic!("{src:?} 未识别为 {expected_kind:?}: {:?}", doc.blocks));
            assert_eq!(
                block.block_id.as_ref().map(|id| id.id.as_str()),
                Some(expected_id),
                "{src:?} 的 trailer 未挂到 {}",
                expected_kind as u8
            );
            assert!(
                !block.text.contains(&format!("^{expected_id}")),
                "{src:?} 的 trailer 不应并入块 text"
            );
            assert!(
                !doc.blocks
                    .iter()
                    .any(|b| b.text.trim() == format!("^{expected_id}")),
                "{src:?} 的 trailer 不应作为独立正文块"
            );
        }
    }

    #[test]
    fn standalone_link_with_trailing_id_keeps_embed_semantics() {
        let src = "[隐式](sub/b.md) ^abc12\n\n[显式](sub/b.md){.embed} ^abc13\n\n[空白变体](sub/b.md){ .embed } ^abc14\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links.len(), 3);
        assert!(doc.links.iter().all(|link| link.embed), "{:?}", doc.links);
        assert_eq!(doc.links[0].block_index, 0, "链接应仍属于带 ID 的独占段落");
        assert_eq!(doc.blocks[0].block_id.as_ref().unwrap().id, "abc12");
        assert_eq!(doc.blocks[1].block_id.as_ref().unwrap().id, "abc13");
        assert_eq!(doc.blocks[2].block_id.as_ref().unwrap().id, "abc14");
    }

    #[test]
    fn trailer_removal_renumbers_ordinals_per_heading() {
        let src = "# A\n\n```\nx\n```\n^c0de5\n\n段落\n\n## B\n\n```\ny\n```\n^c0de6\n\n尾段\n";
        let doc = parse_doc(src);
        let addrs: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| (b.heading_index, b.ordinal, b.kind))
            .collect();
        assert_eq!(
            addrs,
            vec![
                (1, 1, BlockKind::Heading),
                (1, 2, BlockKind::Code),
                (1, 3, BlockKind::Paragraph),
                (2, 1, BlockKind::Heading),
                (2, 2, BlockKind::Code),
                (2, 3, BlockKind::Paragraph),
            ]
        );
        assert_eq!(doc.blocks[1].block_id.as_ref().unwrap().id, "c0de5");
        assert_eq!(doc.blocks[4].block_id.as_ref().unwrap().id, "c0de6");
    }

    #[test]
    fn trailer_only_attaches_when_isolated_between_blocks() {
        // trailer 行后还有正文：该段不是纯 trailer，不得吞掉正文
        let src = "```\nx\n```\n^c0de5 后文\n\n下一段\n";
        let doc = parse_doc(src);
        assert!(doc.blocks[0].block_id.is_none());
        assert!(doc.blocks[1].text.contains("后文"));
        // 文本块与代码块之间的独立 `^id` 行也不再作为正文块存在
        let src = "```\nx\n```\n^c0de5\n\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(doc.blocks.len(), 2);
        assert_eq!(doc.blocks[0].block_id.as_ref().unwrap().id, "c0de5");
        assert_eq!(doc.blocks[1].text, "正文");
        assert_eq!(doc.blocks[1].ordinal, 2);
    }

    #[test]
    fn setext_heading_id_is_on_content_line() {
        let src = "标题 ^h3k9m\n=====\n\n正文\n";
        let doc = parse_doc(src);
        assert_eq!(kinds(&doc), vec!["heading", "paragraph"]);
        let heading = &doc.blocks[0];
        let span = heading.block_id.as_ref().expect("setext 标题 ID");
        assert_eq!(span.id, "h3k9m");
        assert_eq!(&src[span.start_byte..span.end_byte], "^h3k9m");
        assert_eq!(heading.text, "标题 ^h3k9m\n=====");
    }

    #[test]
    fn setext_heading_multiline_id_is_on_last_content_line() {
        let src = "第一行\n第二行 ^abc12\n=====\n";
        let doc = parse_doc(src);
        let heading = &doc.blocks[0];
        assert_eq!(heading.kind, BlockKind::Heading);
        let span = heading.block_id.as_ref().expect("多行 setext 标题 ID");
        assert_eq!(span.id, "abc12");
        assert_eq!(&src[span.start_byte..span.end_byte], "^abc12");
    }

    #[test]
    fn atx_heading_with_underline_like_body_is_not_setext() {
        let src = "# 标题\n---\n";
        let doc = parse_doc(src);
        assert_eq!(
            kinds(&doc),
            vec!["heading"],
            "--- 是分隔线，不是 heading 正文"
        );
        assert!(doc.blocks[0].block_id.is_none());
    }

    #[test]
    fn extracts_links_with_target_text_raw_and_block() {
        let src = "# A\n\n[文档](sub/b.md)\n\n前 [块引用](sub/b.md#^b1b1b) 后\n\n[同文](#^a1a1a)\n";
        let doc = parse_doc(src);
        let links = &doc.links;
        assert_eq!(links.len(), 3);
        assert_eq!(links[0].target, "sub/b.md");
        assert_eq!(links[0].text, "文档");
        assert_eq!(links[0].raw, "[文档](sub/b.md)");
        assert_eq!(doc.blocks[links[0].block_index].kind, BlockKind::Paragraph);
        assert_eq!(links[1].target, "sub/b.md#^b1b1b");
        assert_eq!(links[1].text, "块引用");
        assert!(!links[1].embed, "段内有其它文字，不是嵌入");
        assert_eq!(links[2].target, "#^a1a1a");
        assert_eq!(links[2].text, "同文");
        assert_eq!(links[2].raw, "[同文](#^a1a1a)");
    }

    #[test]
    fn standalone_paragraph_link_is_embed_and_suffix_is_allowed() {
        let src =
            "[隐式](sub/b.md)\n\n[显式](sub/b.md){.embed}\n\n[块嵌入](sub/b.md#^b1b1b){.embed}\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links.len(), 3);
        assert!(doc.links.iter().all(|l| l.embed), "独占段落应为嵌入");
        assert_eq!(doc.links[1].raw, "[显式](sub/b.md)");
    }

    #[test]
    fn standalone_autolinks_are_never_embeds() {
        let src = "https://example.com\n\n<https://example.com>\n\na@b.com\n\nwww.example.com\n\n[真链接](doc.md)\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links.len(), 5, "{:?}", doc.links);
        let embeds: Vec<_> = doc.links.iter().filter(|l| l.embed).collect();
        assert_eq!(embeds.len(), 1, "只有真正的链接才能是嵌入：{:?}", doc.links);
        assert_eq!(embeds[0].target, "doc.md");
        for link in doc.links.iter().filter(|l| l.target != "doc.md") {
            assert!(!link.embed, "自动链接永不判为嵌入：{link:?}");
        }
        assert_eq!(doc.links[2].target, "mailto:a@b.com");
        assert_eq!(doc.links[3].target, "http://www.example.com");
    }

    #[test]
    fn autolink_cjk_boundaries_trim_comrak_tail_and_keep_cjk_path() {
        let doc = parse_doc("见 https://example.com，后面\n");
        assert_eq!(doc.links.len(), 1);
        assert_eq!(doc.links[0].target, "https://example.com");
        assert_eq!(doc.links[0].raw, "https://example.com");
        assert_eq!(doc.links[0].text, "https://example.com");
        assert!(!doc.links[0].embed);

        let doc = parse_doc("见 www.example.com。后面\n");
        assert_eq!(doc.links[0].target, "http://www.example.com");
        assert_eq!(doc.links[0].raw, "www.example.com");

        // 带路径时 CJK 字符 / 全角标点属于路径（与 GFM 自动链接 / Lezer 同口径）。
        let doc = parse_doc("https://example.com/path中文\n");
        assert_eq!(doc.links[0].target, "https://example.com/path中文");
        assert_eq!(doc.links[0].raw, "https://example.com/path中文");

        let doc = parse_doc("https://example.com.\n");
        assert_eq!(doc.links[0].target, "https://example.com");
        assert_eq!(doc.links[0].raw, "https://example.com");
    }

    #[test]
    fn bare_autolink_domains_follow_gfm_and_lezer_rules() {
        let invalid = "www.a_b.com\n\nwww.foo_bar.com\n\nwww..com\n\nHTTPS://example.com\n\nwww.例子.com\n\nhttps://例子.com\n\nwww.example.com_\n";
        let doc = parse_doc(invalid);
        assert!(
            doc.links.is_empty(),
            "非法裸链不得进入 links：{:?}",
            doc.links
        );

        let valid = "www.example.com\n\nhttp://a_b.example.com\n\nhttps://example.com/a&amp;x\n\nhttps://example.com/a&#xAB;\n\nhttps://example.com/foo_bar\n";
        let doc = parse_doc(valid);
        assert_eq!(doc.links.len(), 5, "{:?}", doc.links);
        assert_eq!(doc.links[0].target, "http://www.example.com");
        assert_eq!(doc.links[1].target, "http://a_b.example.com");
        assert_eq!(doc.links[2].target, "https://example.com/a&amp;x");
        assert_eq!(doc.links[3].target, "https://example.com/a&#xAB;");
        assert_eq!(doc.links[4].target, "https://example.com/foo_bar");
    }

    #[test]
    fn block_id_placement_records_inline_and_trailer_origin() {
        let doc = parse_doc("段落 ^abcde\n\n# 标题 ^fghij\n\n```\nx\n```\n^klmno\n");
        let inline: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref())
            .filter(|id| !id.is_trailer)
            .map(|id| id.id.as_str())
            .collect();
        let trailers: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref())
            .filter(|id| id.is_trailer)
            .map(|id| id.id.as_str())
            .collect();
        assert_eq!(inline, vec!["abcde", "fghij"]);
        assert_eq!(trailers, vec!["klmno"]);
    }

    #[test]
    fn links_in_code_are_not_extracted() {
        let src = "```\n[x](a.md)\n```\n\n前 `[y](b.md)` 后\n\n    [z](c.md)\n";
        let doc = parse_doc(src);
        assert!(doc.links.is_empty(), "代码围栏/行内代码/缩进代码不产生链接");
    }

    #[test]
    fn link_text_is_plain_text_and_images_use_alt() {
        let src = "[**粗体** 与 `代码`](a.md)\n\n[![图注](img.png)](b.md)\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links[0].text, "粗体 与 代码");
        assert_eq!(doc.links[1].text, "图注");
    }

    #[test]
    fn links_are_assigned_to_heading_list_and_quote_blocks() {
        let src = "# [标题内](a.md)\n\n- [列表内](b.md)\n\n> [引用内](c.md)\n";
        let doc = parse_doc(src);
        assert_eq!(doc.links.len(), 3);
        let kinds: Vec<_> = doc
            .links
            .iter()
            .map(|l| doc.blocks[l.block_index].kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                BlockKind::Heading,
                BlockKind::ListItem,
                BlockKind::QuoteParagraph
            ]
        );
        for link in &doc.links {
            let block = &doc.blocks[link.block_index];
            assert!(
                block.text.contains(&link.raw),
                "raw 应落在所属块内：{link:?}"
            );
        }
    }

    #[test]
    fn link_destination_path_spans_cover_plain_angle_fragment_and_assets() {
        let src = "[普通](dir/a.md)\n\n[块](b.md#^abc12)\n\n[标题](c.md \"提示\")\n\n[角](<dir/with space.md>)\n\n[自](#^abc12)\n\n![图](assets/x.png)\n\n[引用][r]\n\n[r]: d.md\n";
        let doc = parse_doc(src);
        let spans: Vec<(&str, Option<&str>)> = doc
            .links
            .iter()
            .map(|l| {
                (
                    l.raw.as_str(),
                    l.path_start_byte
                        .zip(l.path_end_byte)
                        .map(|(s, e)| &src[s..e]),
                )
            })
            .collect();
        assert_eq!(spans[0].1, Some("dir/a.md"));
        assert_eq!(spans[1].1, Some("b.md"), "fragment 不属 path span");
        assert_eq!(spans[2].1, Some("c.md"), "title 不属 path span");
        assert_eq!(spans[3].1, Some("dir/with space.md"));
        assert_eq!(spans[4].1, Some(""), "同文档 #^id 的 path 为空");
        assert_eq!(spans[5].1, None, "引用式链接不提供 span");
        assert_eq!(
            doc.assets.len(),
            2,
            "同文档锚点也进 assets（missing_assets 过滤空路径）"
        );
        let asset = doc
            .assets
            .iter()
            .find(|a| a.target == "assets/x.png")
            .expect("图片 asset");
        assert_eq!(
            asset
                .path_start_byte
                .zip(asset.path_end_byte)
                .map(|(s, e)| &src[s..e]),
            Some("assets/x.png")
        );
    }

    #[test]
    fn duplicate_candidates_are_kept_by_parser_and_demoted_by_index() {
        // parser 只负责结构；全库唯一性由索引层裁决（见 index 测试）
        let doc = parse_doc("甲 ^abc12\n\n乙 ^abc12\n");
        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|s| s.id.as_str()))
            .collect();
        assert_eq!(ids, vec!["abc12", "abc12"]);
    }

    // ---------- M3 S1 方言识别（spec §2.7 / v0.33） ----------

    #[test]
    fn heading_numbering_counts_all_h1_h3_and_skips_unnumbered() {
        let src = "# 一\n\n## 二 {#sec:b}\n\n### 三\n\n## 摘要 {-#sec:abs}\n\n## 四\n\n#### 四级\n";
        let doc = parse_doc(src);
        let hs: Vec<_> = doc
            .dialect
            .headings
            .iter()
            .map(|h| (h.number.clone(), h.sec_id.clone(), h.unnumbered))
            .collect();
        assert_eq!(
            hs,
            vec![
                (Some("1".into()), None, false),
                (Some("1.1".into()), Some("b".into()), false),
                (Some("1.1.1".into()), None, false),
                (None, Some("abs".into()), true),
                (Some("1.2".into()), None, false),
                (None, None, false), // H4 不计数
            ]
        );
    }

    #[test]
    fn heading_attrs_and_block_id_coexist_both_orders() {
        let src = "## 标题 {#sec:a} ^abc12\n\n## 另一 ^def34 {#sec:b}\n";
        let doc = parse_doc(src);
        let ids: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.block_id.as_ref().map(|s| s.id.clone()))
            .collect();
        assert_eq!(ids, vec!["abc12", "def34"]);
        assert_eq!(
            doc.dialect.headings[0].sec_id.as_deref(),
            Some("a"),
            "canonical：属性块在前"
        );
        assert_eq!(
            doc.dialect.headings[1].sec_id.as_deref(),
            Some("b"),
            "容忍：块 ID 在前"
        );
    }

    #[test]
    fn figure_table_numbering_and_crossref_resolution() {
        let src = "\
![甲图](a.png){#fig:a}

Table: 甲表 {#tbl:t}

| x |
|---|
| 1 |

见 [@fig:a] [@tbl:t] [@sec:x] [@fig:missing]。

![乙图](b.png){#fig:b}
";
        let doc = parse_doc(src);
        let d = &doc.dialect;
        assert_eq!(
            d.figures
                .iter()
                .map(|f| (f.fig_id.as_str(), f.number_label.as_str()))
                .collect::<Vec<_>>(),
            vec![("a", "图 1"), ("b", "图 2")]
        );
        assert_eq!(d.tables.len(), 1);
        assert_eq!(d.tables[0].tbl_id, "t");
        assert_eq!(d.tables[0].caption, "甲表");
        assert_eq!(d.tables[0].number_label, "表 1");
        let refs: Vec<_> = d
            .crossrefs
            .iter()
            .map(|r| {
                (
                    r.kind,
                    r.target_id.as_str(),
                    r.number_label.clone(),
                    r.dangling,
                )
            })
            .collect();
        assert_eq!(
            refs,
            vec![
                (CrossrefKind::Fig, "a", Some("图 1".into()), false),
                (CrossrefKind::Tbl, "t", Some("表 1".into()), false),
                (CrossrefKind::Sec, "x", None, true),
                (CrossrefKind::Fig, "missing", None, true),
            ]
        );
    }

    #[test]
    fn callout_known_and_unknown_types() {
        let src = "> [!warning] 注意\n> 内容。\n\n> [!danger]\n> 未知。\n";
        let doc = parse_doc(src);
        assert_eq!(doc.dialect.callouts.len(), 2);
        assert_eq!(doc.dialect.callouts[0].callout_type, "warning");
        assert_eq!(doc.dialect.callouts[0].title.as_deref(), Some("注意"));
        assert!(doc.dialect.callouts[0].known);
        assert_eq!(doc.dialect.callouts[1].callout_type, "danger");
        assert!(!doc.dialect.callouts[1].known);
    }

    #[test]
    fn footnote_numbering_first_ref_order_and_repeat() {
        let src = "先[^b]后[^a]再[^b]。\n\n[^a]: 甲。\n[^b]: 乙。\n";
        let doc = parse_doc(src);
        let d = &doc.dialect;
        let nums: Vec<_> = d
            .footnote_refs
            .iter()
            .map(|r| (r.label.as_str(), r.number))
            .collect();
        assert_eq!(nums, vec![("b", Some(1)), ("a", Some(2)), ("b", Some(1))]);
        let mut defs: Vec<_> = d
            .footnotes
            .iter()
            .map(|f| (f.label.as_str(), f.number))
            .collect();
        defs.sort_by_key(|(l, _)| *l); // 定义块顺序不作契约（comrak 会重排）
        assert_eq!(defs, vec![("a", Some(2)), ("b", Some(1))]);
    }

    #[test]
    fn crossref_spans_are_source_bytes_after_entities() {
        let src = "&amp; [@fig:a]";
        let doc = parse_doc(src);
        assert_eq!(doc.dialect.crossrefs.len(), 1);
        let r = &doc.dialect.crossrefs[0];
        assert_eq!((r.start_byte, r.end_byte), (6, 14));
        assert_eq!(&src[r.start_byte..r.end_byte], "[@fig:a]");
    }

    #[test]
    fn crossref_backslash_parity() {
        let escaped = parse_doc("x \\[@fig:a]");
        assert!(escaped.dialect.crossrefs.is_empty(), "单反斜杠转义不解析");

        let src = "x \\\\[@fig:a]";
        let doubled = parse_doc(src);
        assert_eq!(doubled.dialect.crossrefs.len(), 1, "双反斜杠仍是真引用");
        let r = &doubled.dialect.crossrefs[0];
        assert_eq!((r.start_byte, r.end_byte), (4, 12));
        assert_eq!(&src[r.start_byte..r.end_byte], "[@fig:a]");
    }

    #[test]
    fn escaped_footnote_ref_not_parsed() {
        assert!(
            parse_doc("x \\[^a]\n\n[^a]: note")
                .dialect
                .footnote_refs
                .is_empty(),
            "单反斜杠转义不构成脚注引用"
        );
        let src = "x \\\\[^a]\n\n[^a]: note";
        let doc = parse_doc(src);
        assert_eq!(doc.dialect.footnote_refs.len(), 1);
        let r = &doc.dialect.footnote_refs[0];
        assert_eq!(&src[r.start_byte..r.end_byte], "[^a]");
    }

    #[test]
    fn crossref_inside_code_span_not_parsed() {
        let src = "正文 `[@fig:a]` 与\n\n```\n[@fig:b]\n```\n\n真引用 [@fig:c]。\n\n![图](c.png){#fig:c}\n";
        let doc = parse_doc(src);
        assert_eq!(
            doc.dialect.crossrefs.len(),
            1,
            "行内代码与围栏代码内的 [@…] 不解析"
        );
        assert_eq!(doc.dialect.crossrefs[0].target_id, "c");
    }

    /// `parse_doc` 的输入契约：调用方已去 BOM / 归一 LF（见 `vault::read_doc`）。
    /// 这里固定「不剥 BOM」的行为——剥掉会平移全部原文坐标。
    #[test]
    fn parse_doc_does_not_strip_bom() {
        let doc = parse_doc("\u{FEFF}---\ntitle: x\n---\n\n# A\n");
        assert_eq!(doc.body_offset, 0, "带 BOM 时首行不是 frontmatter 定界");
        assert!(doc.frontmatter_error.is_none());
        // 去掉 BOM 后同一份文本才能被识别为 frontmatter。
        let stripped = parse_doc("---\ntitle: x\n---\n\n# A\n");
        assert!(stripped.body_offset > 0, "已去 BOM 的文本才走 frontmatter");
    }

    /// 引用块内的 Setext 标题不进 `dialect.headings`（编辑器镜像同口径，见语料
    /// `quote-setext-not-in-headings`）；`setext_content_end` 不识别 `>` 前缀这件事
    /// 只影响 `heading_plain_text` 的显示文本，不改方言语义。
    #[test]
    fn quote_setext_heading_is_not_a_dialect_heading() {
        let doc = parse_doc("> 标题 {#sec:q}\n> ===\n\n## 正常 {#sec:n}\n");
        let ids: Vec<_> = doc
            .dialect
            .headings
            .iter()
            .map(|h| h.sec_id.clone())
            .collect();
        assert_eq!(ids, vec![Some("n".to_string())]);
        assert!(
            doc.dialect.crossrefs.iter().all(|r| r.target_id != "q"),
            "引用块内标题不提供锚点"
        );
    }
}
