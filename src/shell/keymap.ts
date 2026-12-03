// 集中快捷键注册：所有全局快捷键只在此声明。
// 组合输入期间（含 compositionend 后的短宽限）一律忽略，避免中文组合态误触发。
//
// v0.4.1：
// - 平台无关：macOS 用 ⌘（metaKey），Windows/Linux 用 Ctrl（ctrlKey），两者等价匹配
//   （roadmap §1.1 要求快捷键在代码与测试中保持平台无关）。此前只匹配 metaKey，
//   Windows 上所有 ⌘ 快捷键全部失效。
// - 忽略 `event.repeat`：按住不放不再反复触发面板开关。
// - IME 组合态复用 `shared/ime` 的单一状态源，不再各自维护一份。

import { imeGraceActive } from "../shared/ime";

export interface ShortcutBinding {
  /** KeyboardEvent.key，如 "k"、"o" */
  key: string;
  /** ⌘（macOS）/ Ctrl（Windows、Linux） */
  meta?: boolean;
  shift?: boolean;
  handler: (event: KeyboardEvent) => void;
}

/** 修饰键匹配：⌘ 与 Ctrl 等价；alt 与另一侧修饰键不匹配（避免误触）。 */
function modifierMatch(binding: ShortcutBinding, event: KeyboardEvent): boolean {
  const want = !!binding.meta;
  const got = event.metaKey || event.ctrlKey;
  if (want !== got) return false;
  if (event.altKey) return false;
  return !!binding.shift === event.shiftKey;
}

export function bindShortcuts(bindings: ShortcutBinding[]): () => void {
  const listener = (event: KeyboardEvent) => {
    // 组合态（含结束后的宽限窗口）一律让位；isImeComposing 覆盖 WebKit 的
    // compositionend 先于 keydown 的时序。
    if (event.isComposing || imeGraceActive()) return;
    if (event.repeat) return;
    // 模态打开时全局快捷键让位：焦点陷阱只管 Tab，不能阻止 window 级监听。
    if (document.querySelector("[data-modal]")) return;
    for (const binding of bindings) {
      const keyMatch = event.key.toLowerCase() === binding.key.toLowerCase();
      if (keyMatch && modifierMatch(binding, event)) {
        event.preventDefault();
        binding.handler(event);
        return;
      }
    }
  };
  window.addEventListener("keydown", listener);
  return () => window.removeEventListener("keydown", listener);
}
