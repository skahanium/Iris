// R1：块身份的行尾徽记与拆分/合并仲裁。
//
// 文件是真相：ID 是正文里的 `^xxxxx`；这里只负责显示与把 Enter/Backspace
// 造成的文本变化整理回「前块保留 ID」的形态，不写入第二份状态。

import {
  EditorState,
  Prec,
  RangeSetBuilder,
  StateField,
  type Extension,
} from "@codemirror/state";
import { Decoration, EditorView, WidgetType, keymap, type DecorationSet } from "@codemirror/view";

const ID_RE = /[ \t](\^[a-z0-9]{5})[ \t]*$/;
const ALL_ID_RE = /\^[a-z0-9]{5}/g;

export type TerminalId = {
  id: string;
  /** 相对行首，含 `^` */
  start: number;
  /** 相对行首，开区间 */
  end: number;
};

/** 返回行尾 ID；没有前置空白或不是 5 位 base36 时返回 null。 */
export function findTerminalId(line: string): TerminalId | null {
  const m = ID_RE.exec(line);
  if (!m) return null;
  const start = m.index + m[0].indexOf("^");
  return { id: m[1].slice(1), start, end: start + 6 };
}

function stripAllIds(line: string): string {
  return line.replace(ALL_ID_RE, "");
}

function withId(line: string, id: string): string {
  const body = stripAllIds(line).trim();
  return body ? `${body} ^${id}` : `^${id}`;
}

/**
 * 一次文本变化后的 ID 仲裁：
 * - 一行拆成两行：原 ID 留在前半段；
 * - 两行合并成一行：保留前块 ID，后块 ID 删除。
 * 只处理单行拆分/合并；其他编辑不动。
 */
export function reconcileAfterEdit(before: string, after: string): string {
  if (before === after) return after;
  const b = before.split("\n");
  const a = after.split("\n");
  let prefix = 0;
  while (prefix < b.length && prefix < a.length && b[prefix] === a[prefix]) prefix += 1;
  let suffix = 0;
  while (
    suffix < b.length - prefix &&
    suffix < a.length - prefix &&
    b[b.length - 1 - suffix] === a[a.length - 1 - suffix]
  ) {
    suffix += 1;
  }
  const bm = b.slice(prefix, b.length - suffix);
  const am = a.slice(prefix, a.length - suffix);
  if (bm.length === 1 && am.length === 2) {
    const firstId = findTerminalId(bm[0]);
    if (!firstId) return after;
    am[0] = withId(am[0], firstId.id);
    am[1] = stripAllIds(am[1]).trim();
    return [...a.slice(0, prefix), ...am, ...a.slice(a.length - suffix)].join("\n");
  }
  if (bm.length === 2 && am.length === 1) {
    const firstId = findTerminalId(bm[0]);
    if (!firstId) return after;
    am[0] = withId(am[0], firstId.id);
    return [...a.slice(0, prefix), ...am, ...a.slice(a.length - suffix)].join("\n");
  }
  return after;
}

class BlockIdBadge extends WidgetType {
  constructor(readonly id: string) {
    super();
  }

  eq(other: BlockIdBadge): boolean {
    return other.id === this.id;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-block-id";
    span.textContent = `^${this.id}`;
    span.title = `块身份 ^${this.id}`;
    return span;
  }
}

function buildDecorations(state: EditorState): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (let n = 1; n <= state.doc.lines; n += 1) {
    const line = state.doc.line(n);
    const found = findTerminalId(line.text);
    if (!found) continue;
    builder.add(
      line.from + found.start,
      line.from + found.end,
      Decoration.replace({ widget: new BlockIdBadge(found.id) }),
    );
  }
  return builder.finish();
}

const blockIdField = StateField.define<DecorationSet>({
  create: (state) => buildDecorations(state),
  update: (value, tr) => (tr.docChanged ? buildDecorations(tr.state) : value),
});

function splitAtId(view: EditorView): boolean {
  const sel = view.state.selection.main;
  if (!sel.empty) return false;
  const line = view.state.doc.lineAt(sel.head);
  const found = findTerminalId(line.text);
  if (!found) return false;
  const cursor = sel.head - line.from;
  if (cursor >= found.start) return false; // 默认 Enter 已在 ID 之后，ID 自然留在前半段
  const before = line.text.slice(0, cursor);
  const after = line.text.slice(cursor, found.start);
  const first = `${before.trimEnd()} ^${found.id}`;
  const second = after.trimStart();
  const insert = `${first}\n${second}`;
  view.dispatch({
    changes: { from: line.from, to: line.to, insert },
    selection: { anchor: line.from + first.length + 1 },
  });
  return true;
}

function mergeAtId(view: EditorView): boolean {
  const sel = view.state.selection.main;
  if (!sel.empty) return false;
  const line = view.state.doc.lineAt(sel.head);
  if (sel.head !== line.from || line.number <= 1) return false;
  const prev = view.state.doc.line(line.number - 1);
  const prevId = findTerminalId(prev.text);
  const currentId = findTerminalId(line.text);
  if (!prevId && !currentId) return false;
  const joined = stripAllIds(prev.text) + stripAllIds(line.text);
  const merged = prevId ? withId(joined, prevId.id) : joined;
  const anchor = prev.from + stripAllIds(prev.text).length;
  view.dispatch({
    changes: { from: prev.from, to: line.to, insert: merged },
    selection: { anchor },
  });
  return true;
}

/** CM6 扩展：隐藏行尾 ID、阻止光标进入、并在 Enter/Backspace 时仲裁 ID。 */
export function blockIdExtension(): Extension {
  return [
    Prec.high(
      keymap.of([
        { key: "Enter", run: splitAtId },
        { key: "Backspace", run: mergeAtId },
      ]),
    ),
    blockIdField,
    EditorView.decorations.from(blockIdField),
    EditorView.atomicRanges.of((view) => view.state.field(blockIdField)),
  ];
}
