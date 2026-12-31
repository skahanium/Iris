import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import corpusRaw from "../../../tests/corpus/m2-settings.json?raw";
import indexHtml from "../../../index.html?raw";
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
  resolveTheme,
  saveAppearance,
  withAppearancePatch,
  type Theme,
} from "../appearance";

/** M2 设置语料（Rust `m2_corpus.rs` 与本文件共读，防止边界漂移）。 */
const corpus = JSON.parse(corpusRaw) as {
  version: number;
  theme: { values: string[]; default: string };
  fontSize: { min: number; max: number; default: number };
  contentWidth: { min: number; max: number; default: number };
  /** v0.8.0：第五项「章节编号」开关（默认关）。 */
  headingNumbering: { default: boolean };
  about: { readonly: boolean; fields: string[] };
};

beforeEach(() => {
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
  document.documentElement.removeAttribute("style");
  // testSetup 的 matchMedia 桩读这个全局决定 prefers-color-scheme: dark 是否匹配
  (window as unknown as { __irisPrefersDark?: boolean }).__irisPrefersDark = false;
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
      prefs: { theme: "dark", fontSize: 21, contentWidth: 48, headingNumbering: false, fontProse: "", accentColor: "", paragraphIndent: false },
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
    ).toEqual({ theme: "system", fontSize: 21, contentWidth: 48, headingNumbering: false, fontProse: "", accentColor: "", paragraphIndent: false });
  });

  it("清空字体与强调色后内联属性被移除，回落 token 默认", () => {
    applyAppearance({
      theme: "light",
      fontSize: 17,
      contentWidth: 68,
      headingNumbering: false,
      fontProse: "Songti SC, Georgia, serif",
      accentColor: "#a8352a",
      paragraphIndent: false,
    });
    expect(document.documentElement.style.getPropertyValue("--font-prose")).toBe(
      "Songti SC, Georgia, serif",
    );
    expect(document.documentElement.style.getPropertyValue("--accent")).toBe(
      "#a8352a",
    );

    applyAppearance({ ...DEFAULT_APPEARANCE, fontProse: "", accentColor: "" });
    expect(document.documentElement.style.getPropertyValue("--font-prose")).toBe("");
    expect(document.documentElement.style.getPropertyValue("--accent")).toBe("");
  });

  it("applyAppearance 只改根元素 token", () => {
    applyAppearance({ theme: "dark", fontSize: 19, contentWidth: 80, headingNumbering: false, fontProse: "", accentColor: "", paragraphIndent: false });
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.style.getPropertyValue("--fs-prose")).toBe(
      "19px",
    );
    expect(
      document.documentElement.style.getPropertyValue("--content-width"),
    ).toBe("80ch");
  });
});

