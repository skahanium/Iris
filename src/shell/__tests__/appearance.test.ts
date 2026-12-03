import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  APPEARANCE_KEY,
  applyAppearance,
  DEFAULT_APPEARANCE,
  loadAppearance,
  normalizeAppearance,
  saveAppearance,
  withAppearancePatch,
} from "../appearance";

beforeEach(() => {
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
  document.documentElement.removeAttribute("style");
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("appearance prefs", () => {
  it("无存储时返回默认值且无错误", () => {
    expect(loadAppearance()).toEqual({
      prefs: DEFAULT_APPEARANCE,
      error: null,
    });
  });

  it("读取合法值并钳制越界项", () => {
    localStorage.setItem(
      APPEARANCE_KEY,
      JSON.stringify({ schema: 1, theme: "dark", fontSize: 99, contentWidth: 10 }),
    );
    expect(loadAppearance()).toEqual({
      prefs: { theme: "dark", fontSize: 21, contentWidth: 48 },
      error: null,
    });
  });

  it("坏 JSON/坏类型回退默认并报错", () => {
    localStorage.setItem(APPEARANCE_KEY, "{not json");
    expect(loadAppearance()).toEqual({
      prefs: DEFAULT_APPEARANCE,
      error: expect.stringContaining("损坏"),
    });
    expect(normalizeAppearance({ theme: "sepia", fontSize: "x" })).toEqual(
      DEFAULT_APPEARANCE,
    );
  });

  it("读取抛错时回退默认并报错", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    expect(loadAppearance()).toEqual({
      prefs: DEFAULT_APPEARANCE,
      error: expect.stringContaining("读取失败"),
    });
  });

  it("写入成功返回 null，失败返回提示", () => {
    expect(saveAppearance({ ...DEFAULT_APPEARANCE, theme: "dark" })).toBeNull();
    expect(JSON.parse(localStorage.getItem(APPEARANCE_KEY) ?? "{}")).toMatchObject(
      { schema: 1, theme: "dark", fontSize: 17, contentWidth: 68 },
    );

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota");
    });
    expect(saveAppearance({ ...DEFAULT_APPEARANCE, theme: "dark" })).toContain(
      "未能保存",
    );
  });

  it("补丁合并后钳制", () => {
    expect(
      withAppearancePatch(DEFAULT_APPEARANCE, { fontSize: 30, contentWidth: 20 }),
    ).toEqual({ theme: "light", fontSize: 21, contentWidth: 48 });
  });

  it("applyAppearance 只改根元素 token", () => {
    applyAppearance({ theme: "dark", fontSize: 19, contentWidth: 80 });
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.style.getPropertyValue("--fs-prose")).toBe(
      "19px",
    );
    expect(
      document.documentElement.style.getPropertyValue("--content-width"),
    ).toBe("80ch");
  });
});
