// S2/S4：链接显示层 —— 普通模式隐藏路径、只显示链接文字；块引用加「［引：］」
// 出处框；独占段落的嵌入渲染为只读卡片；源码模式完整显示。
//
// 文件是真相：这里只添加 replace/mark 装饰，不改文档字节。

import { replacedRangesOf, type Span } from "./replacedRanges";
import {
  EditorState,
  Facet,
  StateField,
  type Extension,
} from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { gfmParser } from "./markdownParser";
import { sourceMode } from "./blockIds";
import { dialectField } from "./dialectField";
import { linkViews, type LinkView } from "./linkViews";

/** callout 标记 `[!type]`：与 `dialect.ts` 的 `CALLOUT_LINE` 同口径（仅小写）。 */
const CALLOUT_MARKER = /^\[![a-z0-9]+\]$/;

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
    // title / targetDoc / targetBlock / snapshot 必须参与身份：漏比会让卡片标题与
    // 出处框在目标改名或快照更新后不刷新。
    return (
      other.view.raw === this.view.raw &&
      other.view.status === this.view.status &&
      other.view.content === this.view.content &&
      other.view.title === this.view.title &&
      other.view.targetDoc === this.view.targetDoc &&
      other.view.targetBlock === this.view.targetBlock &&
      other.view.snapshot === this.view.snapshot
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

/** 独占段落 = 整行只有链接（允许 `{.embed}` / `{ .embed }` 后缀与行尾 `^id`）。
 *  spec §2.4：行尾 ID 是徽记，不参与「独占段落的单一链接」判定。 */
function exclusiveLine(lineText: string, raw: string): boolean {
  const withoutId = lineText.trim().replace(/[ \t]+\^[a-z0-9]{5}$/, "");
  if (withoutId === raw) return true;
  const rest = withoutId.slice(raw.length).trim();
  return withoutId.startsWith(raw) && /^\{\s*\.?\s*embed\s*\}$/.test(rest);
}

function build(state: EditorState): LinkDisplay {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { decorations: Decoration.none, hidden: Decoration.none };
  }
  const text = state.doc.toString();
  const tree = gfmParser.parse(text);
  const dangling = state.facet(danglingLinks);
  const views = state.facet(linkViews);
  const missingMap = state.facet(missingAssets);
  const invalidMap = state.facet(invalidLinks);
  const ranges: Array<{ from: number; to: number; deco: Decoration }> = [];
  const hiddenRanges: Array<{ from: number; to: number }> = [];

  // —— 让位给长文方言 ——
  //
  // Lezer 把 S4 的三种括号记法**全部**解析成 Link 节点（实测）：
  //   `[^a]与重复[^a]`  → 一个 Link [0,11]，横跨两个脚注引用与中间正文
  //                        （`[^a]:` 是合法链接引用定义，所有 `[^a]` 都成真链接）
  //   `[@fig:flow]`     → Link [0,11]
  //   `> [!note] 标题`   → Link [2,9]
  // linkDisplay 对 Link 节点**无条件**隐藏 `[`、给 from+1..textEnd 打 cm-link-text、
  // 隐藏 `]`。后果有二：① 两个脚注引用之间的普通正文被渲染成朱砂下划线**假链接**
  // （实机取证 `与重复` = rgb(176,58,46) + underline，已在库基线里）；② 光标进入时
  // longformViews 不加 replace，标记显隐（spec §3.1）对 callout / 交叉引用 / 脚注
  // 三类全部失效——用户编辑时看不到自己在改的括号。
  //
  // 与 longformViews.ts:424-433 的 coveredByLinkDisplay 是同一类「让位」判据，
  // 方向相反：那边是 longformViews 让给 linkDisplay，这边是 linkDisplay 让给方言。
  const dialect = state.field(dialectField, false);
  // dialect 区间是「已剥 BOM」坐标（dialect.ts:823-825），需补偿。
  const bom = text.charCodeAt(0) === 0xfeff ? 1 : 0;
  const claimedByDialect = (from: number, to: number): boolean => {
    if (!dialect) return false;
    const a = from - bom;
    const b = to - bom;
    // 严格重叠（与 longformViews.ts:420-422 的 overlaps 同口径）
    for (const r of dialect.footnoteRefs) if (a < r.to && b > r.from) return true;
    for (const r of dialect.crossrefs) if (a < r.to && b > r.from) return true;
    return false;
  };

  tree.iterate({
    enter: (node) => {
      if (node.name !== "Link" && node.name !== "Image") return;
      const raw = text.slice(node.from, node.to);
      // 方言已接管的 Link 整节点跳过（不下降子节点）：脚注引用 / 交叉引用由
      // longformViews 的 widget 渲染，callout 标记由 CalloutTagWidget 渲染。
      if (node.name === "Link" && (claimedByDialect(node.from, node.to) || CALLOUT_MARKER.test(raw))) {
        return false;
      }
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
            // 此前零 role / 零 tabIndex：块引用链接键盘不可达
            attributes: { role: "link", tabindex: "0" },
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

/** 本层当前**实际替换**的区间（v0.7.1 S3；供 markerHide / htmlBlocks 让位）。 */
export function linkDisplayReplacedRanges(state: EditorState): Span[] {
  const v = state.field(linkDisplayField, false);
  return v ? replacedRangesOf(v.decorations, state.doc.length) : [];
}
