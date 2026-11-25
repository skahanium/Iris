import { useEffect, useRef } from "react";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import type { DocContent } from "../ipc/bindings/DocContent";
import styles from "./ReadOnlyDoc.module.css";

export interface ReadOnlyDocProps {
  doc: DocContent;
}

/** 只读文档视图（S1）：CM6 readOnly + markdown 高亮 + 「砚」prose 主题。 */
export function ReadOnlyDoc({ doc }: ReadOnlyDocProps) {
  const host = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!host.current) return;
    const state = EditorState.create({
      doc: doc.text,
      extensions: [
        EditorState.readOnly.of(true),
        EditorView.editable.of(false),
        markdown(),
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
            caretColor: "transparent",
          },
        }),
      ],
    });
    const view = new EditorView({ state, parent: host.current });
    return () => view.destroy();
  }, [doc]);

  return (
    <div className={styles.wrap}>
      <div className={styles.header}>
        <span className={styles.path}>{doc.rel_path}</span>
        <span className={styles.badge}>只读</span>
      </div>
      <div className={styles.editor} ref={host} />
    </div>
  );
}
