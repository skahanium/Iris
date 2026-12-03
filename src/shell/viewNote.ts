// 视图笔记的展示解析（M2 S3）：frontmatter 之后的说明文字、`iris` 查询块摘要、
// 文件 `sort` 子句（仅用于表头初始指示；查询排序仍以内核返回为准）。
//
// 这里只做展示层解析，不是查询引擎：语法错误以内核 `view_query.errors` 为准。

import type { RowOut } from "../ipc/bindings/RowOut";
import type { ViewSort } from "../ipc/bindings/ViewSort";

export interface ParsedViewNote {
  /** `iris` 块源码；缺失时为 null。 */
  query: string | null;
  /** 一行摘要：`where: … · sort: …`；空块为空串。 */
  summary: string;
  /** 表格下方的说明文字（已去掉 frontmatter、iris 块与开头 H1）。 */
  explanation: string;
  /** 文件 `sort` 子句，用于初始表头指示。 */
  fileSort: ViewSort[];
}

function stripFrontmatter(text: string): string {
  const lines = text.split("\n");
  if (lines[0]?.trimEnd() !== "---") return text;
  for (let i = 1; i < lines.length; i += 1) {
    const t = lines[i].trimEnd();
    if (t === "---" || t === "...") return lines.slice(i + 1).join("\n");
  }
  // 未闭合：内核会报错，这里按正文展示，不吞内容。
  return text;
}

export function parseQuerySort(queryLines: string[]): ViewSort[] {
  const line = queryLines
    .map((l) => l.trim())
    .find((l) => l.startsWith("sort:"));
  if (!line) return [];
  const value = line.slice("sort:".length).trim();
  const out: ViewSort[] = [];
  for (const raw of value.split(",")) {
    const part = raw.trim();
    if (!part) continue;
    // 字段名语法与内核 DSL 同宽（spec v0.29/v0.30：Unicode 字母/数字/`_`/`.`）；
    // 此前仅 ASCII，`sort: 评分 desc` 的表头指示会静默丢失。
    const match = /^([\p{L}_][\p{L}\p{N}_.]*)(?:\s+(asc|desc))?$/u.exec(part);
    if (!match) continue;
    out.push({
      field: match[1],
      dir: match[2] === "desc" ? "desc" : "asc",
    });
  }
  return out;
}

export function parseViewNote(text: string): ParsedViewNote {
  const body = stripFrontmatter(text.replace(/\r\n/g, "\n"));
  const kept: string[] = [];
  let queryLines: string[] | null = null;
  let current: string[] | null = null;
  let inIris = false;

  for (const line of body.split("\n")) {
    const t = line.trim();
    if (!inIris && t === "```iris") {
      inIris = true;
      current = [];
      if (queryLines === null) queryLines = current;
      continue;
    }
    if (inIris && t === "```") {
      inIris = false;
      current = null;
      continue;
    }
    if (inIris) {
      current?.push(line);
      continue;
    }
    kept.push(line);
  }

  // 去掉开头 H1（视图名在工具行已有；H1 属于说明标题，不重复占位）。
  let explanationLines = kept;
  const first = explanationLines.findIndex((l) => l.trim() !== "");
  if (first >= 0 && /^#\s+/.test(explanationLines[first].trimStart())) {
    explanationLines = [
      ...explanationLines.slice(0, first),
      ...explanationLines.slice(first + 1),
    ];
  }

  const query = queryLines === null ? null : queryLines.join("\n").trimEnd();
  const summary =
    queryLines === null
      ? ""
      : queryLines
          .map((l) => l.trim())
          .filter(Boolean)
          .join(" · ");

  return {
    query,
    summary,
    explanation: explanationLines.join("\n").trim(),
    fileSort: queryLines ? parseQuerySort(queryLines) : [],
  };
}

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
