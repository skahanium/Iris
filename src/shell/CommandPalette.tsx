import { useEffect, useMemo, useRef, useState } from "react";
import type { CommandDescriptor } from "../ipc/bindings/CommandDescriptor";
import { isSubsequence } from "./fuzzy";
import { isImeComposing } from "../shared/ime";
import { Modal } from "./Modal";
import styles from "./CommandPalette.module.css";

export interface CommandPaletteProps {
  commands: CommandDescriptor[];
  onExecute: (id: string) => void;
  onClose: () => void;
}

/** ⌘K 命令面板：过滤、上下选择、Enter 执行、Esc 关闭。 */
export function CommandPalette({
  commands,
  onExecute,
  onClose,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const composingRef = useRef(false);
  const compositionEndedAt = useRef(Number.NEGATIVE_INFINITY);

  // 子序列匹配标题 / ID / 描述；不排序（S4 §4.3）
  const filtered = useMemo(() => {
    const q = query.trim();
    if (!q) return commands;
    return commands.filter(
      (c) =>
        isSubsequence(q, c.title) || isSubsequence(q, c.id) || isSubsequence(q, c.description),
    );
  }, [commands, query]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query, commands]);

  const handleKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (
      isImeComposing(event.nativeEvent, composingRef.current, compositionEndedAt.current)
    ) {
      return;
    }
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        setSelectedIndex((i) =>
          Math.min(i + 1, Math.max(filtered.length - 1, 0)),
        );
        break;
      case "ArrowUp":
        event.preventDefault();
        setSelectedIndex((i) => Math.max(i - 1, 0));
        break;
      case "Enter": {
        event.preventDefault();
        const command = filtered[selectedIndex];
        if (command) onExecute(command.id);
        break;
      }
      case "Escape":
        event.preventDefault();
        onClose();
        break;
      case "Tab":
        event.preventDefault();
        break;
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      variant="palette"
      labelledBy="command-palette-title"
      dismissOnEsc={false}
      initialFocusRef={inputRef}
      testId="palette-backdrop"
    >
      <h2 id="command-palette-title" className={styles.srTitle}>
        命令面板
      </h2>
      <input
        ref={inputRef}
        className={styles.input}
        value={query}
        placeholder="输入命令…"
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={handleKeyDown}
        onCompositionStart={() => {
          composingRef.current = true;
        }}
        onCompositionEnd={() => {
          composingRef.current = false;
          compositionEndedAt.current = performance.now();
        }}
        aria-label="命令过滤"
      />
      <ul className={styles.list} role="listbox" aria-label="命令列表">
        {filtered.map((command, i) => (
          <li
            key={command.id}
            role="option"
            aria-selected={i === selectedIndex}
            data-command-id={command.id}
            data-selected={i === selectedIndex}
            className={i === selectedIndex ? styles.selected : styles.item}
            onMouseEnter={() => setSelectedIndex(i)}
            onClick={() => onExecute(command.id)}
          >
            <span className={styles.title}>{command.title}</span>
            {command.description && (
              <span className={styles.description}>{command.description}</span>
            )}
          </li>
        ))}
        {filtered.length === 0 && (
          <li className={styles.empty}>没有匹配的命令。</li>
        )}
      </ul>
    </Modal>
  );
}
