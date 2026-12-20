// 块身份的受控键位命令（CM6 视图层）：受控 Enter（写块分隔）与受控 Backspace（删块分隔）。
// 由 blockIds.ts 门面 re-export 既有导出，对外路径不变。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { completionStatus } from "@codemirror/autocomplete";
import { imeGraceActive } from "../shared/ime";
import { buildEditorModel, editorModelField } from "./editorModel";
import { findTerminalId } from "./blockScan";
import { caretAfterText } from "./blockIdReconcile";

type SyntaxContext = {
  /** 列表 / 引用 / 表格 / 代码 / HTML —— 块分隔与并列语义交给默认键位。 */
  mergeable: boolean;
  paragraph: boolean;
  heading: boolean;
};

/** 容器构造（IR id）：出现即 `inMergeableContext`。 */
const MERGEABLE_IDS: ReadonlySet<string> = new Set([
  "code_fenced",
  "code_indented",
  "table",
  "html_table",
  "html_block",
  "blockquote",
  "list_bullet",
  "list_ordered",
  "task_list",
]);

/**
 * 光标位置的块上下文（B2：从 IR constructs 读，不再 resolve 语法树）。
 * side 口径对齐旧 `resolveInner(pos, side)`：-1 取 `start < pos <= end`，1 取
 * `start <= pos < end`。
 */
function syntaxContext(state: EditorState, pos: number, side: -1 | 1 = -1): SyntaxContext {
  const model = state.field(editorModelField, false) ?? buildEditorModel(state.doc.toString());
  let mergeable = false;
  let paragraph = false;
  let heading = false;
  for (const c of model.syntax.constructs) {
    const startsBefore = side === 1 ? c.start_utf16 <= pos : c.start_utf16 < pos;
    const endsAfter = side === 1 ? c.end_utf16 > pos : c.end_utf16 >= pos;
    if (!startsBefore || !endsAfter) continue;
    if (MERGEABLE_IDS.has(c.id)) mergeable = true;
    else if (c.id === "paragraph") paragraph = true;
    else if (c.id === "heading_atx" || c.id === "heading_setext") heading = true;
  }
  return { mergeable, paragraph, heading };
}


/** 受控 Enter：普通段落/标题写入块分隔（空行），列表/引用/代码交给默认命令。 */
/**
 * 从 `pos` 起跳过空白（空格 / 制表符 / 换行），返回下一段内容的起点与跳过的换行数。
 *
 * 光标在行尾时后面已经有一个换行（行终止符）；所有插入都先用本函数数出缺口里已有的
 * 换行，再补到「至少一个空行」——没有空行时补到两个换行；已有一个空行时也再补一个
 * （空行可无限叠加，v0.12.5 走查修订）。v0.11.20 之前无条件插 `\n\n`，行尾会叠出
 * 两个空行——那是当时修复的缺陷。
 */
function gapAfter(state: EditorState, pos: number): { next: number; newlines: number } {
  const doc = state.doc;
  let i = pos;
  let newlines = 0;
  while (i < doc.length) {
    const ch = doc.sliceString(i, i + 1);
    if (ch === "\n") {
      newlines += 1;
      i += 1;
      continue;
    }
    if (ch === " " || ch === "\t" || ch === "\r") {
      i += 1;
      continue;
    }
    break;
  }
  return { next: i, newlines };
}

/** `pos` 之前到上一段内容之间已有的换行数（跨过空行与行首空白）。 */
function newlinesBefore(state: EditorState, pos: number): number {
  const doc = state.doc;
  let i = pos;
  let newlines = 0;
  while (i > 0) {
    const ch = doc.sliceString(i - 1, i);
    if (ch === "\n") {
      newlines += 1;
      i -= 1;
      continue;
    }
    if (ch === " " || ch === "\t" || ch === "\r") {
      i -= 1;
      continue;
    }
    break;
  }
  return newlines;
}

