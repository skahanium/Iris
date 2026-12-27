// S4：长文组件渲染层 —— callout 卡片、图/表题注与自动编号、交叉引用、脚注标记与页边注。
//
// 契约：spec §2.7（编号取解析层计数，与导出同源）、§3.1（语法标记光标进出显隐）、
// §3.5（页边槽承载脚注；窄屏退化为文末脚注）、设计屏 9。
// 文件是真相：只加 replace / mark / line / widget 装饰与页边覆盖层，不改文档字节。
//
// 与 longformDecor（公式/mermaid）同构：光标进入结构即显示源码，离开即渲染；
// callout 卡片用**行装饰**绘制（不是块替换），嵌套的公式/mermaid/链接不与其冲突。

import { renderCellInline } from "./tableCellInline";
import { replacedRangesOf, type Span } from "./replacedRanges";
import {
  EditorState,
  Facet,
  StateEffect,
  StateField,
  type Extension,
  type Range,
} from "@codemirror/state";
import {
  Decoration,
  EditorView,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { headingNumbering, sourceMode } from "./blockIds";
import { isBlankLine } from "./blankLine";
import { CALLOUT_TYPES } from "./dialect";
import { dialectField, editorModelOf, type DialectStructure } from "./dialectField";
import { invalidLinks, missingAssets, preserveRaw } from "./linkDisplay";
import { overlapsStructural, structuralClaimRanges } from "./structuralClaims";
import {
  CalloutTagWidget,
  CrossrefWidget,
  FigureWidget,
  FootnoteDefBadgeWidget,
  FootnoteDefCollapsedWidget,
  FootnoteEndListWidget,
  FootnoteMarkerWidget,
  HeadingNumberWidget,
  TableCaptionWidget,
  setLastView,
  tagRendered,
  type AssetResolver,
} from "./longformWidgets";

export type { AssetResolver } from "./longformWidgets";

/** callout 类型 → 标签（S0 冻结清单；未知类型标注原类型）。 */
const CALLOUT_LABELS: Record<string, string> = {
  note: "提示",
  tip: "技巧",
  important: "重要",
  warning: "警告",
  caution: "注意",
  quote: "引言",
};

function calloutLabel(type: string): string {
  // 未知类型只给语义名；原类型名由 `.cm-callout-type`（mono）承担，避免「未知：weird」
  // 与紧随其后的 mono `weird` 重复。
  return CALLOUT_LABELS[type] ?? "未知";
}

function isKnownCallout(type: string): boolean {
  return (CALLOUT_TYPES as readonly string[]).includes(type);
}

// 解析层缓存的宿主是 ./dialectField（linkDisplay 也要读它，放这里会成环）。
// 此处 re-export 以保持 App.tsx / tableViews.ts / 测试的既有 import 不变。
export { dialectField };

/** 页边槽模式：rail = 右侧页边注；end = 窄屏退化为文末脚注列表。 */
export type MarginMode = "rail" | "end";

/**
 * 注入项（architecture §3 外壳模块边界）：editor 不直接 import shell/ipc 的值，
 * 由 App 在根组件注入。
 */
export interface LongformViewsOptions {
  /** 窄屏断点（px）。缺省 880——与 `shell/breakpoints.ts` 的 `NARROW_MAX` 同值，生产由 App 注入。 */
  narrowMax?: number;
  /** 图片资源解析。缺省恒 null（图注落「不可用」）；生产由 App 注入（经 ipc/commands）。 */
  resolveAsset?: AssetResolver;
}

interface ViewsConfig {
  narrowMax: number;
  resolveAsset: AssetResolver;
}

/** 缺省断点：与 shell/breakpoints.ts 的 NARROW_MAX 同值（生产路径由 App 注入真实值）。 */
const DEFAULT_NARROW_MAX = 880;

/** 缺省解析器：模块级稳定身份，既作 facet 缺省也作资源缓存分桶键。 */
const NO_ASSET_RESOLVER: AssetResolver = async () => null;

const viewsConfig = Facet.define<ViewsConfig, ViewsConfig>({
  combine: (values) =>
    values[values.length - 1] ?? {
      narrowMax: DEFAULT_NARROW_MAX,
      resolveAsset: NO_ASSET_RESOLVER,
    },
});

const modeChanged = StateEffect.define<null>();
const modeField = StateField.define<MarginMode>({
  create: (state) => (isNarrow(state) ? "end" : "rail"),
  update: (value, tr) => {
    for (const e of tr.effects) if (e.is(modeChanged)) return isNarrow(tr.state) ? "end" : "rail";
    return value;
  },
});

function isNarrow(state: EditorState): boolean {
  const narrowMax = state.facet(viewsConfig).narrowMax;
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia(`(max-width: ${narrowMax}px)`).matches
  );
}


