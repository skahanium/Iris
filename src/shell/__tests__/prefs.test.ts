import { afterEach, describe, expect, it } from "vitest";
import {
  clearUiPrefs,
  loadBoolPref,
  loadNumberPref,
  saveBoolPref,
  saveNumberPref,
} from "../prefs";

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

  it("布尔偏好：缺失与非法值回退默认，读写互逆（v0.15.2 步骤 04）", () => {
    expect(loadBoolPref("viewSectionCollapsed", false)).toBe(false);
    expect(loadBoolPref("viewSectionCollapsed", true)).toBe(true);
    localStorage.setItem("iris.viewSectionCollapsed", "true");
    expect(loadBoolPref("viewSectionCollapsed", false)).toBe(true);
    localStorage.setItem("iris.viewSectionCollapsed", "false");
    expect(loadBoolPref("viewSectionCollapsed", true)).toBe(false);
    // 非法值不得当成 true/false 之外的第三态——回退默认。
    localStorage.setItem("iris.viewSectionCollapsed", "1");
    expect(loadBoolPref("viewSectionCollapsed", true)).toBe(true);
    expect(loadBoolPref("viewSectionCollapsed", false)).toBe(false);
    saveBoolPref("viewSectionCollapsed", true);
    expect(localStorage.getItem("iris.viewSectionCollapsed")).toBe("true");
    saveBoolPref("viewSectionCollapsed", false);
    expect(localStorage.getItem("iris.viewSectionCollapsed")).toBe("false");
  });

  it("clearUiPrefs 只清 iris.*，不碰其他 localStorage 键", () => {
    localStorage.setItem("iris.sidebarWidth", "300");
    localStorage.setItem("other.key", "keep");
    clearUiPrefs();
    expect(localStorage.getItem("iris.sidebarWidth")).toBeNull();
    expect(localStorage.getItem("other.key")).toBe("keep");
  });
});
