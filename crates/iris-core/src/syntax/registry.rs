//! 语法注册表：构造 × 三形态 × 写盘策略 × 语料的唯一事实源（spec §2.7.2 / I10–I13）。
//!
//! 规则：
//! - **本表不含识别逻辑**，只含元数据；识别在 `parser`（内核）与 `src/editor/syntax/`（编辑器）各自完成。
//! - `spec_anchor` 必须是 `docs/spec.md` 中真实存在的文本片段（由 `tests/syntax_registry.rs` 对拍）。
//! - 新增构造：先在此登记 + 写语料，再写实现（spec §2.7.2「准入流程」）。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 构造主键（与 spec 构造表首列 `id` 一一对应；ts-rs 导出给外壳/编辑器）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ConstructId {
    BlockId,
    BlockRef,
    Embed,
    FigureCaption,
    TableCaption,
    Crossref,
    HeadingAttr,
    Callout,
    Math,
    Mermaid,
    HtmlTable,
    Footnote,
    Paragraph,
    HeadingAtx,
    HeadingSetext,
    Emphasis,
    Strikethrough,
    CodeInline,
    CodeFenced,
    CodeIndented,
    Blockquote,
    ListBullet,
    ListOrdered,
    TaskList,
    ThematicBreak,
    LinkInline,
    Image,
    Table,
    LinkReferenceDefinition,
    LinkReference,
    ImageReference,
    HtmlComment,
    HtmlBlock,
    HtmlInline,
    Autolink,
    SoftBreak,
    HardBreak,
    Entity,
    Escape,
    Frontmatter,
    IrisQueryBlock,
    ViewNote,
}

impl ConstructId {
    /// 注册表主键字符串（与 spec `id` 列一致）。
    pub fn as_str(self) -> &'static str {
        self.def().key
    }

    /// 该构造的注册表条目。
    pub fn def(self) -> &'static ConstructDef {
        ALL.iter()
            .find(|d| d.id == self)
            .expect("构造 id 必须登记在 ConstructDef 表中")
    }

    const fn key(self) -> &'static str {
        match self {
            ConstructId::BlockId => "block_id",
            ConstructId::BlockRef => "block_ref",
            ConstructId::Embed => "embed",
            ConstructId::FigureCaption => "figure_caption",
            ConstructId::TableCaption => "table_caption",
            ConstructId::Crossref => "crossref",
            ConstructId::HeadingAttr => "heading_attr",
            ConstructId::Callout => "callout",
            ConstructId::Math => "math",
            ConstructId::Mermaid => "mermaid",
            ConstructId::HtmlTable => "html_table",
            ConstructId::Footnote => "footnote",
            ConstructId::Paragraph => "paragraph",
            ConstructId::HeadingAtx => "heading_atx",
            ConstructId::HeadingSetext => "heading_setext",
            ConstructId::Emphasis => "emphasis",
            ConstructId::Strikethrough => "strikethrough",
            ConstructId::CodeInline => "code_inline",
            ConstructId::CodeFenced => "code_fenced",
            ConstructId::CodeIndented => "code_indented",
            ConstructId::Blockquote => "blockquote",
            ConstructId::ListBullet => "list_bullet",
            ConstructId::ListOrdered => "list_ordered",
            ConstructId::TaskList => "task_list",
            ConstructId::ThematicBreak => "thematic_break",
            ConstructId::LinkInline => "link_inline",
            ConstructId::Image => "image",
            ConstructId::Table => "table",
            ConstructId::LinkReferenceDefinition => "link_reference_definition",
            ConstructId::LinkReference => "link_reference",
            ConstructId::ImageReference => "image_reference",
            ConstructId::HtmlComment => "html_comment",
            ConstructId::HtmlBlock => "html_block",
            ConstructId::HtmlInline => "html_inline",
            ConstructId::Autolink => "autolink",
            ConstructId::SoftBreak => "soft_break",
            ConstructId::HardBreak => "hard_break",
            ConstructId::Entity => "entity",
            ConstructId::Escape => "escape",
            ConstructId::Frontmatter => "frontmatter",
            ConstructId::IrisQueryBlock => "iris_query_block",
            ConstructId::ViewNote => "view_note",
        }
    }
}

/// CommonMark 退化策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradePolicy {
    /// 原样可读（退化后仍是同一段文本）
    AsIs,
    /// 对不认识的渲染器不可见（如 HTML 注释）
    Hidden,
    /// 可见占位（如无法物化的图片）
    VisiblePlaceholder,
}

