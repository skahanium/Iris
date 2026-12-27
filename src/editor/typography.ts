// 正文排版契约的实现（v0.6.0 S8，spec §3.5「正文」九类；v0.43 补入第 9 类「强调」）。
//
// 为什么是行装饰而不是给 `.cm-line` 加通用 margin：CM6 每行一个块，给 `.cm-line`
// 加 margin 会把**段内行距**也拉开。段距只能落在段落末行，标题边距只能落在标题行。
//
// 为什么是 ViewPlugin + visibleRanges 而不是 StateField：装饰要读语法树，StateField
// 每次 docChanged 都要重算全文档（3 万字 ≈ 上千行），与 v0.5.1 S2 修掉的「选区变化
// 全文物化」同类。视口装饰在滚动时补算，代价与可见行数成正比。
//
// 依赖 `@codemirror/language`（syntaxTree / HighlightStyle）与 `@lezer/highlight`
// （tags）——两者在 v0.6.0 S8 由传递依赖提升为**精确锁定**的直接依赖
// （architecture §6.7「引入即锁定版本」）。
//
// v0.15.0（阶段 2）改动：
// - **容器内内容探测**（M-11）：先剥行首引用链与列表标记列，再定位内容节点——
//   `> # 标题` / `- # 标题` / `> - a` 的首行与引用内段落不再丢类；
// - **围栏去正则化**（M-12）：开闭行由 `FencedCode` 的首 / 末 `CodeMark` 节点定位，
//   引用内围栏与四反引号不再误判；
// - **多行 Setext**（M-11）：只排除下划线行（`HeaderMark` 所在行），正文续行保留标题类；
// - **全块级块底距**（M-08，spec §3.5「块距」）：顶层块末行统一 0.75em；
//   容器内分隔行同样折叠，容器内段距不再叠加整行行高；
// - **跨选冻结**（M-05 / M-06）：非空选区不展开折叠空行、不撤回列表标记列；
// - **块公式源码**（M-16）：光标在 `$$…$$` 区间内时屏蔽段落缩进类。

import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";
import { RangeSetBuilder } from "@codemirror/state";
import { Decoration, ViewPlugin, type DecorationSet, type EditorView } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { sourceMode } from "./blockIds";
import { dialectField, editorModelField, editorModelOf } from "./dialectField";
import type { StructNode } from "./structure";
import { preserveRaw } from "./linkDisplay";
import { isBlankLine } from "./blankLine";
import { isDragging } from "./selectionFreeze";

/** 结构投影节点（v0.15.0 阶段 4：装饰层只读 IR 结构投影，不再直接访问 `.tree`）。 */
type Node = StructNode;

/** 引用块前缀（`>` 链，含其前导空白与每个 `>` 后的一个空格）。 */
const QUOTE_PREFIX_RE = /^(?:[ \t]*>[ \t]?)*/;

/** 列表标记与其后的空白（列表标记列）。 */
const LIST_MARK_RE = /^(?:[-*+]|\d{1,9}[.)])[ \t]+/;

/** 列表层级的探针位置：引用前缀与行首缩进之后的第一个字符；空行返回 null。 */
function listProbe(state: EditorState, lineFrom: number, lineTo: number): number | null {
  const text = state.doc.sliceString(lineFrom, lineTo);
  let pos = QUOTE_PREFIX_RE.exec(text)?.[0].length ?? 0;
  while (pos < text.length && (text[pos] === " " || text[pos] === "\t")) pos += 1;
  return pos < text.length ? lineFrom + pos : null;
}

/**
 * 内容探针：剥掉行首容器前缀（引用链 + 列表标记列 / 行首缩进）之后的第一个内容位置。
 *
 * 排版类必须从**内容**位置解析节点——从行首解析会先命中 `QuoteMark` / `ListMark`
 * （它们不是 `Paragraph` / `ATXHeading` 的后代），于是 `> # 标题`、`- # 标题`、
 * `> - a` 的首行与引用内段落全部丢类（M-11）。
 *
 * 纯前缀行（`>` / `- ` 之后没有内容）退回行首：那里解析到的是容器自身，语义正确。
 */
