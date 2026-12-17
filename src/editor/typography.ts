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

import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";
import { RangeSetBuilder } from "@codemirror/state";
import { Decoration, ViewPlugin, type DecorationSet, type EditorView } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { sourceMode } from "./blockIds";
import { dialectField, editorModelField, editorModelOf, type EditorModel } from "./dialectField";
import { preserveRaw } from "./linkDisplay";

/** 语法树节点类型：从 syntaxTree 推断，不引 `@lezer/common`（isolated 下非直接依赖不可解析）。 */
type Node = ReturnType<EditorModel["tree"]["resolveInner"]>;

/** 围栏行（``` / ~~~ 开头）：整行折叠后不挂任何排版类。 */
const FENCE_RE = /^\s*(?:```|~~~)/;

/** 引用块前缀（`>` 链，含其前导空白与每个 `>` 后的一个空格）。 */
const QUOTE_PREFIX_RE = /^(?:[ \t]*>[ \t]?)*/;

/** 列表层级的探针位置：引用前缀与行首缩进之后的第一个字符；空行返回 null。 */
function listProbe(state: EditorState, lineFrom: number, lineTo: number): number | null {
  const text = state.doc.sliceString(lineFrom, lineTo);
  let pos = QUOTE_PREFIX_RE.exec(text)?.[0].length ?? 0;
  while (pos < text.length && (text[pos] === " " || text[pos] === "\t")) pos += 1;
  return pos < text.length ? lineFrom + pos : null;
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

/** 找到包含 `pos` 的最近块级祖先（按 name 匹配）。 */
function enclosing(state: EditorState, pos: number, name: string): Node | null {
  let node: Node | null = editorModelOf(state).tree.resolveInner(pos, 1);
  for (; node; node = node.parent) {
    if (node.name === name) return node;
  }
  return null;
}

/**
 * 顶层块之间的空行（块分隔）。
 *
 * v0.12.5：块分隔的空行在渲染视图折叠为零高（`cm-ink-block-gap`），让一次 Enter
 * 只表现为一次换行 + 段距，而不是一整行空白——Word / Obsidian 的段间观感。
 * 数据层不变：磁盘仍是 `\n\n`，块身份、导出、内核零改动。
 *
 * 五条判据：
 * - 空行（CommonMark 的 blank line：仅空格 U+0020 与制表符）。**不用 `trim()`**：
 *   U+3000 全角空格、NBSP 是正文内容（Tab 缩进会写入 U+3000×2），trim 会把它们误当空行；
 * - **一串连续空行只折叠第一个**：一次 Enter 写出的规范块分隔折叠；在段首 / 段尾
 *   再按 Enter 追加的空行保留可见——空行可无限叠加（spec §3.1 / §3.5）；
 * - 源码模式与 `preserveRaw`（索引不可用时的降级呈现）保持原文，不折叠；
 * - **顶层**：空行不是任何块节点的内容——两侧最近节点都不得跨过该行。代码块、
 *   列表项、引用、表格、HTML / 公式块内部的空行是内容或结构，不能折叠。
 *
 * v0.12.16 拆成两半：`isCollapsibleGapLine` 只管「这一行**是不是**可折叠的块分隔」
 * （与光标无关，供 `blockGapCaret` 的光标守卫复用）；`isBlockGapLine` 再叠加
 * 「选区未触碰」——0 高行没有光标位置，万一光标落上去（程序化定位、编辑后恰好落在
 * 空行上）必须展开成看得见的行。
 */
export function isCollapsibleGapLine(
  state: EditorState,
  lineFrom: number,
  lineTo: number,
): boolean {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) return false;
  if (!/^[ \t]*$/.test(state.doc.sliceString(lineFrom, lineTo))) return false;
  // frontmatter 区间不参与正文排版（与 `classesFor` 同口径）：其中的空行是属性内容。
  const fm = state.field(dialectField, false)?.frontmatter ?? null;
  if (fm && lineFrom >= fm.from && lineFrom < fm.to) return false;
  // 只折叠连串空行的第一个（规范块分隔）。上一个文档行也是空行 → 这是用户追加的空行，
  // 必须看得见；每个空行都要显示（不再受「不叠加」守卫影响）。
  if (lineFrom > 0 && /^[ \t]*$/.test(state.doc.lineAt(lineFrom - 1).text)) return false;
  const tree = editorModelOf(state).tree;
  // 空行不是任何块节点的**内容**：两侧最近节点都不得跨过该行（`from <= lineFrom < to`）。
  // 只查父节点不够——loose list 的空行被 BulletList 整体包住、两侧父节点都是 Document，
  // 会被误判成顶层空行。`node.to > lineFrom` 是严格包含判据：紧邻的段落 / 列表在
  // 空行之前就结束，不算包含；跨过空行的 List / ListItem / FencedCode / Blockquote 算。
  const spanning = (node: Node) =>
    node.name !== "Document" && node.from <= lineFrom && node.to > lineFrom;
  return !spanning(tree.resolveInner(lineFrom, -1)) && !spanning(tree.resolveInner(lineTo, 1));
}

function isBlockGapLine(state: EditorState, lineFrom: number, lineTo: number): boolean {
  if (!isCollapsibleGapLine(state, lineFrom, lineTo)) return false;
  // 光标或选区触碰该行时展开（v0.12.16 起方向键不再落进来，这条只兜底程序化定位与
  // 编辑后恰好落在空行上的情况）。
  return !state.selection.ranges.some((r) => r.from <= lineTo && r.to >= lineFrom);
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
  const out: string[] = [];
  let node: Node | null = editorModelOf(state).tree.resolveInner(lineFrom, 1);
  let sawCode = false;
  for (; node; node = node.parent) {
    const cls = BLOCK_CLASS[node.name];
    if (cls) {
      // Setext 标题的下划线行不挂标题类：v0.7.0 S1 的标记显隐会整行隐藏下划线，
      // 留着标题类会多出一个空的大字号行；源码模式下也不该按标题排版。
      if (
        (node.name === "SetextHeading1" || node.name === "SetextHeading2") &&
        lineFrom > node.from
      ) {
        continue;
      }
      if (cls === "cm-ink-code") {
        if (sawCode) continue; // 只记一次
        sawCode = true;
      }
      out.push(cls);
    }
  }
  // 段落末行：段距 0.75em 落在这里（段内行之间不加）
  const para = enclosing(state, lineFrom, "Paragraph");
  if (para && para.to === lineTo) out.push("cm-ink-para-end");
  // 段落首行：段首缩进（v0.11.4）。`--paragraph-indent` 由设置面板的「段首缩进」开关
  // 写入（appearance.ts:213），此前**零 CSS 消费者**——开关是空操作。
  //
  // 判据用「包含 para.from 的那一行」而非 `para.from === lineFrom`：段落起点可能不在
  // 行首。**注意列表项首行仍拿不到本类**——`enclosing(state, lineFrom, "Paragraph")`
  // 从行首解析，命中的是列表标记而非 Paragraph，`para` 为 null。这是**有意的**：
  // 列表项已有标记缩进，再加段首缩进会双重缩进。`cm-ink-para-end` 用 `para.to ===
  // lineTo` 判据，末行能正常命中，故两者在列表项上不对称。
  if (para && state.doc.lineAt(para.from).from === lineFrom) {
    out.push("cm-ink-para-start");
  }
  // 代码块首/末行：圆角与内边距只给**内容**首末行。
  // v0.7.1 S4：围栏行（``` 与 info string）由 markerHide 整行折叠、不留下空行，
  // 因此首/末样式必须落到内容行；围栏行本身不挂任何排版类。
  if (sawCode) {
    const fenced = enclosing(state, lineFrom, "FencedCode");
    const code = fenced ?? enclosing(state, lineFrom, "CodeBlock");
    if (code) {
      const doc = state.doc;
      const line = doc.lineAt(lineFrom);
      if (fenced && FENCE_RE.test(line.text)) return { classes: [], style: null };
      if (fenced) {
        const open = doc.lineAt(fenced.from);
        const close = doc.lineAt(Math.max(fenced.from, fenced.to - 1));
        const closed = close.number > open.number && FENCE_RE.test(close.text);
        const firstContent = open.number + 1;
        const lastContent = closed ? close.number - 1 : close.number;
        if (line.number === firstContent) out.push("cm-ink-code-first");
        if (line.number === lastContent) out.push("cm-ink-code-last");
      } else {
        if (code.from === lineFrom) out.push("cm-ink-code-first");
        if (code.to === lineTo) out.push("cm-ink-code-last");
      }
    }
  }
  /*
   * 列表标记列（v0.11.20，ADR-0039）：`--li-depth` 决定 `.cm-ink-li` 的左内边距
   * （每层 1.5em），标记列由符号 / 编号 widget 占据。续行在渲染模式恒为 depth
   * （行首缩进由 markerHide 隐去）。
   *
   * 标记显形时（光标在该项内且本行是该项首行 / 源码模式 / `preserveRaw`）不占标记列：
   * 加 `cm-ink-li-shown` 类，CSS 的 `padding-left` 整条让给基础主题，由源码缩进与标记
   * 本身占位。
   *
   * 层级从「引用前缀与行首缩进之后」的第一个字符解析：引用块里的列表从行首解析会先
   * 命中 QuoteMark（它不是 ListItem 的后代），层级会漏算。
   */
  let style: string | null = null;
  const probe = listProbe(state, lineFrom, lineTo);
  if (probe !== null) {
    let liDepth = 0;
    let nearest: Node | null = null;
    for (let a: Node | null = editorModelOf(state).tree.resolveInner(probe, 1); a; a = a.parent) {
      if (a.name === "ListItem") {
        liDepth += 1;
        if (!nearest) nearest = a;
      }
    }
    const item = nearest;
    if (item) {
      const doc = state.doc;
      const first = doc.lineAt(item.from).number === doc.lineAt(lineFrom).number;
      const shown =
        state.facet(sourceMode) ||
        state.facet(preserveRaw) ||
        (first && state.selection.ranges.some((r) => r.from < item.to && r.to > item.from));
      if (shown) out.push("cm-ink-li-shown");
      else style = `--li-depth: ${liDepth}`;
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
