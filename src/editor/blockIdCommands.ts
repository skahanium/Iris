// 块身份的受控键位命令（CM6 视图层）：受控 Enter（写块分隔）、受控 Shift+Enter（写段内
// 单换行）与受控 Backspace（删块分隔）。由 blockIds.ts 门面 re-export 既有导出，对外路径不变。
//
// 契约（spec §3.1「拆分 / 合并」，v0.54）：
// - `Enter` 写块分隔（一个空行 `\n\n`）：普通段落与 ATX 标题适用；光标前后已有空行时
//   不吞键，再按一次再写入一个换行——空行可无限叠加；
// - `Shift+Enter` 写段内单换行 `\n`（`soft_break`：不产生新块、不产生段距，仍属同一块）；
//   有选区时以单个换行替换选区；
// - **空行**只由 ASCII 空格（U+0020）与制表符组成；`U+3000` 全角空格与 `NBSP` 属于正文；
// - **块首 Backspace** 删除块前紧邻的**一个**空行，不跨越正文行；连续多空行时按一次只
//   减少一个空行。只剩规范单空行时：段落、ATX 标题、Setext 标题等文本块并入前块并保留
//   前块 ID；列表、引用、代码按各自的 Markdown 语义处理。段落内的单换行处按 Backspace
//   由默认命令合并为一行，不是块合并。

import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { completionStatus } from "@codemirror/autocomplete";
import { imeGraceActive } from "../shared/ime";
import { buildEditorModel, editorModelField } from "./editorModel";
import { findTerminalId } from "./blockScan";
import { caretAfterText } from "./blockIdReconcile";
import { isBlankLine } from "./blankLine";

