// 界面偏好：统一命名空间、schema 版本与逐字段校验。
// localStorage 是缓存，坏数据必须回退默认，不能阻断应用启动。

import type { FileSort, FolderSort } from "./tree";

export const PREF_PREFIX = "iris.";
/** 启动时自动打开最近列表第一条（应用级偏好，默认开启；关闭后每次启动停在扉页）。 */
export const AUTO_OPEN_LAST_VAULT_KEY = "autoOpenLastVault";
export const AUTO_OPEN_LAST_VAULT_DEFAULT = true;
export const TREE_PREF_SCHEMA = 2;

export interface TreePrefs {
  schema: number;
  expanded: string[];
  currentFolder: string;
  focusRoot: string | null;
  folderSort: FolderSort;
  folderReverse: boolean;
  fileSort: FileSort;
  fileReverse: boolean;
  /** 首次播种完成；显式 [] 也代表用户选择，不再自动展开一级。 */
  seeded: boolean;
}

export interface LoadedTreePrefs {
  prefs: Partial<TreePrefs>;
  seeded: boolean;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function stringArray(value: unknown): string[] | undefined {
  if (!Array.isArray(value)) return undefined;
  return value.filter((item): item is string => typeof item === "string");
}


function booleanValue(value: unknown): boolean | undefined {
  return typeof value === "boolean" ? value : undefined;
}

function folderSort(value: unknown): FolderSort | undefined {
  return value === "name" || value === "count" ? value : undefined;
}

function fileSort(value: unknown): FileSort | undefined {
  return value === "kind" || value === "name" || value === "size" || value === "mtime"
    ? value
    : undefined;
}

export function treePrefKey(vaultRoot: string): string {
  return `${PREF_PREFIX}fileTree.${vaultRoot}`;
}

/** 读取并校验树偏好；坏 JSON/坏类型整体回退，不抛异常。 */
export function loadTreePrefs(vaultRoot?: string): LoadedTreePrefs {
  if (!vaultRoot) return { prefs: {}, seeded: false };
  let raw: unknown;
  try {
    const key = treePrefKey(vaultRoot);
    const stored = localStorage.getItem(key);
    if (stored === null) return { prefs: {}, seeded: false };
    raw = JSON.parse(stored);
  } catch {
    return { prefs: {}, seeded: false };
  }
  if (!isRecord(raw)) return { prefs: {}, seeded: false };

  const expanded = stringArray(raw.expanded);
  const currentFolder = typeof raw.currentFolder === "string" ? raw.currentFolder : undefined;
  const focusRoot =
    raw.focusRoot === null || typeof raw.focusRoot === "string"
      ? (raw.focusRoot as string | null)
      : undefined;
  const folderSortValue = folderSort(raw.folderSort);
  const folderReverse = booleanValue(raw.folderReverse);
  const fileSortValue = fileSort(raw.fileSort);
  const fileReverse = booleanValue(raw.fileReverse);
  // v0.2.4 及更早没有 seeded；已有 expanded 数组即视为已初始化，
  // 避免“用户显式折叠全部后重启又被展开一级”。
  const seeded =
    raw.seeded === true ||
    (typeof raw.schema !== "number" && expanded !== undefined);

  return {
    prefs: {
      schema: TREE_PREF_SCHEMA,
      expanded,
      currentFolder,
      focusRoot,
      folderSort: folderSortValue,
      folderReverse,
      fileSort: fileSortValue,
      fileReverse,
      seeded,
    },
    seeded,
  };
}

export function saveTreePrefs(
  vaultRoot: string,
  prefs: Omit<TreePrefs, "schema">,
) {
  const payload: TreePrefs = {
    ...prefs,
    schema: TREE_PREF_SCHEMA,
    seeded: prefs.seeded,
  };
  try {
    localStorage.setItem(treePrefKey(vaultRoot), JSON.stringify(payload));
  } catch {
    // localStorage 不可用/配额满：偏好不是真相，静默降级。
  }
}

export function loadNumberPref(key: string, fallback: number, min: number, max: number): number {
  try {
    const raw = localStorage.getItem(`${PREF_PREFIX}${key}`);
    if (raw === null || raw.trim() === "") return fallback;
    const saved = Number(raw);
    return Number.isFinite(saved) ? Math.min(Math.max(saved, min), max) : fallback;
  } catch {
    return fallback;
  }
}

export function saveNumberPref(key: string, value: number) {
  try {
    localStorage.setItem(`${PREF_PREFIX}${key}`, String(value));
  } catch {
    // 见上。
  }
}

/**
 * 布尔偏好（v0.15.2 步骤 04：视图分区折叠态）。与 `loadNumberPref` 同命名空间与降级口径：
 * 缺失 / 非法值回退默认，localStorage 不可用时静默降级。
 */
export function loadBoolPref(key: string, fallback: boolean): boolean {
  try {
    const raw = localStorage.getItem(`${PREF_PREFIX}${key}`);
    if (raw === "true") return true;
    if (raw === "false") return false;
    return fallback;
  } catch {
    return fallback;
  }
}

export function saveBoolPref(key: string, value: boolean) {
  try {
    localStorage.setItem(`${PREF_PREFIX}${key}`, String(value));
  } catch {
    // 见上。
  }
}

/** 枚举所有界面偏好键；localStorage 不可用时返回 null（不抛异常）。 */
function uiPrefKeys(): string[] | null {
  try {
    const keys: string[] = [];
    for (let i = 0; i < localStorage.length; i += 1) {
      const key = localStorage.key(i);
      if (key?.startsWith(PREF_PREFIX)) keys.push(key);
    }
    return keys;
  } catch {
    return null;
  }
}

/** 本机界面偏好项数（仅 `iris.` 前缀，与 clearUiPrefs 同口径）；不可读时返回 null。 */
export function countUiPrefs(): number | null {
  const keys = uiPrefKeys();
  return keys === null ? null : keys.length;
}

/** 只清界面偏好，不触碰 vault、文档或 `.iris`。 */
export function clearUiPrefs() {
  const keys = uiPrefKeys();
  if (keys === null) return;
  try {
    for (const key of keys) localStorage.removeItem(key);
  } catch {
    // 无法清理时由用户手动处理。
  }
}
