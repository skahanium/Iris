import { afterEach, describe, expect, it, vi } from "vitest";
import {
  AUTO_OPEN_LAST_VAULT_DEFAULT,
  AUTO_OPEN_LAST_VAULT_KEY,
  clearUiPrefs,
  countUiPrefs,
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

  it("启动自动开库偏好：缺省开启，false 读取为关闭，写入失败不抛", () => {
    expect(AUTO_OPEN_LAST_VAULT_DEFAULT).toBe(true);
    expect(loadBoolPref(AUTO_OPEN_LAST_VAULT_KEY, AUTO_OPEN_LAST_VAULT_DEFAULT)).toBe(true);
    saveBoolPref(AUTO_OPEN_LAST_VAULT_KEY, false);
    expect(localStorage.getItem(`iris.${AUTO_OPEN_LAST_VAULT_KEY}`)).toBe("false");
    expect(loadBoolPref(AUTO_OPEN_LAST_VAULT_KEY, AUTO_OPEN_LAST_VAULT_DEFAULT)).toBe(false);
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota");
    });
    try {
      expect(() => saveBoolPref(AUTO_OPEN_LAST_VAULT_KEY, true)).not.toThrow();
    } finally {
      spy.mockRestore();
    }
  });

  it("clearUiPrefs 只清 iris.*，不碰其他 localStorage 键", () => {
    localStorage.setItem("iris.sidebarWidth", "300");
    localStorage.setItem("other.key", "keep");
    clearUiPrefs();
    expect(localStorage.getItem("iris.sidebarWidth")).toBeNull();
    expect(localStorage.getItem("other.key")).toBe("keep");
  });

  it("countUiPrefs 只数 iris.*，不可读时返回 null（不伪装成 0）", () => {
    localStorage.setItem("iris.sidebarWidth", "300");
    localStorage.setItem("iris.autoOpenLastVault", "false");
    localStorage.setItem("other.key", "keep");
    expect(countUiPrefs()).toBe(2);
    clearUiPrefs();
    expect(countUiPrefs()).toBe(0);

    const keySpy = vi.spyOn(Storage.prototype, "key").mockImplementation(() => {
      throw new Error("storage unavailable");
    });
    try {
      expect(countUiPrefs()).toBeNull();
    } finally {
      keySpy.mockRestore();
    }
  });
});