type SyntaxContext = {
  /** 列表 / 引用 / 表格 / 代码 / HTML —— 块分隔与并列语义交给默认键位。 */
  mergeable: boolean;
  paragraph: boolean;
  heading: boolean;
  /** 当前块的 ATX / Setext 标题（段落为 null）。 */
  headingKind: "heading_atx" | "heading_setext" | null;
  /** 当前文本块（段落 / 标题）覆盖的行数；不在文本块里为 0。 */
  blockLines: number;
  /** 当前文本块的终点（不含行尾换行）；不在文本块里为 -1。 */
  blockTo: number;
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

/** 文本块构造（spec §2.3：块 = 段落 / 标题）。 */
const TEXT_IDS: ReadonlySet<string> = new Set([
  "paragraph",
  "heading_atx",
  "heading_setext",
]);

/**
 * 光标位置的块上下文（B2：从 IR constructs 读，不再 resolve 语法树）。
 * side 口径对齐旧 `resolveInner(pos, side)`：-1 取 `start < pos <= end`，1 取
 * `start <= pos < end`。
 *
 * v0.15.0（M-09①）：行首探针必须用 `line.from` + `side=1`——旧实现探 `line.from + 1`，
 * 单字符行（`甲\n\n乙` 的 `乙`）会落到行尾 / 文档末，段落构造 `end > pos` 不成立，
 * 块合并被误判成「不在段落里」而退回默认命令（只删一个换行、块不合并）。
 */
function syntaxContext(state: EditorState, pos: number, side: -1 | 1 = -1): SyntaxContext {
  const model = state.field(editorModelField, false) ?? buildEditorModel(state.doc.toString());
  let mergeable = false;
  let paragraph = false;
  let heading = false;
  let headingKind: SyntaxContext["headingKind"] = null;
  let blockTo = -1;
  for (const c of model.syntax.constructs) {
    const startsBefore = side === 1 ? c.start_utf16 <= pos : c.start_utf16 < pos;
    const endsAfter = side === 1 ? c.end_utf16 > pos : c.end_utf16 >= pos;
    if (!startsBefore || !endsAfter) continue;
    if (MERGEABLE_IDS.has(c.id)) mergeable = true;
    else if (TEXT_IDS.has(c.id)) {
      if (c.id === "paragraph") paragraph = true;
      else {
        heading = true;
        headingKind = c.id === "heading_setext" ? "heading_setext" : "heading_atx";
      }
      if (c.end_utf16 > blockTo) blockTo = c.end_utf16;
    }
  }
  const doc = state.doc;
  const blockLines =
    blockTo < 0
      ? 0
      : doc.lineAt(Math.max(0, blockTo - 1)).number - doc.lineAt(pos).number + 1;
  return { mergeable, paragraph, heading, headingKind, blockLines, blockTo };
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

/** 键位前置守卫：组合输入 / 补全弹层 / 只读态一律交回默认键位。 */
function guarded(view: EditorView): boolean {
  const { state } = view;
  if (view.composing || imeGraceActive()) return false;
  if (completionStatus(state) !== null) return false;
  if (state.facet(EditorState.readOnly)) return false;
  return true;
}

export function insertBlockBreak(view: EditorView): boolean {
  const { state } = view;
  if (!guarded(view)) return false;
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
  // 行首光标用行首 + 正向偏置做上下文（`line.from + 1` 在单字符行会落到行尾 / 文档末，
  // 块分隔会被误判成「不在段落里」而退回默认 Enter）。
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

/**
 * 受控 Shift+Enter：写段内单换行 `\n`（`soft_break`）——不产生新块、不产生段距，仍属
 * 同一块；有选区时以单个换行替换选区（spec §3.1「拆分 / 合并」）。
 *
 * 不用 `defaultKeymap` 的 `insertNewlineAndIndent`：那条会按 indentService / 当前行缩进
 * 补缩进（列表续行、代码块内还有各自的语义），而段内换行的契约是**恰好一个换行**。
 * 列表 / 引用 / 代码 / 表格 / HTML 容器内仍交回默认键位（沿用 Markdown 编辑语义）。
 */
export function insertSoftBreak(view: EditorView): boolean {
  const { state } = view;
  if (!guarded(view)) return false;
  const sel = state.selection.main;
  if (!sel.empty) {
    const ctx = syntaxContext(state, sel.head, -1);
    if (ctx.mergeable) return false;
    if (!ctx.paragraph && !ctx.heading) return false;
    view.dispatch({
      changes: { from: sel.from, to: sel.to, insert: "\n" },
      selection: { anchor: sel.from + 1 },
      userEvent: "input",
      scrollIntoView: true,
    });
    return true;
  }
  const line = state.doc.lineAt(sel.head);
  const atLineStart = sel.head === line.from && line.length > 0;
  const ctx = syntaxContext(state, atLineStart ? line.from : sel.head, atLineStart ? 1 : -1);
  if (ctx.mergeable) return false;
  if (!ctx.paragraph && !ctx.heading) return false;
  view.dispatch({
    changes: { from: sel.head, to: sel.head, insert: "\n" },
    selection: { anchor: sel.head + 1 },
    userEvent: "input",
    scrollIntoView: true,
  });
  return true;
}

/** 受控 Backspace：块首删除块前紧邻的**一个**空行；只剩规范单空行时文本块并入前块。 */
export function mergeBlockBackward(view: EditorView): boolean {
  const { state } = view;
  if (!guarded(view)) return false;
  const sel = state.selection.main;
  if (!sel.empty) return false;
  const doc = state.doc;
  const line = doc.lineAt(sel.head);
  if (sel.head !== line.from || line.number <= 1) return false;

  // 当前块：行首 + 正向偏置（单字符行不再越界，M-09①）。
  const ctx = syntaxContext(state, line.from, 1);
  if (ctx.mergeable) return false;
  const curIsText = ctx.paragraph || ctx.heading;
  if (!curIsText) return false;

  // 上方紧邻的连续空行：只认 ASCII 空白——全角空格 / NBSP 行是正文（M-03），按一次
  // Backspace 只能由默认命令合并相邻两行，不得吞掉正文行。
  const adjacent = doc.line(line.number - 1);
  if (!isBlankLine(adjacent.text)) return false; // 段内软换行 → 默认命令合并为一行
  let prevNumber = line.number - 2;
  while (prevNumber >= 1 && isBlankLine(doc.line(prevNumber).text)) prevNumber -= 1;

  // 「删掉紧邻的一个空行」= 删掉该空行**整行**（含行内空格与行尾换行）：只删行尾换行
  // 会把空行里的空格并到下一块行首（`甲\n\n  \n乙` → `甲\n\n  乙`）。
  const dropAdjacentBlank = (): true => {
    view.dispatch({
      changes: { from: adjacent.from, to: line.from, insert: "" },
      selection: { anchor: adjacent.from },
      userEvent: "delete.backward",
      scrollIntoView: true,
    });
    return true;
  };

  if (prevNumber < 1) {
    // 文档开头只有空行：删掉紧邻的一个空行即可（不跨越正文行）。
    return dropAdjacentBlank();
  }

  if (prevNumber <= line.number - 3) {
    // 连续多空行：一次只减少一个空行（删掉紧邻当前块的那个），不吞掉其余空行（M-09②）。
    return dropAdjacentBlank();
  }

  // 只剩规范单空行：文本块并入前块并保留前块 ID；前块是列表 / 引用 / 代码等容器时按
  // 各自的 Markdown 语义处理——只删掉这一个空行，结构交给默认键位（不拼行）。
  // 当前块是 Setext 标题时不并入：拼进前段后下划线行会把整块变成标题，是结构跳变。
  const prev = doc.line(prevNumber);
  const prevCtx = syntaxContext(state, prev.to, -1);
  const prevIsText = !prevCtx.mergeable && (prevCtx.paragraph || prevCtx.heading);
  const curSingleLine = ctx.blockLines === 1;
  // 标题只有一行：多行当前块并进去会把余下各行甩成新段落，不是「并入前块」——
  // 这种形态只删空行，结构交给 Markdown 语义。
  const mergeable =
    prevIsText && ctx.headingKind !== "heading_setext" && (prevCtx.paragraph || curSingleLine);
  if (!mergeable) return dropAdjacentBlank();

  if (prevCtx.headingKind === "heading_setext") {
    // Setext 标题：正文并入**下划线之前的最后一行内容**，下划线行移到块末（否则
    // 下划线被并成 `===正文` 会破坏标题）。两段变更同属一次事务：
    // ① 删掉「内容末行 → 当前块首」之间的 `\n===\n\n`，把当前行接到内容末行；
    // ② 在当前行末补回下划线行。
    const contentLast = doc.line(prev.number - 1);
    const hint = findTerminalId(contentLast.text);
    const caretHint = hint ? contentLast.text.slice(0, hint.start) : contentLast.text;
    view.dispatch({
      changes: [
        { from: contentLast.to, to: line.from, insert: "" },
        { from: line.to, to: line.to, insert: `\n${prev.text}` },
      ],
      selection: { anchor: contentLast.to },
      annotations: caretAfterText.of(caretHint),
      userEvent: "delete.backward",
      scrollIntoView: true,
    });
    return true;
  }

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
