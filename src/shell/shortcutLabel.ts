// 快捷键文案按平台呈现（v0.6.2 Windows 收口；v0.10.2 统一 macOS 写法）。
//
// 绑定本身平台无关（keymap.ts 用 metaKey || ctrlKey 等价匹配），这里只改**展示**：
// 内核 registry 用 `Cmd+Shift+F` 这类可解析写法，界面一律换成平台符号——
// macOS「⌘⇧F」/ Windows「Ctrl+Shift+F」。v0.10.2 之前 macOS 分支原样返回 `Cmd+O`，
// 而 `hintKey` 输出「⌘O」，同一应用两套写法（debt B4）。

import { isWindowsChrome } from "./platform";

/** 正文里的单键提示：`hintKey("O")` → macOS「⌘O」/ Windows「Ctrl+O」。 */
export function hintKey(letter: string): string {
  return isWindowsChrome() ? `Ctrl+${letter}` : `⌘${letter}`;
}

/** 符号映射：macOS 用 ⌘ / ⇧ / ⌥ / ⌃，Windows 用 Ctrl+ / Shift+ / Alt+。 */
function toSymbols(shortcut: string, mac: boolean): string {
  const parts = shortcut.split("+").map((p) => p.trim());
  if (!mac) {
    return parts
      .map((p) => (p === "Cmd" ? "Ctrl" : p))
      .join("+");
  }
  const map: Record<string, string> = {
    Cmd: "⌘",
    Shift: "⇧",
    Alt: "⌥",
    Ctrl: "⌃",
  };
  // macOS 习惯：修饰键连写、不加分隔（⌘⇧F）；最后一段是主键
  return parts.map((p) => map[p] ?? p).join("");
}

/** 命令面板的快捷键标签：内核 registry 用 `Cmd+Shift+F`，展示按平台符号化。 */
export function shortcutLabel(shortcut: string): string {
  return toSymbols(shortcut, !isWindowsChrome());
}