// ==================== 装饰 ====================

interface ViewsResult {
  deco: DecorationSet;
  /**
   * 行内 replace widget（插图 / 交叉引用 / 脚注标记）的原子区间：方向键整体跨过。
   * S3 对行内公式用 atomicRanges 规避了同一问题（longformDecor.ts:156-161,258），
   * S4 的三个行内 widget 此前未注册——方向键穿过脚注标记会逐字符进入并反复触发
   * 源码/渲染切换。
   */
  atomic: DecorationSet;
  /**
   * 可点按进源码的区间（插图 / 表题注）。CM6 对 widget 的 `posAtCoords` 只落区间
   * **边界**，而 `overlaps` 是严格重叠（边界不算进入）——所以点了图注/表注不会显
   * 源码，只能用方向键。S3 为此写了 `revealOnPointer`（longformDecor.ts:220-237），
   * S4 未沿用。
   */
  reveal: Array<{ from: number; to: number }>;
  /**
   * 文档文本与 BOM 偏移缓存。**仅 doc 变更时重算**——选区 / facet / mode 变化只重排
   * 装饰，复用这两个值。此前 `update` 用 `tr.selection`（语义是「事务显式设了选区」）
   * 触发整体重跑，而 `buildViews` 每次都 `state.doc.toString()`：3 万字文档每按一次
   * 方向键都做一次 O(n) 字符串物化 + 全量装饰重建，`marginPlugin` 在 docChanged 时
   * 再物化一次。`architecture.md:221` 对同类缺口的既定缓解是「区间识别缓存进
   * StateField，仅 doc 变更重算」，`longformDecor.ts:174-191` 已是正确实现。
   */
  raw: string;
  bom: number;
}

/** 供 marginPlugin 等旁路消费方复用 viewsField 的缓存（字段未装时返回 undefined）。 */
function viewsRawCache(state: EditorState): { raw: string; bom: number } | undefined {
  const v = state.field(viewsField, false);
  return v ? { raw: v.raw, bom: v.bom } : undefined;
}

function overlaps(
  sel: readonly { from: number; to: number }[],
  from: number,
  to: number,
): boolean {
  return sel.some((r) => r.from < to && r.to > from);
}

function coveredByLinkDisplay(
  raw: string,
  map: ReadonlyMap<string, string> | ReadonlySet<string>,
): boolean {
  const keys = map instanceof Map ? map.keys() : map;
  for (const k of keys) {
    if (raw === k || raw.startsWith(k)) return true;
  }
  return false;
}

