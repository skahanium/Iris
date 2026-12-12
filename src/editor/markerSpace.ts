// 行首块标记后的全角空格输入辅助（v0.11.20，ADR-0039）。
//
// CommonMark 只认 ASCII 空格 / 制表符作块标记分隔（Lezer 的 `space()` = 32/9/10/13；
// comrak 同），而中文输入法按空格键得到全角空格 U+3000——于是 `+<U+3000>x` /
// `1.<U+3000>x` / `#<U+3000>标题` 整行成为普通段落（注释里不写真的全角空格：
// ESLint `no-irregular-whitespace` 会拦）。输入辅助把「行首块标记之后紧跟输入的全角空格」
// 换成半角空格。
//
// 不是方言扩展：磁盘形态不变（仍是标准 CommonMark / GFM），内核与导出零改动。
// 边界：组合事务期间不重写（§3.1「输入法」条）；围栏 / 缩进代码块与 frontmatter 内不处理；
// 粘贴不处理（`inputHandler` 只在 DOM 输入变更路径上被调用）；标记之前的行首全角空格不处理。

import { syntaxTree } from "@codemirror/language";
import { EditorView } from "@codemirror/view";
import { frontmatterRangeOf } from "./frontmatterFold";

const FULLWIDTH_SPACE = "\u3000";

/** 语法树节点类型：从 syntaxTree 推断，不引 `@lezer/common`（isolated 下非直接依赖不可解析）。 */
type SyntaxNode = ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]>;

/**
 * 行首块标记（可带引用前缀与缩进）：ATX 标题、无序 / 有序列表标记、引用。
 * 末尾的 `>` 覆盖「只有引用前缀、后面还没有内容」的行（`>` / `> >` / `  >`）。
 */
const BLOCK_MARKER_RE = /^(?:[ \t]*>[ \t]?)*[ \t]*(?:#{1,6}|[-*+]|\d{1,9}[.)]|>)$/;

/**
 * 纯函数：行首到插入点之前的文本 `lineBefore` + 本次插入的 `text` → 应替换成的文本；
 * 不该替换时返回 null。
 */
export function markerSpaceReplacement(lineBefore: string, text: string): string | null {
  if (text !== FULLWIDTH_SPACE) return null;
  return BLOCK_MARKER_RE.test(lineBefore) ? " " : null;
}

/**
 * `EditorView.inputHandler`：返回 true 表示已自行处理本次输入。
 *
 * 调用时机在 DOM 变更**写入状态之前**（`from` / `to` 是当前状态里的位置），组合输入期间
 * 也会被调用——因此先看 `view.composing`，组合事务一律不重写。
 */
export function markerSpaceHandler(
  view: EditorView,
  from: number,
  to: number,
  text: string,
): boolean {
  if (view.composing || from !== to) return false;
  const state = view.state;
  const line = state.doc.lineAt(from);
  const replacement = markerSpaceReplacement(state.doc.sliceString(line.from, from), text);
  if (replacement === null) return false;
  const fm = frontmatterRangeOf(state);
  if (fm && from >= fm.from && from < fm.to) return false;
  for (let a: SyntaxNode | null = syntaxTree(state).resolveInner(from, -1); a; a = a.parent) {
    if (a.name === "FencedCode" || a.name === "CodeBlock") return false;
  }
  view.dispatch(
    state.update({ changes: { from, to, insert: replacement }, userEvent: "input.type" }),
  );
  return true;
}
