// 方言识别结果的数据形状（识别层契约）：纯类型，不依赖 CM6。
// 由 dialect.ts 门面 re-export，对外导出路径不变。

export interface HeadingDialect {
  text: string;
  level: number;
  secId: string | null;
  unnumbered: boolean;
  number: string | null;
  /** 标题块字符区间（Setext 含下划线行） */
  from: number;
  to: number;
  /** 自动编号插入点（`#` 前缀之后 / Setext 内容行首） */
  numberAt: number;
}

export interface FigureDialect {
  figId: string;
  caption: string;
  number: number;
  /** `![alt](src){#fig:id}` 整体字符区间 */
  from: number;
  to: number;
}

export interface TableDialect {
  tblId: string;
  caption: string;
  number: number;
  /** `Table: … {#tbl:id}` 题注行字符区间 */
  from: number;
  to: number;
}

/** 表格块（GFM 表或 `<table` HTML 块）：S5 组件替换与写入边界的锚。 */
export interface TableBlockDialect {
  kind: "gfm" | "html";
  /** 块字符区间（首行起到末行内容止，不含尾随换行） */
  from: number;
  to: number;
}

export interface CalloutDialect {
  type: string;
  title: string | null;
  known: boolean;
  /** callout 区域字符区间（引用块段落首行起到连续非空引用行止） */
  from: number;
  to: number;
}

export interface FootnoteDialect {
  label: string;
  number: number | null;
  /** 定义块字符区间（含续行）；`from` 与内核 FootnoteDefinition sourcepos 同口径，从 `[` 起 */
  from: number;
  to: number;
  /** 正文区间（`[^label]: ` 之后；续行不含标记） */
  bodyFrom: number;
  bodyTo: number;
  /** 定义行所处的引用深度（IR 子解析剥离外层引用前缀用） */
  quoteDepth: number;
  /** 定义行内容缩进列数（含列表内容缩进；续行剥离 `indent + 4` 列） */
  indent: number;
}

export interface CrossrefDialect {
  kind: "fig" | "tbl" | "sec";
  targetId: string;
  numberLabel: string | null;
  dangling: boolean;
  /** `[@fig:id]` 整体字符区间 */
  from: number;
  to: number;
}

/** 图片内联（含无 `{#fig:id}` 的普通图片；有 id 的是图题注）。
 *  `src` 为原始目标文本（vault 相对路径 / URL）。 */
export interface ImageDialect {
  alt: string;
  src: string;
  figId: string | null;
  from: number;
  to: number;
}

/** 脚注引用（`[^label]` 出现处）；渲染层按此放上标标记。 */
export interface FootnoteRefDialect {
  label: string;
  number: number | null;
  from: number;
  to: number;
}

export interface DialectStructure {
  headings: HeadingDialect[];
  /** 全部图片内联（含普通图片）；`figures` 是其中带 `{#fig:id}` 的编号子集 */
  images: ImageDialect[];
  figures: FigureDialect[];
  tables: TableDialect[];
  /** 表格块（S5 组件；含无题注的表） */
  tableBlocks: TableBlockDialect[];
  callouts: CalloutDialect[];
  footnotes: FootnoteDialect[];
  footnoteRefs: FootnoteRefDialect[];
  crossrefs: CrossrefDialect[];
  /**
   * frontmatter 区间（v0.7.1 S2；spec §2.5 定界，与内核 `split_frontmatter` 同口径）：
   * `from` = 0，`to` = 闭合定界行**含换行**之后的偏移（即内核的 `body_offset`）。
   * 无 frontmatter 或未闭合时为 `null`；未闭合另有 `frontmatterUnclosed`。
   * 坐标与其它数组一致（剥 BOM 后），因此**带 BOM 的文档不认 frontmatter**——
   * 内核 `parse_doc` 不剥 BOM（parser.rs 单测锁定），两侧必须同口径（铁律 6）。
   */
  frontmatter: { from: number; to: number } | null;
  /** 首行是 `---` 但没有闭合定界符（内核：整篇按正文 + `frontmatter_error`）。 */
  frontmatterUnclosed: boolean;
}
