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
import { sourceMode } from "./blockIds";
import { editorModelField, editorModelOf } from "./editorModel";
import { overlapsStructural, structuralClaimRanges } from "./structuralClaims";
import { linkViews, type LinkView } from "./linkViews";

/** callout 标记 `[!type]`：与 `dialect.ts` 的 `CALLOUT_LINE` 同口径（仅小写）。 */
const CALLOUT_MARKER = /^\[![a-z0-9]+\]$/;

/**
 * IR 中「已经是链接」的构造 id（v0.12.14 / A51）。
 *
 * 树投影 `EditorModel.links` 收的是**全部** Lezer `Link` / `Image` 节点——Lezer 不校验引用
 * 定义，无定义的 `[foo]`、`[[wikilink]]` 也会成节点。IR 只在 `linkInfo` 解析出目标时才产
 * construct（`ir.ts` 的 `refMap`），所以「有没有覆盖同区间的 IR 构造」就是「能不能按链接
 * 呈现」的单一判据：没有 → 原文呈现（spec §2.7.1「解析失败 → 原文呈现，不得画成链接」）。
 */
const LINK_CONSTRUCT_IDS: ReadonlySet<string> = new Set([
  "link_inline",
  "link_reference",
  "block_ref",
  "embed",
  "image",
  "image_reference",
]);

/** 可点击跳转的构造（内部目标）：嵌入是卡片、自动链接是外部 URL，都不在此列。 */
const LINK_ACTIVATION_IDS: ReadonlySet<string> = new Set([
  "link_inline",
  "link_reference",
  "block_ref",
]);

/** 跳转目标：doc 为 vault 相对路径（内核 `links_for_source` 已解析），block 为裸块 ID。 */
export interface LinkTarget {
  doc: string;
  block: string | null;
}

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

/** 未解析的引用式图片：spec §2.7.1 → alt 文本 + 显式提示（不静默改写）。 */
class UnresolvedImageRefPlaceholder extends WidgetType {
  constructor(readonly alt: string) {
    super();
  }
  eq(other: UnresolvedImageRefPlaceholder): boolean {
    return other instanceof UnresolvedImageRefPlaceholder && other.alt === this.alt;
  }
  toDOM(): HTMLElement {
    const span = document.createElement("span");
    // 复用缺失附件的既有样式（不新增 CSS 规则）；提示文案区分「引用定义缺失」。
    span.className = "cm-asset-missing";
    span.title = "引用定义缺失，图片未解析（不跳转）";
    span.textContent = `〔图片 · ${this.alt || "无 alt"} · 引用定义缺失〕`;
    return span;
  }
}

/** `![alt][ref]` / `![alt][]` / `![ref]` 的 alt 文本（取首个 `]` 之前）。 */
function imageAltOf(raw: string): string {
  const m = /^!\[([^\]]*)\]/.exec(raw);
  return m ? m[1] : "";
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

/**
 * 链接 label 的闭合 `]` 位置（相对全文坐标）：对齐旧实现里 Lezer `LinkMark` 的
 * `]` 子节点。忽略反斜杠转义，按嵌套 `[` 深度配对；**跳过行内 code span**——label 里的
 * `` `]` `` 是代码内容，不是 label 结束（v0.15.0 / M-15：否则 `[a `]` b](target.md)`
 * 只显示 `a `，后半文字被当成 destination 隐藏）。找不到返回 -1。
 */
