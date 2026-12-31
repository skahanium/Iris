// 应用级外观偏好（M2 S1，spec §3.5）：主题深浅、正文字号、正文栏宽、章节编号（v0.8.0）。
//
// localStorage 是应用级缓存，跨 vault；绝不写 vault / iris.yaml。
// 坏数据/读失败回退默认并在设置面板提示；取值越界钳制到合法范围。

export const APPEARANCE_KEY = "iris.appearance";
export const APPEARANCE_SCHEMA = 1;

/**
 * 主题取值三值（v0.6.0 S7，spec §3.5 v0.41）：
 * `system` 跟随 `prefers-color-scheme`；系统偏好不可读时回退 `light`。
 * 已存偏好一律优先于系统偏好。两值方案下「首启跟随系统」是单向门（误选一次即
 * 无法回到跟随系统），且设置面板会显示与实际存储不符的值，故改为三值。
 */
export type Theme = "light" | "dark" | "system";
/** 实际落到 token 上的主题（`system` 解析后的结果）。 */
export type ResolvedTheme = "light" | "dark";

export interface Appearance {
  theme: Theme;
  /** 正文字号，px（15–21，默认 17）。 */
  fontSize: number;
  /** 正文栏宽，ch（48–96，默认 68）。 */
  contentWidth: number;
  /**
   * 章节编号（v0.8.0，spec §2.7 / §3.5）：是否对文档顶层 H1–H3 自动编号。
   *
   * **默认 false**。只作用于「章」这一条线——图/表题注编号与 `[@fig:id]` /
   * `[@tbl:id]` 不受影响。关闭时 `[@sec:id]` 渲染为目标标题文字（与 `{-}` 目标
   * 同一分支），导出经 `numbering?` 参数同源。属 §2.5 已定的应用级偏好
   * （编辑器行为类），跨 vault、不写 vault。
   */
  headingNumbering: boolean;
  /** 正文字体（v0.11.0）：CSS font-family 栈。留空使用系统默认。 */
  fontProse: string;
  /** 强调色（v0.11.0）：CSS 颜色值。留空使用朱砂。 */
  accentColor: string;
  /** 段首缩进（v0.11.0）：正文段落首行缩进 2em。 */
  paragraphIndent: boolean;
}

export const FONT_SIZE_MIN = 15;
export const FONT_SIZE_MAX = 21;
export const CONTENT_WIDTH_MIN = 48;
export const CONTENT_WIDTH_MAX = 96;

export const DEFAULT_APPEARANCE: Appearance = {
  theme: "system",
  fontSize: 17,
  contentWidth: 68,
  headingNumbering: false,
  fontProse: "",
  accentColor: "",
  paragraphIndent: false,
};

