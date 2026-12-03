import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import corpusRaw from "../../../tests/corpus/m2-settings.json?raw";
import {
  APPEARANCE_KEY,
  APPEARANCE_SCHEMA,
  applyAppearance,
  CONTENT_WIDTH_MAX,
  CONTENT_WIDTH_MIN,
  DEFAULT_APPEARANCE,
  FONT_SIZE_MAX,
  FONT_SIZE_MIN,
  loadAppearance,
  normalizeAppearance,
  saveAppearance,
  withAppearancePatch,
} from "../appearance";

/** M2 设置语料（Rust `m2_corpus.rs` 与本文件共读，防止边界漂移）。 */
const corpus = JSON.parse(corpusRaw) as {
  version: number;
  theme: { values: string[]; default: string };
  fontSize: { min: number; max: number; default: number };
  contentWidth: { min: number; max: number; default: number };
  about: { readonly: boolean; fields: string[] };
};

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

describe("m2-settings.json 语料共享（Rust/TS 同源）", () => {
  it("实现边界与金样一致，防止漂移", () => {
    expect(corpus.version).toBe(1);
    expect(FONT_SIZE_MIN).toBe(corpus.fontSize.min);
    expect(FONT_SIZE_MAX).toBe(corpus.fontSize.max);
    expect(CONTENT_WIDTH_MIN).toBe(corpus.contentWidth.min);
    expect(CONTENT_WIDTH_MAX).toBe(corpus.contentWidth.max);
    expect(DEFAULT_APPEARANCE.theme).toBe(
      corpus.theme.default as typeof DEFAULT_APPEARANCE.theme,
    );
    expect(DEFAULT_APPEARANCE.fontSize).toBe(corpus.fontSize.default);
    expect(DEFAULT_APPEARANCE.contentWidth).toBe(corpus.contentWidth.default);
    expect(corpus.theme.values).toEqual(["light", "dark"]);
  });

  it("schema 写而必验：未来版本回退默认并提示", () => {
    localStorage.setItem(
      APPEARANCE_KEY,
      JSON.stringify({
        schema: APPEARANCE_SCHEMA + 1,
        theme: "dark",
        fontSize: 19,
        contentWidth: 70,
      }),
    );
    expect(loadAppearance()).toEqual({
      prefs: DEFAULT_APPEARANCE,
      error: expect.stringContaining("版本过新"),
    });

    localStorage.setItem(
      APPEARANCE_KEY,
      JSON.stringify({ schema: "bad", theme: "dark", fontSize: 19 }),
    );
    expect(loadAppearance()).toEqual({
      prefs: DEFAULT_APPEARANCE,
      error: expect.stringContaining("损坏"),
    });

    // 当前 schema 正常读取
    localStorage.setItem(
      APPEARANCE_KEY,
      JSON.stringify({
        schema: APPEARANCE_SCHEMA,
        theme: "dark",
        fontSize: 19,
        contentWidth: 70,
      }),
    );
    expect(loadAppearance()).toEqual({
      prefs: { theme: "dark", fontSize: 19, contentWidth: 70 },
      error: null,
    });
  });
});
