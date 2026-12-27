import { useEffect, useMemo, useRef } from "react";
import {
  Compartment,
  EditorState,
  Transaction,
  type Extension,
} from "@codemirror/state";
import {
  EditorView,
  ViewPlugin,
  drawSelection,
  highlightActiveLine,
  keymap,
} from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { searchKeymap, search } from "@codemirror/search";
import { markdown } from "@codemirror/lang-markdown";
import { observeKeydownPaint } from "./perfPaint";
import { GFM } from "@lezer/markdown";
import {
  blockIdExtension,
  headingNumbering as headingNumberingFacet,
  programmaticEdit,
  reconcileComposition,
  sourceMode as sourceModeFacet,
} from "./blockIds";
import {
  danglingLinks as danglingLinksFacet,
  invalidLinks as invalidLinksFacet,
  linkDisplayExtension,
  missingAssets as missingAssetsFacet,
  preserveRaw as preserveRawFacet,
} from "./linkDisplay";
import { linkViews as linkViewsFacet, type LinkView } from "./linkViews";
import { linkHoverExtension } from "./linkHover";
import { linkActivationExtension } from "./linkDisplay";
import { irisBlockExtension } from "./irisBlockDecor";
import { linkCompletion, type LinkCompletionDeps } from "./linkCompletion";
import styles from "./DocEditor.module.css";
import "./editor.css";
import { longformExtension } from "./longformDecor";
import { inkHighlighting, typography } from "./typography";
import { blockGapCaretGuard } from "./blockGapCaret";
import { selectionFreezeExtension } from "./selectionFreeze";
import {
  longformViewsExtension,
  type AssetResolver,
} from "./longformViews";
import { tableViewsExtension } from "./tableViews";
import { markerHideExtension } from "./markerHide";
import { listIndentKeymap } from "./listIndent";
import { markerSpaceHandler } from "./markerSpace";
import { pasteExtension } from "./paste";
import { htmlBlocksExtension } from "./htmlBlocks";
import { frontmatterFoldExtension } from "./frontmatterFold";
import {
  DEFAULT_PLUGIN_FENCE_DEPS,
  pluginFenceConfig,
  type PluginFenceBindings,
  type PluginFenceDeps,
} from "./pluginFence";

export interface DocEditorProps {
  text: string;
  /**
   * 权威文本替换令牌（v0.12.12 / A69）：App 每次用外部权威文本整体替换（attach /
   * 外部重载 / 冲突解决 / 回到视图前同步）就 +1。可能 `text` 与上次完全相同（等值重载）
   * 而缓冲已被改脏——只有令牌变化才保证整块替换。
   */
  docRevision?: number;
  readOnly?: boolean;
  autoFocus?: boolean;
  /** 源码模式：显示 `^id` 原文（只改装饰，不改文档）。 */
  sourceMode?: boolean;
  /**
   * 章节编号（v0.8.0，spec §2.7 / §3.5）：是否渲染解析层算出的标题编号；默认关。
   * 只作用于章编号线；关闭时 `[@sec:id]` 渲染为目标标题文字。
   */
  headingNumbering?: boolean;
  /** 目标已删除的链接 raw（S2 §4.3）；只改装饰。 */
  danglingLinks?: ReadonlySet<string>;
  /** 链接视图（S4）：悬停卡与嵌入只读渲染的数据源。 */
  linkViews?: ReadonlyMap<string, LinkView>;
  /** 缺失附件（S4 §4.4）：raw → 显示路径；渲染占位框。 */
  missingAssets?: ReadonlyMap<string, string>;
  /** 非法/逃逸链接（S6 E8）：raw → 原目标；渲染不可跳转占位。 */
  invalidLinks?: ReadonlyMap<string, string>;
  /** 索引不可用时保留原文：停用链接装饰，不隐藏内容。 */
  preserveRaw?: boolean;
  /** 当前文档 vault 相对路径；用于 `[[` 补全与插件围栏渲染（`plugin_render.doc`）。 */
  docPath?: string;
  /**
   * 插件围栏渲染的跨层依赖（M6-8G）：准入快照派生的注册表 + `plugin_render` 调用，
   * 由 App 注入（editor 不 import ipc 的值）。缺省只有内建注册表、不发起调用。
   */
  pluginFence?: PluginFenceBindings;
  /**
   * `[[` 补全的跨层依赖（architecture §3 外壳模块边界）：命令执行与候选查询由 App
   * 注入，editor 不直接 import ipc 的值。未注入时不挂补全扩展。
   */
  linkCompletionDeps?: LinkCompletionDeps;
  /** 窄屏断点（px），由 App 从 shell/breakpoints 注入；缺省 880（与 NARROW_MAX 同值）。 */
  narrowMax?: number;
  /** 图片资源解析器，由 App 注入（经 ipc/commands）；缺省恒 null。 */
  resolveAsset?: AssetResolver;
  /**
   * 粘贴图片落盘命令（v0.15.0 阶段 3；由 App 注入，editor 不 import ipc 的值）。
   * 缺省时粘贴图片显式报错、不插入链接。
   */
  saveAsset?: (args: {
    doc: string;
    ext: string;
    data: string;
  }) => Promise<{ path: string }>;
  /** 粘贴失败提示（v0.15.0 阶段 3；App 注入 → toast）。 */
  onPasteError?: (message: string) => void;
  /** 光标闪烁周期（ms），由 App 从 motion token 注入；缺省 1200（CM6 默认、= --dur-caret）。 */
  caretBlinkMs?: number;
  /** 光标/选区变化；反链面板用它同步当前块（S3）。 */
  onSelectionChange?: (offset: number) => void;
  /** 测试钩子：`[[` 触发补全时回调。 */
  onCompletionOpen?: () => void;
  /** 点击块徽记复制标准块链接（S2）。 */
  onCopyBlockLink?: (blockId: string) => void;
  /**
   * 链接激活（v0.12.14 / A50）：⌘/Ctrl+点击或聚焦链接后回车 → 跳内部目标。
   * 外部 URL 与索引不可用时不回调。
   */
  onOpenLink?: (target: { doc: string; block: string | null }) => void;
  onChange: (text: string, composing: boolean) => void;
  onBlur?: () => void;
  /** 视图创建后回调一次；测试与未来扩展用，不改变行为。 */
  onReady?: (view: EditorView) => void;
  /** 测试构建专用：keydown → 下一帧的耗时样本。 */
  onPerf?: (ms: number) => void;
  /** 测试构建专用：keydown → double-rAF（帧预算代理，不是 paint；见 hardening.md）。 */
  onPerfFrame?: (ms: number) => void;
  /** 测试构建专用：keydown → 下一次绘制（Event Timing API，B40 真实 paint）。 */
  onPerfPaint?: (ms: number) => void;
  /** 测试构建专用：长文组件渲染稳定后的计数（E1 渲染证据的机器断言来源）。 */
  onLongformRendered?: (counts: LongformRenderCounts) => void;
  /** 测试构建专用：长文组件（S4）渲染稳定后的计数（E1 渲染证据的机器断言来源）。 */
  onLongformViewsRendered?: (counts: LongformViewsRenderCounts) => void;
  /**
   * 测试构建专用：Markdown 语法呈现稳定后的计数（v0.7.1 S10；E1 机器断言来源）。
   *
   * v0.7.0 的 E1 只断言长文组件（公式 / mermaid），**新语法一个都没断言**——审查 P1-5。
   * 这里把「标记隐身 / 徽记 / 复选框 / 删除线 / 折叠占位」变成可机械断言的 DOM 计数。
   */
  onSyntaxRendered?: (counts: SyntaxRenderCounts) => void;
}