function buildViews(
  state: EditorState,
  cached?: { raw: string; bom: number },
): ViewsResult {
  // B2：文档原文复用 EditorModel.raw，不再为渲染层单独物化 state.doc。
  const model = editorModelOf(state);
  const raw = cached?.raw ?? model.raw;
  const bom = cached?.bom ?? model.bom;
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { deco: Decoration.none, atomic: Decoration.none, reveal: [], raw, bom };
  }
  const mode = state.field(modeField);
  const d = state.field(dialectField);
  // v0.12.20：模型层结构占位（表格块 / 表题注 / HTML 块 / frontmatter）。图片循环用
  // 它让位；**表题注循环不用**——表题注 widget 是本层自有实现，由本层自己接管。
  const structural = structuralClaimRanges(model);
  const sel = state.selection.ranges;
  const missing = state.facet(missingAssets);
  const invalid = state.facet(invalidLinks);
  const ranges: Array<{ from: number; to: number; deco: Range<Decoration> }> = [];
  const atomic: Array<Range<Decoration>> = [];
  const reveal: Array<{ from: number; to: number }> = [];
  const at = (p: number) => p + bom;

  // —— callout：行装饰恒在（卡片结构不随光标跳变），标记/前缀随光标显隐 ——
  const lineAt = (pos: number) => state.doc.lineAt(pos);
  for (const c of d.callouts) {
    const first = lineAt(at(c.from));
    const last = lineAt(Math.max(at(c.from), at(c.to) - 1));
    for (let n = first.number; n <= last.number; n++) {
      const line = state.doc.line(n);
      const cls = ["cm-callout", `cm-callout-${isKnownCallout(c.type) ? c.type : "unknown"}`];
      if (n === first.number) cls.push("cm-callout-first");
      if (n === last.number) cls.push("cm-callout-last");
      const attrs: Record<string, string> = {};
      if (n === first.number) {
        attrs["data-longform"] = isKnownCallout(c.type) ? "callout" : "callout-unknown";
        attrs["data-longform-state"] = "rendered";
        attrs["role"] = "note";
        attrs["aria-label"] = `${calloutLabel(c.type)}：${c.title ?? ""}`.trim();
      }
      ranges.push({
        from: line.from,
        to: line.from,
        deco: Decoration.line({ class: cls.join(" "), attributes: attrs }).range(line.from),
      });
    }
    if (overlaps(sel, at(c.from), at(c.to))) continue; // 光标进入 → 显源码
    for (let n = first.number; n <= last.number; n++) {
      const line = state.doc.line(n);
      const m = line.text.match(/^(\s*(?:>\s*)+)/);
      if (m) {
        ranges.push({
          from: line.from,
          to: line.from + m[1].length,
          deco: Decoration.replace({}).range(line.from, line.from + m[1].length),
        });
      }
    }
    // `[!type]` 标记 → 类型标签；标题加粗
    const firstText = first.text;
    const marker = `[!${c.type}]`;
    const mi = firstText.indexOf(marker);
    if (mi >= 0) {
      const markerFrom = first.from + mi;
      const markerTo = markerFrom + marker.length;
      ranges.push({
        from: markerFrom,
        to: markerTo,
        deco: Decoration.replace({
          widget: new CalloutTagWidget(c.type, c.title, calloutLabel(c.type), isKnownCallout(c.type)),
        }).range(markerFrom, markerTo),
      });
      const titleStart = markerTo + (firstText.slice(markerTo).length - firstText.slice(markerTo).trimStart().length);
      const titleEnd = first.to;
      if (c.title && titleEnd > titleStart) {
        ranges.push({
          from: titleStart,
          to: titleEnd,
          deco: Decoration.mark({
            class: "cm-callout-title",
            attributes: { role: "heading", "aria-level": "3" },
          }).range(titleStart, titleEnd),
        });
      }
    }
  }

  // —— 标题自动编号（解析层计数；非语法标记，恒显） ——
  // v0.8.0：偏好「章节编号」关闭时不插入编号 widget（解析层仍计数，见 ADR-0029）。
  const numberingOn = state.facet(headingNumbering);
  for (const h of d.headings) {
    if (!numberingOn) break;
    if (!h.number) continue;
    ranges.push({
      from: at(h.numberAt),
      to: at(h.numberAt),
      deco: Decoration.widget({
        widget: new HeadingNumberWidget(h.number),
        side: -1,
      }).range(at(h.numberAt)),
    });
  }

  // —— 图片/图题注：整段替换为图 + 题注（光标进入显源码） ——
  const figNumbers = new Map(d.figures.map((f) => [f.from, f.number]));
  for (const img of d.images) {
    const from = at(img.from);
    const to = at(img.to);
    // v0.12.20 / A45：结构占位内的图片不再由 FigureWidget 整段替换——表格 / HTML
    // 块 / 表题注 / frontmatter 由对应层接管（或整块显示源码），否则会与整块
    // block replace 形成嵌套替换。
    if (overlapsStructural(structural, from, to)) continue;
    const imgRaw = raw.slice(from, to);
    // linkDisplay 已接管缺失/非法附件
    if (coveredByLinkDisplay(imgRaw, missing) || coveredByLinkDisplay(imgRaw, invalid)) continue;
    if (overlaps(sel, from, to)) continue;
    const number = figNumbers.get(img.from) ?? null;
    const figDeco = Decoration.replace({
      widget: new FigureWidget(img, number, state.facet(viewsConfig).resolveAsset),
    }).range(from, to);
    ranges.push({ from, to, deco: figDeco });
    atomic.push(figDeco);
    reveal.push({ from, to });
    // 独占整行时给行加居中样式（设计屏 9：插图居中）
    const line = state.doc.lineAt(from);
    const covered =
      isBlankLine(raw.slice(line.from, from)) && isBlankLine(raw.slice(to, line.to));
    if (covered) {
      ranges.push({
        from: line.from,
        to: line.from,
        deco: Decoration.line({ class: "cm-figure-line" }).range(line.from),
      });
    }
  }

  // —— 表题注：整行替换为题注样式（光标进入显源码） ——
  for (const t of d.tables) {
    const from = at(t.from);
    const to = at(t.to);
    if (overlaps(sel, from, to)) continue;
    ranges.push({
      from,
      to,
      deco: Decoration.replace({
        block: true,
        widget: new TableCaptionWidget(t.number, t.caption, t.from),
      }).range(from, to),
    });
    reveal.push({ from, to });
  }

  // —— 交叉引用与脚注标记（图内 alt 等嵌套处不重复改写） ——
  const inFigure = (p: number) => d.images.some((img) => p >= img.from && p < img.to);
  for (const r of d.crossrefs) {
    const from = at(r.from);
    const to = at(r.to);
    if (inFigure(r.from)) continue;
    if (overlaps(sel, from, to)) continue;
    // crossrefTargetPos 返回 dialect（已剥 BOM）坐标，跳转目标是 doc 坐标，必须过 at()
    // ——此前未补偿，BOM 文档下点击跳偏 1（对照 :600 的 at(def.bodyFrom) 已补偿）。
    const rawTarget = crossrefTargetPos(d, r.kind, r.targetId);
    const jumpTarget = rawTarget === null ? null : at(rawTarget);
    let label: string;
    if (r.dangling) {
      label = `${r.targetId}（目标已删除）`;
    } else if (r.numberLabel && (r.kind !== "sec" || numberingOn)) {
      // v0.8.0：章编号关闭时 `[@sec:id]` 不显示「N.N 节」，走下面的标题文字分支
      // （与 `{-}` 目标同一口径）；图/表题注编号不受开关影响。
      label = r.kind === "sec" ? `${r.numberLabel} 节` : r.numberLabel;
    } else {
      // `{-}` 目标或章编号关闭：渲染标题文字（spec v0.33 / v0.45）
      const h = d.headings.find((x) => x.secId === r.targetId);
      label = h ? h.text : r.targetId;
    }
    const xrefDeco = Decoration.replace({
      widget: new CrossrefWidget(label, r.dangling, jumpTarget),
    }).range(from, to);
    ranges.push({ from, to, deco: xrefDeco });
    atomic.push(xrefDeco);
  }
  for (const r of d.footnoteRefs) {
    const from = at(r.from);
    const to = at(r.to);
    if (inFigure(r.from)) continue;
    if (overlaps(sel, from, to)) continue;
    const def = d.footnotes.find((f) => f.label === r.label);
    const fnDeco = Decoration.replace({
      widget: new FootnoteMarkerWidget(r.number, def ? at(def.bodyFrom) : null, r.label),
    }).range(from, to);
    ranges.push({ from, to, deco: fnDeco });
    atomic.push(fnDeco);
  }

  // —— 脚注定义块 ——
  //
  // 页边注（宽屏）或文末注（窄屏）已承载脚注内容，定义块若继续留在正文流里，同一段
  // 脚注文本会在屏幕上出现两次（屏 9 只呈现一次）。故：光标不在块内时整块折叠为一行
  // 可点按的徽记；光标进入（或源码模式 / preserveRaw，buildViews 已早退）时展开源码。
  // spec §3.5「页边槽」条款已按 ADR-0021 先例新增登记（只补未覆盖情况，不改既有条款）。
  for (const f of d.footnotes) {
    // A42：无引用定义没有页边注承载；折叠会把它从正文和页边同时抹掉。保持源码可见。
    if (f.number === null) continue;
    const from = at(f.from);
    const to = at(f.to);
    const firstLine = lineAt(from);
    const lastLine = lineAt(Math.max(from, to - 1));
    if (overlaps(sel, from, to)) {
      // 光标进入 → 显源码：行装饰 + `[^label]: ` 换成「注 N」徽记
      for (let n = firstLine.number; n <= lastLine.number; n++) {
        const line = state.doc.line(n);
        ranges.push({
          from: line.from,
          to: line.from,
          deco: Decoration.line({ class: "cm-fn-def" }).range(line.from),
        });
      }
      const markerTo = at(f.bodyFrom);
      if (markerTo > from) {
        ranges.push({
          from,
          to: markerTo,
          deco: Decoration.replace({
            widget: new FootnoteDefBadgeWidget(f.number),
          }).range(from, markerTo),
        });
      }
      continue;
    }
    // 折叠：整块替换为一行徽记（block 替换要求区间落在行首/行尾）
    const collapsedFrom = firstLine.from;
    const collapsedTo = lastLine.to;
    ranges.push({
      from: collapsedFrom,
      to: collapsedTo,
      deco: Decoration.replace({
        block: true,
        widget: new FootnoteDefCollapsedWidget(f.number, f.label, collapsedFrom, collapsedTo),
      }).range(collapsedFrom, collapsedTo),
    });
  }

  // —— 窄屏：文末脚注列表（页边注层在窄屏隐藏） ——
  const endFootnotes = d.footnotes.filter((f) => f.number !== null);
  if (mode === "end" && endFootnotes.length > 0) {
    const items = endFootnotes.map((f) => ({
      number: f.number,
      label: f.label,
      body: raw.slice(at(f.bodyFrom), at(f.bodyTo)).trim(),
      backTo: d.footnoteRefs.find((r) => r.label === f.label)
        ? at(d.footnoteRefs.find((r) => r.label === f.label)!.from)
        : null,
    }));
    ranges.push({
      from: state.doc.length,
      to: state.doc.length,
      deco: Decoration.widget({
        widget: new FootnoteEndListWidget(items),
        block: true,
        side: 1,
      }).range(state.doc.length),
    });
  }

  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  return {
    deco: Decoration.set(ranges.map((r) => r.deco), true),
    atomic: Decoration.set(atomic, true),
    reveal,
    raw,
    bom,
  };
}

