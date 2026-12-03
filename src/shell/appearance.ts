// 应用级外观偏好（M2 S1，spec §3.5）：主题深浅、正文字号、正文栏宽。
//
// localStorage 是应用级缓存，跨 vault；绝不写 vault / iris.yaml。
// 坏数据/读失败回退默认并在设置面板提示；取值越界钳制到合法范围。

export const APPEARANCE_KEY = "iris.appearance";
export const APPEARANCE_SCHEMA = 1;

export type Theme = "light" | "dark";

export interface Appearance {
  theme: Theme;
  /** 正文字号，px（15–21，默认 17）。 */
  fontSize: number;
  /** 正文栏宽，ch（48–96，默认 68）。 */
  contentWidth: number;
}

export const FONT_SIZE_MIN = 15;
export const FONT_SIZE_MAX = 21;
export const CONTENT_WIDTH_MIN = 48;
export const CONTENT_WIDTH_MAX = 96;

export const DEFAULT_APPEARANCE: Appearance = {
  theme: "light",
  fontSize: 17,
  contentWidth: 68,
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
  return value === "light" || value === "dark" ? value : undefined;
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
  root.dataset.theme = normalized.theme;
  root.style.colorScheme = normalized.theme;
  root.style.setProperty("--fs-prose", `${normalized.fontSize}px`);
  root.style.setProperty("--content-width", `${normalized.contentWidth}ch`);
}
