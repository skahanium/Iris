// Tab / Shift+Tab 缩进（v0.11.20，ADR-0039）。
//
// 两种语义，按光标所在结构分派：
// - 列表项：按 Markdown 层级嵌套 / 退层（半角空格）。结构（上一项 / 父项）读语法树，
//   列号按行文本算——口径镜像 `@lezer/markdown` 的 `getListIndent`（内容列 = 标记宽 +
//   标记后空白；空白 ≥ 标记宽 + 5 或空项时按 1 计），保证「缩进到上一项内容列」与解析器
//   的嵌套判据一致。多行列表项的**续行**跟着标记行平移同样的列数，保持项内相对缩进。
// - 普通段落：行首加 / 减**两个全角空格**（U+3000×2）——中文排版的「缩进两个汉字」。
//   不能用半角空格：行首 4 个及以上半角空格会把段落变成缩进代码块（CommonMark），
//   而两个汉字宽需要 8 个半角空格。全角空格是正文内容，解析器不当作缩进，导出（docx /
//   PDF）也会保留，视觉与导出都正好两个汉字。
//
// 作用范围：无选区时作用于光标所在的**整个块**（段落全部源行 / 列表项含续行）；
// 有选区时按选区逐行。
//
// 边界：
// - 列表项无上一项时：顶层列表的首项按缩进单位缩进、上限 3 列（CommonMark：列表项相对
//   容器基列最多 3 列，再深即缩进代码块）；嵌套列表的首项已是外层项的子项，不动。
// - 不改写有序列表的源序号：渲染编号按起始号连续计算，导出由 Pandoc 按首项起始号处理。
// - 组合输入期间与只读态不响应；无变化也吞掉按键（焦点遍历走 `defaultKeymap` 的 Ctrl-m）。
// - 围栏 / 缩进代码块内走 `indentMore` / `indentLess`（纯文本缩进）。
// - frontmatter 内不缩进（YAML 缩进有语义）；纯空白行不缩进（不留行尾空白）。

import { indentLess, indentMore } from "@codemirror/commands";
import { getIndentUnit } from "@codemirror/language";
import { Prec, type ChangeSpec, type EditorState, type Line } from "@codemirror/state";
import { keymap, type EditorView } from "@codemirror/view";
import { frontmatterRangeOf } from "./frontmatterFold";
import { editorModelOf, type EditorModel } from "./editorModel";

/** 语法树节点类型：从 syntaxTree 推断，不引 `@lezer/common`（isolated 下非直接依赖不可解析）。 */
type SyntaxNode = ReturnType<EditorModel["tree"]["resolveInner"]>;
type Tree = EditorModel["tree"];

/** 引用块前缀（`>` 链，含其前导空白与每个 `>` 后的一个空格）；缩进从它之后算起。 */
const QUOTE_PREFIX_RE = /^(?:[ \t]*>[ \t]?)*/;
/** 列表标记与其后的空白。 */
const MARKER_RE = /^([-*+]|\d{1,9}[.)])([ \t]*)/;
/** CommonMark：列表项相对容器基列最多缩进 3 列，再深就是缩进代码块。 */
const MAX_ITEM_INDENT = 3;
/** 普通段落的缩进单位：两个全角空格（两个汉字宽；半角空格会把段落变成缩进代码块）。 */
const PROSE_INDENT = "\u3000\u3000";

interface ItemStart {
  item: SyntaxNode;
  /** 标记起点（行内列）。 */
  col: number;
  /** 标记宽度（字符数）。 */
  width: number;
  /** 标记后空白宽度；标记后无正文（空项）为 -1。 */
  gap: number;
}

/**
 * 本行是否以列表项开头（语法树判定）。是则返回该项与标记几何（列号相对行首）。
 * 文本像列表但语法树不认（代码块 / HTML 块 / 表格里的行）一律返回 null。
 */