function crossrefTargetPos(
  d: DialectStructure,
  kind: "fig" | "tbl" | "sec",
  targetId: string,
): number | null {
  if (kind === "fig") return d.figures.find((f) => f.figId === targetId)?.from ?? null;
  if (kind === "tbl") return d.tables.find((t) => t.tblId === targetId)?.from ?? null;
  return d.headings.find((h) => h.secId === targetId)?.from ?? null;
}

const viewsField = StateField.define<ViewsResult>({
  create: (state) => buildViews(state),
  update: (value, tr) => {
    // 三段式（照 longformDecor.ts:174-191）：doc 变更 → 全量重扫（含 raw 物化）；
    // 选区 / facet / mode 变化 → 只重排装饰、复用缓存；其余原样返回。
    //
    // ⚠️ 原条件用的是 `tr.selection`（语义是「本事务**显式设置了**选区」），
    // 不是「选区变了」——与 longformDecor 的 `!tr.startState.selection.eq(...)`
    // 不等价，且无论如何都会触发全量 toString()。
    if (tr.docChanged) return buildViews(tr.state);
    const modeTouched = tr.effects.some((e) => e.is(modeChanged));
    const facetTouched =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw) ||
      tr.startState.facet(headingNumbering) !== tr.state.facet(headingNumbering) ||
      tr.startState.facet(missingAssets) !== tr.state.facet(missingAssets) ||
      tr.startState.facet(invalidLinks) !== tr.state.facet(invalidLinks) ||
      tr.startState.facet(viewsConfig) !== tr.state.facet(viewsConfig);
    if (modeTouched || facetTouched || !tr.startState.selection.eq(tr.state.selection)) {
      return buildViews(tr.state, { raw: value.raw, bom: value.bom });
    }
    return value;
  },
});