export interface LoadedAppearance {
  prefs: Appearance;
  /** 读取失败/数据损坏时的可展示说明；正常读取为 null。 */
  error: string | null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function clampNumber(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function validTheme(value: unknown): Theme | undefined {
  return value === "light" || value === "dark" || value === "system"
    ? value
    : undefined;
}

/** 布尔偏好校验：只接受真布尔，非布尔（含 "true" 字符串）回退默认。 */
function validString(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

function validBoolean(value: unknown): boolean | undefined {
  return typeof value === "boolean" ? value : undefined;
}

/**
 * 解析 `system`：读 `prefers-color-scheme`。
 * `window.matchMedia` 不存在（jsdom 无该 API 的旧环境）或抛错时回退 `light`
 * ——spec §3.5「系统偏好不可读时回退 light」。
 */
export function resolveTheme(theme: Theme): ResolvedTheme {
  if (theme !== "system") return theme;
  try {
    return window.matchMedia?.("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  } catch {
    return "light";
  }
}

function validNumber(
  value: unknown,
  min: number,
  max: number,
): number | undefined {
  if (typeof value !== "number" || !Number.isFinite(value)) return undefined;
  return clampNumber(Math.round(value), min, max);
}

/** 校验并钳制单项偏好；非法值回退对应默认项。 */
export function normalizeAppearance(value: unknown): Appearance {
  if (!isRecord(value)) return { ...DEFAULT_APPEARANCE };
  return {
    theme: validTheme(value.theme) ?? DEFAULT_APPEARANCE.theme,
    fontSize:
      validNumber(value.fontSize, FONT_SIZE_MIN, FONT_SIZE_MAX) ??
      DEFAULT_APPEARANCE.fontSize,
    contentWidth:
      validNumber(value.contentWidth, CONTENT_WIDTH_MIN, CONTENT_WIDTH_MAX) ??
      DEFAULT_APPEARANCE.contentWidth,
    // 布尔字段：非布尔一律回退默认 false（不静默把 "true" 字符串当真）。
    // 旧存档（schema 1）缺该字段时同样落到默认 false，故**不必升 APPEARANCE_SCHEMA**：
    // schema 升级的语义是「旧存档不可读」，而这里旧存档按新默认解释仍然正确。
    headingNumbering: validBoolean(value.headingNumbering) ?? DEFAULT_APPEARANCE.headingNumbering,
    fontProse: validString(value.fontProse) ?? DEFAULT_APPEARANCE.fontProse,
    accentColor: validString(value.accentColor) ?? DEFAULT_APPEARANCE.accentColor,
    paragraphIndent: validBoolean(value.paragraphIndent) ?? DEFAULT_APPEARANCE.paragraphIndent,
  };
}

/** 读取应用级外观偏好；任何读取失败都回退默认，不阻断启动。 */
export function loadAppearance(): LoadedAppearance {
  let stored: string | null;
  try {
    stored = localStorage.getItem(APPEARANCE_KEY);
  } catch {
    return {
      prefs: { ...DEFAULT_APPEARANCE },
      error: "偏好读取失败，已恢复默认设置",
    };
  }
  if (stored === null) return { prefs: { ...DEFAULT_APPEARANCE }, error: null };
  let parsed: unknown;
  try {
    parsed = JSON.parse(stored);
  } catch {
    return {
      prefs: { ...DEFAULT_APPEARANCE },
      error: "偏好数据损坏，已恢复默认设置",
    };
  }
  if (!isRecord(parsed)) {
    return {
      prefs: { ...DEFAULT_APPEARANCE },
      error: "偏好数据损坏，已恢复默认设置",
    };
  }
  // schema 写而必验（spec v0.29 自检）：未来版本的偏好不猜测，回退默认。
  const schema = parsed.schema;
  if (typeof schema === "number" && Number.isFinite(schema)) {
    if (schema > APPEARANCE_SCHEMA) {
      return {
        prefs: { ...DEFAULT_APPEARANCE },
        error: "偏好版本过新，已恢复默认设置",
      };
    }
  } else if (schema !== undefined) {
    return {
      prefs: { ...DEFAULT_APPEARANCE },
      error: "偏好数据损坏，已恢复默认设置",
    };
  }
  return { prefs: normalizeAppearance(parsed), error: null };
}

/** 写入应用级外观偏好；成功返回 null，失败返回可展示说明。 */
export function saveAppearance(prefs: Appearance): string | null {
  try {
    localStorage.setItem(
      APPEARANCE_KEY,
      JSON.stringify({ schema: APPEARANCE_SCHEMA, ...normalizeAppearance(prefs) }),
    );
    return null;
  } catch {
    return "设置未能保存，已恢复默认设置";
  }
}

/** 合并补丁并钳制；供设置项与测试共用。 */
export function withAppearancePatch(
  current: Appearance,
  patch: Partial<Appearance>,
): Appearance {
  return normalizeAppearance({ ...current, ...patch });
}

/**
 * 即时生效：主题切 token 预设，字号/栏宽覆盖 CSS 变量。
 * 只改根元素样式，不触碰 vault；组件只消费变量。
 */
export function applyAppearance(prefs: Appearance): void {
  const root = document.documentElement;
  const normalized = normalizeAppearance(prefs);
  const resolved = resolveTheme(normalized.theme);
  root.dataset.theme = resolved;
  root.style.colorScheme = resolved;
  root.style.setProperty("--fs-prose", `${normalized.fontSize}px`);
  root.style.setProperty("--content-width", `${normalized.contentWidth}ch`);
  // v0.11.0：字体 / 强调色 / 段首缩进
  // v0.16.1 缺陷修：清空字体或强调色时必须移除内联属性，否则上一次的值仍留在根元素上。
  if (normalized.fontProse) {
    root.style.setProperty("--font-prose", normalized.fontProse);
  } else {
    root.style.removeProperty("--font-prose");
  }
  if (normalized.accentColor) {
    root.style.setProperty("--accent", normalized.accentColor);
  } else {
    root.style.removeProperty("--accent");
  }
  root.style.setProperty("--paragraph-indent", normalized.paragraphIndent ? "2em" : "0");
}