/** v0.6.0 S7：三值主题与 system 解析（spec §3.5 v0.41）。 */
describe("主题三值与 system 解析", () => {
  it("light / dark 原样解析；system 读 prefers-color-scheme", () => {
    expect(resolveTheme("light")).toBe("light");
    expect(resolveTheme("dark")).toBe("dark");
    expect(resolveTheme("system")).toBe("light");

    (window as unknown as { __irisPrefersDark?: boolean }).__irisPrefersDark = true;
    expect(resolveTheme("system")).toBe("dark");
    // 已存偏好优先于系统偏好
    expect(resolveTheme("light")).toBe("light");
    expect(resolveTheme("dark")).toBe("dark");
  });

  it("matchMedia 抛错时 system 回退 light（系统偏好不可读）", () => {
    vi.spyOn(window, "matchMedia").mockImplementation(() => {
      throw new Error("unsupported");
    });
    expect(resolveTheme("system")).toBe("light");
  });

  it("applyAppearance 落的是解析后的值，不是 system", () => {
    (window as unknown as { __irisPrefersDark?: boolean }).__irisPrefersDark = true;
    applyAppearance({ theme: "system", fontSize: 17, contentWidth: 68, headingNumbering: false, fontProse: "", accentColor: "", paragraphIndent: false });
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.style.colorScheme).toBe("dark");
  });

  /**
   * index.html 的首帧内联脚本与 resolveTheme 必须同逻辑——否则深色系统下首帧是浅色、
   * React 挂载后跳成深色（闪烁）。这里把内联脚本抽出来在受控环境里跑，逐组合对拍。
   * 用 ?raw 而非 node:fs（check-boundaries R2 禁 src 内 node:*，测试也不豁免）。
   */
  it("index.html 首帧脚本与 resolveTheme 逐组合对拍", () => {
    const script = indexHtml.match(/<script>([\s\S]*?)<\/script>/)?.[1] ?? "";
    expect(script).toContain("prefers-color-scheme: dark");

    const runInline = (stored: string | null, prefersDark: boolean): string => {
      const root = {
        dataset: {} as Record<string, string>,
        style: { colorScheme: "" } as { colorScheme: string },
      };
      const fakeWindow = {
        matchMedia: (q: string) => ({
          matches: q.includes("prefers-color-scheme: dark") && prefersDark,
        }),
      };
      const fakeLocalStorage = { getItem: () => stored };
      const fakeDocument = { documentElement: root };
      new Function("window", "document", "localStorage", script)(
        fakeWindow,
        fakeDocument,
        fakeLocalStorage,
      );
      return root.dataset.theme;
    };

    const cases: Array<[string | null, boolean]> = [
      [null, false],
      [null, true],
      [JSON.stringify({ schema: 1, theme: "system" }), false],
      [JSON.stringify({ schema: 1, theme: "system" }), true],
      [JSON.stringify({ schema: 1, theme: "light" }), true],
      [JSON.stringify({ schema: 1, theme: "dark" }), false],
      [JSON.stringify({ schema: 1, theme: "sepia" }), true], // 非法值回退 system
    ];
    for (const [stored, prefersDark] of cases) {
      (window as unknown as { __irisPrefersDark?: boolean }).__irisPrefersDark =
        prefersDark;
      let storedTheme: Theme = "system";
      if (stored) {
        const parsed = JSON.parse(stored) as { theme?: string };
        if (parsed.theme === "light" || parsed.theme === "dark" || parsed.theme === "system") {
          storedTheme = parsed.theme;
        }
      }
      const want = resolveTheme(storedTheme);
      expect(runInline(stored, prefersDark)).toBe(want);
    }
  });

  it("非法 theme 回退默认 system；语料三值与实现一致", () => {
    expect(normalizeAppearance({ theme: "sepia" }).theme).toBe("system");
    expect(corpus.theme.values).toEqual(["light", "dark", "system"]);
    expect(corpus.theme.default).toBe("system");
  });
});

describe("m2-settings.json 语料共享（Rust/TS 同源）", () => {
  it("实现边界与金样一致，防止漂移", () => {
    expect(corpus.version).toBe(2);
    expect(FONT_SIZE_MIN).toBe(corpus.fontSize.min);
    expect(FONT_SIZE_MAX).toBe(corpus.fontSize.max);
    expect(CONTENT_WIDTH_MIN).toBe(corpus.contentWidth.min);
    expect(CONTENT_WIDTH_MAX).toBe(corpus.contentWidth.max);
    expect(DEFAULT_APPEARANCE.theme).toBe(
      corpus.theme.default as typeof DEFAULT_APPEARANCE.theme,
    );
    expect(DEFAULT_APPEARANCE.fontSize).toBe(corpus.fontSize.default);
    expect(DEFAULT_APPEARANCE.contentWidth).toBe(corpus.contentWidth.default);
    // v0.8.0：第五项「章节编号」默认关，与金样一致。
    expect(DEFAULT_APPEARANCE.headingNumbering).toBe(
      corpus.headingNumbering.default,
    );
  });

  it("章节编号：缺字段 / 非布尔一律回退默认 false（不把字符串当真）", () => {
    expect(normalizeAppearance({}).headingNumbering).toBe(false);
    expect(normalizeAppearance({ headingNumbering: "true" }).headingNumbering).toBe(false);
    expect(normalizeAppearance({ headingNumbering: 1 }).headingNumbering).toBe(false);
    expect(normalizeAppearance({ headingNumbering: true }).headingNumbering).toBe(true);
    expect(normalizeAppearance({ headingNumbering: false, fontProse: "", accentColor: "", paragraphIndent: false }).headingNumbering).toBe(false);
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
      prefs: { theme: "dark", fontSize: 19, contentWidth: 70, headingNumbering: false, fontProse: "", accentColor: "", paragraphIndent: false },
      error: null,
    });
  });
});