function contentProbe(state: EditorState, lineFrom: number, lineTo: number): number {
  const text = state.doc.sliceString(lineFrom, lineTo);
  let col = QUOTE_PREFIX_RE.exec(text)?.[0].length ?? 0;
  const mark = LIST_MARK_RE.exec(text.slice(col));
  if (mark) col += mark[0].length;
  else while (col < text.length && (text[col] === " " || text[col] === "\t")) col += 1;
  return col < text.length ? lineFrom + col : lineFrom;
}

/** 块级节点 → 行类名。行类名带 `cm-ink-` 前缀，与 CM6 base 的类名不冲突。 */
const BLOCK_CLASS: Readonly<Record<string, string>> = {
  ATXHeading1: "cm-ink-h1",
  SetextHeading1: "cm-ink-h1",
  ATXHeading2: "cm-ink-h2",
  SetextHeading2: "cm-ink-h2",
  ATXHeading3: "cm-ink-h3",
  Blockquote: "cm-ink-quote",
  FencedCode: "cm-ink-code",
  CodeBlock: "cm-ink-code",
  ListItem: "cm-ink-li",
  HorizontalRule: "cm-ink-hr",
};

/** 已经自带块底距的行类（段落末行 0.75em / H1–H3 下边距 0.75em / 分割线上下 1.5em）。 */
const HAS_BLOCK_BOTTOM: ReadonlySet<string> = new Set([
  "cm-ink-para-end",
  "cm-ink-h1",
  "cm-ink-h2",
  "cm-ink-h3",
  "cm-ink-hr",
]);

/** 找到包含 `pos` 的最近块级祖先（按 name 匹配）。 */
function enclosing(state: EditorState, pos: number, name: string): Node | null {
  let node: Node | null = editorModelOf(state).projection.resolveInner(pos, 1);
  for (; node; node = node.parent) {
    if (node.name === name) return node;
  }
  return null;
}

/** Setext 标题下划线行（`HeaderMark` 所在行）的行号；没有则 null。 */
function setextUnderlineLine(state: EditorState, node: Node): number | null {
  for (let c = node.firstChild; c; c = c.nextSibling) {
    if (c.name === "HeaderMark") return state.doc.lineAt(c.from).number;
  }
  return null;
}

/**
 * 围栏的开栏行与闭栏行行号（由 `FencedCode` 的首 / 末 `CodeMark` 节点定位）。
 * 未闭合围栏的 `close` 为 null——不再用行文本正则（M-12：四反引号内的 ```` ``` ````、
 * 引用内围栏 `> ```js` 与未闭合围栏的末行都曾被误判）。
 */
function fenceLines(state: EditorState, fenced: Node): { open: number | null; close: number | null } {
  const doc = state.doc;
  let open: number | null = null;
  let close: number | null = null;
  for (let c = fenced.firstChild; c; c = c.nextSibling) {
    if (c.name !== "CodeMark") continue;
    if (open === null) open = doc.lineAt(c.from).number;
    else close = doc.lineAt(c.from).number;
  }
  return { open, close };
}

/** 该行是否落在「光标正在编辑」的块公式区间内（`$$…$$` 源码态，M-16）。 */
function inOpenMathRange(state: EditorState, lineFrom: number, lineTo: number): boolean {
  const model = editorModelOf(state);
  for (const r of model.longform) {
    if (r.kind !== "math-block") continue;
    if (lineFrom < r.from || lineTo > r.to) continue;
    if (state.selection.ranges.some((s) => s.from < r.to && s.to > r.from)) return true;
  }
  return false;
}

