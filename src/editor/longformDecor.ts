// M3 S3：长文组件 CM6 装饰层——KaTeX 公式与 mermaid 围栏的 widget 渲染。
//
// 契约（spec §3.1 / §3.5，屏 9 基线）：
// - 标记显隐：光标/选区**严格重叠**区间时显示源码，离开即渲染（边界不算
//   进入，方向键经过不塌陷）；行内公式另加 atomicRanges 兜底，方向键整体
//   跨过；点按 widget 直接把光标放进区间（否则鼠标无法进入源码）。
// - 源码模式（sourceMode）：一律原文；
// - 渲染失败就地显示源码 + 轻提示，不改写、不隔离（文件是真相）；
// - mermaid 懒渲染 + 同源缓存（renderMermaidSvg），与导出预渲染共用渲染器。
//
// 性能：区间识别（全文档多遍扫描）只在文档变化时重算并随装饰一起缓存；
// 选择/主题变化只重排装饰，不重扫全文。
//
// 实现约束：CM6 规定 block 级替换装饰必须来自 StateField（不能来自
// ViewPlugin）——与 linkDisplay 同构。视口懒渲染由 CM6 承担（widget 的
// toDOM 仅对可见区间调用）；IME 组合期间靠 widget.eq() 保 DOM 稳定
// （区间未变不重建节点），组合结束后 docChanged 自然重算。

import { replacedRangesOf, type Span } from "./replacedRanges";
import {
  Annotation,
  EditorState,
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
} from "@codemirror/view";
import { sourceMode } from "./blockIds";
import { preserveRaw } from "./linkDisplay";
import { LONGFORM_COPY } from "./copy";
import type { LongformRange } from "./longform";
import { editorModelField, editorModelOf } from "./editorModel";
import { overlapsStructural, structuralClaimRanges } from "./structuralClaims";
import { pluginFenceConfig, type PluginFenceDeps } from "./pluginFence";
import { validateTree, treeToDom } from "./pluginTree";
import { errorText } from "../shared/errorText";
import { preloadMathRenderer, renderMathTex } from "./renderMath";
import {
  clearMermaidCache,
  currentMermaidTheme,
  preloadMermaidRenderer,
  renderMermaidSvg,
} from "./renderMermaid";

/** mermaid 渲染完成前的占位高度（避免视口/滚动条跳动）。 */
const MERMAID_ESTIMATED_HEIGHT = 240;

class MathWidget extends WidgetType {
  constructor(
    readonly tex: string,
    readonly display: boolean,
  ) {
    super();
  }
  eq(other: MathWidget): boolean {
    return other.tex === this.tex && other.display === this.display;
  }
  ignoreEvent(event: Event): boolean {
    return event.type !== "mousedown";
  }
  toDOM(): HTMLElement {
    const el = document.createElement(this.display ? "div" : "span");
    el.className = this.display ? "cm-math-block" : "cm-math-inline";
    // 渲染状态走 data-attribute：E1 渲染证据（DocEditor 的 onLongformRendered）
    // 依赖它计数，避免把「类名」当契约——类名可随视觉基线调整而证据不失效。
    el.dataset.longform = this.display ? "math-block" : "math-inline";
    el.dataset.longformState = "pending";
    // v0.6.0 S9：块级公式给「渲染中…」占位（与 MermaidWidget 一致）。此前 pending 态
    // 是空元素，KaTeX 懒加载期间块级公式塌成 0 高、渲染完再撑开。行内公式不给占位：
    // 它渲染是毫秒级，占位文字会闪一下，反而更吵。
    if (this.display) el.textContent = LONGFORM_COPY.rendering;
    void renderMathTex(this.tex, this.display).then((r) => {
      if (!el.isConnected) return;
      if (r.ok) {
        el.innerHTML = r.html;
        el.dataset.longformState = "rendered";
        return;
      }
      // 失败显式：原文 + 轻提示（spec §3.1）
      el.className += " cm-longform-error";
      el.dataset.longformState = "error";
      el.textContent = this.display ? `$$${this.tex}$$` : `$${this.tex}$`;
      el.title = LONGFORM_COPY.mathError(r.message);
    });
    return el;
  }
}

