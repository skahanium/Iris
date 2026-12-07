// macOS 应用菜单：在默认菜单中加入“文件 > 打开文件夹…（⌘O）”。
// 原生菜单 action 绕过 WebView keymap，因此由 App 提供的 action 再做 IME/导航锁守卫。

import type { RefObject } from "react";
import { Menu, Submenu } from "@tauri-apps/api/menu";
import { isWindowsChrome } from "./platform";

export interface AppMenuActions {
  openVault: () => void;
  closeTab: () => void;
}

let installed: Promise<void> | null = null;

/**
 * 只安装一次。Tauri 默认菜单在 macOS 已含 App/Edit/View/Window/Help；
 * 在 App 子菜单之后插入 File，避免覆盖默认的复制粘贴与窗口菜单。
 */
export function installAppMenu(
  actionsRef: RefObject<AppMenuActions>,
): Promise<void> {
  if (installed) return installed;
  // Windows 自绘标题栏（ADR-0026）：不装原生菜单栏——muda 与 decorations 无耦合，只要设了
  // 应用菜单就会画出来；「打开文件夹…」入口改由 TopBar 提供。
  if (isWindowsChrome()) return Promise.resolve();
  installed = (async () => {
    const menu = await Menu.default();
    const openItem = {
      id: "file.openVault",
      text: "打开文件夹…",
      accelerator: "CmdOrCtrl+O",
      action: () => actionsRef.current.openVault(),
    };
    const closeItem = {
      id: "file.closeTab",
      text: "关闭标签页",
      action: () => actionsRef.current.closeTab(),
    };

    // macOS 默认菜单已含 File（Close Window）。优先复用它，避免菜单栏出现
    // 两个“File/文件”；没有时才新建并放在 App 菜单之后。
    let file: Submenu | null = null;
    for (const item of await menu.items()) {
      if (item instanceof Submenu) {
        const label = await item.text();
        if (label === "File" || label === "文件") {
          file = item;
          break;
        }
      }
    }
    if (file) {
      await file.setText("文件");
      await file.prepend([closeItem, openItem]);
    } else {
      file = await Submenu.new({
        id: "file",
        text: "文件",
        items: [openItem, closeItem],
      });
      try {
        await menu.insert(file, 1);
      } catch {
        await menu.append(file);
      }
    }
    await menu.setAsAppMenu();
  })().catch((error: unknown) => {
    // 菜单失败不应阻塞应用；前端 ⌘O 仍可打开 vault。
    installed = null;
    throw error;
  });
  return installed;
}