/** Markdown 语法呈现计数（v0.7.1 S10）。 */
export interface SyntaxRenderCounts {
  /** 视口内**仍可见**的语法标记 span 数：普通模式（光标在结构外）必须为 0。 */
  marker_visible: number;
  /** 任务列表复选框（只读呈现）。 */
  task_box: number;
  /** HTML 注释徽记（块级 + 行内）。 */
  comment_badge: number;
  /** frontmatter 折叠徽记。 */
  fm_badge: number;
  /** 删除线。 */
  strike: number;
  /** 加粗 / 斜体 / 行内代码。 */
  strong: number;
  em: number;
  inline_code: number;
  /** 围栏 / Setext 整行折叠的零高占位。 */
  fold_gap: number;
  /** 原生 HTML 块标签。 */
  html_label: number;
  /** 表格单元格内联：链接与子集外提示。 */
  cell_link: number;
  cell_hint: number;
}

/** S4/S5 长文组件渲染计数（callout / 题注 / 交叉引用 / 脚注 / 表格组件）。 */
export interface LongformViewsRenderCounts {
  callout: number;
  callout_unknown: number;
  figure: number;
  /** 插图加载失败（`data-longform-state="error"`）。与 `figure` 互斥，E1 必须断言为 0。 */
  figure_error: number;
  table_caption: number;
  heading_number: number;
  crossref: number;
  crossref_dangling: number;
  footnote_marker: number;
  margin_note: number;
  footnote_end: number;
  table_widget: number;
  table_broken: number;
}

/** 长文组件渲染计数（`.cm-math-*` / `.cm-mermaid` 的实际 DOM 结果）。 */
export interface LongformRenderCounts {
  math_inline: number;
  math_block: number;
  mermaid_svg: number;
  math_error: number;
  mermaid_error: number;
}

const EMPTY_MAP: ReadonlyMap<string, never> = new Map<string, never>();

const editableComp = new Compartment();
/**
 * 历史（撤销栈）单独放 Compartment：spec §3.1 要求「CM6 撤销栈随重挂重置」。
 * 同路径重挂（属性写回 / 冻结 ID / 改链）走的是「外部换文」effect，此前只给替换事务
 * 加了 `addToHistory(false)`，history() 扩展本身从不重建——旧 change 的逆操作会被映射到
 * 新文档偏移上，⌘Z 可能破坏 frontmatter 并被自动保存落盘（v0.4.1）。
 */
const historyComp = new Compartment();
const sourceComp = new Compartment();
/** 章节编号开关（v0.8.0）：只重配装饰，不产生文档变化。 */
const numberingComp = new Compartment();
const linkStatusComp = new Compartment();
const linkViewsComp = new Compartment();
const assetComp = new Compartment();
/** M6-8G：插件围栏依赖（准入注册表 / 文档路径 / render 注入）——只重配装饰，不触碰文档。 */
const pluginFenceComp = new Compartment();

/**
 * 编辑器主题 spec（**模块级**）。
 *
 * 此前写在 useEffect 里：App.tsx 用 key={selected} 切文档会重挂 DocEditor，每次
 * 挂载都新建一份 StyleModule，而 @codemirror/view 全文没有 unmount——旧模块永不
 * 卸载，一个会话切 200 篇笔记就堆 200 份规则进 adoptedStyleSheets，既拖慢样式
 * 重算，也让后续改主题出现幽灵规则。
 */
