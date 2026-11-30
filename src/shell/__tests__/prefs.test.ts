import { afterEach, describe, expect, it } from "vitest";
import { clearUiPrefs, loadNumberPref, saveNumberPref } from "../prefs";

afterEach(() => {
  localStorage.clear();
});

describe("prefs", () => {
  it("缺失、空串与坏数字回退默认值，合法数字按范围夹取", () => {
    expect(loadNumberPref("sidebarWidth", 260, 160, 480)).toBe(260);
    localStorage.setItem("iris.sidebarWidth", "");
    expect(loadNumberPref("sidebarWidth", 260, 160, 480)).toBe(260);
    localStorage.setItem("iris.sidebarWidth", "abc");
    expect(loadNumberPref("sidebarWidth", 260, 160, 480)).toBe(260);
    localStorage.setItem("iris.sidebarWidth", "300");
    expect(loadNumberPref("sidebarWidth", 260, 160, 480)).toBe(300);
    localStorage.setItem("iris.sidebarWidth", "9999");
    expect(loadNumberPref("sidebarWidth", 260, 160, 480)).toBe(480);
    saveNumberPref("panelWidth", 240);
    expect(loadNumberPref("panelWidth", 200, 200, 420)).toBe(240);
  });

  it("clearUiPrefs 只清 iris.*，不碰其他 localStorage 键", () => {
    localStorage.setItem("iris.sidebarWidth", "300");
    localStorage.setItem("other.key", "keep");
    clearUiPrefs();
    expect(localStorage.getItem("iris.sidebarWidth")).toBeNull();
    expect(localStorage.getItem("other.key")).toBe("keep");
  });
});
