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
  WidgetType,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { headingNumbering, sourceMode } from "./blockIds";
import { CALLOUT_TYPES, type ImageDialect } from "./dialect";
import { dialectField, editorModelOf, type DialectStructure } from "./dialectField";
import { invalidLinks, missingAssets, preserveRaw } from "./linkDisplay";
import { overlapsStructural, structuralClaimRanges } from "./structuralClaims";

// 解析层缓存的宿主是 ./dialectField（linkDisplay 也要读它，放这里会成环）。
// 此处 re-export 以保持 App.tsx / tableViews.ts / 测试的既有 import 不变。
export { dialectField };

/** 页边槽模式：rail = 右侧页边注；end = 窄屏退化为文末脚注列表。 */
export type MarginMode = "rail" | "end";

/** 图片资源解析器：vault 相对路径 → 可加载 URL；不可解析时返回 null。 */
export type AssetResolver = (rel: string) => Promise<string | null>;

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

/**
 * 打上 `data-longform` / `data-longform-state` 标记。
 *
 * 三态口径与 `longformDecor.ts` 的公式 / mermaid widget 一致：`pending`（渲染中）→
 * `rendered`（成功落定）| `error`（失败落定）。**`error` 不可用 `rendered` 冒充**——
 * E1 的渲染证据（`DocEditor.tsx` 的 `onLongformViewsRendered`）按 state 计数，
 * 把失败标成 rendered 会让「插图不可用」在 `figure>=1` 断言下恒真（S4 的实际缺陷）。
 */
function tagRendered(
  el: HTMLElement,
  kind: string,
  state: "rendered" | "pending" | "error" = "rendered",
): HTMLElement {
  el.setAttribute("data-longform", kind);
  el.setAttribute("data-longform-state", state);
  return el;
}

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

// ==================== widgets ====================

class HeadingNumberWidget extends WidgetType {
  constructor(readonly number: string) {
    super();
  }
  eq(other: HeadingNumberWidget): boolean {
    return other.number === this.number;
  }
  toDOM(): HTMLElement {
    const span = tagRendered(document.createElement("span"), "heading-number");
    // 纯装饰：否则读屏会把「1」「2.1」当正文朗读
    span.setAttribute("aria-hidden", "true");
    span.className = "cm-heading-number";
    span.textContent = this.number;
    return span;
  }
}

class CrossrefWidget extends WidgetType {
  constructor(
    readonly label: string,
    readonly dangling: boolean,
    readonly jumpTo: number | null,
  ) {
    super();
  }
  eq(other: CrossrefWidget): boolean {
    // jumpTo 必须参与身份：目标位置随文档编辑漂移，漏比会让点击跳到旧偏移。
    return (
      other.label === this.label &&
      other.dangling === this.dangling &&
      other.jumpTo === this.jumpTo
    );
  }
  ignoreEvent(): boolean {
    return false; // 点击跳转
  }
  toDOM(): HTMLElement {
    const span = tagRendered(
      document.createElement("span"),
      this.dangling ? "crossref-dangling" : "crossref",
    );
    span.className = this.dangling ? "cm-crossref cm-crossref-dangling" : "cm-crossref";
    span.textContent = this.label;
    span.title = this.dangling ? "目标已删除" : "跳转到目标";
    if (!this.dangling && this.jumpTo !== null) {
      span.setAttribute("role", "link");
      span.tabIndex = 0;
      const go = () => jumpToPos(this.jumpTo);
      span.addEventListener("click", go);
      span.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          go();
        }
      });
    } else if (this.dangling) {
      // 悬空引用此前不给 role / tabIndex：键盘不可达、读屏不播报。spec §2.7 要求
      // 「目标缺失按悬空口径（快照 / 目标名 + 标记）」——「标记」此前只有 title。
      span.setAttribute("role", "link");
      span.setAttribute("aria-disabled", "true");
      span.tabIndex = 0;
      span.setAttribute("aria-label", `交叉引用目标已删除：${this.label}`);
    }
    return span;
  }
}

