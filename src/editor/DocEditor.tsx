import { useEffect, useRef } from "react";
import { Compartment, EditorState, Transaction } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import {
  blockIdExtension,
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
import { linkCompletion } from "./linkCompletion";
import styles from "./DocEditor.module.css";
import "./editor.css";
import { longformExtension } from "./longformDecor";

export interface DocEditorProps {
  text: string;
  readOnly?: boolean;
  autoFocus?: boolean;
  /** 源码模式：显示 `^id` 原文（只改装饰，不改文档）。 */
  sourceMode?: boolean;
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
  /** 当前文档 vault 相对路径；用于 `[[` 补全。 */
  docPath?: string;
  /** 光标/选区变化；反链面板用它同步当前块（S3）。 */
  onSelectionChange?: (offset: number) => void;
  /** 测试钩子：`[[` 触发补全时回调。 */
  onCompletionOpen?: () => void;
  /** 点击块徽记复制标准块链接（S2）。 */
  onCopyBlockLink?: (blockId: string) => void;
  onChange: (text: string, composing: boolean) => void;
  onBlur?: () => void;
  /** 视图创建后回调一次；测试与未来扩展用，不改变行为。 */
  onReady?: (view: EditorView) => void;
  /** 测试构建专用：keydown → 下一帧的耗时样本。 */
  onPerf?: (ms: number) => void;
  /** 测试构建专用：长文组件渲染稳定后的计数（E1 渲染证据的机器断言来源）。 */
  onLongformRendered?: (counts: LongformRenderCounts) => void;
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
const linkStatusComp = new Compartment();
const linkViewsComp = new Compartment();
const assetComp = new Compartment();

/** 文档编辑器（S2）：CM6 可编辑 + 历史 + 「砚」prose 主题。外部换文时重建内容。 */
export function DocEditor({
  text,
  readOnly = false,
  autoFocus = false,
  sourceMode = false,
  danglingLinks,
  linkViews,
  missingAssets,
  invalidLinks,
  preserveRaw = false,
  docPath,
  onSelectionChange,
  onCompletionOpen,
  onCopyBlockLink,
  onChange,
  onBlur,
  onReady,
  onPerf,
  onLongformRendered,
}: DocEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const lastEmitted = useRef(text);
  const programmatic = useRef(false);
  const onChangeRef = useRef(onChange);
  const onBlurRef = useRef(onBlur);
  const onReadyRef = useRef(onReady);
  const onPerfRef = useRef(onPerf);
  const keyAtRef = useRef<number | null>(null);
  const compositionStartRef = useRef<string | null>(null);
  const onCopyBlockLinkRef = useRef(onCopyBlockLink);
  const onSelectionChangeRef = useRef(onSelectionChange);
  const onCompletionOpenRef = useRef(onCompletionOpen);
  onChangeRef.current = onChange;
  onBlurRef.current = onBlur;
  onReadyRef.current = onReady;
  onPerfRef.current = onPerf;
  const onLongformRef = useRef(onLongformRendered);
  onLongformRef.current = onLongformRendered;
  onCopyBlockLinkRef.current = onCopyBlockLink;
  onSelectionChangeRef.current = onSelectionChange;
  onCompletionOpenRef.current = onCompletionOpen;

  useEffect(() => {
    if (!host.current) return;
    const state = EditorState.create({
      doc: text,
      extensions: [
        editableComp.of(EditorState.readOnly.of(readOnly)),
        historyComp.of(history()),
        blockIdExtension({
          onCopyLink: (id) => onCopyBlockLinkRef.current?.(id),
        }),
        linkDisplayExtension(),
        longformExtension(),
        linkHoverExtension(),
        linkStatusComp.of(danglingLinksFacet.of(danglingLinks ?? new Set())),
        linkViewsComp.of(linkViewsFacet.of(linkViews ?? new Map())),
        assetComp.of([
          missingAssetsFacet.of(missingAssets ?? new Map()),
          invalidLinksFacet.of(invalidLinks ?? new Map()),
          preserveRawFacet.of(preserveRaw),
        ]),
        ...(docPath
          ? [linkCompletion(docPath, () => onCompletionOpenRef.current?.())]
          : []),
        sourceComp.of(sourceModeFacet.of(sourceMode)),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        markdown(),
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
        EditorView.theme({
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
            lineHeight: "1.8",
          },
          ".cm-selectionBackground, &.cm-focused .cm-selectionBackground": {
            backgroundColor:
              "color-mix(in srgb, var(--accent) 18%, transparent)",
          },
          ".cm-cursor, .cm-dropCursor": {
            borderLeftColor: "var(--accent)",
          },
          ".cm-tooltip": {
            border: "none",
            background: "transparent",
            boxShadow: "none",
          },
          ".cm-block-id": {
            fontFamily: "var(--font-mono)",
            fontSize: "11px",
            color: "var(--muted)",
            border: "1px solid var(--hairline)",
            borderRadius: "4px",
            padding: "0 3px",
            verticalAlign: "2px",
            cursor: "copy",
          },
          ".cm-block-id-source": {
            fontFamily: "var(--font-mono)",
            fontSize: "12px",
            color: "var(--muted)",
            backgroundColor: "var(--hairline)",
            borderRadius: "2px",
          },
          ".cm-link-text": {
            color: "var(--accent)",
            textDecoration: "underline",
            textUnderlineOffset: "2px",
            textDecorationThickness: "1px",
          },
          ".cm-link-dangling": {
            textDecorationStyle: "dotted",
          },
          ".cm-invalid-link": {
            padding: "0 4px",
            border: "1px dashed var(--accent)",
            borderRadius: "4px",
            color: "var(--accent)",
            fontFamily: "var(--font-ui)",
            fontSize: "11px",
            verticalAlign: "1px",
          },
          ".cm-link-dangling-note": {
            marginLeft: "4px",
            padding: "0 3px",
            border: "1px solid var(--hairline)",
            borderRadius: "4px",
            color: "var(--muted)",
            fontFamily: "var(--font-ui)",
            fontSize: "10px",
            verticalAlign: "2px",
          },
          ".cm-link-ref-bracket": {
            color: "var(--accent)",
            fontFamily: "var(--font-ui)",
            fontSize: "12px",
          },
          ".cm-embed": {
            display: "block",
            margin: "0.5em 0",
            padding: "8px 12px",
            border: "1px solid var(--hairline)",
            borderLeft: "2px solid var(--accent)",
            borderRadius: "var(--radius)",
            background: "color-mix(in srgb, var(--shell) 40%, transparent)",
            fontFamily: "var(--font-ui)",
          },
          ".cm-embed[data-dangling='true']": {
            borderLeftStyle: "dashed",
          },
          ".cm-embed-head": {
            display: "block",
            fontSize: "11px",
            color: "var(--muted)",
            letterSpacing: "0.04em",
            marginBottom: "4px",
          },
          ".cm-embed-where": {
            marginLeft: "8px",
            fontFamily: "var(--font-mono)",
            fontSize: "10px",
          },
          ".cm-embed-body": {
            display: "block",
            fontFamily: "var(--font-prose)",
            fontSize: "14px",
            lineHeight: "1.7",
            color: "var(--ink)",
            whiteSpace: "pre-wrap",
          },
          ".cm-link-card": {
            maxWidth: "320px",
            padding: "8px 12px",
            border: "1px solid var(--hairline)",
            borderRadius: "var(--radius)",
            background: "var(--paper)",
            boxShadow: "none",
            fontFamily: "var(--font-ui)",
            fontSize: "12px",
            lineHeight: "1.7",
          },
          ".cm-link-card-title": {
            fontWeight: "500",
            color: "var(--ink)",
            marginBottom: "4px",
          },
          ".cm-link-card-row": {
            display: "flex",
            gap: "8px",
          },
          ".cm-link-card-label": {
            flexShrink: 0,
            color: "var(--muted)",
          },
          ".cm-link-card-value": {
            color: "var(--ink)",
            overflowWrap: "anywhere",
          },
          ".cm-link-card-dangling": {
            marginTop: "4px",
            color: "var(--muted)",
            fontSize: "11px",
          },
          ".cm-asset-missing": {
            display: "inline-block",
            padding: "2px 8px",
            border: "1px dashed var(--hairline)",
            borderRadius: "var(--radius)",
            color: "var(--muted)",
            fontFamily: "var(--font-ui)",
            fontSize: "12px",
            verticalAlign: "2px",
          },
          ".cm-tooltip.cm-tooltip-autocomplete": {
            border: "1px solid var(--hairline)",
            borderRadius: "var(--radius)",
            background: "var(--paper)",
            boxShadow: "none",
            overflow: "hidden",
          },
          ".cm-tooltip-autocomplete > ul": {
            fontFamily: "var(--font-ui)",
            fontSize: "13px",
            maxHeight: "260px",
          },
          ".cm-tooltip-autocomplete > ul > li": {
            padding: "4px 10px",
            color: "var(--ink)",
          },
          ".cm-tooltip-autocomplete > ul > li[aria-selected]": {
            background: "color-mix(in srgb, var(--accent) 12%, transparent)",
            boxShadow: "inset 2px 0 0 var(--accent)",
            color: "var(--ink)",
          },
          ".cm-tooltip-autocomplete .cm-completionDetail": {
            color: "var(--muted)",
            fontSize: "11px",
            fontStyle: "normal",
            marginLeft: "10px",
          },
          ".cm-content": {
            maxWidth: "var(--content-width)",
            margin: "0 auto",
            padding: "24px 16px 40vh",
          },
        }),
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
    if (!onLongformRef.current) return;
    let last = "";
    let stable = 0;
    const timer = window.setInterval(() => {
      const view = viewRef.current;
      if (!view) return;
      const root = view.dom;
      const counts: LongformRenderCounts = {
        math_inline: root.querySelectorAll(".cm-math-inline .katex").length,
        math_block: root.querySelectorAll(".cm-math-block .katex").length,
        mermaid_svg: root.querySelectorAll(".cm-mermaid svg").length,
        math_error: root.querySelectorAll(
          ".cm-math-inline.cm-longform-error, .cm-math-block.cm-longform-error",
        ).length,
        mermaid_error: root.querySelectorAll(".cm-mermaid.cm-longform-error").length,
      };
      const sig = JSON.stringify(counts);
      if (sig === last) {
        stable += 1;
        if (stable === 2) onLongformRef.current?.(counts);
      } else {
        last = sig;
        stable = 0;
      }
    }, 300);
    return () => window.clearInterval(timer);
  }, []);

  // 外部换文（重新载入 / 打开文档）：整体替换，保留视图实例
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (text !== lastEmitted.current) {
      programmatic.current = true;
      lastEmitted.current = text;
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
    if (autoFocus) view.focus();
  }, [text, autoFocus]);

  // 只读切换（冲突期间）
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: editableComp.reconfigure(EditorState.readOnly.of(readOnly)),
    });
  }, [readOnly]);

  // 源码模式切换：只重配装饰，不产生文档变化，因此不触发保存。
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    if (view.state.facet(sourceModeFacet) === sourceMode) return;
    view.dispatch({
      effects: sourceComp.reconfigure(sourceModeFacet.of(sourceMode)),
    });
  }, [sourceMode]);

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
    />
  );
}