class MermaidWidget extends WidgetType {
  constructor(
    readonly source: string,
    readonly theme: string,
  ) {
    super();
  }
  eq(other: MermaidWidget): boolean {
    return other.source === this.source && other.theme === this.theme;
  }
  get estimatedHeight(): number {
    return MERMAID_ESTIMATED_HEIGHT;
  }
  ignoreEvent(event: Event): boolean {
    return event.type !== "mousedown";
  }
  toDOM(): HTMLElement {
    const box = document.createElement("div");
    box.className = "cm-mermaid";
    box.dataset.longform = "mermaid";
    box.dataset.longformState = "pending";
    box.textContent = LONGFORM_COPY.rendering;
    void renderMermaidSvg(this.source).then((r) => {
      if (!box.isConnected) return;
      if (r.ok) {
        box.innerHTML = r.svg;
        box.dataset.longformState = "rendered";
        return;
      }
      // 失败显式：源码 + 轻提示（spec §3.1）
      box.className = "cm-mermaid cm-longform-error";
      box.dataset.longformState = "error";
      const note = document.createElement("div");
      note.className = "cm-longform-error-note";
      note.textContent = LONGFORM_COPY.mermaidError(r.message);
      const pre = document.createElement("pre");
      pre.textContent = this.source;
      box.replaceChildren(note, pre);
    });
    return box;
  }
}

function widgetFor(r: LongformRange, theme: string, deps: PluginFenceDeps): WidgetType {
  if (r.kind === "mermaid") return new MermaidWidget(r.source, theme);
  if (r.kind === "plugin-fence") {
    return new PluginFenceWidget(r.pluginId, r.rendererId, r.info, r.source, deps);
  }
  return new MathWidget(r.tex, r.kind !== "math-inline");
}

/** M6-8G：插件围栏渲染器 widget（异步 `plugin_render` → 声明式树 → 宿主建 DOM）。 */
class PluginFenceWidget extends WidgetType {
  constructor(
    readonly pluginId: string,
    readonly rendererId: string,
    readonly info: string,
    readonly source: string,
    readonly deps: PluginFenceDeps,
  ) {
    super();
  }
  eq(other: PluginFenceWidget): boolean {
    // deps 的引用身份编码了「文档路径 / 注册表 / render 注入」的变化：任一变都要重建。
    return (
      other.pluginId === this.pluginId &&
      other.rendererId === this.rendererId &&
      other.info === this.info &&
      other.source === this.source &&
      other.deps === this.deps
    );
  }
  ignoreEvent(event: Event): boolean {
    return event.type !== "mousedown";
  }
  toDOM(): HTMLElement {
    const box = document.createElement("div");
    box.className = "cm-plugin-fence";
    box.dataset.longform = "plugin-fence";
    box.dataset.longformState = "pending";
    box.textContent = LONGFORM_COPY.rendering;
    void this.deps
      .render({
        pluginId: this.pluginId,
        rendererId: this.rendererId,
        doc: this.deps.docPath,
        info: this.info,
        source: this.source,
      })
      .then((value) => {
        // 迟到结果丢弃（spec §6）：widget 已被移出 DOM（文档变更 / 显隐 / 停用）就不再注入。
        if (!box.isConnected) return;
        const check = validateTree(value);
        if (!check.ok) {
          this.showError(
            box,
            `渲染树未通过校验：${check.error.path} ${check.error.reason}`,
          );
          return;
        }
        // `treeToDom` 只使用安全 DOM API（不拼 HTML）；校验已在上面做过一遍。
        box.replaceChildren(treeToDom(check.node));
        box.dataset.longformState = "rendered";
      })
      .catch((e: unknown) => {
        if (!box.isConnected) return;
        // 撤权 / 禁用 / 停用 / 「立即卸载全部」打断在途渲染 → `CANCELLED`：宿主撤下了这次调用，
        // 不是渲染器出错。丢弃占位、不呈现错误态（与 ipc.rs `render_runtime_error` 的口径一致）：
        // 原文以代码块形态留在原地，等准入快照刷新后围栏自然退化为代码块。
        if (isCancelled(e)) {
          this.showCancelled(box);
          return;
        }
        this.showError(box, errorText(e));
      });
    return box;
  }
  /** 失败显式呈现原文 + 提示，不改写文档（spec §6「错误态」）。 */
  private showError(box: HTMLElement, message: string): void {
    box.classList.add("cm-longform-error");
    box.dataset.longformState = "error";
    const note = document.createElement("div");
    note.className = "cm-longform-error-note";
    note.textContent = LONGFORM_COPY.pluginFenceError(message);
    const pre = document.createElement("pre");
    pre.textContent = this.source;
    box.replaceChildren(note, pre);
    box.title = message;
  }
  /**
   * 在途渲染被宿主撤下（`CANCELLED`）：丢弃占位、不呈现错误态——原文以代码块形态留在原地，
   * 不加错误类、不设 `title`（撤权不是渲染器故障）。
   */
  private showCancelled(box: HTMLElement): void {
    box.dataset.longformState = "cancelled";
    const pre = document.createElement("pre");
    pre.textContent = this.source;
    box.replaceChildren(pre);
  }
}