/**
 * 顶层块之间、以及容器内部块之间的空行（块分隔）。
 *
 * v0.12.5：块分隔的空行在渲染视图折叠为零高（`cm-ink-block-gap`），让一次 Enter
 * 只表现为一次换行 + 段距，而不是一整行空白——Word / Obsidian 的段间观感。
 * 数据层不变：磁盘仍是 `\n\n`，块身份、导出、内核零改动。
 *
 * 判据：
 * - 空行（CommonMark 的 blank line：仅空格 U+0020 与制表符）。**不用 `trim()`**：
 *   U+3000 全角空格、NBSP 是正文内容（Tab 缩进会写入 U+3000×2），trim 会把它们误当空行；
 * - **一串连续空行只折叠第一个**：一次 Enter 写出的规范块分隔折叠；在段首 / 段尾
 *   再按 Enter 追加的空行保留可见——空行可无限叠加（spec §3.1 / §3.5）；
 * - 源码模式与 `preserveRaw`（索引不可用时的降级呈现）保持原文，不折叠；
 * - **顶层**：空行不是任何块节点的内容——两侧最近节点都不得跨过该行；
 * - **容器内**（v0.15.0 / M-08）：引用块里只剩 `>` 的行、loose list 里分隔两项的空行
 *   同样是块分隔，折叠后容器内段距才等于块底距 0.75em（spec §3.5「块距」：容器内段距
 *   不叠加整行行高）；但代码块 / 表格 / HTML 块 / 公式块内部的空行是内容，不折叠。
 *
 * v0.12.16 拆成两半：`isCollapsibleGapLine` 只管「这一行**是不是**可折叠的块分隔」
 * （与光标无关，供 `blockGapCaret` 的光标守卫复用）；`isBlockGapLine` 再叠加
 * 「折叠光标未落入」——0 高行没有光标位置，万一光标落上去（程序化定位、编辑后恰好落在
 * 空行上）必须展开成看得见的行。
 */
export function isCollapsibleGapLine(
  state: EditorState,
  lineFrom: number,
  lineTo: number,
): boolean {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) return false;
  const doc = state.doc;
  const text = doc.sliceString(lineFrom, lineTo);
  // 顶层空行；或容器里只剩前缀的行（引用块内 `>` / `> `）。
  if (!isBlankLine(text) && !isBlankLine(text.replace(QUOTE_PREFIX_RE, ""))) return false;
  // frontmatter 区间不参与正文排版（与 `classesFor` 同口径）：其中的空行是属性内容。
  const fm = state.field(dialectField, false)?.frontmatter ?? null;
  if (fm && lineFrom >= fm.from && lineFrom < fm.to) return false;
  // 只折叠连串空行的第一个（规范块分隔）。上一个文档行也是空行 → 这是用户追加的空行，
  // 必须看得见；每个空行都要显示（不再受「不叠加」守卫影响）。
  if (lineFrom > 0) {
    const prev = doc.lineAt(lineFrom - 1).text;
    if (isBlankLine(prev) || isBlankLine(prev.replace(QUOTE_PREFIX_RE, ""))) return false;
  }
  const model = editorModelOf(state);
  // 公式块 / mermaid / 插件围栏内部的空行是内容（源码态要能编辑）。
  if (
    model.longform.some(
      (r) =>
        (r.kind === "math-block" || r.kind === "mermaid" || r.kind === "plugin-fence") &&
        lineFrom >= r.from &&
        lineTo <= r.to,
    )
  ) {
    return false;
  }
  const tree = model.projection;
  // 空行不是任何块节点的**内容**：两侧最近节点及其祖先都不得跨过该行
  // （`from <= lineFrom < to`）。只查解析到的那个节点不够——`resolveInner` 会落到
  // 起点在行内的 `CodeText` / `QuoteMark` 上，它们自身不跨行，跨行的是祖先
  // `FencedCode` / `Blockquote` / `BulletList`。
  const spansLine = (node: Node | null): boolean => {
    for (let a = node; a; a = a.parent) {
      if (a.name !== "Document" && a.from <= lineFrom && a.to > lineFrom) return true;
    }
    return false;
  };
  const left = tree.resolveInner(lineFrom, -1);
  const right = tree.resolveInner(lineTo, 1);
  if (!spansLine(left) && !spansLine(right)) return true; // 顶层块分隔
  // 容器内分隔（引用块 / 列表项）：代码块 / 表格 / HTML 块内部的空行是内容，不折叠。
  for (const start of [left, right]) {
    for (let a: Node | null = start; a; a = a.parent) {
      if (
        a.name === "FencedCode" ||
        a.name === "CodeBlock" ||
        a.name === "Table" ||
        a.name === "HTMLBlock"
      ) {
        return false;
      }
    }
  }
  return true;
}

