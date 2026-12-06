// 正文排版契约的实现（v0.6.0 S8，spec §3.5「正文」八类）。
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

import { syntaxTree, HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";
import { RangeSetBuilder } from "@codemirror/state";
import { Decoration, ViewPlugin, type DecorationSet, type EditorView } from "@codemirror/view";
import { tags } from "@lezer/highlight";

/** 语法树节点类型：从 syntaxTree 推断，不引 `@lezer/common`（isolated 下非直接依赖不可解析）。 */
type Node = ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]>;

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
  let node: Node | null = syntaxTree(state).resolveInner(pos, 1);
  for (; node; node = node.parent) {
    if (node.name === name) return node;
  }
  return null;
}

/** 该行在视口内的排版类名。 */
function classesFor(state: EditorState, lineFrom: number, lineTo: number): string[] {
  const out: string[] = [];
  let node: Node | null = syntaxTree(state).resolveInner(lineFrom, 1);
  let sawCode = false;
  for (; node; node = node.parent) {
    const cls = BLOCK_CLASS[node.name];
    if (cls) {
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
  // 代码块首/末行：圆角与内边距只给首末行
  if (sawCode) {
    const code = enclosing(state, lineFrom, "FencedCode") ?? enclosing(state, lineFrom, "CodeBlock");
    if (code) {
      if (code.from === lineFrom) out.push("cm-ink-code-first");
      if (code.to === lineTo) out.push("cm-ink-code-last");
    }
  }
  return out;
}

function build(view: EditorView): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (const { from, to } of view.visibleRanges) {
    let pos = from;
    while (pos <= to) {
      const line = view.state.doc.lineAt(pos);
      const classes = classesFor(view.state, line.from, line.to);
      if (classes.length > 0) {
        builder.add(line.from, line.from, Decoration.line({ attributes: { class: classes.join(" ") } }));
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
      startState: EditorState;
      state: EditorState;
      view: EditorView;
    }) {
      if (
        update.docChanged ||
        update.viewportChanged ||
        syntaxTree(update.startState) !== syntaxTree(update.state)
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
    { tag: tags.strong, class: "cm-ink-strong" },
    { tag: tags.emphasis, class: "cm-ink-em" },
    { tag: tags.monospace, class: "cm-ink-inline-code" },
    { tag: tags.quote, class: "cm-ink-quote-text" },
    { tag: tags.link, class: "cm-ink-link" },
    { tag: tags.url, class: "cm-ink-url" },
    { tag: tags.heading1, class: "cm-ink-h1-text" },
    { tag: tags.heading2, class: "cm-ink-h2-text" },
    { tag: tags.heading3, class: "cm-ink-h3-text" },
    // —— 语法高亮 ——
    { tag: tags.comment, class: "cm-ink-tok-comment" },
    { tag: tags.keyword, class: "cm-ink-tok-keyword" },
    { tag: [tags.string, tags.special(tags.string)], class: "cm-ink-tok-string" },
    { tag: [tags.number, tags.bool, tags.null], class: "cm-ink-tok-number" },
    { tag: [tags.function(tags.variableName), tags.typeName], class: "cm-ink-tok-name" },
    { tag: tags.processingInstruction, class: "cm-ink-tok-comment" },
    { tag: tags.operator, class: "cm-ink-tok-operator" },
  ]),
);