const EDITOR_THEME_SPEC = {
  "&": {
    height: "100%",
    backgroundColor: "var(--paper)",
    color: "var(--ink)",
    fontSize: "var(--fs-prose)",
    caretColor: "var(--accent)",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: "var(--font-prose)",
    lineHeight: "var(--lh-prose)",
  },
  /*
   * v0.10.2：`--raised` 与 `--paper` 同值 → 浅色下选区不可见（P0）。
   * spec §3.5「光标与当前行」：选区底色为中性墨色派生，且必须与原生 `::selection`
   * 同色（tokens.css 的 `::selection` 用 `--selection`）。
   *
   * 必须 `!important`：CM6 baseTheme 的聚焦态选中是
   * `&light.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground`
   * （#d7d4f0，特异性 0,5,0），而 `EditorView.theme` **不支持 `&light`**
   * （`buildTheme` 只认 `&`，其它 `&xxx` 抛 `Unsupported selector`——写上去会
   * 让整个应用白屏）。baseTheme 的 light/dark 类名是运行时生成的，无法在业务
   * 主题里用同形选择器对拍，故用 `!important` 覆盖这一条。
   */
  "& .cm-selectionBackground": {
    backgroundColor: "var(--selection) !important",
  },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground": {
    backgroundColor: "var(--selection) !important",
  },
  ".cm-cursor, .cm-dropCursor": {
    borderLeftColor: "var(--accent)",
  },
  ".cm-tooltip": {
    border: "none",
    background: "transparent",
    boxShadow: "none",
    // CM6 base 的 .cm-tooltip 是 z-index:500，会画在模态浮层
    // （--z-overlay:40 / --z-toast:60）之上。补全弹窗与
    // 链接悬停卡都必须留在编辑器层内。
    zIndex: "var(--z-menu)",
  },
  ".cm-block-id": {
    fontFamily: "var(--font-mono)",
    fontSize: "var(--fs-12)",
    // 徽记是用户要读要复制的 ID，不是装饰：--muted（3.2:1）不达 AA，
    // tokens.css:32 明写 --muted 只留给图标与装饰。
    color: "var(--text-secondary)",
    border: "var(--hairline)",
    borderRadius: "var(--r-1)",
    padding: "0 var(--sp-1)",
    // 行内徽标的光学对齐：没有对应 token，保留像素微调
    verticalAlign: "2px",
    cursor: "copy",
  },
  ".cm-block-id-source": {
    fontFamily: "var(--font-mono)",
    fontSize: "var(--fs-12)",
    color: "var(--text-secondary)",
    // --line 是边框 token（tokens.css:29），不能当底色用
    backgroundColor: "var(--shell)",
    borderRadius: "var(--r-1)",
  },
  ".cm-link-text": {
    color: "var(--accent)",
    textDecoration: "underline",
    // 下划线的光学参数：没有对应 token
    textUnderlineOffset: "2px",
    textDecorationThickness: "1px",
  },
  ".cm-link-dangling": {
    textDecorationStyle: "dotted",
  },
  ".cm-invalid-link": {
    padding: "0 var(--sp-1)",
    border: "1px dashed var(--warning)",
    borderRadius: "var(--r-1)",
    color: "var(--warning)",
    fontFamily: "var(--font-ui)",
    fontSize: "var(--fs-12)",
    verticalAlign: "1px",
  },
  ".cm-link-dangling-note": {
    marginLeft: "var(--sp-1)",
    padding: "0 var(--sp-1)",
    border: "var(--hairline)",
    borderRadius: "var(--r-1)",
    color: "var(--text-secondary)",
    fontFamily: "var(--font-ui)",
    fontSize: "var(--fs-12)",
    verticalAlign: "2px",
  },
  ".cm-link-ref-bracket": {
    color: "var(--accent)",
    fontFamily: "var(--font-ui)",
    fontSize: "var(--fs-12)",
  },
  ".cm-embed": {
    display: "block",
    margin: "0.5em 0",
    padding: "var(--sp-2) var(--sp-3)",
    border: "var(--hairline)",
    borderLeft: "2px solid var(--accent)",
    borderRadius: "var(--r-1)",
    // 嵌入块是「凹进去的引文」：用 --shell 实底表达层级，
    // 不自造 color-mix(shell 40%) 这类 token 集里没有的半透明底。
    background: "var(--shell)",
    fontFamily: "var(--font-ui)",
  },
  ".cm-embed[data-dangling='true']": {
    borderLeftStyle: "dashed",
  },
  ".cm-embed-head": {
    display: "block",
    fontSize: "var(--fs-12)",
    color: "var(--text-secondary)",
    // 字间距是排版参数：没有对应 token
    letterSpacing: "0.04em",
    marginBottom: "var(--sp-1)",
  },
  ".cm-embed-where": {
    marginLeft: "var(--sp-2)",
    fontFamily: "var(--font-mono)",
    fontSize: "var(--fs-12)",
  },
  ".cm-embed-body": {
    display: "block",
    fontFamily: "var(--font-prose)",
    fontSize: "var(--fs-14)",
    lineHeight: "var(--lh-prose)",
    color: "var(--ink)",
    whiteSpace: "pre-wrap",
  },
  ".cm-link-card": {
    // 悬停卡的宽度上限是布局约束：没有对应 token
    maxWidth: "320px",
    padding: "var(--sp-2) var(--sp-3)",
    border: "var(--hairline)",
    borderRadius: "var(--r-1)",
    background: "var(--paper)",
    // 卡片浮在 --paper 正文上，同色叠同色只靠 1px 发丝线分不开；
    // --shadow-popover 本就是为浮层准备的 token。
    boxShadow: "var(--shadow-popover)",
    fontFamily: "var(--font-ui)",
    fontSize: "var(--fs-12)",
    lineHeight: "var(--lh-ui)",
  },
  ".cm-link-card-title": {
    fontWeight: "var(--fw-medium)",
    color: "var(--ink)",
    marginBottom: "var(--sp-1)",
  },
  ".cm-link-card-row": {
    display: "flex",
    gap: "var(--sp-2)",
  },
  ".cm-link-card-label": {
    flexShrink: 0,
    color: "var(--text-secondary)",
  },
  ".cm-link-card-value": {
    color: "var(--ink)",
    overflowWrap: "anywhere",
  },
  ".cm-link-card-dangling": {
    marginTop: "var(--sp-1)",
    color: "var(--text-secondary)",
    fontSize: "var(--fs-12)",
  },
  ".cm-asset-missing": {
    display: "inline-block",
    padding: "var(--sp-1) var(--sp-2)",
    border: "1px dashed var(--line)",
    borderRadius: "var(--r-1)",
    color: "var(--text-secondary)",
    fontFamily: "var(--font-ui)",
    fontSize: "var(--fs-12)",
    verticalAlign: "2px",
  },
  ".cm-tooltip.cm-tooltip-autocomplete": {
    border: "var(--hairline)",
    borderRadius: "var(--r-1)",
    background: "var(--paper)",
    // 补全弹窗是菜单类（v0.6.0 S2：三级阴影各自绑定用途）。
    boxShadow: "var(--shadow-menu)",
    overflow: "hidden",
  },
  // 补全弹窗：选择器必须带 `.cm-tooltip` 前缀。@codemirror/autocomplete 的
  // base theme 生成 `.cm-tooltip.cm-tooltip-autocomplete > ul`（特异度 0,3,1），
  // 而 CM6 主题只提升样式表顺序、**不提升特异度**——写成
  // `.cm-tooltip-autocomplete > ul`（0,2,1）会让下面三条全部是死代码，
  // 弹窗退回 base 的 monospace / max-height:10em / 1px 3px padding。
  ".cm-tooltip.cm-tooltip-autocomplete > ul": {
    fontFamily: "var(--font-ui)",
    fontSize: "var(--fs-13)",
    lineHeight: "var(--lh-ui)",
    maxHeight: "260px",
    // base 是 min(700px, 95vw)，会横向溢出 68ch 正文栏
    maxWidth: "min(520px, 92vw)",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": {
    padding: "var(--sp-1) var(--sp-2)",
    color: "var(--ink)",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]": {
    // 纸面浮层：`--raised` 空操作，选中改用 `--shell`（spec §3.5「选中语言」）
    background: "var(--shell)",
    color: "var(--ink)",
  },
  ".cm-tooltip.cm-tooltip-autocomplete .cm-completionDetail": {
    color: "var(--text-secondary)",
    fontSize: "var(--fs-12)",
    fontStyle: "normal",
    marginLeft: "var(--sp-2)",
  },
  ".cm-content": {
    maxWidth: "var(--content-width)",
    margin: "0 auto",
    // 40vh 是「滚过末尾」的留白 hack，不是间距：刻意不进 token
    padding: "var(--sp-6) var(--sp-4) 40vh",
  },
};