class FootnoteMarkerWidget extends WidgetType {
  constructor(
    readonly number: number | null,
    readonly jumpTo: number | null,
    readonly label: string,
  ) {
    super();
  }
  eq(other: FootnoteMarkerWidget): boolean {
    // jumpTo 必须参与身份：定义块位置随编辑漂移，漏比会让点击跳到旧偏移。
    return (
      other.number === this.number &&
      other.label === this.label &&
      other.jumpTo === this.jumpTo
    );
  }
  ignoreEvent(event: Event): boolean {
    // mousemove 放行给编辑器（hoverTooltip 靠它触发预览）；click 自己处理跳转
    return event.type === "mousemove" || event.type === "mouseover";
  }
  toDOM(): HTMLElement {
    const span = tagRendered(document.createElement("span"), "fn-marker");
    span.className = "cm-fn-marker";
    span.setAttribute("data-fn-label", this.label);
    span.textContent = String(this.number ?? "?");
    span.title = "脚注（点击跳到定义）";
    span.setAttribute("role", "doc-noteref");
    span.tabIndex = 0;
    const go = () => {
      if (this.jumpTo !== null) jumpToPos(this.jumpTo);
    };
    span.addEventListener("click", go);
    span.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        go();
      }
    });
    return span;
  }
}

class CalloutTagWidget extends WidgetType {
  constructor(
    readonly type: string,
    readonly title: string | null,
  ) {
    super();
  }
  eq(other: CalloutTagWidget): boolean {
    return other.type === this.type && other.title === this.title;
  }
  toDOM(): HTMLElement {
    const wrap = document.createElement("span");
    wrap.className = "cm-callout-tagwrap";
    const known = isKnownCallout(this.type);
    const tag = document.createElement("span");
    tag.className = known ? "cm-callout-tag" : "cm-callout-tag cm-callout-tag-unknown";
    tag.textContent = calloutLabel(this.type);
    wrap.appendChild(tag);
    // 屏 9 标签行 = 粗体标签 + mono 原类型名。**只对未知类型**追加原名——
    // 已知类型（note / tip / …）的中文本地化标签已经表达了同一个信息，再挂一个
    // `note` 会让首行读成「提示 note 提示」（v0.10.2 实测）。未知类型必须保留原名，
    // 否则用户看到「未知」却不知道写的是什么。
    if (!known) {
      const type = document.createElement("span");
      type.className = "cm-callout-type";
      type.textContent = this.type;
      wrap.appendChild(type);
    }
    return wrap;
  }
}

class FootnoteDefBadgeWidget extends WidgetType {
  constructor(readonly number: number | null) {
    super();
  }
  eq(other: FootnoteDefBadgeWidget): boolean {
    return other.number === this.number;
  }
  toDOM(): HTMLElement {
    const span = tagRendered(document.createElement("span"), "fn-def-badge");
    span.className = "cm-fn-def-badge";
    // 纯装饰：正文里已有脚注标记，读屏再念一遍「注 1」是冗余
    span.setAttribute("aria-hidden", "true");
    span.textContent = `注 ${this.number ?? "?"}`;
    return span;
  }
}

/**
 * 折叠态的脚注定义块：页边注 / 文末注已承载内容，正文里只留一行可点按的徽记。
 *
 * 自带 mousedown / keydown 监听器而不是走 `revealOnPointer`：实测 block 替换 widget
 * 的 mousedown 不进 CM6 的 `EditorView.domEventHandlers`（同文档里 `.cm-caption-table`
 * 进、`.cm-fn-def-collapsed` 不进），所以直接在 toDOM(view) 里自持——与
 * CrossrefWidget / FootnoteMarkerWidget 的 click/keydown 同一手法。
 */
