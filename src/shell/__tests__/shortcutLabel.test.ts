import { afterEach, describe, expect, it } from "vitest";

import { hintKey, shortcutLabel } from "../shortcutLabel";

afterEach(() => {
  delete document.documentElement.dataset.platform;
});

describe("快捷键文案按平台呈现", () => {
  it("macOS 用符号写法（与 hintKey 同一套）", () => {
    expect(hintKey("O")).toBe("⌘O");
    // v0.10.2：此前 macOS 分支原样返回 `Cmd+O`，与 hintKey 的「⌘O」两套写法
    expect(shortcutLabel("Cmd+O")).toBe("⌘O");
    expect(shortcutLabel("Cmd+Shift+F")).toBe("⌘⇧F");
    expect(shortcutLabel("Cmd+Shift+B")).toBe("⌘⇧B");
  });

  it("Windows 换成 Ctrl", () => {
    document.documentElement.dataset.platform = "windows";
    expect(hintKey("O")).toBe("Ctrl+O");
    expect(hintKey("S")).toBe("Ctrl+S");
    expect(shortcutLabel("Cmd+O")).toBe("Ctrl+O");
    expect(shortcutLabel("Cmd+Shift+F")).toBe("Ctrl+Shift+F");
  });

  it("非 Cmd 前缀不受影响", () => {
    document.documentElement.dataset.platform = "windows";
    expect(shortcutLabel("Enter")).toBe("Enter");
    expect(shortcutLabel("")).toBe("");
  });
});
