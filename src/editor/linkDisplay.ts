// S2：链接显示层 —— 普通模式隐藏路径、只显示链接文字；源码模式完整显示。
//
// 文件是真相：这里只添加 replace/mark 装饰，不改文档字节。

import { EditorState, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, type DecorationSet } from "@codemirror/view";
import { markdownLanguage } from "@codemirror/lang-markdown";
import { sourceMode } from "./blockIds";

type LinkDisplay = {
  decorations: DecorationSet;
  hidden: DecorationSet;
};

function build(state: EditorState): LinkDisplay {
  if (state.facet(sourceMode)) {
    return { decorations: Decoration.none, hidden: Decoration.none };
  }
  const text = state.doc.toString();
  const tree = markdownLanguage.parser.parse(text);
  const ranges: Array<{ from: number; to: number; deco: Decoration }> = [];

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
      if (textEnd > node.from + 1) {
        ranges.push({
          from: node.from + 1,
          to: textEnd,
          deco: Decoration.mark({ class: "cm-link-text" }),
        });
      }
      if (textEnd < node.to) {
        ranges.push({
          from: textEnd,
          to: node.to,
          deco: Decoration.replace({}),
        });
      }
    },
  });

  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  const decorations = Decoration.set(
    ranges.map((r) => r.deco.range(r.from, r.to)),
    true,
  );
  const hidden = Decoration.set(
    ranges
      .filter((r) => r.deco.spec.class !== "cm-link-text")
      .map((r) => Decoration.replace({}).range(r.from, r.to)),
    true,
  );
  return { decorations, hidden };
}

const linkDisplayField = StateField.define<LinkDisplay>({
  create: build,
  update: (value, tr) =>
    tr.docChanged || tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode)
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