// ==================== 页边注层 ====================

interface MarginNote {
  label: string;
  number: number | null;
  pos: number;
  body: string;
}

function collectMarginNotes(
  state: EditorState,
  cached?: { raw: string; bom: number },
): MarginNote[] {
  // 复用 viewsField 的缓存：此前这里在 docChanged 时**再**做一次全文物化
  // （viewsField 已经物化过一遍），一次击键两遍。
  const model = editorModelOf(state);
  const raw = cached?.raw ?? model.raw;
  const bom = cached?.bom ?? model.bom;
  const d = state.field(dialectField);
  // 一条脚注一条页边注（屏 9），锚定在**首次引用**处；重复引用同号不重复内容
  // （与导出侧「页底不重复内容」同口径）
  const seen = new Set<string>();
  const out: MarginNote[] = [];
  for (const r of d.footnoteRefs) {
    if (seen.has(r.label)) continue;
    seen.add(r.label);
    const def = d.footnotes.find((f) => f.label === r.label);
    out.push({
      label: r.label,
      number: r.number,
      pos: r.from + bom,
      body: def ? raw.slice(def.bodyFrom + bom, def.bodyTo + bom).trim() : "",
    });
  }
  return out;
}

/** 页边注堆叠：把 read 阶段测得的 top/height 变为不重叠的最终 top（gap=8）。
 *  write 阶段只消费结果、不再读 offsetHeight（v0.12.12 / B5-H）。 */