function isBlockGapLine(state: EditorState, lineFrom: number, lineTo: number): boolean {
  if (!isCollapsibleGapLine(state, lineFrom, lineTo)) return false;
  // 仅「折叠光标（r.empty）意外落入该行」时展开（v0.12.16 起方向键不再落进来，这条只
  // 兜底程序化定位与编辑后恰好落在空行上的情况）。**非空选区（拖拽 / 双击 / 程序化
  // 选区）跨过该行时保持零高**（spec §3.5「块分隔」v0.54）：展开会让选区终点随之下移，
  // 拖选时页面跳动、选区漂移（M-05）。
  return !state.selection.ranges.some(
    (r) => r.empty && r.from <= lineTo && r.to >= lineFrom,
  );
}

/** 该行在视口内的排版类名与行内样式（列表标记列的 `--li-depth`）。 */
function classesFor(
  state: EditorState,
  lineFrom: number,
  lineTo: number,
): { classes: string[]; style: string | null } {
  // frontmatter 区间不参与正文排版（v0.7.1 S2；spec §3.1 v0.44）：它的 `---` 会被
  // Lezer 当 HorizontalRule / Setext 下划线，套上标题或分割线类就是 v0.6.2 起的旧缺陷。
  const fm = state.field(dialectField, false)?.frontmatter ?? null;
  if (fm && lineFrom >= fm.from && lineFrom < fm.to) return { classes: [], style: null };
  if (isBlockGapLine(state, lineFrom, lineTo)) {
    return { classes: ["cm-ink-block-gap"], style: null };
  }
  const doc = state.doc;
  const line = doc.lineAt(lineFrom);
  const model = editorModelOf(state);
  const probe = contentProbe(state, lineFrom, lineTo);
  const out: string[] = [];
  let sawCode = false;
  let sawListItem = false;
  /** 顶层块（父节点直抵 Document 的那一层）。 */
  let topLevel: Node | null = null;
  let blockEndsHere = false;
  for (let node: Node | null = model.projection.resolveInner(probe, 1); node; node = node.parent) {
    const cls = BLOCK_CLASS[node.name];
    if (cls) {
      // Setext 标题的下划线行不挂标题类：v0.7.0 S1 的标记显隐会整行隐藏下划线，
      // 留着标题类会多出一个空的大字号行；**正文续行照常挂标题类**（M-11）。
      if (
        (node.name === "SetextHeading1" || node.name === "SetextHeading2") &&
        setextUnderlineLine(state, node) === line.number
      ) {
        continue;
      }
      if (cls === "cm-ink-code") {
        if (sawCode) continue; // 只记一次
        sawCode = true;
      }
      out.push(cls);
    }
    if (node.name === "ListItem") sawListItem = true;
    if (node.parent?.name === "Document") topLevel = node;
    // 最近的块级祖先是否在这一行结束（块底距的落点）。
    if (
      !blockEndsHere &&
      (node.name === "Paragraph" ||
        node.name.startsWith("ATXHeading") ||
        node.name.startsWith("SetextHeading") ||
        node.name === "ListItem" ||
        node.name === "Blockquote" ||
        node.name === "FencedCode" ||
        node.name === "CodeBlock" ||
        node.name === "HTMLBlock" ||
        node.name === "Table" ||
        node.name === "HorizontalRule")
    ) {
      blockEndsHere = doc.lineAt(Math.max(node.from, node.to - 1)).number === line.number;
    }
  }
  // 段落末行：段距 0.75em 落在这里（段内行之间不加）
  const para = enclosing(state, probe, "Paragraph");
  if (para && para.to === lineTo) out.push("cm-ink-para-end");
  // 段落首行：段首缩进（v0.11.4）。`--paragraph-indent` 由设置面板的「段首缩进」开关
  // 写入（appearance.ts:213），此前**零 CSS 消费者**——开关是空操作。
  //
  // 列表项首行不拿本类：列表项已有标记缩进，再加段首缩进会双重缩进（有意的）。
  // 块公式源码态（光标在 `$$…$$` 内）同样不缩进（M-16）。
  if (
    para &&
    !sawListItem &&
    !inOpenMathRange(state, lineFrom, lineTo) &&
    doc.lineAt(para.from).from === lineFrom
  ) {
    out.push("cm-ink-para-start");
  }
  // 代码块首/末行：圆角与内边距只给**内容**首末行。
  // v0.7.1 S4：围栏行（``` 与 info string）由 markerHide 整行折叠、不留下空行，
  // 因此首/末样式必须落到内容行；围栏行本身不挂任何排版类。
  let codeLastLine = false;
  /** 本行所属代码块的**末行**行号（围栏取闭栏行；闭栏行被整行折叠，块底距落在内容末行）。 */
  let codeBlockLastLine: number | null = null;
  if (sawCode) {
    const fenced = enclosing(state, probe, "FencedCode");
    const code = fenced ?? enclosing(state, probe, "CodeBlock");
    if (code) {
      if (fenced) {
        const { open, close } = fenceLines(state, fenced);
        if (open !== null && (line.number === open || line.number === close)) {
          return { classes: [], style: null };
        }
        const firstContent = open !== null ? open + 1 : line.number;
        const lastContent =
          close !== null ? close - 1 : doc.lineAt(Math.max(fenced.from, fenced.to - 1)).number;
        codeBlockLastLine =
          close !== null ? close : doc.lineAt(Math.max(fenced.from, fenced.to - 1)).number;
        if (line.number === firstContent) out.push("cm-ink-code-first");
        if (line.number === lastContent) {
          out.push("cm-ink-code-last");
          codeLastLine = true;
        }
      } else {
        if (code.from === lineFrom) out.push("cm-ink-code-first");
        if (code.to === lineTo) {
          out.push("cm-ink-code-last");
          codeLastLine = true;
          codeBlockLastLine = line.number;
        }
      }
    }
  }
  /*
   * 列表标记列（v0.11.20，ADR-0039）：`--li-depth` 决定 `.cm-ink-li` 的左内边距
   * （每层 1.5em），标记列由符号 / 编号 widget 占据。续行在渲染模式恒为 depth
   * （行首缩进由 markerHide 隐去）。
   *
   * 标记显形时（**折叠光标**在该项内且本行是该项首行 / 源码模式 / `preserveRaw`）不占
   * 标记列：加 `cm-ink-li-shown` 类，CSS 的 `padding-left` 整条让给基础主题，由源码缩进
   * 与标记本身占位。范围选区不撤回标记列（spec §3.1「范围选区不展开沿途标记」，M-06）。
   *
   * 层级从「引用前缀与行首缩进之后」的第一个字符解析：引用块里的列表从行首解析会先
   * 命中 QuoteMark（它不是 ListItem 的后代），层级会漏算。
   */
  let style: string | null = null;
  const liProbe = listProbe(state, lineFrom, lineTo);
  if (liProbe !== null) {
    let liDepth = 0;
    let nearest: Node | null = null;
    for (let a: Node | null = model.projection.resolveInner(liProbe, 1); a; a = a.parent) {
      if (a.name === "ListItem") {
        liDepth += 1;
        if (!nearest) nearest = a;
      }
    }
    const item = nearest;
    if (item) {
      const first = doc.lineAt(item.from).number === line.number;
      const shown =
        state.facet(sourceMode) ||
        state.facet(preserveRaw) ||
        (first &&
          !isDragging(state) &&
          state.selection.ranges.some((r) => r.empty && r.from < item.to && r.to > item.from));
      if (shown) out.push("cm-ink-li-shown");
      else style = `--li-depth: ${liDepth}`;
    }
  }
  /*
   * 块底距（spec §3.5「块距」v0.54）：顶层块末行统一 0.75em。段落末行与 H1–H3 已经
   * 自带 0.75em 下边距、分割线自带 1.5em，这里只补齐其余块类型（H4–H6、代码块末行、
   * 引用块末行、列表末项、HTML 块）；容器内部块在**下一行是可折叠分隔**时同样补齐，
   * 让容器内段距等于 0.75em 而不是 0.75em + 整行行高。
   *
   * 表格 / 表题注 / 公式 / mermaid / 图片由各自 widget 的 CSS 边距负责（widget 整块替换
   * 会吞掉行装饰），不在这里叠加。
   */
  if (blockEndsHere || codeLastLine) {
    const bom = model.bom;
    const widgetOwned =
      model.longform.some(
        (r) =>
          (r.kind === "math-block" || r.kind === "mermaid" || r.kind === "plugin-fence") &&
          lineFrom >= r.from &&
          lineTo <= r.to,
      ) ||
      model.tableBlocks.some((b) => lineFrom >= b.from + bom && lineTo <= b.to + bom) ||
      model.tables.some((t) => lineFrom >= t.from + bom && lineTo <= t.to + bom);
    // 顶层块的末行；围栏的闭栏行被整行折叠，块底距落在最后一行**内容**上。
    let topEnd: number | null =
      topLevel === null ? null : doc.lineAt(Math.max(topLevel.from, topLevel.to - 1)).number;
    if (topLevel !== null && sawCode) {
      const fenced = enclosing(state, probe, "FencedCode");
      if (fenced && fenced.from === topLevel.from) {
        const { close } = fenceLines(state, fenced);
        if (close !== null) topEnd = close - 1;
      }
    }
    const isTopLevelEnd = topEnd !== null && topEnd === line.number;
    // 「下一行」按**块的末行**算：围栏的闭栏行被整行折叠，块底距要落在内容末行，
    // 判据必须看闭栏行之后的那一行（容器内的代码块尤其如此）。
    const afterLine = codeBlockLastLine ?? line.number;
    const next = afterLine < doc.lines ? doc.line(afterLine + 1) : null;
    const nextIsGap =
      next !== null && isCollapsibleGapLine(state, next.from, next.to);
    // 列表行的 `padding-bottom` 由 `.cm-line.cm-ink-li`（项间距 0.25em，规则更靠后）说了算——
    // 段落末行 / 标题的 0.75em 在列表行上**不生效**，所以列表行必须自己发块底距。
    const liLine = out.includes("cm-ink-li");
    const alreadyHasBottom = !liLine && out.some((c) => HAS_BLOCK_BOTTOM.has(c));
    if (!widgetOwned && (isTopLevelEnd || nextIsGap) && !alreadyHasBottom) {
      out.push("cm-ink-block-end");
    }
  }
  return { classes: out, style };
}

