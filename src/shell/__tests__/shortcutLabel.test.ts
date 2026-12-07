import { afterEach, describe, expect, it } from "vitest";

import { hintKey, shortcutLabel } from "../shortcutLabel";

afterEach(() => {
  delete document.documentElement.dataset.platform;
});

describe("快捷键文案按平台呈现", () => {
  it("macOS 保持既有写法（基线不变）", () => {
    expect(hintKey("O")).toBe("⌘O");
    expect(shortcutLabel("Cmd+O")).toBe("Cmd+O");
    expect(shortcutLabel("Cmd+Shift+F")).toBe("Cmd+Shift+F");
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
