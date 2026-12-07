// 快捷键文案按平台呈现（v0.6.2 Windows 收口）。
//
// 绑定本身平台无关（keymap.ts 用 metaKey || ctrlKey 等价匹配），这里只改**展示**：
// macOS 输出保持既有写法（⌘ / Cmd+…，基线逐字节不变），Windows 换成 Ctrl——
// 否则空态提示与命令面板会在 Windows 上教用户按不存在的键。

import { isWindowsChrome } from "./platform";

/** 正文里的单键提示：`hintKey("O")` → macOS「⌘O」/ Windows「Ctrl+O」。 */
export function hintKey(letter: string): string {
  return isWindowsChrome() ? `Ctrl+${letter}` : `⌘${letter}`;
}

/** 命令面板的快捷键标签：内核 registry 用 macOS 写法（`Cmd+Shift+F`），Windows 换成 `Ctrl+…`。 */
export function shortcutLabel(shortcut: string): string {
  return isWindowsChrome() ? shortcut.replace(/^Cmd\+/, "Ctrl+") : shortcut;
}