/** 宿主错误是否是「调用被撤下」（`CANCELLED`）；IPC 拒绝形状为 `{code, message, details}`。 */
function isCancelled(e: unknown): boolean {
  return (
    typeof e === "object" &&
    e !== null &&
    (e as { code?: unknown }).code === "CANCELLED"
  );
}

type LongformState = {
  /** 区间识别结果（仅文档变化时重算）。 */
  ranges: LongformRange[];
  decos: DecorationSet;
  /** 行内公式的原子区间（方向键整体跨过）。 */
  atomic: DecorationSet;
  theme: string;
};

function buildState(
  state: EditorState,
  ranges: LongformRange[],
): LongformState {
  const theme = currentMermaidTheme();
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { ranges, decos: Decoration.none, atomic: Decoration.none, theme };
  }
  const deps = state.facet(pluginFenceConfig);
  const claims = structuralClaimRanges(editorModelOf(state));
  const entered = (from: number, to: number): boolean =>
    state.selection.ranges.some((r) => r.from < to && r.to > from);
  const decos: Array<Range<Decoration>> = [];
  const atomic: Array<Range<Decoration>> = [];
  for (const r of ranges) {
    // A39：未闭合的 display Math（closed:false）按源码呈现，不做 widget。
    // M6-8G：plugin-fence 区间没有 closed 字段，未闭合围栏不会产出区间（按源码处理）。
    if (r.kind !== "mermaid" && r.kind !== "plugin-fence" && r.closed === false) continue;
    // A43：表格块 / HTML 块 / frontmatter 内的 `$…$`、mermaid 不进入公式层；
    // 结构性占位来自模型，表格即使暂时以源码显示也不会嵌套替换。
    // v0.12.20：`claims` 已按 from 升序且互不重叠 → 二分判定，避免 O(n·m)。
    if (overlapsStructural(claims, r.from, r.to)) continue;
    // 标记显隐：严格重叠才算「进入」——光标紧贴区间边界不塌陷
    if (entered(r.from, r.to)) continue;
    const block =
      r.kind === "math-block" || r.kind === "mermaid" || r.kind === "plugin-fence";
    // block widget 必须吸附到整行，否则前导/尾随空白会多渲染一条空行。
    const from = block ? state.doc.lineAt(r.from).from : r.from;
    const to = block ? state.doc.lineAt(r.to).to : r.to;
    const deco = Decoration.replace({
      widget: widgetFor(r, theme, deps),
      block,
    });
    decos.push(deco.range(from, to));
    if (r.kind === "math-inline") atomic.push(deco.range(r.from, r.to));
  }
  return {
    ranges,
    decos: Decoration.set(decos, true),
    atomic: Decoration.set(atomic, true),
    theme,
  };
}