function labelEnd(text: string, from: number, to: number): number {
  const open = text.indexOf("[", from);
  if (open < 0 || open >= to) return -1;
  let depth = 1;
  for (let i = open + 1; i < to; i += 1) {
    const ch = text[i];
    if (ch === "\\") {
      i += 1;
      continue;
    }
    if (ch === "`") {
      // 行内代码：定界串是同长度的反引号 run；未闭合时按字面处理（不跳过）。
      let run = 0;
      while (text[i + run] === "`") run += 1;
      let j = i + run;
      let closed = false;
      while (j < to) {
        if (text[j] === "\\") {
          j += 2;
          continue;
        }
        if (text[j] !== "`") {
          j += 1;
          continue;
        }
        let run2 = 0;
        while (text[j + run2] === "`") run2 += 1;
        if (run2 === run) {
          j += run2;
          closed = true;
          break;
        }
        j += run2;
      }
      if (closed) {
        i = j - 1;
        continue;
      }
      i += run - 1;
      continue;
    }
    if (ch === "[") depth += 1;
    else if (ch === "]") {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return -1;
}

function build(state: EditorState): LinkDisplay {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { decorations: Decoration.none, hidden: Decoration.none };
  }
  const model = editorModelOf(state);
  const text = model.raw;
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
  // A51：IR 构造区间（source 坐标，与 model.links 同坐标；dialect 数组才是剥 BOM 坐标）。
  const constructRanges: Array<{ from: number; to: number }> = [];
  for (const c of model.syntax.constructs) {
    if (!LINK_CONSTRUCT_IDS.has(c.id)) continue;
    constructRanges.push({ from: c.start_utf16, to: c.end_utf16 });
  }
  const hasLinkConstruct = (from: number, to: number): boolean =>
    constructRanges.some((r) => r.from <= from && r.to >= to);

  const bom = model.bom;
  const structural = structuralClaimRanges(model);
  const claimedByDialect = (from: number, to: number): boolean => {
    // A45：表格块 / 表题注 / HTML 块 / frontmatter 整块由其它层接管，链接（以及
    // 图片）不得在其内再产出 `[` / `](目标)` 的 replace，否则会与整块 block replace 嵌套。
    // v0.12.20：`structural` 按 from 升序且已合并重叠——用二分，不再逐项线性扫。
    if (overlapsStructural(structural, from, to)) return true;
    const a = from - bom;
    const b = to - bom;
    // 严格重叠（与 longformViews.ts:420-422 的 overlaps 同口径）
    for (const r of model.footnoteRefs) if (a < r.to && b > r.from) return true;
    for (const r of model.crossrefs) if (a < r.to && b > r.from) return true;
    return false;
  };

  // B2：链接/图片读 EditorModel.links（同一次 parse 的树投影；IR construct 只覆盖
  // 已解析的 target，未解析的 `[[wikilink]]` / 悬空引用不产出 construct，故用树投影）。
  // 投影里的节点顺序 = Lezer 先序遍历（与旧 tree.iterate 一致）。
  // 旧实现的 ``return false``（不再下钻子节点）用 stopped 区间模拟：被方言接管 /
  // 非法 / 缺失 / 整行嵌入替换后，其内部的嵌套 Link/Image 不再处理。
  const stopped: Array<{ from: number; to: number }> = [];
  for (const c of model.links) {
    const isImage = c.image;
    const from = c.from;
    const to = c.to;
    if (stopped.some((s) => from >= s.from && to <= s.to)) continue;
    const raw = text.slice(from, to);
    // 方言已接管的整节点跳过：脚注引用 / 交叉引用由 longformViews 的 widget
    // 渲染，callout 标记由 CalloutTagWidget 渲染。
    // A45（v0.12.20 修全）：**结构占位判定在 isImage 之前**——图片节点同样要结构
    // 让位；否则表格 / HTML 块 / 表题注内的未解析图片、缺失 / 非法图片仍会产出
    // 嵌套 replace。callout 标记只对链接节点生效（图片 raw 以 `![` 开头）。
    if (claimedByDialect(from, to) || (!isImage && CALLOUT_MARKER.test(raw))) {
      stopped.push({ from, to });
      continue;
    }
    // A51：没有覆盖同区间的 IR 构造 = 解析不出目标（无定义的引用式链接 / `[[wikilink]]` /
    // 未解析的引用式图片）。链接按原文呈现；图片按 spec 给 alt + 显式提示。
    if (!hasLinkConstruct(from, to)) {
      if (isImage) {
        ranges.push({
          from,
          to,
          deco: Decoration.replace({ widget: new UnresolvedImageRefPlaceholder(imageAltOf(raw)) }),
        });
        hiddenRanges.push({ from, to });
        stopped.push({ from, to });
      }
      continue;
    }

    const missing = missingMap.get(raw);
    const invalid = invalidMap.get(raw);

    // 非法/逃逸链接：可见占位，保留原文于文档字节（S6 E8）。
    if (invalid !== undefined) {
      ranges.push({
        from,
        to,
        deco: Decoration.replace({ widget: new InvalidLinkPlaceholder(invalid) }),
      });
      hiddenRanges.push({ from, to });
      stopped.push({ from, to });
      continue;
    }

    // 缺失附件：整节点替换为占位框（S4 §4.4）；跳过子节点避免装饰重叠。
    if (missing !== undefined) {
      ranges.push({
        from,
        to,
        deco: Decoration.replace({ widget: new AssetPlaceholder(missing) }),
      });
      hiddenRanges.push({ from, to });
      stopped.push({ from, to });
      continue;
    }
    if (isImage) continue;

    // 用配对的 `]` 位置切出文字与目标（对齐旧 LinkMark 子节点判据）。
    const textEnd = labelEnd(text, from, to);
    if (textEnd < 0) continue;
    const view = views.get(raw);
    const isDangling = dangling.has(raw) || view?.status === "dangling";

    // 嵌入：独占段落的链接整行替换为只读卡片（含 `{.embed}` 后缀）。
    if (view?.kind === "embed") {
      const line = state.doc.lineAt(from);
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
        stopped.push({ from: line.from, to: line.to });
        continue;
      }
    }

    ranges.push({
      from: from,
      to: from + 1,
      deco: view?.targetBlock
        ? Decoration.replace({ widget: new RefBracket("［引：") })
        : Decoration.replace({}),
    });
    hiddenRanges.push({ from: from, to: from + 1 });
    if (textEnd > from + 1) {
      ranges.push({
        from: from + 1,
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
    if (textEnd < to) {
      ranges.push({
        from: textEnd,
        to: to,
        deco: view?.targetBlock
          ? Decoration.replace({ widget: new RefBracket("］") })
          : Decoration.replace({}),
      });
      hiddenRanges.push({ from: textEnd, to: to });
    }
  }

  // —— A50：自动链接（v0.12.14）——
  //
  // Lezer 把 `<https://…>` 解析成 `Autolink`、裸 URL / `www.` / 邮箱解析成 `URL` 节点，
  // **都不在 `model.links` 树投影里**，所以此前只有 typography 的 `.cm-ink-url` 染色。
  // 这里按 IR 的 `autolink` 构造补上与内联链接同一套呈现（role=link + tabindex），
  // 尖括号仍由 markerHide 显隐；裸 URL 没有可隐藏的标记。
  for (const c of model.syntax.constructs) {
    if (c.id !== "autolink") continue;
    const from = c.start_utf16;
    const to = c.end_utf16;
    if (c.payload.type !== "autolink") continue;
    // 已被链接 / 让位区间覆盖的自动链接不再重复装饰（避免嵌套 role=link）。
    if (stopped.some((r) => r.from <= from && r.to >= to)) continue;
    if (hiddenRanges.some((r) => r.from <= from && r.to >= to)) continue;
    // v0.12.20 占位口径归一：自动链接与方言分支共用模型层结构占位 accessor
    // （表格块 / 表题注 / HTML 块 / frontmatter），不再单独消费 `syntax.masks`。
    if (overlapsStructural(structural, from, to)) continue;
    const inner = c.payload.kind === "angle" ? { from: from + 1, to: to - 1 } : { from, to };
    if (inner.to <= inner.from) continue;
    ranges.push({
      from: inner.from,
      to: inner.to,
      deco: Decoration.mark({
        class: "cm-link-text cm-ink-url",
        attributes: { role: "link", tabindex: "0" },
      }),
    });
  }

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
    editorModelField,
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

/**
 * 链接激活（v0.12.14 / A50）：⌘/Ctrl+点击，或聚焦链接（`tabindex=0`）后回车 → 跳内部目标。
 *
 * - 只在 `linkViews`（内核 `links_for_source` 已解析的 vault 相对目标）给出 `targetDoc` 时跳转；
 *   外部 URL、索引不可用、非法/逃逸链接一律不动作（spec §3.2「运行时不跳转」）。
 * - 普通点击不改行为（光标仍可落进链接文字编辑）；不修改文档字节。
 */
export function linkActivationExtension(onOpen: (target: LinkTarget) => void): Extension {
  const activate = (view: EditorView, node: EventTarget | null): boolean => {
    // IME 组合期间不响应（与 blockIds 的键处理同口径）；组合中的 Enter 属于候选确认。
    if (view.composing) return false;
    const el = node instanceof HTMLElement ? node.closest(".cm-link-text") : null;
    if (!el) return false;
    const pos = view.posAtDOM(el);
    const model = editorModelOf(view.state);
    let best: { from: number; to: number } | null = null;
    for (const c of model.syntax.constructs) {
      if (!LINK_ACTIVATION_IDS.has(c.id)) continue;
      if (pos < c.start_utf16 || pos >= c.end_utf16) continue;
      if (!best || c.start_utf16 > best.from) best = { from: c.start_utf16, to: c.end_utf16 };
    }
    if (!best) return false;
    const raw = model.raw.slice(best.from, best.to);
    if (view.state.facet(invalidLinks).has(raw)) return false;
    const info = view.state.facet(linkViews).get(raw);
    if (!info || !info.targetDoc) return false;
    onOpen({ doc: info.targetDoc, block: info.targetBlock ?? null });
    return true;
  };
  return EditorView.domEventHandlers({
    mousedown(event, view) {
      if (!(event.metaKey || event.ctrlKey)) return false;
      if (!activate(view, event.target)) return false;
      event.preventDefault();
      return true;
    },
    keydown(event, view) {
      if (event.key !== "Enter") return false;
      if (!activate(view, document.activeElement)) return false;
      event.preventDefault();
      return true;
    },
  });
}