class FootnoteDefCollapsedWidget extends WidgetType {
  constructor(
    readonly number: number | null,
    readonly label: string,
    readonly from: number,
    readonly to: number,
  ) {
    super();
  }
  eq(other: FootnoteDefCollapsedWidget): boolean {
    return (
      other.number === this.number &&
      other.label === this.label &&
      other.from === this.from &&
      other.to === this.to
    );
  }
  ignoreEvent(): boolean {
    return true; // 点按自持处理
  }
  get estimatedHeight(): number {
    return 24;
  }
  toDOM(view: EditorView): HTMLElement {
    const div = tagRendered(document.createElement("div"), "fn-def-collapsed");
    div.className = "cm-fn-def-collapsed";
    div.setAttribute("role", "button");
    div.tabIndex = 0;
    div.setAttribute(
      "aria-label",
      `脚注 ${this.number ?? "?"} 的定义已折叠，内容在页边注；按 Enter 展开编辑`,
    );
    const badge = document.createElement("span");
    badge.className = "cm-fn-def-badge";
    badge.textContent = `注 ${this.number ?? "?"}`;
    div.appendChild(badge);
    const hint = document.createElement("span");
    hint.className = "cm-fn-def-hint";
    hint.textContent = "内容见页边注 · 点按展开";
    div.appendChild(hint);
    // 光标放进块内 → overlaps 成立 → 下次 buildViews 展开源码
    const reveal = () => {
      view.dispatch({ selection: { anchor: Math.min(this.from + 1, this.to - 1) } });
    };
    div.addEventListener("mousedown", (e) => {
      e.preventDefault();
      reveal();
    });
    div.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" && e.key !== " ") return;
      e.preventDefault();
      reveal();
    });
    return div;
  }
}

class TableCaptionWidget extends WidgetType {
  constructor(
    readonly number: number,
    readonly caption: string,
    readonly from: number,
  ) {
    super();
  }
  eq(other: TableCaptionWidget): boolean {
    // number 必须参与身份：编号由解析层计数（§2.7 与导出同源），漏比会让题注在
    // 表增删后不刷新——渲染与解析层计数脱钩。
    return (
      other.from === this.from &&
      other.caption === this.caption &&
      other.number === this.number
    );
  }
  get estimatedHeight(): number {
    // 单行题注。缺 estimatedHeight 时 CM6 按一行行高估算离屏 block widget，
    // 文档总高度被低估 → 滚动条位置错误、滚到底部时随渲染跳变。
    return 24;
  }
  ignoreEvent(event: Event): boolean {
    return event.type !== "mousedown"; // 点击回到源码
  }
  toDOM(): HTMLElement {
    const div = tagRendered(document.createElement("div"), "table-caption");
    div.className = "cm-caption cm-caption-table";
    div.textContent = `表 ${this.number} · ${this.caption}`;
    return div;
  }
}