/// Iris 呈现策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderPolicy {
    /// 保持原文可见
    Keep,
    /// 标记染色 / 显隐，文字保留
    Mark,
    /// 整体替换为内容或 widget
    Replace,
}

/// 导出策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportPolicy {
    /// 映射到 Typst / docx 的对应结构
    Mapped,
    /// 过滤器剥离：不进入交给 reader 的正文（spec §2.7.1 导出列）
    Stripped,
    /// 作为文档元数据交给 reader（frontmatter）：不进入正文；Iris 无法忠实表示时剥离
    Metadata,
    /// 子集内映射、子集外显式失败（HTML 合并表：不得静默剥 caption / 内嵌标签 / 属性）
    MappedOrExplicitFailure,
    /// 无法保真时显式失败（不得静默降级）
    ExplicitFailure,
}

/// `writes = BlockRewrite` 的 fail-closed 测试名（spec §2.7.2 完备性）。
///
/// - 无前缀：Rust 侧测试名，在 `crates/iris-core/tests/*.rs` 中查找；
/// - `ts:` 前缀：TS 侧测试标题，在 `src/**/__tests__/*.test.ts` 中查找——写回由宿主组件
///   执行时用（GFM 表格的升格/降格在 `src/editor/tableGrid.ts`，内核只返回宿主意图）；
/// - 空串：尚未登记，必须出现在 `tests/syntax_registry.rs` 的待办清单里并带 debt 编号。
pub fn fail_closed_test(id: ConstructId) -> &'static str {
    match id {
        ConstructId::HtmlTable => "html_table_subset_outside_constructs_fail_explicitly",
        ConstructId::Table => "ts:存在合并或列对齐时拒绝降格/升格（丢合并或对齐的转换必须拒绝）",
        _ => "",
    }
}

/// 写盘策略（I13：语法层不写盘；改写必须登记）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WritePolicy {
    None,
    /// 只替换标记区间（如块 ID、frontmatter 单键）
    SpanRewrite,
    /// 整块重写（必须 fail-closed，如表格组件升格）
    BlockRewrite,
}

/// 一个构造的注册表条目。
#[derive(Debug, Clone, Copy)]
pub struct ConstructDef {
    pub id: ConstructId,
    /// 注册表主键字符串（与 spec `id` 列一致）。
    pub key: &'static str,
    pub name: &'static str,
    /// 必须能在 `docs/spec.md` 中找到的文本片段。
    pub spec_anchor: &'static str,
    pub disk: &'static str,
    pub degrade: DegradePolicy,
    pub render: RenderPolicy,
    pub export: ExportPolicy,
    pub writes: WritePolicy,
    /// 语料 case 名（至少一条；`tests/corpus/syntax-constructs.json`）。
    pub corpus: &'static [&'static str],
    /// 引入该构造的方言版本（0 = CommonMark / GFM 基线）。
    pub dialect_from: u16,
}

#[allow(clippy::too_many_arguments)]
const fn def(
    id: ConstructId,
    name: &'static str,
    spec_anchor: &'static str,
    disk: &'static str,
    degrade: DegradePolicy,
    render: RenderPolicy,
    export: ExportPolicy,
    writes: WritePolicy,
    corpus: &'static [&'static str],
    dialect_from: u16,
) -> ConstructDef {
    ConstructDef {
        id,
        key: id.key(),
        name,
        spec_anchor,
        disk,
        degrade,
        render,
        export,
        writes,
        corpus,
        dialect_from,
    }
}

