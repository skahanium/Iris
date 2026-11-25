import { useEffect, useRef } from "react";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import styles from "./DocEditor.module.css";

export interface DocEditorProps {
  text: string;
  readOnly?: boolean;
  autoFocus?: boolean;
  onChange: (text: string, composing: boolean) => void;
  onBlur?: () => void;
}

const editableComp = new Compartment();

/** 文档编辑器（S2）：CM6 可编辑 + 历史 + 「砚」prose 主题。外部换文时重建内容。 */
export function DocEditor({ text, readOnly = false, autoFocus = false, onChange, onBlur }: DocEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const lastEmitted = useRef(text);
  const programmatic = useRef(false);
  const onChangeRef = useRef(onChange);
  const onBlurRef = useRef(onBlur);
  onChangeRef.current = onChange;
  onBlurRef.current = onBlur;

  useEffect(() => {
    if (!host.current) return;
    const state = EditorState.create({
      doc: text,
      extensions: [
        editableComp.of(EditorState.readOnly.of(false)),
        history(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        markdown(),
        EditorView.updateListener.of((u) => {
          if (u.docChanged) {
            lastEmitted.current = u.state.doc.toString();
            // 外部换文（程序 dispatch）不算用户编辑，不得触发保存
            if (!programmatic.current) {
              onChangeRef.current?.(lastEmitted.current, u.view.composing);
            }
          }
          if (u.focusChanged && !u.view.hasFocus) {
            onBlurRef.current?.();
          }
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

  return <div className={styles.editor} ref={host} />;
}
