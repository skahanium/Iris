// 长文组件的 widget 层（组件）：插图 / 表题注 / 交叉引用 / 脚注标记与文末列表 /
// callout 标签 / 标题编号。由 longformViews.ts 门面 re-export 既有导出，对外路径不变。
//
// 资源解析（图题注用）与「最近一次视图」引用也在此：widget 的点击跳转需要它。

import { EditorView, WidgetType } from "@codemirror/view";
import { renderCellInline } from "./tableCellInline";
import type { ImageDialect } from "./dialect";

/** 图片资源解析器：vault 相对路径 → 可加载 URL；不可解析时返回 null。 */
export type AssetResolver = (rel: string) => Promise<string | null>;


/**
 * 打上 `data-longform` / `data-longform-state` 标记。
 *
 * 三态口径与 `longformDecor.ts` 的公式 / mermaid widget 一致：`pending`（渲染中）→
 * `rendered`（成功落定）| `error`（失败落定）。**`error` 不可用 `rendered` 冒充**——
 * E1 的渲染证据（`DocEditor.tsx` 的 `onLongformViewsRendered`）按 state 计数，
 * 把失败标成 rendered 会让「插图不可用」在 `figure>=1` 断言下恒真（S4 的实际缺陷）。
 */
export function tagRendered(
  el: HTMLElement,
  kind: string,
  state: "rendered" | "pending" | "error" = "rendered",
): HTMLElement {
  el.setAttribute("data-longform", kind);
  el.setAttribute("data-longform-state", state);
  return el;
}

// ==================== widgets ====================

export class HeadingNumberWidget extends WidgetType {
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

export class CrossrefWidget extends WidgetType {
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

export class FootnoteMarkerWidget extends WidgetType {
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

export class CalloutTagWidget extends WidgetType {
  constructor(
    readonly type: string,
    readonly title: string | null,
    readonly label: string,
    readonly known: boolean,
  ) {
    super();
  }
  eq(other: CalloutTagWidget): boolean {
    return (
      other.type === this.type &&
      other.title === this.title &&
      other.label === this.label &&
      other.known === this.known
    );
  }
  toDOM(): HTMLElement {
    const wrap = document.createElement("span");
    wrap.className = "cm-callout-tagwrap";
    const known = this.known;
    const tag = document.createElement("span");
    tag.className = known ? "cm-callout-tag" : "cm-callout-tag cm-callout-tag-unknown";
    tag.textContent = this.label;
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

export class FootnoteDefBadgeWidget extends WidgetType {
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
export class FootnoteDefCollapsedWidget extends WidgetType {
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

export class TableCaptionWidget extends WidgetType {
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

export class FigureWidget extends WidgetType {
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

export class FootnoteEndListWidget extends WidgetType {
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

/** 记录最近一次视图（装饰层与页边注插件在构造 / 更新时调用）；传 null 释放引用。 */
export function setLastView(view: EditorView | null): void {
  lastView = view;
}