function itemStartAt(state: EditorState, tree: Tree, line: Line): ItemStart | null {
  const text = line.text;
  let col = QUOTE_PREFIX_RE.exec(text)?.[0].length ?? 0;
  while (col < text.length && (text[col] === " " || text[col] === "\t")) col += 1;
  const m = col < text.length ? MARKER_RE.exec(text.slice(col)) : null;
  if (!m) return null;
  const node = tree.resolveInner(line.from + col, 1);
  if (node.name !== "ListMark") return null;
  const item = node.parent;
  if (!item || item.name !== "ListItem") return null;
  if (state.doc.lineAt(item.from).number !== line.number) return null;
  const gapText = m[2];
  const hasContent = gapText.length < text.length - col - m[1].length;
  return { item, col, width: m[1].length, gap: hasContent ? gapText.length : -1 };
}

/** 某列表项的缩进列与内容列（相对该行引用前缀之后；供「缩进到上一项内容列」用）。 */
function itemColumns(
  state: EditorState,
  tree: Tree,
  item: SyntaxNode,
): { indent: number; content: number } | null {
  const line = state.doc.lineAt(item.from);
  const start = itemStartAt(state, tree, line);
  if (!start) return null;
  const prefix = QUOTE_PREFIX_RE.exec(line.text)?.[0].length ?? 0;
  const indent = start.col - prefix;
  const gap = start.gap < 0 || start.gap >= start.width + 5 ? 1 : start.gap;
  return { indent, content: indent + start.width + gap };
}

/** 列表里本项的上一兄弟项。 */
function prevSiblingItem(item: SyntaxNode): SyntaxNode | null {
  const prev = item.prevSibling;
  return prev && prev.name === "ListItem" ? prev : null;
}

/** 列表的父列表项（列表嵌套在某个列表项里时）；顶层列表返回 null。 */
function parentItem(item: SyntaxNode): SyntaxNode | null {
  const parent = item.parent?.parent;
  return parent && parent.name === "ListItem" ? parent : null;
}

/** 最近的祖先列表项（列表直接嵌套，或隔着引用块嵌套）；顶层列表返回 null。 */
function enclosingItem(item: SyntaxNode): SyntaxNode | null {
  for (let a = item.parent?.parent; a; a = a.parent) {
    if (a.name === "ListItem") return a;
  }
  return null;
}

/** 所在列表首项的缩进列（列表的基列）。 */
function listBaseIndent(state: EditorState, tree: Tree, item: SyntaxNode, fallback: number): number {
  const first = item.parent?.firstChild;
  if (!first || first.name !== "ListItem") return fallback;
  return itemColumns(state, tree, first)?.indent ?? fallback;
}

/** 选区覆盖的行（多光标去重；非空选区止于行首时不含那一行）。 */
function selectedLines(state: EditorState): Line[] {
  const seen = new Set<number>();
  const out: Line[] = [];
  for (const r of state.selection.ranges) {
    const end = !r.empty && r.to === state.doc.lineAt(r.to).from ? r.to - 1 : r.to;
    const first = state.doc.lineAt(r.from);
    const last = state.doc.lineAt(Math.max(r.from, end));
    for (let n = first.number; n <= last.number; n += 1) {
      if (seen.has(n)) continue;
      seen.add(n);
      out.push(state.doc.line(n));
    }
  }
  return out;
}

/** 节点覆盖的行（首行到末行）。 */
function linesOfNode(state: EditorState, node: SyntaxNode): Line[] {
  const first = state.doc.lineAt(node.from);
  const last = state.doc.lineAt(Math.max(node.from, node.to - 1));
  const out: Line[] = [];
  for (let n = first.number; n <= last.number; n += 1) out.push(state.doc.line(n));
  return out;
}

/** 光标所在位置是否在围栏 / 缩进代码块里。 */
function inCode(tree: Tree, pos: number): boolean {
  for (let a: SyntaxNode | null = tree.resolveInner(pos, 1); a; a = a.parent) {
    if (a.name === "FencedCode" || a.name === "CodeBlock") return true;
  }
  return false;
}

/** 行首的引用前缀长度（缩进与标记都从它之后算起）。 */
function quotePrefixLength(line: Line): number {
  return QUOTE_PREFIX_RE.exec(line.text)?.[0].length ?? 0;
}