/**
 * CM6 的 `dark` 标记是**静态**的（themeClasses 据此选 baseLightID / baseDarkID），
 * 而应用主题随 data-theme 动态切换。不声明 dark 时，深色下 base theme 的 `&light`
 * 规则（caret 黑、selection #d9d9d9、tooltip #f5f5f5、button 灰白渐变）继续生效——
 * 现在靠本 spec 逐条覆盖侥幸压住，但任何新增 CM 扩展（fold gutter / panel /
 * snippet）都会在深色下漏出浅色值。故建两份实例 + Compartment 按主题重配。
 */
const EDITOR_THEME_LIGHT = EditorView.theme(EDITOR_THEME_SPEC);
const EDITOR_THEME_DARK = EditorView.theme(EDITOR_THEME_SPEC, { dark: true });
const themeComp = new Compartment();

function currentEditorMode(): "light" | "dark" {
  return document.documentElement.dataset.theme === "dark" ? "dark" : "light";
}

function currentEditorTheme(): Extension {
  return currentEditorMode() === "dark" ? EDITOR_THEME_DARK : EDITOR_THEME_LIGHT;
}

/** data-theme 变化时重配 themeComp（与 longformDecor 的 ThemeWatcher 同构）。 */
const themeWatcher = ViewPlugin.fromClass(
  class {
    private mode: "light" | "dark";
    private observer: MutationObserver | null = null;
    constructor(private readonly view: EditorView) {
      this.mode = currentEditorMode();
      if (typeof MutationObserver === "undefined") return;
      this.observer = new MutationObserver(() => {
        const next = currentEditorMode();
        if (next === this.mode) return;
        this.mode = next;
        this.view.dispatch({
          effects: themeComp.reconfigure(
            next === "dark" ? EDITOR_THEME_DARK : EDITOR_THEME_LIGHT,
          ),
        });
      });
      this.observer.observe(document.documentElement, {
        attributes: true,
        attributeFilter: ["data-theme"],
      });
    }
    destroy(): void {
      this.observer?.disconnect();
    }
  },
);