export interface MarginNoteBox {
  show: boolean;
  top: number;
  height: number;
}

export function stackMarginNotes(notes: readonly MarginNoteBox[], gap = 8): number[] {
  const tops: number[] = [];
  let lastBottom = -Infinity;
  for (const note of notes) {
    if (!note.show) {
      tops.push(0);
      continue;
    }
    const top = Math.max(note.top, lastBottom + gap);
    tops.push(top);
    lastBottom = top + note.height;
  }
  return tops;
}

const marginPlugin = ViewPlugin.fromClass(
  class {
    root: HTMLElement;
    preview: HTMLElement;
    notes: MarginNote[] = [];
    mediaCleanup: (() => void) | null = null;
    onScroll: (() => void) | null = null;
    onMove: ((e: MouseEvent) => void) | null = null;
    onLeave: (() => void) | null = null;
    hoveredLabel: string | null = null;
    raf = 0;
    contentSignature = "";
    constructor(readonly view: EditorView) {
      setLastView(view);
      this.root = document.createElement("div");
      this.root.className = "cm-margin-notes";
      this.root.setAttribute("role", "complementary");
      this.root.setAttribute("aria-label", "页边脚注");
      this.preview = document.createElement("div");
      this.preview.className = "cm-fn-preview";
      this.preview.style.display = "none";
      this.notes = collectMarginNotes(view.state, viewsRawCache(view.state));
      view.dom.appendChild(this.root);
      view.dom.appendChild(this.preview);
      // 内容渲染不读布局（构造/update 阶段读布局会被 CM6 判定插件 crash）；
      // 位置只在 requestMeasure 的 read/write 阶段算。
      this.renderContent();
      this.position();
      // 构造期的 measure 请求可能被丢弃：补一次 rAF 后的重测，确保首帧后
      // 页边注按 coordsAtPos 定位（否则绝对定位元素会堆在编辑器左上角）
      this.raf = requestAnimationFrame(() => {
        this.raf = 0;
        this.position();
      });
      // 滚动会改变引用的视口坐标 → 重新定位（rAF 合并：每帧最多一次 requestMeasure）。
      this.onScroll = () => {
        this.schedulePosition();
      };
      view.scrollDOM.addEventListener("scroll", this.onScroll, { passive: true });
      // 悬停预览：target 命中（hoverTooltip 的 posAtCoords 边界判定对行内
      // 替换 widget 不可靠——映射到区间端点后盒模型校验常失败）
      this.onMove = (e: MouseEvent) => {
        const el = e.target instanceof Element ? e.target.closest(".cm-fn-marker") : null;
        const label = el?.getAttribute("data-fn-label") ?? null;
        if (label === this.hoveredLabel) return;
        this.hoveredLabel = label;
        this.renderPreview();
        this.position(); // 与页边注同一套 MeasureRequest 定位（事件里手算坐标不可靠）
      };
      this.onLeave = () => {
        this.hoveredLabel = null;
        this.preview.style.display = "none";
      };
      view.contentDOM.addEventListener("mousemove", this.onMove, { passive: true });
      view.contentDOM.addEventListener("mouseleave", this.onLeave);
      // 窗口跨断点（≤880px ↔ 宽屏）时切换 rail/end 模式（spec §3.5 窄屏退化）
      if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
        const mq = window.matchMedia(
          `(max-width: ${view.state.facet(viewsConfig).narrowMax}px)`,
        );
        const onChange = () => {
          this.view.dispatch({ effects: modeChanged.of(null) });
        };
        mq.addEventListener?.("change", onChange);
        this.mediaCleanup = () => mq.removeEventListener?.("change", onChange);
      }
    }
    update(u: ViewUpdate) {
      if (u.docChanged) this.notes = collectMarginNotes(u.state, viewsRawCache(u.state));
      // facet 变化（源码模式 / preserveRaw）此前不在重建条件里：页边注保持旧内容。
      const facetTouched =
        u.startState.facet(sourceMode) !== u.state.facet(sourceMode) ||
        u.startState.facet(preserveRaw) !== u.state.facet(preserveRaw);
      if (
        u.docChanged ||
        facetTouched ||
        u.viewportChanged ||
        u.geometryChanged ||
        u.transactions.some((tr) => tr.effects.some((e) => e.is(modeChanged)))
      ) {
        this.renderContent();
        this.position();
      }
    }
    /** 悬停预览内容（不读布局）。 */
    renderPreview() {
      const def = this.notes.find((n) => n.label === this.hoveredLabel);
      this.preview.replaceChildren();
      if (!def) {
        this.preview.style.display = "none";
        return;
      }
      const num = document.createElement("span");
      num.className = "cm-fn-preview-num";
      num.textContent = String(def.number ?? "?");
      this.preview.appendChild(num);
      const body = document.createElement("span");
      body.appendChild(renderCellInline(def.body));
      this.preview.appendChild(body);
      this.preview.style.display = "";
    }

    /** 内容签名：文档/facet/mode 未变则不重建 DOM（viewport/geometry 变化只重新定位）。 */
    contentSignatureOf(): string {
      const st = this.view.state;
      return JSON.stringify([
        st.facet(sourceMode),
        st.facet(preserveRaw),
        st.field(modeField),
        this.notes.map((n) => [n.label, n.number, n.body]),
      ]);
    }

    /** 只建元素、不读布局。 */
    renderContent() {
      const signature = this.contentSignatureOf();
      if (signature === this.contentSignature) return;
      this.contentSignature = signature;
      this.root.replaceChildren();
      // 源码模式 / 索引不可用：页边注层必须回退（spec §3.1「源码模式全部可见」）。
      // 此前 renderContent 与 update 都不读这两个 facet——切源码模式时页边注保持旧
      // 内容不变，preserveRaw（索引不可用）下还可能显示过期内容。装饰层
      // （buildViews）有早退，页边注层没有，两侧不一致。
      const st = this.view.state;
      if (st.facet(sourceMode) || st.facet(preserveRaw)) return;
      if (this.notes.length === 0) return;
      if (st.field(modeField) === "end") return; // 窄屏：文末列表接管
      for (const note of this.notes) {
        const el = tagRendered(document.createElement("div"), "fn-margin");
        el.className = "cm-margin-note";
        // 先隐藏（保留布局可测高度），position 的 write 再揭示——比 display:none 的
        // 离屏测量方案少一次「write 后读 offsetHeight」的强制回流。
        el.style.visibility = "hidden";
        const num = document.createElement("span");
        num.className = "cm-margin-note-num";
        // 编号在正文标记处已播报，页边注里再念一遍是冗余
        num.setAttribute("aria-hidden", "true");
        num.textContent = String(note.number ?? "?");
        el.appendChild(num);
        const body = document.createElement("span");
        body.className = "cm-margin-note-body";
        body.appendChild(renderCellInline(note.body));
        el.appendChild(body);
        this.root.appendChild(el);
      }
    }
    /** 滚动/事件里的定位请求用 rAF 合并（每帧至多一次 requestMeasure）。 */
    schedulePosition() {
      if (this.raf !== 0) return;
      this.raf = requestAnimationFrame(() => {
        this.raf = 0;
        this.position();
      });
    }
    /**
     * 定位走 `requestMeasure({read, write})`：CM6 的 ViewPlugin 没有 `measure()`
     * 方法（写了也不会被调），布局读取只允许发生在 measure 请求的 read/write 阶段。
     * v0.12.12 / B5-H：高度在 read 阶段一次量完，write 阶段只写样式、零布局读。
     * 离屏页边注用 `visibility:hidden` 而非 `display:none`，高度才可测。
     */
    position() {
      if (this.root.children.length === 0) return;
      this.view.requestMeasure({
        read: () => {
          const view = this.view;
          const editorRect = view.dom.getBoundingClientRect();
          const contentRect = view.contentDOM.getBoundingClientRect();
          const elements = Array.from(this.root.children) as HTMLElement[];
          // 悬停预览：锚定被悬停脚注的首个引用位置
          let preview = null;
          if (this.hoveredLabel) {
            const anchor = this.notes.find((n) => n.label === this.hoveredLabel);
            const coords = anchor ? view.coordsAtPos(anchor.pos) : null;
            if (coords) {
              const h = this.preview.offsetHeight;
              preview = {
                top: coords.top - editorRect.top - h - 6,
                left: Math.max(0, coords.left - editorRect.left),
              };
            }
          }
          return {
            preview,
            notes: this.notes.map((note, i) => {
              const coords = view.coordsAtPos(note.pos);
              const height = elements[i]?.offsetHeight ?? 0;
              // 引用不在可视区内（滚过 / 在折叠下方）→ 不显示该条页边注
              if (!coords || coords.bottom < editorRect.top || coords.top > editorRect.bottom) {
                return { show: false, top: 0, left: 0, height };
              }
              return {
                show: true,
                top: coords.top - editorRect.top,
                left: contentRect.right - editorRect.left + 12,
                height,
              };
            }),
          };
        },
        write: (layout) => {
          if (layout.preview) {
            this.preview.style.top = `${layout.preview.top}px`;
            this.preview.style.left = `${layout.preview.left}px`;
          } else if (!this.hoveredLabel) {
            this.preview.style.display = "none";
          }
          const elements = Array.from(this.root.children) as HTMLElement[];
          const tops = stackMarginNotes(layout.notes);
          for (let i = 0; i < elements.length; i++) {
            const el = elements[i];
            const l = layout.notes[i];
            if (!l) break;
            if (!l.show) {
              el.style.visibility = "hidden";
              continue;
            }
            el.style.visibility = "visible";
            el.style.top = `${tops[i]}px`;
            el.style.left = `${l.left}px`;
          }
        },
      });
    }
    destroy() {
      if (this.raf !== 0) cancelAnimationFrame(this.raf);
      this.raf = 0;
      this.mediaCleanup?.();
      if (this.onScroll) this.view.scrollDOM.removeEventListener("scroll", this.onScroll);
      if (this.onMove) this.view.contentDOM.removeEventListener("mousemove", this.onMove);
      if (this.onLeave) this.view.contentDOM.removeEventListener("mouseleave", this.onLeave);
      this.root.remove();
      this.preview.remove();
      // 模块级 `lastView` 此前只在 updateListener 里赋值、从不清理：编辑器卸载后仍持有
      // 最后一个 EditorView（含其 DOM 与 state）。本插件随扩展一起销毁，在此释放。
      setLastView(null);
    }
  },
);