function build(view: EditorView): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (const { from, to } of view.visibleRanges) {
    let pos = from;
    while (pos <= to) {
      const line = view.state.doc.lineAt(pos);
      const { classes, style } = classesFor(view.state, line.from, line.to);
      if (classes.length > 0 || style) {
        const attributes: Record<string, string> = {};
        if (classes.length > 0) attributes.class = classes.join(" ");
        if (style) attributes.style = style;
        builder.add(line.from, line.from, Decoration.line({ attributes }));
      }
      if (line.to >= to) break;
      pos = line.to + 1;
    }
  }
  return builder.finish();
}

export const typography = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = build(view);
    }
    update(update: {
      docChanged: boolean;
      viewportChanged: boolean;
      selectionSet: boolean;
      startState: EditorState;
      state: EditorState;
      view: EditorView;
    }) {
      if (
        update.docChanged ||
        update.viewportChanged ||
        // 列表标记列随光标进出该项而变（`cm-ink-li-shown` / `--li-depth`，v0.11.20），选区变化也要重建。
        update.selectionSet ||
        // 拖拽状态变化会改「范围选区是否撤回列表标记列」（M-06）。
        isDragging(update.startState) !== isDragging(update.state) ||
        // 源码模式 / degrade 开关会改变空行与列表标记的呈现（v0.12.5）。
        update.startState.facet(sourceMode) !== update.state.facet(sourceMode) ||
        update.startState.facet(preserveRaw) !== update.state.facet(preserveRaw) ||
        // B2：模型随 docChanged 同步重建（无后台 parse 完成事件）；字段缺席时忽略。
        update.startState.field(editorModelField, false) !==
          update.state.field(editorModelField, false)
      ) {
        this.decorations = build(update.view);
      }
    }
  },
  { decorations: (v) => v.decorations },
);