class FigureWidget extends WidgetType {
  constructor(
    readonly image: ImageDialect,
    readonly number: number | null,
    readonly resolveAsset: AssetResolver,
  ) {
    super();
  }
  eq(other: FigureWidget): boolean {
    // src / alt / to 必须参与身份：原地换图或改 alt（长度不变时 from 不变）此前
    // 不重建 widget，题注与图片都不刷新。解析器身份同参：注入不同解析器必须重建。
    return (
      other.image.from === this.image.from &&
      other.image.to === this.image.to &&
      other.image.src === this.image.src &&
      other.image.alt === this.image.alt &&
      other.number === this.number &&
      other.resolveAsset === this.resolveAsset
    );
  }
  // 刻意不给 estimatedHeight：图片高度取决于自然尺寸，而 asset URL 是异步解析的
  // （resolveAsset），getter 里拿不到。曾用常量 260 试过——猜测值会改变 CM6 的高度
  // 估算与视口范围，实测让 9 项渲染测试失败（jsdom 下视口变小，离屏 widget 不再
  // 实例化）。TableCaptionWidget / FootnoteEndListWidget / TableBlockWidget 的估值
  // 都能从实际数据推导（行数 / 项数），故保留；插图没有可靠来源，就不猜。
  ignoreEvent(event: Event): boolean {
    return event.type !== "mousedown"; // 点击回到源码
  }
  toDOM(): HTMLElement {
    // 行内 widget（不用 block 替换：CM6 要求块替换整行对齐，图可能嵌在句中）
    // <figure>/<figcaption> 而非 <span>：此前无 role="figure"，读屏对图题注结构无感知
    // （linkDisplay.ts:128 的 EmbedCard 已有 role="figure" 先例）。
    const figure = tagRendered(document.createElement("figure"), "figure", "pending");
    figure.className = "cm-figure";
    const frame = document.createElement("div");
    frame.className = "cm-figure-frame";
    const img = document.createElement("img");
    // v0.12.12 / B5-H：插图解码离开主线程（不阻塞输入/滚动帧）；几何由 figure 的尺寸预留。
    img.decoding = "async";
    img.className = "cm-figure-img";
    img.alt = this.image.alt;
    img.draggable = false;
    frame.appendChild(img);
    figure.appendChild(frame);
    const cap = document.createElement("figcaption");
    cap.className = "cm-caption";
    cap.textContent =
      this.number !== null && this.image.alt
        ? `图 ${this.number} · ${this.image.alt}`
        : this.number !== null
          ? `图 ${this.number}`
          : this.image.alt;
    // 题注与图片程序化关联：读屏读 alt 时能带上题注
    const capId = `cm-fig-cap-${this.image.from}`;
    cap.id = capId;
    img.setAttribute("aria-describedby", capId);
    figure.appendChild(cap);
    // 图片布局落定（load / error / 不可用）前保持 pending：img.complete 对**尚无
    // src** 的元素返回 true，等待方按 complete 放行会在 resolveAsset 回来后被图片
    // 加载的布局位移打个措手不及（滚动落点漂移、截图错位）。
    //
    // 落定后必须区分成功与失败：S4 把三条路径都标 `rendered`，使 `figure>=1`
    // 断言对「〔插图不可用〕」恒真——插图全链路故障因此在 S4/S5/S6 三步验收全绿的
    // 情况下存活到 S7 才被人工看图发现。
    const settleOk = () => figure.setAttribute("data-longform-state", "rendered");
    const settleError = () => figure.setAttribute("data-longform-state", "error");
    const markMissing = () => {
      frame.classList.add("cm-figure-missing");
      frame.textContent = "〔插图不可用〕";
    };
    void resolveAssetWith(this.resolveAsset, this.image.src).then((url) => {
      if (url) {
        // 有固有尺寸记录时先按宽高预留占位（width/height 属性推导 aspect-ratio），
        // 图片解码完成前布局不塌缩——widget 重建时不再跳动（CLS）
        const dims = figureDimCache.get(url);
        if (dims) {
          img.width = dims.width;
          img.height = dims.height;
        }
        img.addEventListener(
          "load",
          () => {
            // 固有尺寸为 0 视为失败：解码成功但零尺寸的图在纸面上不可见，
            // 与「加载成功」不可区分，E1 的 naturalWidth>0 断言会失去意义。
            if (img.naturalWidth > 0 && img.naturalHeight > 0) {
              img.width = img.naturalWidth;
              img.height = img.naturalHeight;
              if (figureDimCache.size >= ASSET_CACHE_LIMIT) figureDimCache.clear();
              figureDimCache.set(url, { width: img.naturalWidth, height: img.naturalHeight });
              settleOk();
              return;
            }
            markMissing();
            settleError();
          },
          { once: true },
        );
        img.addEventListener(
          "error",
          () => {
            markMissing();
            settleError();
          },
          { once: true },
        );
        img.src = url;
      } else {
        markMissing();
        settleError();
      }
    });
    return figure;
  }
}

