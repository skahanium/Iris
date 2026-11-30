// 集中快捷键注册：所有全局快捷键只在此声明。
// 组合输入期间（含 compositionend 后的短宽限）一律忽略，避免中文组合态误触发。

import { isImeComposing } from "../shared/ime";

let composing = false;
let compositionEndedAt = Number.NEGATIVE_INFINITY;
if (typeof window !== "undefined") {
  window.addEventListener(
    "compositionstart",
    () => {
      composing = true;
    },
    true,
  );
  window.addEventListener(
    "compositionend",
    () => {
      composing = false;
      compositionEndedAt = performance.now();
    },
    true,
  );
}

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
    if (isImeComposing(event, composing, compositionEndedAt)) return;
    // 模态打开时全局快捷键让位：焦点陷阱只管 Tab，不能阻止 window 级监听。
    if (document.querySelector("[data-modal]")) return;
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
