// S2/S4：链接显示层 —— 普通模式隐藏路径、只显示链接文字；块引用加「［引：］」
// 出处框；独占段落的嵌入渲染为只读卡片；源码模式完整显示。
//
// 文件是真相：这里只添加 replace/mark 装饰，不改文档字节。

import {
  EditorState,
  Facet,
  StateField,
  type Extension,
} from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { markdownLanguage } from "@codemirror/lang-markdown";
import { sourceMode } from "./blockIds";
import { linkViews, type LinkView } from "./linkViews";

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

/** 缺失附件（S4 §4.4）：raw → 显示路径；渲染占位框，运行时不跳转。 */
export const missingAssets = Facet.define<
  ReadonlyMap<string, string>,
  ReadonlyMap<string, string>
>({
  combine: (values) => values[values.length - 1] ?? new Map(),
});

/** 非法/逃逸 Markdown 链接（S6 E8）：raw → 原目标；显示占位，运行时不跳转。 */
export const invalidLinks = Facet.define<
  ReadonlyMap<string, string>,
  ReadonlyMap<string, string>
>({
  combine: (values) => values[values.length - 1] ?? new Map(),
});

/** 索引不可用时保留原文（S4 §4.4）：停用一切链接/嵌入装饰，不隐藏内容。 */
export const preserveRaw = Facet.define<boolean, boolean>({
  combine: (values) => values.some(Boolean),
});

class AssetPlaceholder extends WidgetType {
  constructor(readonly path: string) {
    super();
  }
  eq(other: AssetPlaceholder): boolean {
    return other.path === this.path;
  }
  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-asset-missing";
    span.title = "缺失附件（不跳转）";
    span.textContent = `〔缺失附件 · ${this.path}〕`;
    return span;
  }
}

class InvalidLinkPlaceholder extends WidgetType {
  constructor(readonly path: string) {
    super();
  }
  eq(other: InvalidLinkPlaceholder): boolean {
    return other.path === this.path;
  }
  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-invalid-link";
    span.title = "非法链接路径，不跳转";
    span.textContent = `〔非法链接 · ${this.path}〕`;
    return span;
  }
}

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

/** 块引用出处框：`［引：…］`（设计屏 2）。 */
class RefBracket extends WidgetType {
  constructor(readonly text: string) {
    super();
  }
  eq(other: RefBracket): boolean {
    return other.text === this.text;
  }
  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-link-ref-bracket";
    span.textContent = this.text;
    return span;
  }
}

/** 嵌入只读卡片：目标内容（或悬空占位）替换独占段落链接。 */
class EmbedCard extends WidgetType {
  constructor(readonly view: LinkView) {
    super();
  }
  eq(other: EmbedCard): boolean {
    return (
      other.view.raw === this.view.raw &&
      other.view.status === this.view.status &&
      other.view.content === this.view.content
    );
  }
  toDOM(): HTMLElement {
    const box = document.createElement("span");
    box.className = "cm-embed";
    box.setAttribute("role", "figure");
    const head = document.createElement("span");
    head.className = "cm-embed-head";
    head.textContent = this.view.title || this.view.targetDoc || "嵌入";
    const where = document.createElement("span");
    where.className = "cm-embed-where";
    where.textContent = this.view.targetBlock
      ? `^${this.view.targetBlock}`
      : this.view.targetDoc || "";
    head.appendChild(where);
    box.appendChild(head);
    const body = document.createElement("span");
    body.className = "cm-embed-body";
    if (this.view.status === "dangling") {
      box.setAttribute("data-dangling", "true");
      body.textContent = this.view.snapshot || "（无快照）";
      const note = document.createElement("span");
      note.className = "cm-link-dangling-note";
      note.textContent = "目标已删除";
      body.appendChild(note);
    } else {
      body.textContent = this.view.content ?? "";
    }
    box.appendChild(body);
    return box;
  }
}

/** 独占段落 = 整行只有链接（允许 `{.embed}` / `{ .embed }` 后缀与空白）。 */
function exclusiveLine(lineText: string, raw: string): boolean {
  const t = lineText.trim();
  if (t === raw) return true;
  const rest = t.slice(raw.length).trim();
  return t.startsWith(raw) && /^\{\s*\.?\s*embed\s*\}$/.test(rest);
}

function build(state: EditorState): LinkDisplay {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { decorations: Decoration.none, hidden: Decoration.none };
  }
  const text = state.doc.toString();
  const tree = markdownLanguage.parser.parse(text);
  const dangling = state.facet(danglingLinks);
  const views = state.facet(linkViews);
  const missingMap = state.facet(missingAssets);
  const invalidMap = state.facet(invalidLinks);
  const ranges: Array<{ from: number; to: number; deco: Decoration }> = [];
  const hiddenRanges: Array<{ from: number; to: number }> = [];

  tree.iterate({
    enter: (node) => {
      if (node.name !== "Link" && node.name !== "Image") return;
      const raw = text.slice(node.from, node.to);
      const missing = missingMap.get(raw);
      const invalid = invalidMap.get(raw);

      // 非法/逃逸链接：可见占位，保留原文于文档字节（S6 E8）。
      if (invalid !== undefined) {
        ranges.push({
          from: node.from,
          to: node.to,
          deco: Decoration.replace({ widget: new InvalidLinkPlaceholder(invalid) }),
        });
        hiddenRanges.push({ from: node.from, to: node.to });
        return false;
      }

      // 缺失附件：整节点替换为占位框（S4 §4.4）；跳过子节点避免装饰重叠。
      if (missing !== undefined) {
        ranges.push({
          from: node.from,
          to: node.to,
          deco: Decoration.replace({ widget: new AssetPlaceholder(missing) }),
        });
        hiddenRanges.push({ from: node.from, to: node.to });
        return false;
      }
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
      const view = views.get(raw);
      const isDangling = dangling.has(raw) || view?.status === "dangling";

      // 嵌入：独占段落的链接整行替换为只读卡片（含 `{.embed}` 后缀）。
      if (view?.kind === "embed") {
        const line = state.doc.lineAt(node.from);
        if (exclusiveLine(line.text, raw)) {
          ranges.push({
            from: line.from,
            to: line.to,
            deco: Decoration.replace({
              block: true,
              widget: new EmbedCard(view),
            }),
          });
          hiddenRanges.push({ from: line.from, to: line.to });
          return false;
        }
      }

      ranges.push({
        from: node.from,
        to: node.from + 1,
        deco: view?.targetBlock
          ? Decoration.replace({ widget: new RefBracket("［引：") })
          : Decoration.replace({}),
      });
      hiddenRanges.push({ from: node.from, to: node.from + 1 });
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
          deco: view?.targetBlock
            ? Decoration.replace({ widget: new RefBracket("］") })
            : Decoration.replace({}),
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
    tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw) ||
    tr.startState.facet(danglingLinks) !== tr.state.facet(danglingLinks) ||
    tr.startState.facet(linkViews) !== tr.state.facet(linkViews) ||
    tr.startState.facet(missingAssets) !== tr.state.facet(missingAssets) ||
    tr.startState.facet(invalidLinks) !== tr.state.facet(invalidLinks)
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
