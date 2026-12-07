import { useEffect, useMemo, useRef, useState } from "react";
import type { CommandDescriptor } from "../ipc/bindings/CommandDescriptor";
import { isSubsequence } from "./fuzzy";
import { shortcutLabel } from "./shortcutLabel";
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

  // 键盘选中行必须滚入视野：面板 max-height 约 12–13 行，命令数通常 26+，
  // 此前无 scrollIntoView，按 ↓ 超过 12 次后选中行滚出可视区，用户不知道选中了什么。
  const listRef = useRef<HTMLUListElement>(null);
  useEffect(() => {
    listRef.current
      ?.querySelector<HTMLElement>('[data-selected="true"]')
      ?.scrollIntoView?.({ block: "nearest" });
  }, [selectedIndex, filtered.length]);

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
        aria-controls="command-palette-list"
        aria-activedescendant={
          filtered[selectedIndex] ? `palette-option-${filtered[selectedIndex].id}` : undefined
        }
        aria-autocomplete="list"
      />
      <ul
        ref={listRef}
        className={styles.list}
        id="command-palette-list"
        role="listbox"
        aria-label="命令列表"
      >
        {filtered.map((command, i) => (
          <li
            key={command.id}
            id={`palette-option-${command.id}`}
            role="option"
            aria-selected={i === selectedIndex}
            data-command-id={command.id}
            data-selected={i === selectedIndex}
            className={i === selectedIndex ? styles.selected : styles.item}
            onMouseMove={(event) => {
              // 只有指针**真的移动**才接管选中：键盘 ↓ 滚动列表时，静止的鼠标
              // 指针下方会滑过新行，onMouseEnter 会瞬间把选中项拽走（VS Code 等
              // 成熟实现都要求鼠标实际位移）。
              const { movementX, movementY } = event;
              if (movementX === 0 && movementY === 0) return;
              setSelectedIndex(i);
            }}
            onClick={() => onExecute(command.id)}
          >
            <span className={styles.title}>{command.title}</span>
            {command.description && (
              <span className={styles.description}>{command.description}</span>
            )}
            {command.shortcut && (
              // 命令面板是快捷键的唯一发现入口，此前 shortcut 字段存在却从不渲染。
              <kbd className={styles.shortcut}>{shortcutLabel(command.shortcut)}</kbd>
            )}
          </li>
        ))}
        {filtered.length === 0 && (
          // 空态不是可选项：给 role="presentation"，否则屏幕阅读器会把它当 option 朗读
          <li className={styles.empty} role="presentation">
            没有匹配的命令。
          </li>
        )}
      </ul>
      <div className={styles.footer} aria-hidden="true">
        <span>↑↓ 选择</span>
        <span>⏎ 执行</span>
        <span>Esc 关闭</span>
      </div>
    </Modal>
  );
}