/** 文档编辑器（S2）：CM6 可编辑 + 历史 + 「砚」prose 主题。外部换文时重建内容。 */
export function DocEditor({
  text,
  docRevision = 0,
  readOnly = false,
  autoFocus = false,
  sourceMode = false,
  headingNumbering = false,
  danglingLinks,
  linkViews,
  missingAssets,
  invalidLinks,
  preserveRaw = false,
  docPath,
  pluginFence,
  linkCompletionDeps,
  narrowMax,
  resolveAsset,
  saveAsset,
  onPasteError,
  caretBlinkMs = 1200,
  onSelectionChange,
  onCompletionOpen,
  onCopyBlockLink,
  onOpenLink,
  onChange,
  onBlur,
  onReady,
  onPerf,
  onPerfFrame,
  onPerfPaint,
  onLongformRendered,
  onLongformViewsRendered,
  onSyntaxRendered,
}: DocEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const lastEmitted = useRef(text);
  const appliedRevisionRef = useRef(docRevision);
  const programmatic = useRef(false);
  const onChangeRef = useRef(onChange);
  const onBlurRef = useRef(onBlur);
  const onReadyRef = useRef(onReady);
  const onPerfRef = useRef(onPerf);
  const onPerfFrameRef = useRef(onPerfFrame);
  const onPerfPaintRef = useRef(onPerfPaint);
  const paintEnabled = onPerfPaint !== undefined;
  const keyAtRef = useRef<number | null>(null);
  const compositionStartRef = useRef<string | null>(null);
  const onCopyBlockLinkRef = useRef(onCopyBlockLink);
  const onOpenLinkRef = useRef(onOpenLink);
  onOpenLinkRef.current = onOpenLink;
  const onSelectionChangeRef = useRef(onSelectionChange);
  const onCompletionOpenRef = useRef(onCompletionOpen);
  onChangeRef.current = onChange;
  onBlurRef.current = onBlur;
  onReadyRef.current = onReady;
  onPerfRef.current = onPerf;
  onPerfFrameRef.current = onPerfFrame;
  onPerfPaintRef.current = onPerfPaint;
  const onLongformRef = useRef(onLongformRendered);
  onLongformRef.current = onLongformRendered;
  const onLongformViewsRef = useRef(onLongformViewsRendered);
  onLongformViewsRef.current = onLongformViewsRendered;
  const onSyntaxRef = useRef(onSyntaxRendered);
  onSyntaxRef.current = onSyntaxRendered;
  onCopyBlockLinkRef.current = onCopyBlockLink;
  onSelectionChangeRef.current = onSelectionChange;
  onCompletionOpenRef.current = onCompletionOpen;
  const saveAssetRef = useRef(saveAsset);
  saveAssetRef.current = saveAsset;
  const onPasteErrorRef = useRef(onPasteError);
  onPasteErrorRef.current = onPasteError;

  // M6-8G：插件围栏依赖。`docPath` 用本组件已有的 prop；未注入时退化为「只有内建注册表」。
  // 引用身份即 facet 的「是否变化」判据——App 用 useMemo 稳定 renderers / render 引用。
  const fenceRenderers =
    pluginFence?.renderers ?? DEFAULT_PLUGIN_FENCE_DEPS.renderers;
  const fenceRender = pluginFence?.render ?? DEFAULT_PLUGIN_FENCE_DEPS.render;
  const fenceDeps = useMemo<PluginFenceDeps>(
    () => ({ renderers: fenceRenderers, docPath: docPath ?? "", render: fenceRender }),
    [fenceRenderers, fenceRender, docPath],
  );

  // B40：只有测试构建传入 onPerfPaint 时才挂 Event Timing observer（生产零 observer）。
  useEffect(() => {
    if (!paintEnabled) return;
    return observeKeydownPaint((ms) => onPerfPaintRef.current?.(ms)) ?? undefined;
  }, [paintEnabled]);

  useEffect(() => {
    if (!host.current) return;
    const state = EditorState.create({
      doc: text,
      extensions: [
        editableComp.of(EditorState.readOnly.of(readOnly)),
        historyComp.of(history()),
        pluginFenceComp.of(pluginFenceConfig.of(fenceDeps)),
        blockIdExtension({
          onCopyLink: (id) => onCopyBlockLinkRef.current?.(id),
        }),
        linkDisplayExtension(),
        linkActivationExtension((target) => onOpenLinkRef.current?.(target)),
        irisBlockExtension(),
        longformExtension(),
        longformViewsExtension({ narrowMax, resolveAsset }),
        tableViewsExtension(),
        // v0.7.0 S1：标准 Markdown 语法标记显隐（spec §3.1 v0.43）。让位给既有 widget
        // （表格 / 公式 / 图 / callout / 交叉引用 / 脚注 / 行尾 ID），源码模式一律原文。
        markerHideExtension(),
        search({ top: true }),
        // v0.7.0 S3：HTML 注释折叠为徽记（不进入正文、导出不含）；原生 HTML 块按原文
        // 显示并标注（spec §3.1 v0.43 / §2.7.1）。
        htmlBlocksExtension(),
        // v0.7.1 S2：frontmatter 折叠为徽记（不进入正文呈现；区间内不参与标记显隐与
        // 正文排版，spec §2.7.1 v0.44）。
        frontmatterFoldExtension(),
        linkHoverExtension(),
        linkStatusComp.of(danglingLinksFacet.of(danglingLinks ?? new Set())),
        linkViewsComp.of(linkViewsFacet.of(linkViews ?? new Map())),
        assetComp.of([
          missingAssetsFacet.of(missingAssets ?? new Map()),
          invalidLinksFacet.of(invalidLinks ?? new Map()),
          preserveRawFacet.of(preserveRaw),
        ]),
        ...(docPath && linkCompletionDeps
          ? [
              linkCompletion(docPath, linkCompletionDeps, () =>
                onCompletionOpenRef.current?.(),
              ),
            ]
          : []),
        sourceComp.of(sourceModeFacet.of(sourceMode)),
        numberingComp.of(headingNumberingFacet.of(headingNumbering)),
        keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap]),
        // v0.11.20（ADR-0039）：Tab / Shift+Tab（⌘] / ⌘[ 同口径）按 Markdown 列表层级
        // 嵌套 / 退层，其余行按缩进单位整体缩进。模块内已用 `Prec.high` 盖过 defaultKeymap
        // 的纯文本缩进。
        listIndentKeymap,
        // v0.7.0 S4：GFM 基座（表格 / 任务列表 / 删除线 / 自动链接）。刻意**不**用
        // lang-markdown 的 `markdownLanguage`——它额外带上下标与 emoji 短码，超出
        // spec §2.7.1 的构造清单；这里只挂 GFM 扩展。围栏内部语法高亮需要语言包，
        // 按 architecture §6「依赖最小化」本版本不引入（记录为残余）。
        markdown({ extensions: GFM }),
        // v0.6.0 S8：正文排版契约（spec §3.5「正文」九类，v0.43 补入「强调」）。行装饰读语法树，
        // 只装饰视口内行；inkHighlighting 把 Lezer tag 映射到「墨/次要/朱砂」三档。
        typography,
        inkHighlighting,
        // v0.12.16：块分隔光标守卫——方向键 / 词级移动 / 指针定位不得把光标放到折叠为
        // 零高的块分隔行上（否则该行被「触碰即展开」撑成整行高，内容下移一行）。只拦
        // 纯选择集事务，删除语义零改动（见 blockGapCaret.ts 头部的实测依据）。
        blockGapCaretGuard,
        // v0.15.0（M-05 / M-06）：范围选区呈现冻结——拖拽期间与非空选区不展开沿途标记、
        // 不弹开折叠空行、不撤回列表标记列（spec §3.1「范围选区不展开沿途标记」）。
        selectionFreezeExtension,
        // v0.15.0（M-16）：生产编辑器开启多光标——此前只有测试组合装这个 facet，
        // 「多光标」在生产里等于不存在。
        EditorState.allowMultipleSelections.of(true),
        /*
         * v0.6.0 S10：`drawSelection()` 此前**全仓零命中**——`.cm-cursor` /
         * `.cm-cursorLayer` / `.cm-selectionBackground` 从不在 DOM 里，
         * `EDITOR_THEME_SPEC` 里那两条规则是**死代码**；实际用的是浏览器原生 caret +
         * `::selection`。装上后两条规则才生效，且光标闪烁可由 CSS 改成渐隐渐显。
         * `cursorBlinkRate` 走 CM6 的 `setBlinkRate`（写**内联** animationDuration），
         * 所以 CSS 只能覆盖 animation-name / timing-function，不能覆盖 duration。
         */
        // v0.10.2：时长走 `--dur-caret` token（减少动态效果下 motionMs 返回 0 = 常亮）。
        drawSelection({ cursorBlinkRate: caretBlinkMs }),
        // 当前行高亮：CM6 base 色是青蓝 #cceeff44，**违反「唯一强调色朱砂」**——
        // 必须同时给 token 覆盖（见 editor.css 的 .cm-activeLine）。
        highlightActiveLine(),
        EditorView.lineWrapping,
        EditorView.updateListener.of((u) => {
          if (u.docChanged) {
            lastEmitted.current = u.state.doc.toString();
            // 外部换文（程序 dispatch）不算用户编辑，不得触发保存
            if (!programmatic.current) {
              onChangeRef.current?.(lastEmitted.current, u.view.composing);
            }
            const keyAt = keyAtRef.current;
            keyAtRef.current = null;
            if (keyAt !== null && onPerfRef.current) {
              const sample = onPerfRef.current;
              requestAnimationFrame(() => sample(performance.now() - keyAt));
            }
            // 帧预算代理：第一帧绘制完成后的下一个 rAF；只用于趋势，不得当 paint。
            if (keyAt !== null && onPerfFrameRef.current) {
              const sampleFrame = onPerfFrameRef.current;
              requestAnimationFrame(() => {
                requestAnimationFrame(() => sampleFrame(performance.now() - keyAt));
              });
            }
          }
          if (!u.docChanged && u.selectionSet) {
            // 光标移动口径（方向键等只改选区不改正文）：同样采样 keydown → 下一帧
            const moveKeyAt = keyAtRef.current;
            keyAtRef.current = null;
            if (moveKeyAt !== null && onPerfRef.current) {
              const sample = onPerfRef.current;
              requestAnimationFrame(() => sample(performance.now() - moveKeyAt));
            }
          }
          if (u.docChanged || u.selectionSet) {
            onSelectionChangeRef.current?.(u.state.selection.main.head);
          }
          if (u.focusChanged && !u.view.hasFocus) {
            onBlurRef.current?.();
          }
        }),
        // v0.11.20（ADR-0039）：行首块标记后的全角空格转半角（输入辅助，不是方言扩展；
        // 组合事务期间不重写）。
        EditorView.inputHandler.of(markerSpaceHandler),
        // v0.15.0 阶段 3（spec §3.1）：粘贴处理——图片落盘插标准链接 / HTML 清洗转
        // Markdown / 纯文本交给默认粘贴；依赖由 App 注入（editor 不 import ipc 的值）。
        pasteExtension({
          docPath: docPath ?? "",
          saveAsset: (args) => {
            const fn = saveAssetRef.current;
            if (!fn) return Promise.reject(new Error("未接入图片保存命令"));
            return fn(args);
          },
          onError: (message) => onPasteErrorRef.current?.(message),
        }),
        // 组合结束补一次非组合态变更：不依赖 CM6 是否额外补发 docChanged
        EditorView.domEventHandlers({
          mousedown: () => {
            // 鼠标点击不计入击键延迟采样
            keyAtRef.current = null;
            return false;
          },
          keydown: (event) => {
            if (!event.isComposing) keyAtRef.current = performance.now();
            return false;
          },
          beforeinput: () => {
            keyAtRef.current = performance.now();
            return false;
          },
          compositionstart: (_event, view) => {
            compositionStartRef.current = view.state.doc.toString();
            return false;
          },
          compositionend: (_event, view) => {
            const before = compositionStartRef.current;
            compositionStartRef.current = null;
            // 组合事务不重写；结束后补一次 ID 仲裁，避免组合终态永久绕过。
            setTimeout(() => {
              if (!view.dom.isConnected) return;
              if (before !== null) reconcileComposition(view, before);
              onChangeRef.current?.(view.state.doc.toString(), false);
            }, 0);
            return false;
          },
        }),
        themeComp.of(currentEditorTheme()),
        themeWatcher,
      ],
    });
    const view = new EditorView({ state, parent: host.current });
    viewRef.current = view;
    onReadyRef.current?.(view);
    // 捕获阶段记录击键时刻：CM6 的 keymap 在冒泡阶段同步 dispatch 选区变更，
    // 晚于 domEventHandlers 的 keydown，会让「光标移动」口径采不到样本。
    const hostEl = host.current;
    const onKeyDownCapture = (event: KeyboardEvent) => {
      if (!event.isComposing) keyAtRef.current = performance.now();
    };
    hostEl?.addEventListener("keydown", onKeyDownCapture, true);
    return () => {
      hostEl?.removeEventListener("keydown", onKeyDownCapture, true);
      view.destroy();
      viewRef.current = null;
    };
    // 仅创建一次；text 的外部更新由下方 effect 处理
  }, []);

  // 测试构建专用：长文组件渲染稳定（计数连续两次不变）后上报一次，供 E1 渲染证据断言
  useEffect(() => {
    if (!onLongformRef.current && !onLongformViewsRef.current && !onSyntaxRef.current) return;
    let last = "";
    let stable = 0;
    const timer = window.setInterval(() => {
      const view = viewRef.current;
      if (!view) return;
      const root = view.dom;
      const q = (kind: string) =>
        root.querySelectorAll(`[data-longform="${kind}"][data-longform-state="rendered"]`)
          .length;
      const n = (selector: string) => root.querySelectorAll(selector).length;
      const syntaxCounts: SyntaxRenderCounts = {
        marker_visible: n(".cm-ink-tok-marker"),
        task_box: n(".cm-ink-task-box"),
        comment_badge: n(".cm-ink-comment-badge"),
        fm_badge: n(".cm-fm-badge"),
        strike: n(".cm-ink-strike"),
        strong: n(".cm-ink-strong"),
        em: n(".cm-ink-em"),
        inline_code: n(".cm-ink-inline-code"),
        fold_gap: n(".cm-ink-fold-gap"),
        html_label: n(".cm-ink-html-label"),
        cell_link: n(".cm-ink-cell-link"),
        cell_hint: n(".cm-ink-cell-hint"),
      };
      const viewCounts: LongformViewsRenderCounts = {
        callout: q("callout"),
        callout_unknown: q("callout-unknown"),
        figure: q("figure"),
        // 不能走 q()：q() 只认 rendered，失败态要单独数（照 math_error 的写法）。
        figure_error: root.querySelectorAll(
          '[data-longform="figure"][data-longform-state="error"]',
        ).length,
        table_caption: q("table-caption"),
        heading_number: q("heading-number"),
        crossref: q("crossref"),
        crossref_dangling: q("crossref-dangling"),
        footnote_marker: q("fn-marker"),
        margin_note: q("fn-margin"),
        footnote_end: q("fn-end"),
        table_widget: q("table"),
        table_broken: q("table-broken"),
      };
      const counts: LongformRenderCounts = {
        math_inline: root.querySelectorAll(
          '[data-longform="math-inline"][data-longform-state="rendered"]',
        ).length,
        math_block: root.querySelectorAll(
          '[data-longform="math-block"][data-longform-state="rendered"]',
        ).length,
        mermaid_svg: root.querySelectorAll(
          '[data-longform="mermaid"][data-longform-state="rendered"]',
        ).length,
        math_error: root.querySelectorAll(
          '[data-longform="math-inline"][data-longform-state="error"], [data-longform="math-block"][data-longform-state="error"]',
        ).length,
        mermaid_error: root.querySelectorAll(
          '[data-longform="mermaid"][data-longform-state="error"]',
        ).length,
      };
      const sig = JSON.stringify([counts, viewCounts, syntaxCounts]);
      if (sig === last) {
        stable += 1;
        if (stable === 2) {
          onLongformRef.current?.(counts);
          onLongformViewsRef.current?.(viewCounts);
          onSyntaxRef.current?.(syntaxCounts);
        }
      } else {
        last = sig;
        stable = 0;
      }
    }, 300);
    return () => window.clearInterval(timer);
  }, []);

  // 外部换文（重新载入 / 打开文档）：整体替换，保留视图实例。
  // v0.12.12 / A69：除 text 变化外，`docRevision` 递増也强制整块替换——等值外部重载
  // （磁盘内容与旧 prop 相同、但缓冲已被改脏）必须覆盖缓冲，否则 `editorText` 就是第二真相。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (text !== lastEmitted.current || docRevision !== appliedRevisionRef.current) {
      appliedRevisionRef.current = docRevision;
      lastEmitted.current = text;
      // v0.12.13 复核修补：权威文本与缓冲**已经一致**时不必整块替换。revision 令牌是为了
      // 覆盖「prop 等值但缓冲被改脏」（A69），不是为了让干净缓冲也重放一次事务——那会
      // 白丢撤销栈、把光标甩到文末，并多发一次选区通知（大纲高亮跟着跳）。
      if (view.state.doc.toString() !== text) {
        programmatic.current = true;
        view.dispatch({
          changes: { from: 0, to: view.state.doc.length, insert: text },
          // 程序化换文不进入撤销栈、不参与 ID 仲裁；文档切换由父层 key 重建状态
          annotations: [programmaticEdit.of(true), Transaction.addToHistory.of(false)],
          // 重挂即重置撤销栈（spec §3.1）：旧栈的逆操作会映射到新文档偏移上，
          // ⌘Z 可能破坏 frontmatter。属性编辑用单步撤销提示补偿。
          effects: historyComp.reconfigure(history()),
        });
        programmatic.current = false;
      }
    }
    if (autoFocus) view.focus();
  }, [text, docRevision, autoFocus]);

  // 只读切换（冲突期间）
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: editableComp.reconfigure(EditorState.readOnly.of(readOnly)),
    });
  }, [readOnly]);

  // M6-8G：插件围栏依赖变化（准入快照刷新 / 切文档 / render 注入变化）→ 只重配 facet，
  // 不触碰文档、不触发保存。facet 引用相等时短路（同 linkViews 的写法）。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (view.state.facet(pluginFenceConfig) === fenceDeps) return;
    view.dispatch({
      effects: pluginFenceComp.reconfigure(pluginFenceConfig.of(fenceDeps)),
    });
  }, [fenceDeps]);

  // 源码模式切换：只重配装饰，不产生文档变化，因此不触发保存。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (view.state.facet(sourceModeFacet) === sourceMode) return;
    view.dispatch({
      effects: sourceComp.reconfigure(sourceModeFacet.of(sourceMode)),
    });
  }, [sourceMode]);

  // 章节编号开关切换：同样只重配装饰，不产生文档变化、不触发保存（v0.8.0）。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (view.state.facet(headingNumberingFacet) === headingNumbering) return;
    view.dispatch({
      effects: numberingComp.reconfigure(
        headingNumberingFacet.of(headingNumbering),
      ),
    });
  }, [headingNumbering]);

  // 悬空链接状态只重配装饰；不触碰文档、不触发保存。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (view.state.facet(danglingLinksFacet) === danglingLinks) return;
    view.dispatch({
      effects: linkStatusComp.reconfigure(
        danglingLinksFacet.of(danglingLinks ?? new Set()),
      ),
    });
  }, [danglingLinks]);

  // 链接视图（悬停卡/嵌入）只重配装饰；不触碰文档、不触发保存。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const next = linkViews ?? EMPTY_MAP;
    if (view.state.facet(linkViewsFacet) === next) return;
    view.dispatch({
      effects: linkViewsComp.reconfigure(linkViewsFacet.of(next)),
    });
  }, [linkViews]);

  // 缺失附件占位与「保留原文」模式只重配装饰；不触碰文档、不触发保存。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const nextAssets = missingAssets ?? EMPTY_MAP;
    const nextInvalid = invalidLinks ?? EMPTY_MAP;
    if (
      view.state.facet(missingAssetsFacet) === nextAssets &&
      view.state.facet(invalidLinksFacet) === nextInvalid &&
      view.state.facet(preserveRawFacet) === preserveRaw
    ) {
      return;
    }
    view.dispatch({
      effects: assetComp.reconfigure([
        missingAssetsFacet.of(nextAssets),
        invalidLinksFacet.of(nextInvalid),
        preserveRawFacet.of(preserveRaw),
      ]),
    });
  }, [missingAssets, invalidLinks, preserveRaw]);

  return (
    <div
      className={styles.editor}
      ref={host}
      data-readonly={readOnly ? "true" : undefined}
      // data-readonly 只驱动视觉角标（DocEditor.module.css）；辅助技术此前无从
      // 得知文档已只读（冲突/属性写回/导航锁期间）。
      aria-readonly={readOnly ? "true" : undefined}
    />
  );
}