/// 全部登记构造（42 项 = spec 两张构造表 40 个 + 2 个结构构造）。
pub const ALL: [ConstructDef; 42] = [
    def(
        ConstructId::BlockId,
        "块 ID",
        "| `block_id` | 块 ID |",
        "行尾 `^id` / trailer 行",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Stripped,
        WritePolicy::SpanRewrite,
        &["block-id-basic"],
        1,
    ),
    def(
        ConstructId::BlockRef,
        "块引用",
        "| `block_ref` | 块引用 |",
        "`[快照](doc.md#^id)`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["block-ref-basic"],
        1,
    ),
    def(
        ConstructId::Embed,
        "嵌入",
        "| `embed` | 嵌入 |",
        "独占段落的链接",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["embed-basic"],
        1,
    ),
    def(
        ConstructId::FigureCaption,
        "图题注",
        "| `figure_caption` | 图题注 |",
        "`![题注](img){#fig:id}`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::SpanRewrite,
        &["figure-caption-basic"],
        1,
    ),
    def(
        ConstructId::TableCaption,
        "表题注",
        "| `table_caption` | 表题注 |",
        "`Table: 题注 {#tbl:id}`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::SpanRewrite,
        &["table-caption-basic"],
        1,
    ),
    def(
        ConstructId::Crossref,
        "交叉引用",
        "| `crossref` | 交叉引用 |",
        "`[@fig:id]` / `[@tbl:id]` / `[@sec:id]`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["crossref-basic"],
        1,
    ),
    def(
        ConstructId::HeadingAttr,
        "章节编号",
        "| `heading_attr` | 章节编号 |",
        "`{#sec:id}` / `{-}` / `{-#sec:id}`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::SpanRewrite,
        &["heading-attr-basic"],
        1,
    ),
    def(
        ConstructId::Callout,
        "Callout",
        "| `callout` | Callout |",
        "`> [!type] 标题`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["callout-basic"],
        1,
    ),
    def(
        ConstructId::Math,
        "公式",
        "| `math` | 公式 |",
        "`$…$` / `$$…$$`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["math-basic"],
        1,
    ),
    def(
        ConstructId::Mermaid,
        "绘图",
        "| `mermaid` | 绘图 |",
        "mermaid 围栏代码块",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["mermaid-basic"],
        1,
    ),
    def(
        ConstructId::HtmlTable,
        "表格合并",
        "| `html_table` | 表格合并 |",
        "HTML table 块",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::MappedOrExplicitFailure,
        WritePolicy::BlockRewrite,
        &["html-table-basic"],
        1,
    ),
    def(
        ConstructId::Footnote,
        "脚注",
        "| `footnote` | 脚注 |",
        "`[^label]` / `[^label]:`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["footnote-basic"],
        1,
    ),
    def(
        ConstructId::Paragraph,
        "段落",
        "| `paragraph` |",
        "连续文本",
        DegradePolicy::AsIs,
        RenderPolicy::Keep,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["paragraph-basic"],
        0,
    ),
    def(
        ConstructId::HeadingAtx,
        "ATX 标题",
        "| `heading_atx` |",
        "`#`–`######`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["heading-atx-basic"],
        0,
    ),
    def(
        ConstructId::HeadingSetext,
        "Setext 标题",
        "| `heading_setext` |",
        "内容行 + `===` / `---`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["heading-setext-basic"],
        0,
    ),
    def(
        ConstructId::Emphasis,
        "强调",
        "| `emphasis` |",
        "`**x**` / `__x__` / `*x*` / `_x_`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["emphasis-basic"],
        0,
    ),
    def(
        ConstructId::Strikethrough,
        "删除线",
        "| `strikethrough` |",
        "`~~x~~`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["strikethrough-basic"],
        0,
    ),
    def(
        ConstructId::CodeInline,
        "行内代码",
        "| `code_inline` |",
        "`` `x` ``",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["code-inline-basic"],
        0,
    ),
    def(
        ConstructId::CodeFenced,
        "围栏代码块",
        "`code_fenced`",
        "```` ```info ````",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["code-fenced-basic"],
        0,
    ),
    def(
        ConstructId::CodeIndented,
        "缩进代码块",
        "`code_indented`",
        "四空格",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["code-indented-basic"],
        0,
    ),
    def(
        ConstructId::Blockquote,
        "引用",
        "| `blockquote` |",
        "`>`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["blockquote-basic"],
        0,
    ),
    def(
        ConstructId::ListBullet,
        "无序列表",
        "`list_bullet`",
        "`-` / `*` / `+`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["list-bullet-basic"],
        0,
    ),
    def(
        ConstructId::ListOrdered,
        "有序列表",
        "`list_ordered`",
        "`1.` / `1)`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["list-ordered-basic"],
        0,
    ),
    def(
        ConstructId::TaskList,
        "任务列表",
        "| `task_list` |",
        "`- [ ]` / `- [x]`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["task-list-basic"],
        0,
    ),
    def(
        ConstructId::ThematicBreak,
        "分割线",
        "| `thematic_break` |",
        "`---` / `***` / `___`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["thematic-break-basic"],
        0,
    ),
    def(
        ConstructId::LinkInline,
        "链接",
        "| `link_inline` |",
        "`[t](u)`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["link-inline-basic"],
        0,
    ),
    def(
        ConstructId::Image,
        "图片",
        "| `image` |",
        "`![alt](src)`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["image-basic"],
        0,
    ),
    // GFM 表格的整块写回（升格 / 降格，合并不丢）由**宿主表格组件**执行、经内核写闸门落盘
    // （I8 / I9）；内核不直接改写表块字节，`table.*` 命令只返回宿主意图。fail-closed 证据
    // 因此指向 TS 侧 `src/editor/__tests__/tableGrid.test.ts`（见 `fail_closed_test`）。
    def(
        ConstructId::Table,
        "表格",
        "| `table` |",
        "管道表（含列对齐）",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::BlockRewrite,
        &["table-basic"],
        0,
    ),
    def(
        ConstructId::LinkReferenceDefinition,
        "链接引用定义",
        "| `link_reference_definition` |",
        "`[label]: dest \"title\"`",
        DegradePolicy::AsIs,
        RenderPolicy::Keep,
        ExportPolicy::Stripped,
        WritePolicy::None,
        &["link-ref-def-basic"],
        0,
    ),
    def(
        ConstructId::LinkReference,
        "引用式链接",
        "| `link_reference` |",
        "`[t][ref]` / `[t][]` / `[ref]`",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["link-ref-basic"],
        0,
    ),
    def(
        ConstructId::ImageReference,
        "引用式图片",
        "| `image_reference` |",
        "`![alt][ref]`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["image-ref-basic"],
        0,
    ),
    def(
        ConstructId::HtmlComment,
        "HTML 注释",
        "| `html_comment` |",
        "`<!-- … -->`",
        DegradePolicy::Hidden,
        RenderPolicy::Replace,
        ExportPolicy::Stripped,
        WritePolicy::None,
        &["html-comment-basic"],
        0,
    ),
    def(
        ConstructId::HtmlBlock,
        "原生 HTML 块",
        "| `html_block` |",
        "`<div>…</div>` 等",
        DegradePolicy::AsIs,
        RenderPolicy::Keep,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["html-block-basic"],
        0,
    ),
    def(
        ConstructId::HtmlInline,
        "行内 HTML",
        "| `html_inline` |",
        "`<span>…</span>` 等",
        DegradePolicy::AsIs,
        RenderPolicy::Keep,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["html-inline-basic"],
        0,
    ),
    def(
        ConstructId::Autolink,
        "自动链接",
        "| `autolink` |",
        "`<https://…>` / 裸 URL / `www.` / 邮箱",
        DegradePolicy::AsIs,
        RenderPolicy::Mark,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["autolink-basic"],
        0,
    ),
    def(
        ConstructId::SoftBreak,
        "软换行",
        "| `soft_break` |",
        "段内单个换行",
        DegradePolicy::AsIs,
        RenderPolicy::Keep,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["soft-break-basic"],
        0,
    ),
    def(
        ConstructId::HardBreak,
        "硬换行",
        "| `hard_break` |",
        "行尾两空格 / 反斜杠",
        DegradePolicy::AsIs,
        RenderPolicy::Keep,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["hard-break-basic"],
        0,
    ),
    def(
        ConstructId::Entity,
        "转义与实体",
        "`entity`",
        "`&amp;` / `&#…;`",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["entity-basic"],
        0,
    ),
    def(
        ConstructId::Escape,
        "转义与实体",
        "`escape`",
        "`\\*`",
        DegradePolicy::AsIs,
        RenderPolicy::Keep,
        ExportPolicy::Mapped,
        WritePolicy::None,
        &["escape-basic"],
        0,
    ),
    def(
        ConstructId::Frontmatter,
        "frontmatter",
        "| `frontmatter` |",
        "文件首行 `---` 到闭合",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Metadata,
        WritePolicy::SpanRewrite,
        &["frontmatter-basic"],
        0,
    ),
    def(
        ConstructId::IrisQueryBlock,
        "iris 查询块",
        "`iris_query_block`",
        "顶层 `iris` 围栏代码块",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::SpanRewrite,
        &["iris-query-basic"],
        1,
    ),
    def(
        ConstructId::ViewNote,
        "视图笔记",
        "`view_note`",
        "`type: view` frontmatter + 正文查询块",
        DegradePolicy::AsIs,
        RenderPolicy::Replace,
        ExportPolicy::Mapped,
        WritePolicy::SpanRewrite,
        &["view-note-basic"],
        1,
    ),
];

/// 全部构造 id（供完备性门禁与调试）。
pub fn all_ids() -> impl Iterator<Item = ConstructId> {
    ALL.iter().map(|d| d.id)
}

/// 按 id 取注册表条目。
pub fn get(id: ConstructId) -> &'static ConstructDef {
    id.def()
}

#[cfg(test)]
mod tests {
    use ts_rs::TS;

    /// ts-rs 导出：`cargo test` 生成 `src/ipc/bindings/ConstructId.ts`。
    #[test]
    fn export_ts_bindings() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        super::ConstructId::export_all_to(&dir).unwrap();
    }
}
