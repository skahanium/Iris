//! 语法模型（IR）：内核与编辑器共用的识别结果（spec §2.7.2）。
//!
//! 设计约束：
//! - **不重复块模型**：块仍在 `parser::Block`；本模型只补「构造 span + 掩码 + 诊断」。
//! - **跨侧坐标统一 UTF-16 半开区间**；字节区间只在内核内部切片用。
//! - 构造 id 与三形态元数据在 `registry`，本文件只描述"识别到了什么"。

use serde::{Deserialize, Serialize};

/// 一篇文档的语法模型。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SyntaxModel {
    /// 方言版本。dialect 1 当前冻结（spec §2.7），`build` 恒填 1；未来多方言时需由调用方
    /// 传入（`parse_doc` 无 vault 上下文，拿不到 `iris.yaml`）。
    pub dialect_version: u16,
    /// 构造 span（按 `start_byte` 排序；同起点按注册表 id 字典序）。
    pub constructs: Vec<ConstructSpan>,
    /// 掩码：内核与呈现层都不应把区间内文本当作 Markdown 语法。
    pub masks: Vec<MaskRange>,
    /// 识别诊断（不阻断解析；供索引/编辑器提示）。
    pub diagnostics: Vec<Diagnostic>,
}

/// 一个被识别出的语法构造。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstructSpan {
    /// 注册表主键（`registry::ConstructId`）。
    pub id: crate::syntax::registry::ConstructId,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
    /// 所属容器构造在 `constructs` 中的下标（引用块 / 列表项 / 表格单元格等）。
    pub owner: Option<u32>,
    pub payload: ConstructPayload,
}

/// 构造的结构化载荷；没有结构化信息的构造为 [`ConstructPayload::None`]。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConstructPayload {
    None,
    BlockId {
        value: String,
        placement: IdPlacement,
    },
    HeadingAttrs {
        sec_id: Option<String>,
        unnumbered: bool,
        number: Option<String>,
    },
    Callout {
        kind: String,
        title: Option<String>,
        known: bool,
    },
    FigureCaption {
        id: String,
        caption: String,
        number: u32,
    },
    TableCaption {
        id: String,
        caption: String,
        number: u32,
    },
    Crossref {
        kind: crate::syntax::model::CrossrefKind,
        target: String,
        dangling: bool,
        number: Option<String>,
    },
    Footnote {
        label: String,
        kind: FootnoteKind,
        number: Option<u32>,
    },
    Math {
        display: bool,
        closed: bool,
    },
    Table {
        align: Vec<Align>,
    },
    CodeFence {
        info: String,
    },
    Mermaid,
    Link {
        target: String,
        text: String,
    },
    Image {
        target: String,
        alt: String,
    },
    Embed {
        target: String,
    },
    BlockRef {
        target: String,
    },
    Autolink {
        url: String,
        kind: AutolinkKind,
    },
    ReferenceDef {
        label: String,
    },
    Reference {
        label: String,
        image: bool,
    },
    HtmlBlock {
        block_type: u8,
    },
    HtmlInline,
    Entity {
        raw: String,
        /// 是否为 HTML5 实体表内的已知实体。未知命名实体按 GFM 口径**保持字面**
        /// （spec §2.7.1），呈现层据本字段区分「解码显示」与「原样显示」。
        known: bool,
    },
    Escape {
        text: String,
    },
    Emphasis {
        strong: bool,
    },
    IrisQuery {
        query: String,
    },
    Frontmatter {
        /// 正文起点（**UTF-16**）：字节偏移不进跨侧 payload（spec §2.7.2 坐标约定）。
        body_offset_utf16: usize,
    },
    ViewNote {
        view_type: String,
    },
}

/// 块 ID 落点：文本块行尾 / 非文本块 trailer 行。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdPlacement {
    Inline,
    Trailer,
}

/// 脚注构造的两种形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FootnoteKind {
    Definition,
    Reference,
}

/// 交叉引用种类（图 / 表 / 章）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossrefKind {
    Fig,
    Tbl,
    Sec,
}

/// 自动链接形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutolinkKind {
    /// `<https://…>`
    Angle,
    /// 裸 URL / `www.` / 邮箱（GFM）
    Bare,
}

/// GFM 表格列对齐（与分隔行 `---` / `:--` / `:-:` / `--:` 对应）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    None,
    Left,
    Center,
    Right,
}

/// 掩码种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskKind {
    Code,
    Math,
    Html,
    /// HTML 注释（同时位于 `Html` 掩码内；单独标出供「注释徽记」呈现）。
    Comment,
    Frontmatter,
}

/// 一段掩码区间。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaskRange {
    pub kind: MaskKind,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
}

/// 诊断级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// 一条识别诊断。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    /// 稳定错误码（供索引与编辑器分支；不随文案变化）。
    pub code: String,
    pub message: String,
    pub start_utf16: usize,
    pub end_utf16: usize,
}

impl SyntaxModel {
    /// 按 id 找第一个构造（调试 / 测试辅助）。
    pub fn first(&self, id: crate::syntax::registry::ConstructId) -> Option<&ConstructSpan> {
        self.constructs.iter().find(|c| c.id == id)
    }

    /// 某构造的全部 span。
    pub fn all_of(
        &self,
        id: crate::syntax::registry::ConstructId,
    ) -> impl Iterator<Item = &ConstructSpan> {
        self.constructs.iter().filter(move |c| c.id == id)
    }
}
