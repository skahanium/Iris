// 集中快捷键注册：所有全局快捷键只在此声明。
// event.isComposing 为真时一律忽略，避免中文组合态误触发。

export interface ShortcutBinding {
  /** KeyboardEvent.key，如 "k"、"o" */
  key: string;
  /** Cmd（macOS） */
  meta?: boolean;
  shift?: boolean;
  handler: (event: KeyboardEvent) => void;
}

export function bindShortcuts(bindings: ShortcutBinding[]): () => void {
  const listener = (event: KeyboardEvent) => {
    if (event.isComposing) return;
    for (const binding of bindings) {
      const keyMatch = event.key.toLowerCase() === binding.key.toLowerCase();
      const metaMatch = !!binding.meta === event.metaKey;
      const shiftMatch = !!binding.shift === event.shiftKey;
      if (keyMatch && metaMatch && shiftMatch) {
        event.preventDefault();
        binding.handler(event);
        return;
      }
    }
  };
  window.addEventListener("keydown", listener);
  return () => window.removeEventListener("keydown", listener);
}