/** 行首半角缩进长度。 */
function asciiIndentAt(line: Line, prefix: number): number {
  let col = prefix;
  while (col < line.text.length && (line.text[col] === " " || line.text[col] === "\t")) col += 1;
  return col - prefix;
}

/** 段落行首已有的全角缩进长度（U+3000 的个数，最多 2）。 */
function fullWidthIndentAt(line: Line, prefix: number): number {
  let n = 0;
  while (n < 2 && line.text[prefix + n] === "\u3000") n += 1;
  return n;
}

/** 普通段落的缩进 / 取消缩进（整行：两个全角空格）。 */
function proseChanges(line: Line, outdent: boolean): ChangeSpec | null {
  const prefix = quotePrefixLength(line);
  if (outdent) {
    // 先退全角空格（可能是 Tab 加的 2 个，也可能是手打的 1 个）；没有则退最多 2 个半角空格
    const full = fullWidthIndentAt(line, prefix);
    if (full > 0) {
      return { from: line.from + prefix, to: line.from + prefix + full, insert: "" };
    }
    const ascii = asciiIndentAt(line, prefix);
    const cut = Math.min(2, ascii);
    if (cut === 0) return null;
    return { from: line.from + prefix, to: line.from + prefix + cut, insert: "" };
  }
  if (prefix >= line.text.length) return null; // 纯空白行：不留行尾空白
  return { from: line.from + prefix, insert: PROSE_INDENT };
}

/** 列表项缩进 / 退层：标记行移到目标列，续行同步平移同样的列数。 */
function itemChanges(
  state: EditorState,
  tree: Tree,
  item: SyntaxNode,
  delta: number,
): ChangeSpec[] {
  if (delta === 0) return [];
  const out: ChangeSpec[] = [];
  const first = state.doc.lineAt(item.from);
  const indent = itemColumns(state, tree, item)?.indent ?? 0;
  out.push({
    from: first.from + quotePrefixLength(first),
    to: first.from + quotePrefixLength(first) + indent,
    insert: " ".repeat(Math.max(0, indent + delta)),
  });
  // 续行（含项内空行以外的行）：保持项内相对缩进，跟着平移
  const last = state.doc.lineAt(Math.max(item.from, item.to - 1));
  for (let n = first.number + 1; n <= last.number; n += 1) {
    const line = state.doc.line(n);
    if (line.from >= item.to) break;
    const prefix = quotePrefixLength(line);
    if (prefix >= line.text.length) continue; // 空行 / 纯引用前缀行
    const cur = asciiIndentAt(line, prefix);
    const next = Math.max(0, cur + delta);
    if (next === cur) continue;
    out.push({
      from: line.from + prefix,
      to: line.from + prefix + cur,
      insert: " ".repeat(next),
    });
  }
  return out;
}

/** 列表项缩进 / 退层的目标位移（列）。 */
function itemDelta(state: EditorState, tree: Tree, item: SyntaxNode, outdent: boolean): number {
  const columns = itemColumns(state, tree, item);
  if (!columns) return 0;
  const { indent } = columns;
  const unit = getIndentUnit(state);
  let target: number;
  if (outdent) {
    const parent = parentItem(item);
    if (parent) {
      // 退到父项标记列：成为父项的同级
      target = itemColumns(state, tree, parent)?.indent ?? Math.max(0, indent - unit);
    } else {
      // 顶层项：退到所在列表的基列
      target = listBaseIndent(state, tree, item, 0);
    }
  } else {
    const prev = prevSiblingItem(item);
    if (prev) {
      // 缩进到上一兄弟项的内容列：成为它的子项；已是子项（缩进 ≥ 内容列）则不动
      target = itemColumns(state, tree, prev)?.content ?? indent + unit;
    } else if (enclosingItem(item)) {
      // 嵌套列表的首项：已经是外层项的子项，没有更深的可嵌套对象
      target = indent;
    } else {
      // 顶层列表的首项：按单位缩进，上限 MAX_ITEM_INDENT（再深就成了缩进代码块）
      target = Math.min(indent + unit, MAX_ITEM_INDENT);
    }
  }
  return target - indent;
}

