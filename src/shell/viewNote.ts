// 视图笔记的展示层本地排序（M2 S3 起；v0.12.15 / B6b 收窄）。
//
// 视图笔记的结构解析（frontmatter 键集、`iris` 块源码/行号、说明文字、`sort` 子句）已
// 归内核：只读 IPC `view_note_model`（ADR-0043 决定 7）是唯一来源，本文件不再手写扫描。
// 这里只剩「表头点击后的本地排序」——它是展示层行为，不是查询引擎。

import type { RowOut } from "../ipc/bindings/RowOut";
import type { ViewSort } from "../ipc/bindings/ViewSort";

function rank(value: unknown): number {
  if (value === null || value === undefined) return 0;
  if (typeof value === "boolean") return 1;
  if (typeof value === "number") return 2;
  if (typeof value === "string") return 3;
  if (Array.isArray(value)) return 4;
  return 5;
}

/**
 * 按码点比较字符串。内核按 UTF-8 字节序（= 码点序）比较，JS 的 `<` 按 UTF-16 码元，
 * 星平面字符（emoji / CJK Ext-B）顺序会与内核不一致（v0.4.1；铁律 6 语义对齐）。
 */
function compareCodePoints(a: string, b: string): number {
  if (a === b) return 0;
  const ai = Array.from(a);
  const bi = Array.from(b);
  const len = Math.min(ai.length, bi.length);
  for (let i = 0; i < len; i += 1) {
    const x = ai[i].codePointAt(0) ?? 0;
    const y = bi[i].codePointAt(0) ?? 0;
    if (x !== y) return x < y ? -1 : 1;
  }
  return ai.length - bi.length;
}

/** 视图列排序比较：null 最小；bool < number < string < array；数组按字典序。 */
export function compareFieldValues(a: unknown, b: unknown): number {
  const ra = rank(a);
  const rb = rank(b);
  if (ra !== rb) return ra - rb;
  if (a === null || a === undefined || b === null || b === undefined) return 0;
  if (typeof a === "boolean" && typeof b === "boolean") {
    return Number(a) - Number(b);
  }
  if (typeof a === "number" && typeof b === "number") {
    return a === b ? 0 : a < b ? -1 : 1;
  }
  if (typeof a === "string" && typeof b === "string") {
    return compareCodePoints(a, b);
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    const len = Math.min(a.length, b.length);
    for (let i = 0; i < len; i += 1) {
      const ord = compareFieldValues(a[i], b[i]);
      if (ord !== 0) return ord;
    }
    return a.length - b.length;
  }
  return 0;
}

/** 本地排序：稳定；同值保持内核返回顺序（含文件多字段 sort 的结果）。 */
export function sortRows(rows: RowOut[], sort: ViewSort | null): RowOut[] {
  if (!sort) return rows;
  const indexed = rows.map((row, index) => ({ row, index }));
  indexed.sort((a, b) => {
    const va = a.row.fields[sort.field] ?? null;
    const vb = b.row.fields[sort.field] ?? null;
    let ord = compareFieldValues(va, vb);
    if (sort.dir === "desc") ord = -ord;
    if (ord !== 0) return ord;
    return a.index - b.index;
  });
  return indexed.map((item) => item.row);
}
