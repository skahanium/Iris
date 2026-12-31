// 最近打开的库（v0.9.0 / M3e）。
//
// 应用级缓存，跨 vault；只落 localStorage，**不写 vault**（与 appearance / tree prefs 同口径）。
// 用途只有一个：首次启动时把「唯一的入口动作」从快捷键里拿出来——空态此前只有一行
// 灰字和一句 ⌘O 提示，新用户第一分钟必卡住。
//
// 读取失败 / 数据损坏一律回退空列表，不阻断启动。

export const RECENT_VAULTS_KEY = "iris.recentVaults";
export const RECENT_VAULTS_MAX = 5;

export interface RecentVault {
  /** 库根的绝对路径（唯一键）。 */
  path: string;
  /** 库名（目录名），展示用。 */
  name: string;
  /** 最近一次打开的时间戳（ms）。 */
  openedAt: number;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function normalize(value: unknown): RecentVault[] {
  if (!Array.isArray(value)) return [];
  const out: RecentVault[] = [];
  for (const item of value) {
    if (!isRecord(item)) continue;
    const path = item.path;
    const name = item.name;
    const openedAt = item.openedAt;
    if (typeof path !== "string" || path === "") continue;
    if (typeof name !== "string" || name === "") continue;
    if (typeof openedAt !== "number" || !Number.isFinite(openedAt)) continue;
    out.push({ path, name, openedAt });
  }
  // 去重（后出现者为准）并按时间倒序，截到上限。
  const seen = new Set<string>();
  const deduped: RecentVault[] = [];
  for (const item of out.sort((a, b) => b.openedAt - a.openedAt)) {
    if (seen.has(item.path)) continue;
    seen.add(item.path);
    deduped.push(item);
  }
  return deduped.slice(0, RECENT_VAULTS_MAX);
}

/** 读取最近打开的库；任何失败都回退空列表。 */
export function loadRecentVaults(): RecentVault[] {
  let stored: string | null;
  try {
    stored = localStorage.getItem(RECENT_VAULTS_KEY);
  } catch {
    return [];
  }
  if (stored === null) return [];
  try {
    return normalize(JSON.parse(stored));
  } catch {
    return [];
  }
}

/** 记一次成功打开；写入失败静默忽略（缓存丢了不影响功能）。 */
export function rememberVault(path: string, name: string): RecentVault[] {
  const next = normalize([
    { path, name, openedAt: Date.now() },
    ...loadRecentVaults(),
  ]);
  try {
    localStorage.setItem(RECENT_VAULTS_KEY, JSON.stringify(next));
  } catch {
    // 隐私模式 / 配额满：只丢缓存，不提示（这不是用户关心的失败）
  }
  return next;
}

/** 从最近列表移除一条（按绝对路径）；写失败静默，返回新列表。 */
export function forgetVault(path: string): RecentVault[] {
  const next = loadRecentVaults().filter((item) => item.path !== path);
  try {
    localStorage.setItem(RECENT_VAULTS_KEY, JSON.stringify(next));
  } catch {
    // 隐私模式 / 配额满：缓存丢了不影响功能。
  }
  return next;
}

/** 相对时间标签：今天 / 昨天 / MM-DD（跨年时给年份）。 */
export function recentLabel(openedAt: number, now = Date.now()): string {
  const d = new Date(openedAt);
  const t = new Date(now);
  const sameDay = (a: Date, b: Date) =>
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate();
  if (sameDay(d, t)) return "今天";
  const yesterday = new Date(t);
  yesterday.setDate(t.getDate() - 1);
  if (sameDay(d, yesterday)) return "昨天";
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return d.getFullYear() === t.getFullYear()
    ? `${mm}-${dd}`
    : `${d.getFullYear()}-${mm}-${dd}`;
}