/**
 * 行内标记与语法高亮（spec §3.5「正文」语法高亮条）：
 * 只用「墨 / 次要 / 朱砂」三档 + 字重，**不引入第四种色相**——朱砂仍是唯一品牌
 * 强调色，用量克制。类名由 `class` 指定，样式在 editor.css（受设计门禁扫描）。
 */
export const inkHighlighting = syntaxHighlighting(
  HighlightStyle.define([
    // —— 正文行内（spec §3.5「强调」第 9 类 / 「行内代码」）——
    { tag: tags.strong, class: "cm-ink-strong" },
    { tag: tags.emphasis, class: "cm-ink-em" },
    { tag: tags.monospace, class: "cm-ink-inline-code" },
    // GFM 删除线（v0.7.0 S4；spec §2.7.1「删除线」行的 Iris 渲染）
    { tag: tags.strikethrough, class: "cm-ink-strike" },
    // —— 语法高亮（spec §3.5「语法高亮」：墨 / 次要 / 朱砂三档 + 字重）——
    { tag: tags.comment, class: "cm-ink-tok-comment" },
    // 语法标记（`#` / `*` / 反引号 / `>` / 列表标记等）用专用 token，与注释区分（v0.43）。
    { tag: tags.processingInstruction, class: "cm-ink-tok-marker" },
    { tag: tags.keyword, class: "cm-ink-tok-keyword" },
    { tag: [tags.string, tags.special(tags.string)], class: "cm-ink-tok-string" },
    { tag: [tags.number, tags.bool, tags.null], class: "cm-ink-tok-number" },
    { tag: [tags.function(tags.variableName), tags.typeName], class: "cm-ink-tok-name" },
    { tag: tags.operator, class: "cm-ink-tok-operator" },
    // v0.7.0 S2 清理：tags.quote / tags.link / tags.heading1-3 此前映射到
    // cm-ink-quote-text / cm-ink-link / cm-ink-h*-text，这五个类全仓**零 CSS**
    // （引用文字色由 .cm-ink-quote 行类给，链接文字由 linkDisplay 的 cm-link-text 给，
    // 标题排版由 .cm-ink-h1/h2/h3 行类给）——死类已删，不再发出无样式的 span。
    // tags.url 例外：自查发现自动链接（`<url>` / GFM 裸 URL）的「链接呈现」在 spec
    // §2.7.1 有契约而全仓无实现，故恢复该规则并补上真实 CSS（不再是死类）。
    { tag: tags.url, class: "cm-ink-url" },
  ]),
);