class FootnoteEndListWidget extends WidgetType {
  constructor(
    readonly items: Array<{ number: number | null; label: string; body: string; backTo: number | null }>,
  ) {
    super();
  }
  eq(other: FootnoteEndListWidget): boolean {
    // body / backTo 必须参与身份：窄屏下改正文后文末列表此前保持旧文本，
    // 回跳也指向旧偏移。
    return (
      other.items.length === this.items.length &&
      other.items.every(
        (it, i) =>
          it.label === this.items[i].label &&
          it.number === this.items[i].number &&
          it.body === this.items[i].body &&
          it.backTo === this.items[i].backTo,
      )
    );
  }
  get estimatedHeight(): number {
    // 头部一行 + 每条脚注一行
    return 32 + this.items.length * 24;
  }
  ignoreEvent(): boolean {
    return false;
  }
  toDOM(): HTMLElement {
    const box = tagRendered(document.createElement("div"), "fn-end");
    box.className = "cm-fn-end";
    box.setAttribute("role", "doc-endnotes");
    box.setAttribute("aria-label", "脚注");
    const head = document.createElement("div");
    head.className = "cm-fn-end-head";
    head.setAttribute("role", "heading");
    head.setAttribute("aria-level", "2");
    head.textContent = "脚注";
    box.appendChild(head);
    for (const it of this.items) {
      const row = document.createElement("div");
      row.className = "cm-fn-end-item";
      const num = document.createElement("span");
      num.className = "cm-fn-end-num";
      num.textContent = String(it.number ?? "?");
      if (it.backTo !== null) {
        num.tabIndex = 0;
        num.setAttribute("role", "link");
        num.title = "回到引用处";
        const back = it.backTo;
        const go = () => jumpToPos(back);
        num.addEventListener("click", go);
        num.addEventListener("keydown", (e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            go();
          }
        });
      }
      row.appendChild(num);
      const body = document.createElement("span");
      body.className = "cm-fn-end-body";
      body.appendChild(renderCellInline(it.body));
      row.appendChild(body);
      box.appendChild(row);
    }
    return box;
  }
}

// ==================== 资源解析（图题注用） ====================

// 缓存按解析器分桶：注入不同 resolver（测试 / 多编辑器）不得互相污染。
const assetCache = new WeakMap<AssetResolver, Map<string, Promise<string | null>>>();
// 图片固有尺寸缓存：toDOM 重建时先按固有宽高占位，避免异步加载完成后的布局跳动（CLS）
const figureDimCache = new Map<string, { width: number; height: number }>();

/**
 * 缓存上限。两个 Map 此前都是模块级、**无 clear / evict / 上限**，进程内单调增长；
 * `resolveAsset` 失败（null）也会被永久缓存。对照 mermaid 有 clearMermaidCache()
 * （renderMermaid.ts:254，由 longformDecor.ts:203 在主题切换时调用）——资源缓存缺一个
 * 同类失效入口。
 */
const ASSET_CACHE_LIMIT = 256;

function resolveAssetWith(
  resolver: AssetResolver,
  rel: string,
): Promise<string | null> {
  let cache = assetCache.get(resolver);
  if (!cache) {
    cache = new Map();
    assetCache.set(resolver, cache);
  }
  let hit = cache.get(rel);
  if (!hit) {
    // 同步异常也要吞掉（测试 mock 缺导出、非 Tauri 环境等）：图题注渲染不能
    // 因资源解析失败而抛进组件树
    hit = (async () => {
      try {
        return await resolver(rel);
      } catch {
        return null;
      }
    })();
    if (cache.size >= ASSET_CACHE_LIMIT) cache.clear();
    cache.set(rel, hit);
  }
  return hit;
}

// ==================== 跳转 ====================

function jumpToPos(pos: number | null): void {
  if (pos === null) return;
  // 经 DOM 事件触发：最近一次 view 引用由装饰层记录
  const view = lastView;
  if (!view) return;
  view.dispatch({
    selection: { anchor: pos },
    effects: EditorView.scrollIntoView(pos, { y: "center" }),
  });
}

let lastView: EditorView | null = null;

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
          widget: new CalloutTagWidget(c.type, c.title),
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
      raw.slice(line.from, from).trim() === "" && raw.slice(to, line.to).trim() === "";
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
      lastView = view;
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
      lastView = null;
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
      lastView = u.view;
    }),
  ];
}

/** 本层当前**实际替换**的区间（v0.7.1 S3；供 markerHide / htmlBlocks 让位）。 */
export function viewsReplacedRanges(state: EditorState): Span[] {
  const v = state.field(viewsField, false);
  return v ? replacedRangesOf(v.deco, state.doc.length) : [];
}
