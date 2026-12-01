// 文档标签页的纯逻辑：只记录打开路径与显示标题；不持有编辑器缓冲。
// 单活动编辑器语义由 App 负责：切换前保存，切回时重新读盘。

export interface DocTab {
  relPath: string;
  title: string;
}

/** 追加一个标签；同一 relPath 已存在时保持原顺序。 */
export function addTab(tabs: DocTab[], tab: DocTab): DocTab[] {
  if (tabs.some((t) => t.relPath === tab.relPath)) return tabs;
  return [...tabs, tab];
}

export interface CloseTabResult {
  tabs: DocTab[];
  /** 关闭后应激活的路径；关闭最后一个标签时为 null。 */
  next: string | null;
}

/**
 * 关闭标签并选择下一个活动项。
 * 活动标签关闭后优先右邻，右侧没有则取左邻；非活动标签关闭不改变活动项。
 */
export function closeTab(
  tabs: DocTab[],
  relPath: string,
  active: string | null,
): CloseTabResult {
  const index = tabs.findIndex((t) => t.relPath === relPath);
  if (index < 0) return { tabs, next: active };
  const remaining = tabs.filter((t) => t.relPath !== relPath);
  if (active !== relPath) return { tabs: remaining, next: active };
  const next = remaining[index] ?? remaining[index - 1] ?? null;
  return { tabs: remaining, next: next?.relPath ?? null };
}

/** 文档标题回退：vault 尚未刷新时用路径末段。 */
export function tabTitle(relPath: string, titles: Record<string, string>): string {
  return titles[relPath] ?? relPath.replace(/\.md$/, "").split("/").pop() ?? relPath;
}

/** S5：文件改名/移动后同步标签路径与标题（保持原顺序）。 */
export function remapTab(
  tabs: DocTab[],
  oldPath: string,
  newPath: string,
  title: string,
): DocTab[] {
  if (!tabs.some((tab) => tab.relPath === oldPath)) return tabs;
  return tabs.map((tab) =>
    tab.relPath === oldPath ? { relPath: newPath, title } : tab,
  );
}