/**
 * 光标所在块：最近的列表项，否则最近的段落（无段落则取当前行）。
 *
 * v0.15.0（M-10）：先做**正向**探针（`side = 1`：`start <= pos < end`）再退回反向探针。
 * 旧实现只用 `resolveInner(pos, -1)`（`start < pos <= end`），光标在段首（offset 0）时
 * 段落起点恰等于 pos，正向区间不成立 → 只拿到当前行，Tab 只缩进首行；正向探针把
 * `Paragraph.from === pos` 的整段（含全部源行）纳入作用范围（spec §3.1「作用范围」）。
 */
function blockAt(
  state: EditorState,
  tree: Tree,
  pos: number,
): { item: SyntaxNode } | { lines: Line[] } {
  for (const side of [1, -1] as const) {
    for (let a: SyntaxNode | null = tree.resolveInner(pos, side); a; a = a.parent) {
      if (a.name === "ListItem") return { item: a };
    }
    for (let a: SyntaxNode | null = tree.resolveInner(pos, side); a; a = a.parent) {
      if (a.name === "Paragraph") return { lines: linesOfNode(state, a) };
    }
  }
  const line = state.doc.lineAt(pos);
  const start = itemStartAt(state, tree, line);
  return start ? { item: start.item } : { lines: [line] };
}

function run(view: EditorView, outdent: boolean): boolean {
  if (view.composing) return false;
  const state = view.state;
  if (state.readOnly) return false;
  const tree = editorModelOf(state).tree;
  const head = state.selection.main.head;
  if (inCode(tree, head)) {
    return outdent ? indentLess(view) : indentMore(view);
  }
  const fm = frontmatterRangeOf(state);
  const inFrontmatter = (line: Line) => !!fm && line.from >= fm.from && line.from < fm.to;
  const changes: ChangeSpec[] = [];

  if (state.selection.main.empty) {
    // 无选区：作用于光标所在的整个块
    const block = blockAt(state, tree, head);
    if ("item" in block) {
      const delta = itemDelta(state, tree, block.item, outdent);
      if (delta !== 0) changes.push(...itemChanges(state, tree, block.item, delta));
    } else {
      for (const line of block.lines) {
        if (inFrontmatter(line)) continue;
        const change = proseChanges(line, outdent);
        if (change) changes.push(change);
      }
    }
  } else {
    // 有选区：按选区逐行
    for (const line of selectedLines(state)) {
      if (inFrontmatter(line)) continue;
      const start = itemStartAt(state, tree, line);
      if (start) {
        const delta = itemDelta(state, tree, start.item, outdent);
        if (delta !== 0) changes.push(...itemChanges(state, tree, start.item, delta));
        continue;
      }
      const change = proseChanges(line, outdent);
      if (change) changes.push(change);
    }
  }

  // 无变化也吞掉按键，避免焦点跳出编辑器。
  if (changes.length === 0) return true;
  view.dispatch(state.update({ changes, userEvent: outdent ? "delete.dedent" : "input.indent" }));
  return true;
}

/** Tab：列表项缩进到上一兄弟项的内容列（成为其子项）；普通段落行首加两个全角空格。 */
export function indentMarkdown(view: EditorView): boolean {
  return run(view, false);
}

/** Shift+Tab：列表项退到父项标记列（成为父项的同级）；普通段落行首退两个全角空格。 */
export function outdentMarkdown(view: EditorView): boolean {
  return run(view, true);
}

/**
 * Tab / Shift+Tab 与 ⌘] / ⌘[（`defaultKeymap` 的纯文本缩进）统一走列表层级语义。
 * `Prec.high`：盖过 `defaultKeymap` 里的 `Mod-]` / `Mod-[`；不与 `blockIds` 的
 * `Prec.highest`（Enter / Backspace）或 `markdownKeymap`（`Prec.high`，同为 Enter /
 * Backspace）冲突。
 */
export const listIndentKeymap = Prec.high(
  keymap.of([
    { key: "Tab", run: indentMarkdown, shift: outdentMarkdown },
    { key: "Mod-]", run: indentMarkdown },
    { key: "Mod-[", run: outdentMarkdown },
  ]),
);
