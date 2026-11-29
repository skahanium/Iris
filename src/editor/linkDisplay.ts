// S2：链接显示层 —— 普通模式隐藏路径、只显示链接文字；源码模式完整显示。
//
// 文件是真相：这里只添加 replace/mark 装饰，不改文档字节。

import { EditorState, Facet, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { markdownLanguage } from "@codemirror/lang-markdown";
import { sourceMode } from "./blockIds";

type LinkDisplay = {
  decorations: DecorationSet;
  hidden: DecorationSet;
};

/** 当前文档中目标已删除的链接 raw（S2 §4.3 / S3）。 */
export const danglingLinks = Facet.define<
  ReadonlySet<string>,
  ReadonlySet<string>
>({
  combine: (values) => values[values.length - 1] ?? new Set(),
});

class DanglingNote extends WidgetType {
  eq(other: DanglingNote): boolean {
    return other instanceof DanglingNote;
  }

  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-link-dangling-note";
    span.textContent = "目标已删除";
    span.title = "目标已删除，显示历史快照";
    return span;
  }
}

function build(state: EditorState): LinkDisplay {
  if (state.facet(sourceMode)) {
    return { decorations: Decoration.none, hidden: Decoration.none };
  }
  const text = state.doc.toString();
  const tree = markdownLanguage.parser.parse(text);
  const dangling = state.facet(danglingLinks);
  const ranges: Array<{ from: number; to: number; deco: Decoration }> = [];
  const hiddenRanges: Array<{ from: number; to: number }> = [];

  tree.iterate({
    enter: (node) => {
      if (node.name !== "Link") return;
      // Lezer 的 Link 子节点含 LinkMark；用 ] 的位置切出文字与目标。
      let textEnd = -1;
      let child = node.node.firstChild;
      while (child) {
        if (
          child.name === "LinkMark" &&
          text.slice(child.from, child.to) === "]"
        ) {
          textEnd = child.from;
          break;
        }
        child = child.nextSibling;
      }
      if (textEnd < 0) return;
      ranges.push({
        from: node.from,
        to: node.from + 1,
        deco: Decoration.replace({}),
      });
      hiddenRanges.push({ from: node.from, to: node.from + 1 });
      const raw = text.slice(node.from, node.to);
      const isDangling = dangling.has(raw);
      if (textEnd > node.from + 1) {
        ranges.push({
          from: node.from + 1,
          to: textEnd,
          deco: Decoration.mark({
            class: isDangling ? "cm-link-text cm-link-dangling" : "cm-link-text",
          }),
        });
      }
      if (isDangling) {
        ranges.push({
          from: textEnd,
          to: textEnd,
          deco: Decoration.widget({ widget: new DanglingNote(), side: 1 }),
        });
      }
      if (textEnd < node.to) {
        ranges.push({
          from: textEnd,
          to: node.to,
          deco: Decoration.replace({}),
        });
        hiddenRanges.push({ from: textEnd, to: node.to });
      }
    },
  });

  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  const decorations = Decoration.set(
    ranges.map((r) => r.deco.range(r.from, r.to)),
    true,
  );
  const hidden = Decoration.set(
    hiddenRanges.map((r) => Decoration.replace({}).range(r.from, r.to)),
    true,
  );
  return { decorations, hidden };
}

const linkDisplayField = StateField.define<LinkDisplay>({
  create: build,
  update: (value, tr) =>
    tr.docChanged ||
    tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
    tr.startState.facet(danglingLinks) !== tr.state.facet(danglingLinks)
      ? build(tr.state)
      : value,
});

/** 普通模式：链接只显示文字；源码模式：完整 Markdown。 */
export function linkDisplayExtension(): Extension {
  return [
    linkDisplayField,
    EditorView.decorations.from(linkDisplayField, (value) => value.decorations),
    EditorView.atomicRanges.of((view) => view.state.field(linkDisplayField).hidden),
  ];
}