export function insertBlockBreak(view: EditorView): boolean {
  const { state } = view;
  if (view.composing || imeGraceActive()) return false;
  // 补全弹层 active/pending 时，Enter 归补全，不拆块。
  if (completionStatus(state) !== null) return false;
  if (state.facet(EditorState.readOnly)) return false;
  const sel = state.selection.main;
  if (!sel.empty) {
    // 选区 Enter 也遵守 §3.1：普通段落/ATX 标题替换为块分隔，不退化成单换行。
    const ctxForSelection = syntaxContext(state, sel.head, -1);
    if (ctxForSelection.mergeable) return false;
    if (!ctxForSelection.paragraph && !ctxForSelection.heading) return false;
    // 选区止于行尾时，把其后的空白（换行与空格）一并并入替换区间：否则插入的 `\n\n`
    // 会叠加在既有换行之后，得到两个空行（与行内 Enter 同一缺陷）。
    let to = sel.to;
    if (to === state.doc.lineAt(to).to) to = gapAfter(state, to).next;
    view.dispatch({
      changes: { from: sel.from, to, insert: "\n\n" },
      selection: { anchor: sel.from + 2 },
      userEvent: "input",
      scrollIntoView: true,
    });
    return true;
  }
  const line = state.doc.lineAt(sel.head);
  // 行首光标用行首字符 + 正向偏置做上下文（`line.from + 1` 在单字符行会落到行尾 / 文档末，
  // resolveInner 只给 Document，块分隔会被误判成「不在段落里」而退回默认 Enter）。
  const atLineStart = sel.head === line.from && line.length > 0;
  const ctx = syntaxContext(state, atLineStart ? line.from : sel.head, atLineStart ? 1 : -1);
  if (ctx.mergeable) return false;
  const inParagraph = ctx.paragraph;
  const inHeading = ctx.heading;
  if (!inParagraph && !inHeading) return false;

  let from = sel.head;
  while (from > line.from && /[ \t]/.test(state.doc.sliceString(from - 1, from))) from -= 1;
  // 拆分点两侧的空白归块间分隔，避免第二块以空格开头。
  let to = sel.head;
  while (to < line.to && /[ \t]/.test(state.doc.sliceString(to, to + 1))) to += 1;

  // 块分隔 = 一个空行（两个换行）。三种光标位置，目标都是「光标所在处至少一个空行」：
  // - 光标在行首：分隔落在光标**之前**，数上面的换行；
  // - 光标在行尾：数下面的换行；
  // - 光标在行内：插两个换行 = 一个空行，光标落在右半段开头。
  // 已有空行时**再补一个换行，不再吞键**——空行可无限叠加（v0.12.5 修订：此前
  // before>=2 / gap.newlines>=2 会 return true 却什么都不插）。渲染层只把一串连续空行
  // 里的第一个折叠为规范分隔（typography.ts::isBlockGapLine），其余空行照常可见。
  if (sel.head === line.from) {
    const before = newlinesBefore(state, line.from);
    const insert = "\n".repeat(Math.max(1, 2 - before));
    view.dispatch({
      changes: { from: line.from, to: line.from, insert },
      selection: { anchor: line.from + insert.length },
      userEvent: "input",
      scrollIntoView: true,
    });
    return true;
  }

  const gap = gapAfter(state, to);
  const insert = "\n".repeat(Math.max(1, 2 - gap.newlines));
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: gap.next + insert.length },
    userEvent: "input",
    scrollIntoView: true,
  });
  return true;
}

/** 受控 Backspace：块首删除块分隔（空行），保留前块 ID；其余交给默认命令。 */
export function mergeBlockBackward(view: EditorView): boolean {
  const { state } = view;
  if (view.composing || imeGraceActive()) return false;
  if (completionStatus(state) !== null) return false;
  if (state.facet(EditorState.readOnly)) return false;
  const sel = state.selection.main;
  if (!sel.empty) return false;
  const line = state.doc.lineAt(sel.head);
  if (sel.head !== line.from || line.number <= 1) return false;

  const ctx =
    line.length > 0
      ? syntaxContext(state, line.from + 1, 1)
      : syntaxContext(state, line.from, 1);
  if (ctx.mergeable || !ctx.paragraph) return false;

  let prevNumber = line.number - 1;
  while (prevNumber >= 1 && state.doc.line(prevNumber).text.trim() === "") prevNumber -= 1;
  if (prevNumber < 1) return false;
  if (prevNumber === line.number - 1) return false; // 软换行，默认命令合并行
  const prev = state.doc.line(prevNumber);
  const prevCtx = syntaxContext(state, prev.to);
  if (prevCtx.mergeable || !prevCtx.paragraph) return false;

  const prevId = findTerminalId(prev.text);
  const caretHint = prevId ? prev.text.slice(0, prevId.start) : prev.text;
  view.dispatch({
    changes: { from: prev.to, to: line.from, insert: "" },
    selection: { anchor: prev.to },
    annotations: caretAfterText.of(caretHint),
    userEvent: "delete.backward",
    scrollIntoView: true,
  });
  return true;
}
