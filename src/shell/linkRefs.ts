// v0.12.12 / B5-C：链接派生数据（dangling Set / 视图 Map / 缺失与非法 Map）的引用稳定。
//
// `DocEditor` 对 facet 的短路是引用比较：每次 refresh 都新建 Set/Map 会让
// `danglingLinks` / `linkViews` / `missingAssets` / `invalidLinks` 必然"变化"，
// 触发装饰全量重建。内容相等时复用旧引用；内容不同才换。
import type { LinkView } from "../editor/linkViews";

export function sameStringSet(a: ReadonlySet<string>, b: ReadonlySet<string>): boolean {
  if (a === b) return true;
  if (a.size !== b.size) return false;
  for (const value of a) if (!b.has(value)) return false;
  return true;
}

export function sameStringMap(
  a: ReadonlyMap<string, string>,
  b: ReadonlyMap<string, string>,
): boolean {
  if (a === b) return true;
  if (a.size !== b.size) return false;
  for (const [key, value] of a) if (b.get(key) !== value) return false;
  return true;
}

function sameLinkView(a: LinkView, b: LinkView): boolean {
  return (
    a.raw === b.raw &&
    a.kind === b.kind &&
    a.status === b.status &&
    a.snapshot === b.snapshot &&
    a.sourceDoc === b.sourceDoc &&
    a.sourceBlock === b.sourceBlock &&
    a.sourceTitle === b.sourceTitle &&
    a.targetDoc === b.targetDoc &&
    a.targetBlock === b.targetBlock &&
    a.title === b.title &&
    a.content === b.content
  );
}

export function sameLinkViewMap(
  a: ReadonlyMap<string, LinkView>,
  b: ReadonlyMap<string, LinkView>,
): boolean {
  if (a === b) return true;
  if (a.size !== b.size) return false;
  for (const [key, value] of a) {
    const other = b.get(key);
    if (!other || !sameLinkView(value, other)) return false;
  }
  return true;
}
