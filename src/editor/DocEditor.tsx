import { useEffect, useRef } from "react";
import { Compartment, EditorState, Transaction } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import {
  blockIdExtension,
  programmaticEdit,
  sourceMode as sourceModeFacet,
} from "./blockIds";
import { linkDisplayExtension } from "./linkDisplay";
import { linkCompletion } from "./linkCompletion";
import styles from "./DocEditor.module.css";

export interface DocEditorProps {
  text: string;
  readOnly?: boolean;
  autoFocus?: boolean;
  /** 源码模式：显示 `^id` 原文（只改装饰，不改文档）。 */
  sourceMode?: boolean;
  /** 当前文档 vault 相对路径；用于 `[[` 补全。 */
  docPath?: string;
  /** 光标/选区变化；反链面板用它同步当前块（S3）。 */
  onSelectionChange?: (offset: number) => void;
  /** 点击块徽记复制标准块链接（S2）。 */
  onCopyBlockLink?: (blockId: string) => void;
  onChange: (text: string, composing: boolean) => void;
  onBlur?: () => void;
  /** 视图创建后回调一次；测试与未来扩展用，不改变行为。 */
  onReady?: (view: EditorView) => void;
  /** 测试构建专用：keydown → 下一帧的耗时样本。 */
  onPerf?: (ms: number) => void;
}

const editableComp = new Compartment();
const sourceComp = new Compartment();

/** 文档编辑器（S2）：CM6 可编辑 + 历史 + 「砚」prose 主题。外部换文时重建内容。 */
export function DocEditor({
  text,
  readOnly = false,
  autoFocus = false,
  sourceMode = false,
  docPath,
  onSelectionChange,
  onCopyBlockLink,
  onChange,
  onBlur,
  onReady,
  onPerf,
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
  const onCopyBlockLinkRef = useRef(onCopyBlockLink);
  const onSelectionChangeRef = useRef(onSelectionChange);
  onChangeRef.current = onChange;
  onBlurRef.current = onBlur;
  onReadyRef.current = onReady;
  onPerfRef.current = onPerf;
  onCopyBlockLinkRef.current = onCopyBlockLink;
  onSelectionChangeRef.current = onSelectionChange;

  useEffect(() => {
    if (!host.current) return;
    const state = EditorState.create({
      doc: text,
      extensions: [
        editableComp.of(EditorState.readOnly.of(readOnly)),
        history(),
        blockIdExtension({
          onCopyLink: (id) => onCopyBlockLinkRef.current?.(id),
        }),
        linkDisplayExtension(),
        ...(docPath ? [linkCompletion(docPath)] : []),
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
          if (u.docChanged || u.selectionSet) {
            onSelectionChangeRef.current?.(u.state.selection.main.head);
          }
          if (u.focusChanged && !u.view.hasFocus) {
            onBlurRef.current?.();
          }
        }),
        // 组合结束补一次非组合态变更：不依赖 CM6 是否额外补发 docChanged
        EditorView.domEventHandlers({
          keydown: (event) => {
            if (!event.isComposing) keyAtRef.current = performance.now();
            return false;
          },
          beforeinput: () => {
            keyAtRef.current = performance.now();
            return false;
          },
          compositionend: (_event, view) => {
            onChangeRef.current?.(view.state.doc.toString(), false);
            return false;
          },
        }),
        EditorView.theme({
          "&": {
            height: "100%",
            backgroundColor: "var(--paper)",
            color: "var(--ink)",
            fontSize: "17px",
          },
          "&.cm-focused": { outline: "none" },
          ".cm-scroller": {
            fontFamily: "var(--font-prose)",
            lineHeight: "1.8",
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
            maxWidth: "68ch",
            margin: "0 auto",
            padding: "24px 16px 40vh",
          },
        }),
      ],
    });
    const view = new EditorView({ state, parent: host.current });
    viewRef.current = view;
    onReadyRef.current?.(view);
    return () => {
      view.destroy();
      viewRef.current = null;
    };
    // 仅创建一次；text 的外部更新由下方 effect 处理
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

  return <div className={styles.editor} ref={host} />;
}
