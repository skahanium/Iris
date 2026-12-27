// A52（v0.12.14 / B6a）：表格后紧跟 `=` / `-` 行的 GFM 口径修复。
//
// 契约（spec §2.7.1 表格行，v0.12.14 补条款）：**表格后紧跟的 `---` 是分割线，不构成
// Setext 标题**；紧跟的 `===` 并入表格（按 GFM/comrak 实测：comrak 把无空行的后续非空行
// 当表行）。Lezer 两者都当 Setext 标题，与内核分叉——本模块给出一个**纯函数**判定，供
// 两处消费：
// - `ir.ts`：在 parse 前把该行等长掩码（保住偏移），让 Lezer 正确解析出表；再按 `kind`
//   合成 `thematic_break` 构造或把 table 构造延到该行行尾；
// - `dialect.ts`：行分类器不再把它判成 Setext（否则表块只剩表头 + 分隔行、标题误编号）。
//
// 判定刻意保守（避免误伤真 Setext 标题与嵌套结构）：表块必须**每行都含 `|`**、第 2 行是
// 分隔行、缩进 ≤3、不在引用/列表/围栏内。只认「无空行紧跟」的形态。
//
// 本模块零依赖（不 import ir / dialect），避免循环引用；blankLine 同样是零依赖模块。

import { isBlankLine } from "./blankLine";

export type TableUnderlineKind = "thematic_break" | "table_row";

export interface RepairedUnderline {
  /** 行首偏移（UTF-16）。 */
  from: number;
  /** 行尾偏移（不含换行）。 */
  to: number;
  kind: TableUnderlineKind;
}

const DELIMITER_ROW = /^ {0,3}\|?[ \t]*:?-+:?([ \t]*\|[ \t]*:?-+:?)*[ \t]*\|?[ \t]*$/;

export function isDelimiterRowLine(line: string): boolean {
  return DELIMITER_ROW.test(line.replace(/\r$/, ""));
}

/**
 * `lines[index]` 是 `=` / `-` 下划线行且**紧跟一个 GFM 表块**时返回其归宿与表块起始行；
 * 否则返回 null（保持既有 Setext 语义）。
 */
export function tableUnderlineAt(
  lines: string[],
  index: number,
): { kind: TableUnderlineKind; start: number } | null {
  const line = (lines[index] ?? "").replace(/\r$/, "");
  const m = /^ {0,3}(=+|-+)[ \t]*$/.exec(line);
  if (!m) return null;
  let start = index - 1;
  while (start >= 0 && !isBlankLine(lines[start])) start -= 1;
  start += 1;
  if (index - start < 2) return null;
  for (let k = start; k < index; k++) {
    const l = lines[k].replace(/\r$/, "");
    if (!l.includes("|")) return null;
    if (k !== start + 1 && isDelimiterRowLine(l)) return null;
    if (/^ {4,}/.test(l) || /^ {0,3}>/.test(l)) return null;
    if (/^ {0,3}#{1,6}([ \t]|$)/.test(l)) return null;
    if (/^ {0,3}([-*+]|\d{1,9}[.)])([ \t]+|$)/.test(l)) return null;
    if (/^ {0,3}(`{3,}|~{3,})/.test(l)) return null;
  }
  if (!isDelimiterRowLine(lines[start + 1] ?? "")) return null;
  return { kind: m[1][0] === "-" ? "thematic_break" : "table_row", start };
}

/**
 * 返回给 Lezer 用的解析文本（表后下划线行等长掩码为空格）与需要合成的构造区间。
 * 围栏内一律不动。
 */
export function repairTableUnderlines(text: string): {
  parseText: string;
  repaired: RepairedUnderline[];
} {
  const lines = text.split("\n");
  const starts: number[] = new Array(lines.length);
  {
    let pos = 0;
    for (let i = 0; i < lines.length; i++) {
      starts[i] = pos;
      pos += lines[i].length + 1;
    }
  }
  const repaired: RepairedUnderline[] = [];
  let fence: { ch: string; run: number } | null = null;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].replace(/\r$/, "");
    const trimmed = line.trimStart();
    const open = /^(?:`{3,}|~{3,})/.exec(trimmed);
    if (open) {
      const ch = open[0][0];
      const run = open[0].length;
      if (!fence) fence = { ch, run };
      else if (ch === fence.ch && run >= fence.run && trimmed.slice(run).trim() === "") fence = null;
      continue;
    }
    if (fence) continue;
    const hit = tableUnderlineAt(lines, i);
    if (!hit) continue;
    repaired.push({ from: starts[i], to: starts[i] + line.length, kind: hit.kind });
  }
  if (repaired.length === 0) return { parseText: text, repaired };
  const chars = text.split("");
  for (const r of repaired) {
    for (let k = r.from; k < r.to && k < chars.length; k++) chars[k] = " ";
  }
  return { parseText: chars.join(""), repaired };
}
