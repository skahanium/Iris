// S4：大纲纯逻辑（层级行、当前标题、折叠过滤）；与文档同源，不做第二份解析。

import type { OutlineItem } from "../ipc/bindings/OutlineItem";

export interface OutlineRow {
  item: OutlineItem;
  /** 相对最小层级的缩进深度（0 起）。 */
  depth: number;
  hasChildren: boolean;
  collapsed: boolean;
}

/** 当前标题：最后一个 start_utf16 <= offset 的项；offset 在首个标题前返回 -1。 */
export function currentOutlineIndex(
  items: OutlineItem[],
  offset: number | null,
): number {
  if (offset === null || items.length === 0) return -1;
  let found = -1;
  for (let i = 0; i < items.length; i += 1) {
    if (items[i].start_utf16 <= offset) found = i;
    else break;
  }
  return found;
}

/** 折叠过滤后的可见行；depth 按最小层级归零，避免全篇 H2 时缩进过深。 */
export function outlineRows(
  items: OutlineItem[],
  collapsed: ReadonlySet<string>,
): OutlineRow[] {
  const minLevel = items.reduce(
    (min, item) => Math.min(min, item.level),
    Number.POSITIVE_INFINITY,
  );
  const rows: OutlineRow[] = [];
  let hidingBelow: number | null = null;
  for (let i = 0; i < items.length; i += 1) {
    const item = items[i];
    const depth = item.level - (Number.isFinite(minLevel) ? minLevel : 0);
    const next = items[i + 1];
    const hasChildren = next !== undefined && next.level > item.level;
    if (hidingBelow !== null) {
      if (depth > hidingBelow) continue;
      hidingBelow = null;
    }
    const isCollapsed = collapsed.has(item.address);
    rows.push({ item, depth, hasChildren, collapsed: isCollapsed });
    if (isCollapsed && hasChildren) hidingBelow = depth;
  }
  return rows;
}

/** 切换折叠：返回新集合（不改原集合）。 */
export function toggleCollapsed(
  collapsed: ReadonlySet<string>,
  address: string,
): Set<string> {
  const next = new Set(collapsed);
  if (next.has(address)) next.delete(address);
  else next.add(address);
  return next;
}