/** 主题变化标记（由 themeWatcher 派发；用于触发 widget 重建）。 */
const themeChanged = Annotation.define<boolean>();

const longformField = StateField.define<LongformState>({
  create: (state) => buildState(state, editorModelOf(state).longform),
  update: (value, tr) => {
    const sourceToggled =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode);
    if (tr.docChanged || sourceToggled) {
      return buildState(tr.state, editorModelOf(tr.state).longform);
    }
    // M6-8G：模型身份变化（含围栏注册表 / 准入快照重配后 editorModelField 重建）
    // 也要按新模型的 longform 重排——否则旧装饰会继续引用已撤权的注册表。
    if (
      tr.startState.field(editorModelField, false) !==
      tr.state.field(editorModelField, false)
    ) {
      return buildState(tr.state, editorModelOf(tr.state).longform);
    }
    // M6-8G：注册表 / 文档路径 / render 注入变化 → widget 需按新 deps 重建（eq 比 deps 引用）。
    if (
      tr.startState.facet(pluginFenceConfig) !== tr.state.facet(pluginFenceConfig)
    ) {
      return buildState(tr.state, value.ranges);
    }
    if (
      tr.annotation(themeChanged) !== undefined ||
      !tr.startState.selection.eq(tr.state.selection)
    ) {
      return buildState(tr.state, value.ranges);
    }
    return value;
  },
});

/** 供其他装饰层让位：已安装时返回长文区间（公式 / mermaid），未安装时返回空数组。 */
/** 主题切换 → 清缓存 + 重建 widget（深色下默认主题不可读）。 */
class ThemeWatcher {
  private observer: MutationObserver | null = null;

  constructor(private readonly view: EditorView) {
    if (typeof MutationObserver === "undefined") return;
    this.observer = new MutationObserver(() => {
      if (currentMermaidTheme() === this.view.state.field(longformField).theme) {
        return;
      }
      clearMermaidCache();
      this.view.dispatch({ annotations: themeChanged.of(true) });
    });
    this.observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
  }

  destroy(): void {
    this.observer?.disconnect();
  }
}

const themeWatcher = ViewPlugin.fromClass(ThemeWatcher);

/** 点按 widget → 光标进入区间（否则鼠标只能落在边界，源码不可编辑）。 */
const revealOnPointer = EditorView.domEventHandlers({
  mousedown(event, view) {
    const target = event.target;
    if (!(target instanceof Element)) return false;
    const host = target.closest(
      ".cm-math-inline, .cm-math-block, .cm-mermaid, .cm-plugin-fence",
    );
    if (!host) return false;
    const pos = view.posAtDOM(host);
    const range = view.state
      .field(longformField)
      .ranges.find((r) => pos >= r.from && pos <= r.to);
    if (!range) return false;
    event.preventDefault();
    view.dispatch({
      selection: { anchor: Math.min(range.from + 1, range.to - 1) },
    });
    return true;
  },
});

/** 首屏之后空闲预加载渲染器（mermaid 核心与 KaTeX 不进首屏 chunk）。 */
function scheduleRendererPreload(): void {
  const run = (): void => {
    void preloadMathRenderer();
    void preloadMermaidRenderer();
  };
  if (typeof requestIdleCallback === "function") {
    requestIdleCallback(run, { timeout: 2000 });
    return;
  }
  setTimeout(run, 200);
}

/** 长文组件装饰扩展（DocEditor 装配）。 */
export function longformExtension(): Extension {
  scheduleRendererPreload();
  return [
    editorModelField,
    longformField,
    EditorView.decorations.from(longformField, (value) => value.decos),
    EditorView.atomicRanges.of((view) => view.state.field(longformField).atomic),
    themeWatcher,
    revealOnPointer,
  ];
}

/** 本层当前**实际替换**的区间（v0.7.1 S3；供 markerHide / htmlBlocks 让位）。 */
export function longformReplacedRanges(state: EditorState): Span[] {
  const v = state.field(longformField, false);
  return v ? replacedRangesOf(v.decos, state.doc.length) : [];
}