// ==================== 装配 ====================

/** 长文组件渲染扩展（S4）：callout / 题注 / 交叉引用 / 脚注。 */
/**
 * 点按插图 / 表题注 → 光标进入区间（否则鼠标只能落在边界，源码不可编辑）。
 * 范式照 `longformDecor.ts:220-237`。
 */
const REVEAL_SELECTOR = ".cm-figure, .cm-caption-table";

function revealInto(host: Element, view: EditorView): boolean {
  const pos = view.posAtDOM(host);
  const range = view.state
    .field(viewsField)
    .reveal.find((r) => pos >= r.from && pos <= r.to);
  if (!range) return false;
  view.dispatch({ selection: { anchor: Math.min(range.from + 1, range.to - 1) } });
  return true;
}

const revealOnPointer = EditorView.domEventHandlers({
  mousedown(event, view) {
    const target = event.target;
    if (!(target instanceof Element)) return false;
    const host = target.closest(REVEAL_SELECTOR);
    if (!host) return false;
    if (!revealInto(host, view)) return false;
    event.preventDefault();
    return true;
  },
  // 折叠态徽记是 role="button" + tabIndex=0，键盘必须等价可达
  keydown(event, view) {
    if (event.key !== "Enter" && event.key !== " ") return false;
    const target = event.target;
    if (!(target instanceof Element)) return false;
    const host = target.closest(REVEAL_SELECTOR);
    if (!host) return false;
    if (!revealInto(host, view)) return false;
    event.preventDefault();
    return true;
  },
});

export function longformViewsExtension(options: LongformViewsOptions = {}): Extension {
  const config: ViewsConfig = {
    narrowMax: options.narrowMax ?? DEFAULT_NARROW_MAX,
    resolveAsset: options.resolveAsset ?? NO_ASSET_RESOLVER,
  };
  return [
    viewsConfig.of(config),
    modeField,
    dialectField,
    viewsField,
    EditorView.decorations.from(viewsField, (v) => v.deco),
    EditorView.atomicRanges.of((view) => view.state.field(viewsField).atomic),
    revealOnPointer,
    marginPlugin,
    EditorView.updateListener.of((u) => {
      setLastView(u.view);
    }),
  ];
}

/** 本层当前**实际替换**的区间（v0.7.1 S3；供 markerHide / htmlBlocks 让位）。 */
export function viewsReplacedRanges(state: EditorState): Span[] {
  const v = state.field(viewsField, false);
  return v ? replacedRangesOf(v.deco, state.doc.length) : [];
}
