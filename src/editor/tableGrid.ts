// 表格网格模型（M3 S5）：GFM 表格 / HTML table 子集 ↔ 可编辑网格，
// 合并/拆分/行列操作与升格/降格（spec §2.7，合并不丢）。
//
// 语义与内核 export/filter.rs 的 parse_html_table / layout_grid 同源（铁律 6）：
// HTML 子集只认 `<tr>` / `<td|th colspan rowspan>` / 纯文本单元格；span 下限 1；
// rowspan 覆盖计数口径一致。语义对拍走 tests/corpus/m3-table-roundtrip.json
// 双侧语料（Rust html_table_grid ↔ 本文件 parseHtml + toGridShape）。
//
// 编辑表示是「槽位矩阵」：每个槽位持有对锚点单元格的引用（被 rowspan/colspan
// 覆盖的续格与锚点同引用）。操作只改矩阵；序列化时按锚点左上角输出 tr/td。

import { decodeEntitiesStrict } from "./htmlEntities";
import { tableAlignments, type Align } from "./ir";

export type { Align } from "./ir";

/** 真实单元格（锚点）。text 为纯文本（HTML 侧已剥标签/解实体）。 */
export interface Anchor {
  text: string;
  colspan: number;
  rowspan: number;
  header: boolean;
  /** 单元格内容在解析输入文本中的字符区间（编辑器定位用；操作后失效） */
  from?: number;
  to?: number;
}

/** 槽位：引用一个锚点。锚点左上角槽位即该单元格的「所在」。 */
export interface Slot {
  anchor: Anchor;
}

export interface Grid {
  rows: number;
  cols: number;
  slot: Slot[][];
  /** 列对齐（spec §2.7.1 表格行，v0.49）：长度 = cols；HTML 子集无对齐 → 全 none。 */
  align: Align[];
}

// ==================== 解析 ====================

/** 解析 GFM 表格块文本 → 网格（无合并；首行为表头）。 */
export function parseGfm(text: string): Grid {
  const rows: Slot[][] = [];
  let delimiterSeen = false;
  let offset = 0;
  let lineIndex = 0;
  for (const line of text.split("\n")) {
    const lineOffset = offset;
    offset += line.length + 1;
    if (line.trim() === "") continue;
    // 第 2 行是分隔行（|---|---|），只跳这一行；正文里的 --- 行不误杀
    const isSecond = lineIndex === 1;
    lineIndex += 1;
    if (isSecond && isDelimiterRow(line)) {
      delimiterSeen = true;
      continue;
    }
    rows.push(
      splitGfmRow(line).map((cell) => ({
        anchor: {
          text: cell.text,
          colspan: 1,
          rowspan: 1,
          header: false,
          from: lineOffset + cell.from,
          to: lineOffset + cell.to,
        },
      })),
    );
  }
  if (rows.length === 0) throw new Error("GFM 表格无可解析行");
  // 列数由表头决定（spec §2.7.1 v0.49）：数据行多出的单元格丢弃，少的补空。
  const cols = rows[0].length;
  for (const r of rows) {
    while (r.length < cols) {
      r.push({ anchor: { text: "", colspan: 1, rowspan: 1, header: false } });
    }
    r.length = cols;
  }
  for (const c of rows[0]) c.anchor.header = true;
  // 对齐复用 ir.ts 的 tableAlignments（不写第二份解析）；分隔行没有的列补 none。
  const headerStart = text.split("\n").findIndex((l) => l.trim() !== "");
  const alignedText =
    headerStart > 0 ? text.split("\n").slice(headerStart).join("\n") : text;
  const parsedAlign = delimiterSeen ? tableAlignments(alignedText) : [];
  const align: Align[] = Array.from({ length: cols }, (_, c) => parsedAlign[c] ?? "none");
  return { rows: rows.length, cols, slot: rows, align };
}

function isDelimiterRow(line: string): boolean {
  return /^\s*\|?\s*:?-{1,}:?\s*(\|\s*:?-{1,}:?\s*)*\|?\s*$/.test(line);
}

function splitGfmRow(line: string): Array<{ text: string; from: number; to: number }> {
  const out: Array<{ text: string; from: number; to: number }> = [];
  let s = line.trim();
  // base 必须随裁剪同步推进：此前在裁掉前导竖线**之前**算 `line.length - s.length`，
  // 于是每个单元格的 from/to 整体偏移 −1。实测 `"| 3 | 4 |"` 的 cell "3" 解析为
  // [1,2]（真实起点 2）、`"|abc|def|"` 的 cell "abc" 解析为 [0,3]（真实起点 1）。
  // 后果：resolveCell 用 `at >= a.from && at <= a.to` 定位，光标停在格末（刚打完字的
  // 最自然位置）时落在区间外 → 返回 null → 命令**静默失效**；紧凑写法下更糟，光标会
  // 落进**下一格**的区间，命令作用在错误的列。toGfm 恒定输出前导 `|`，所以组件自己
  // 写出的每张表都带此缺陷。
  let base = line.length - s.length;
  if (s.startsWith("|")) {
    s = s.slice(1);
    base += 1;
  }
  if (s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);
  let segStart = 0;
  const pushSeg = (from: number, to: number) => {
    const raw = s.slice(from, to);
    const lead = raw.length - raw.trimStart().length;
    const trimmedRaw = raw.trim();
    out.push({
      text: trimmedRaw.replace(/\\\|/g, "|"),
      from: base + from + lead,
      to: base + from + lead + trimmedRaw.length,
    });
  };
  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if (ch === "\\" && s[i + 1] === "|") {
      i += 1;
      continue;
    }
    if (ch === "|") {
      pushSeg(segStart, i);
      segStart = i + 1;
    }
  }
  pushSeg(segStart, s.length);
  return out;
}

/** 解析 HTML table 子集 → 网格（含合并）。错误口径与内核一致。 */
export function parseHtml(text: string): Grid {
  return layout(parseHtmlRows(text));
}

/** HTML table 子集 → 锚点行（内核 parse_html_table 同口径）。 */
export function parseHtmlRows(text: string): Anchor[][] {
  const lower = text.toLowerCase();
  const bodyStart = (() => {
    const i = lower.indexOf("<table");
    if (i < 0) return 0;
    const j = text.indexOf(">", i);
    return j < 0 ? 0 : j + 1;
  })();
  const bodyEnd = (() => {
    const i = lower.lastIndexOf("</table>");
    return i < 0 ? text.length : i;
  })();
  if (bodyEnd < bodyStart) throw new Error("HTML 表格结构损坏");
  const body = text.slice(bodyStart, bodyEnd);
  const rowsOfCells: Anchor[][] = [];
  let rest = body;
  let restBase = bodyStart;
  for (;;) {
    const tr = rest.toLowerCase().indexOf("<tr");
    if (tr < 0) break;
    restBase += tr;
    const after = rest.slice(tr);
    const closeIdx = after.toLowerCase().indexOf("</tr>");
    if (closeIdx < 0) throw new Error("HTML 表格结构损坏");
    const rowHtml = after.slice(0, closeIdx);
    rowsOfCells.push(parseHtmlRow(rowHtml, restBase));
    const advance = Math.min(closeIdx + "</tr>".length, after.length);
    rest = after.slice(advance);
    restBase += advance;
  }
  if (rowsOfCells.length === 0) throw new Error("HTML 表格无可解析行");
  return rowsOfCells;
}

function parseHtmlRow(rowHtml: string, base: number): Anchor[] {
  const lower = rowHtml.toLowerCase();
  const cells: Anchor[] = [];
  let cur = 0;
  for (;;) {
    const td = lower.indexOf("<td", cur);
    const th = lower.indexOf("<th", cur);
    let open: number;
    let header = false;
    if (td >= 0 && th >= 0) {
      if (td <= th) {
        open = td;
      } else {
        open = th;
        header = true;
      }
    } else if (td >= 0) {
      open = td;
    } else if (th >= 0) {
      open = th;
      header = true;
    } else {
      break;
    }
    // 有单元格标签但结构残缺（未闭合/无 `>`）→ 显式失败，不猜（内核同口径）
    const tagEnd = rowHtml.indexOf(">", open);
    if (tagEnd < 0) throw new Error("HTML 表格结构损坏");
    const tag = rowHtml.slice(open, tagEnd + 1);
    const colspan = Math.max(1, attrInt(tag, "colspan") ?? 1);
    const rowspan = Math.max(1, attrInt(tag, "rowspan") ?? 1);
    const cellStart = tagEnd + 1;
    const tailLower = lower.slice(cellStart);
    const closeTd = tailLower.indexOf("</td");
    const closeTh = tailLower.indexOf("</th");
    let cellClose: number;
    if (closeTd >= 0 && closeTh >= 0) cellClose = Math.min(closeTd, closeTh);
    else if (closeTd >= 0) cellClose = closeTd;
    else if (closeTh >= 0) cellClose = closeTh;
    else throw new Error("HTML 表格结构损坏");
    const rawText = rowHtml.slice(cellStart, cellStart + cellClose);
    const textText = decodeEntitiesStrict(stripTags(rawText)).trim();
    cells.push({
      text: textText,
      colspan,
      rowspan,
      header,
      from: base + cellStart,
      to: base + cellStart + cellClose,
    });
    const afterClose = rowHtml.indexOf(">", cellStart + cellClose);
    if (afterClose < 0) throw new Error("HTML 表格结构损坏");
    cur = afterClose + 1;
  }
  return cells;
}

function attrInt(tag: string, name: string): number | null {
  const re = new RegExp(`${name}\\s*=\\s*["']?([0-9]+)`, "i");
  const m = re.exec(tag);
  return m ? Number.parseInt(m[1], 10) : null;
}

function stripTags(s: string): string {
  return s.replace(/<[^>]*>/g, "");
}


/** 建模子集内的标签名（小写）。 */
const HTML_SUBSET_TAGS = new Set(["table", "tr", "td", "th"]);
/** 允许出现在 td / th 上的属性。 */
const HTML_SUBSET_CELL_ATTRS = new Set(["colspan", "rowspan"]);

/**
 * 表块文本是否含**建模子集外**的构造；返回可读原因或 null。
 *
 * parseHtmlRows 只扫 `<tr>`、toHtml 只输出 `<table>`/`<tr>`/`<td|th>` + colspan/
 * rowspan、parseHtmlRow 用 stripTags 剥掉内嵌标签——对这样一张表执行任何结构命令都会
 * 整块重写并**静默丢弃** `<caption>`（整段题注）、`<colgroup>`、thead/tbody 分组、
 * 全部属性、单元格内 `<b>`/`<em>`/`<code>`/`<a>`/`<br>`。spec §2.7 的拒绝规则是
 * 「任何会丢失合并或表结构的转换必须拒绝执行并保持原形态」——丢 `<caption>` 就是丢表
 * 结构，而此前 fail-closed 只覆盖「结构残缺」，不覆盖「结构合法但超出建模子集」。
 */
export function htmlSubsetViolation(text: string): string | null {
  for (const m of text.matchAll(/<\s*(\/?)\s*([a-zA-Z][a-zA-Z0-9]*)/g)) {
    const tag = m[2].toLowerCase();
    if (!HTML_SUBSET_TAGS.has(tag)) {
      return `含子集外标签 <${m[1] === "/" ? "/" : ""}${tag}>`;
    }
  }
  for (const m of text.matchAll(/<\s*(table|tr)\b([^>]*)>/gi)) {
    const attrs = m[2].trim();
    if (attrs !== "") return `<${m[1].toLowerCase()}> 带属性（${attrs.slice(0, 40)}）`;
  }
  for (const m of text.matchAll(/<\s*(td|th)\b([^>]*)>/gi)) {
    const bad = cellAttrViolation(m[2]);
    if (bad) return `<${m[1].toLowerCase()}> ${bad}`;
  }
  return null;
}

/** `<td|th>` 属性 tokenizer（与导出 filter.rs 的 gate 同口径）。
 *  允许 `colspan = 2` 的空白；`colspan="1 2"` / 裸 `colspan` 都拒绝。 */
function cellAttrViolation(rest: string): string | null {
  let i = 0;
  while (i < rest.length) {
    while (i < rest.length && /[ \t\n\r\f]/.test(rest[i])) i += 1;
    if (i >= rest.length) break;
    const nameStart = i;
    while (i < rest.length && /[A-Za-z-]/.test(rest[i])) i += 1;
    const name = rest.slice(nameStart, i);
    if (name === "") return `带子集外属性 ${rest.slice(nameStart, nameStart + 12)}`;
    while (i < rest.length && /[ \t\n\r\f]/.test(rest[i])) i += 1;
    if (rest[i] !== "=") return `属性 ${name} 缺值`;
    i += 1;
    while (i < rest.length && /[ \t\n\r\f]/.test(rest[i])) i += 1;
    let value: string;
    if (rest[i] === '"' || rest[i] === "'") {
      const quote = rest[i];
      i += 1;
      const end = rest.indexOf(quote, i);
      if (end < 0) return `属性 ${name} 引号未闭合`;
      value = rest.slice(i, end);
      i = end + 1;
    } else {
      const start = i;
      while (i < rest.length && !/[ \t\n\r\f]/.test(rest[i])) i += 1;
      value = rest.slice(start, i);
    }
    if (!HTML_SUBSET_CELL_ATTRS.has(name.toLowerCase())) {
      return `带子集外属性 ${name}`;
    }
    if (!/^[0-9]+$/.test(value)) return `属性 ${name} 值非法：${value}`;
  }
  return null;
}

function escapeHtmlText(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

interface Cover {
  rowsLeft: number;
  colspan: number;
  fresh: boolean;
  anchor: Anchor;
}

/**
 * 按 rowspan/colspan 推演槽位矩阵（与内核 layout_grid 同覆盖口径）：
 * 单元格 rowspan=R 在本行之后还覆盖 R-1 行；本行新设的覆盖不在本行末递减。
 */
export function layout(rowsOfCells: Anchor[][]): Grid {
  const covered: Cover[] = [];
  const slot: Slot[][] = [];
  let columns = 0;
  for (const cells of rowsOfCells) {
    let col = 0;
    const line: Slot[] = [];
    const pushContinuations = () => {
      while (col < covered.length && covered[col].rowsLeft > 0) {
        const cover = covered[col];
        for (let k = 0; k < cover.colspan; k++) line.push({ anchor: cover.anchor });
        col += cover.colspan;
      }
    };
    for (const cell of cells) {
      pushContinuations();
      // 每列一个槽位：跨列单元格的各列槽位同引用
      for (let k = 0; k < cell.colspan; k++) line.push({ anchor: cell });
      if (cell.rowspan > 1) {
        const end = col + cell.colspan;
        while (covered.length < end) {
          covered.push({ rowsLeft: 0, colspan: 1, fresh: false, anchor: cell });
        }
        for (let c = col; c < end; c++) {
          covered[c] = {
            rowsLeft: cell.rowspan - 1,
            colspan: c === col ? cell.colspan : 1,
            fresh: true,
            anchor: cell,
          };
        }
      }
      col += cell.colspan;
    }
    pushContinuations();
    columns = Math.max(columns, col);
    for (const entry of covered) {
      if (entry.rowsLeft === 0) continue;
      if (entry.fresh) entry.fresh = false;
      else entry.rowsLeft -= 1;
    }
    slot.push(line);
  }
  for (const line of slot) {
    while (line.length < columns) {
      line.push({ anchor: { text: "", colspan: 1, rowspan: 1, header: false } });
    }
  }
  const cols = Math.max(columns, 1);
  // HTML table 子集没有列对齐表达（`<td align>` 属子集外，见 htmlSubsetViolation）。
  const align: Align[] = Array.from({ length: cols }, () => "none");
  return { rows: slot.length, cols, slot, align };
}

// ==================== 序列化 ====================

/** 网格 → GFM 表格（无合并才可表达；否则拒绝，合并不丢）。 */
export function toGfm(grid: Grid): string {
  if (hasMerges(grid)) throw new Error("存在合并单元格，无法降格为 GFM（合并不丢）");
  if (!canDowngrade(grid)) throw new Error("含 GFM 无法表达的表头属性（合并不丢）");
  const delimiterOf = (a: Align | undefined): string => {
    switch (a) {
      case "left":
        return ":--";
      case "center":
        return ":-:";
      case "right":
        return "--:";
      default:
        return "---";
    }
  };
  const lines: string[] = [];
  for (let r = 0; r < grid.rows; r++) {
    const cells: string[] = [];
    for (let c = 0; c < grid.cols; c++) {
      cells.push(grid.slot[r][c].anchor.text.replace(/\\/g, "\\\\").replace(/\|/g, "\\|"));
    }
    lines.push(`| ${cells.join(" | ")} |`);
    if (r === 0) {
      const delimiter = Array.from({ length: grid.cols }, (_, c) =>
        delimiterOf(grid.align?.[c]),
      );
      lines.push(`|${delimiter.join("|")}|`);
    }
  }
  return lines.join("\n");
}

/** 网格 → HTML table 子集（组件升格形态；导出侧同一解析口径）。 */
export function toHtml(grid: Grid): string {
  // HTML table 子集（只有 colspan/rowspan）无法表达列对齐；升格会静默丢对齐 → 拒绝。
  if ((grid.align ?? []).some((a) => a !== "none")) {
    throw new Error("含列对齐的表格无法升格为 HTML table 子集（对齐不丢）");
  }
  const parts: string[] = ["<table>"];
  for (let r = 0; r < grid.rows; r++) {
    const cells: string[] = [];
    for (let c = 0; c < grid.cols; c++) {
      const a = grid.slot[r][c].anchor;
      // 只在锚点左上角输出单元格
      if (originOf(grid, r, c) !== r * grid.cols + c) continue;
      const tag = a.header ? "th" : "td";
      const attrs: string[] = [];
      if (a.colspan > 1) attrs.push(` colspan="${a.colspan}"`);
      if (a.rowspan > 1) attrs.push(` rowspan="${a.rowspan}"`);
      cells.push(`<${tag}${attrs.join("")}>${escapeHtmlText(a.text)}</${tag}>`);
    }
    parts.push(`  <tr>${cells.join("")}</tr>`);
  }
  parts.push("</table>");
  return parts.join("\n");
}

// ==================== 形态判定 ====================

export function hasMerges(grid: Grid): boolean {
  const seen = new Set<Anchor>();
  for (const line of grid.slot) {
    for (const s of line) {
      const a = s.anchor;
      if (seen.has(a)) continue;
      seen.add(a);
      if (a.colspan > 1 || a.rowspan > 1) return true;
    }
  }
  return false;
}

/**
 * 降格可行性（spec §2.7）：无合并，且不含 GFM 无法表达的属性
 * （GFM 只有「首行是表头」一种表头形态；单元格文本不含换行）。
 */
export function canDowngrade(grid: Grid): boolean {
  if (hasMerges(grid)) return false;
  for (let r = 0; r < grid.rows; r++) {
    for (let c = 0; c < grid.cols; c++) {
      const a = grid.slot[r][c].anchor;
      if (a.header !== (r === 0)) return false;
      if (a.text.includes("\n")) return false;
    }
  }
  return true;
}

/** 形态等价（结构 + 文本 + 表头 + 列对齐），语料与往返测试用。 */
export function gridEquals(a: Grid, b: Grid): boolean {
  if (a.rows !== b.rows || a.cols !== b.cols) return false;
  for (let c = 0; c < a.cols; c++) {
    if ((a.align?.[c] ?? "none") !== (b.align?.[c] ?? "none")) return false;
  }
  for (let r = 0; r < a.rows; r++) {
    for (let c = 0; c < a.cols; c++) {
      const x = a.slot[r][c].anchor;
      const y = b.slot[r][c].anchor;
      if (x.text !== y.text || x.header !== y.header) return false;
      const ax = originOf(a, r, c);
      const ay = originOf(b, r, c);
      const xa = a.slot[Math.floor(ax / a.cols)][ax % a.cols].anchor;
      const yb = b.slot[Math.floor(ay / b.cols)][ay % b.cols].anchor;
      if (xa.colspan !== yb.colspan || xa.rowspan !== yb.rowspan) return false;
    }
  }
  return true;
}

/**
 * 共享语料形态（tests/corpus/m3-table-roundtrip.json 的 expect_grid）：
 * 与内核 html_table_grid 同形的**压缩行**——真实格 cell（含 colspan/rowspan），
 * 被覆盖格 continue（整段一个条目，span=覆盖宽度），行宽合计 = columns。
 */
export interface GridShapeCell {
  kind: "cell" | "continue";
  text: string;
  colspan: number;
  rowspan: number;
  header: boolean;
  span: number;
}

export function toGridShape(grid: Grid): { columns: number; rows: GridShapeCell[][] } {
  const rows = grid.slot.map((line, r) => {
    const out: GridShapeCell[] = [];
    for (let c = 0; c < line.length; c++) {
      const a = line[c].anchor;
      const [ar, ac] = originRC(grid, r, c);
      const isOrigin = ar === r && ac === c;
      if (isOrigin) {
        out.push({ kind: "cell", text: a.text, colspan: a.colspan, rowspan: a.rowspan, header: a.header, span: 0 });
      } else if (c === ac) {
        // 覆盖段起点输出一个 continue（内核 Continue(span) 同口径）
        out.push({ kind: "continue", text: "", colspan: 1, rowspan: 1, header: false, span: a.colspan });
      }
    }
    return out;
  });
  return { columns: grid.cols, rows };
}

// ==================== 锚点几何 ====================

/** 锚点左上角槽位下标（行优先）。同引用的第一个槽位即左上角。 */
function originOf(grid: Grid, r: number, c: number): number {
  const a = grid.slot[r][c].anchor;
  for (let rr = 0; rr < grid.rows; rr++) {
    for (let cc = 0; cc < grid.cols; cc++) {
      if (grid.slot[rr][cc].anchor === a) return rr * grid.cols + cc;
    }
  }
  return r * grid.cols + c;
}

function originRC(grid: Grid, r: number, c: number): [number, number] {
  const o = originOf(grid, r, c);
  return [Math.floor(o / grid.cols), o % grid.cols];
}

// ==================== 编辑操作（纯函数） ====================

function cloneGrid(grid: Grid): Grid {
  const anchorMap = new Map<Anchor, Anchor>();
  const get = (a: Anchor): Anchor => {
    let hit = anchorMap.get(a);
    if (!hit) {
      hit = { ...a };
      anchorMap.set(a, hit);
    }
    return hit;
  };
  const slot = grid.slot.map((row) => row.map((s) => ({ anchor: get(s.anchor) })));
  return { rows: grid.rows, cols: grid.cols, slot, align: [...(grid.align ?? [])] };
}

/**
 * 合并矩形区域：区域扩张到不拆分任何单元格。文本合并不丢
 * （区域内各锚点非空文本按行序拼接，重复文本不去重）。
 * 扩张必须到**不动点**：一趟扫描会漏掉被拉进来的新行/列里越界跨度的相邻格
 * （漏检会把它劈开——合并不丢的反例）。
 */
export function mergeCells(grid: Grid, r0: number, c0: number, r1: number, c1: number): Grid {
  const g = cloneGrid(grid);
  let top = Math.min(r0, r1);
  let bottom = Math.max(r0, r1);
  let left = Math.min(c0, c1);
  let right = Math.max(c0, c1);
  let changed = true;
  while (changed) {
    changed = false;
    for (let r = top; r <= bottom; r++) {
      for (let c = left; c <= right; c++) {
        const a = g.slot[r][c].anchor;
        const [ar, ac] = originRC(g, r, c);
        const nr = ar + a.rowspan - 1;
        const nc = ac + a.colspan - 1;
        if (ar < top || ac < left || nr > bottom || nc > right) {
          top = Math.min(top, ar);
          left = Math.min(left, ac);
          bottom = Math.max(bottom, nr);
          right = Math.max(right, nc);
          changed = true;
        }
      }
    }
  }
  top = Math.max(0, top);
  left = Math.max(0, left);
  bottom = Math.min(g.rows - 1, bottom);
  right = Math.min(g.cols - 1, right);
  const anchors: Anchor[] = [];
  const seen = new Set<Anchor>();
  for (let r = top; r <= bottom; r++) {
    for (let c = left; c <= right; c++) {
      const a = g.slot[r][c].anchor;
      if (seen.has(a)) continue;
      seen.add(a);
      anchors.push(a);
    }
  }
  const merged: Anchor = {
    // 单元格文本保持单行不变量（GFM 单元格不含换行）：非空文本按行序以空格拼接
    text: anchors
      .map((a) => a.text)
      .filter((t) => t !== "")
      .join(" "),
    colspan: right - left + 1,
    rowspan: bottom - top + 1,
    header: g.slot[top][left].anchor.header,
  };
  for (let r = top; r <= bottom; r++) {
    for (let c = left; c <= right; c++) g.slot[r][c] = { anchor: merged };
  }
  return g;
}

/** 拆分锚点所在单元格（文本留左上角，其余空；继承表头属性）。 */
export function splitCell(grid: Grid, r: number, c: number): Grid {
  const g = cloneGrid(grid);
  const a = g.slot[r][c].anchor;
  const [ar, ac] = originRC(g, r, c);
  for (let rr = ar; rr < ar + a.rowspan; rr++) {
    for (let cc = ac; cc < ac + a.colspan; cc++) {
      const isTopLeft = rr === ar && cc === ac;
      g.slot[rr][cc] = {
        anchor: {
          text: isTopLeft ? a.text : "",
          colspan: 1,
          rowspan: 1,
          header: a.header,
        },
      };
    }
  }
  return g;
}

export function setCellText(grid: Grid, r: number, c: number, text: string): Grid {
  const g = cloneGrid(grid);
  g.slot[r][c].anchor.text = text;
  return g;
}

/** 在 at 行前插入空行；跨 at 的合并不被劈开（rowspan + 1，新行是续格）。 */
export function insertRow(grid: Grid, at: number): Grid {
  const g = cloneGrid(grid);
  const index = Math.max(0, Math.min(at, g.rows));
  // 插到表头之上：新行接管表头属性，原表头降为表体（GFM 只有首行是表头）
  const demote = index === 0 && g.rows > 0 && g.slot[0].every((s) => s.anchor.header);
  if (demote) {
    for (const a of uniqueAnchors(g)) {
      const [ar] = originRC(g, ...firstSlotOf(g, a));
      if (ar === 0) a.header = false;
    }
  }
  const crossing: Array<{ a: Anchor; ac: number; colspan: number }> = [];
  for (const a of uniqueAnchors(g)) {
    const [ar, ac] = originRC(g, ...firstSlotOf(g, a));
    if (ar < index && ar + a.rowspan > index) {
      a.rowspan += 1;
      crossing.push({ a, ac, colspan: a.colspan });
    }
  }
  const line: Slot[] = [];
  for (let c = 0; c < g.cols; c++) {
    const hit = crossing.find((x) => c >= x.ac && c < x.ac + x.colspan);
    line.push(
      hit
        ? { anchor: hit.a }
        : { anchor: { text: "", colspan: 1, rowspan: 1, header: demote } },
    );
  }
  g.slot.splice(index, 0, line);
  g.rows += 1;
  return normalize(g);
}

export function deleteRow(grid: Grid, at: number): Grid {
  const g = cloneGrid(grid);
  if (g.rows <= 1) throw new Error("表格至少保留一行");
  const index = Math.max(0, Math.min(at, g.rows - 1));
  // 删表头行：新首行接管表头属性（GFM 首行恒为表头）
  const promote = index === 0 && g.slot[0].every((s) => s.anchor.header);
  for (const a of uniqueAnchors(g)) {
    const [ar] = originRC(g, ...firstSlotOf(g, a));
    if (ar === index) {
      // 锚点行被删：有下延则随续格下移（文本随锚点），跨度减 1
      if (a.rowspan > 1) a.rowspan -= 1;
    } else if (ar < index && ar + a.rowspan > index) {
      a.rowspan -= 1;
    }
  }
  g.slot.splice(index, 1);
  g.rows -= 1;
  if (promote) {
    for (const a of uniqueAnchors(g)) {
      const [ar] = originRC(g, ...firstSlotOf(g, a));
      if (ar === 0) a.header = true;
    }
  }
  return normalize(g);
}

/** 在 at 列前插入空列；跨 at 的合并不被劈开（colspan + 1，新列是续格）。 */
export function insertCol(grid: Grid, at: number): Grid {
  const g = cloneGrid(grid);
  const index = Math.max(0, Math.min(at, g.cols));
  // 新列单元格继承行内相邻格的表头属性（保持「首行是表头」不变量）
  const headerAt = (r: number): boolean => {
    const ref = index > 0 ? g.slot[r][index - 1] : g.slot[r][Math.min(index, g.cols - 1)];
    return ref.anchor.header;
  };
  const crossing: Array<{ a: Anchor; ar: number; rowspan: number }> = [];
  for (const a of uniqueAnchors(g)) {
    const [ar, ac] = originRC(g, ...firstSlotOf(g, a));
    if (ac < index && ac + a.colspan > index) {
      a.colspan += 1;
      crossing.push({ a, ar, rowspan: a.rowspan });
    }
  }
  for (let r = 0; r < g.rows; r++) {
    const hit = crossing.find((x) => r >= x.ar && r < x.ar + x.rowspan);
    g.slot[r].splice(
      index,
      0,
      hit
        ? { anchor: hit.a }
        : { anchor: { text: "", colspan: 1, rowspan: 1, header: headerAt(r) } },
    );
  }
  g.cols += 1;
  g.align.splice(index, 0, "none");
  return normalize(g);
}

export function deleteCol(grid: Grid, at: number): Grid {
  const g = cloneGrid(grid);
  if (g.cols <= 1) throw new Error("表格至少保留一列");
  const index = Math.max(0, Math.min(at, g.cols - 1));
  for (const a of uniqueAnchors(g)) {
    const [, ac] = originRC(g, ...firstSlotOf(g, a));
    if (ac === index) {
      if (a.colspan > 1) a.colspan -= 1;
    } else if (ac < index && ac + a.colspan > index) {
      a.colspan -= 1;
    }
  }
  for (const line of g.slot) line.splice(index, 1);
  g.cols -= 1;
  g.align.splice(index, 1);
  return normalize(g);
}

function uniqueAnchors(grid: Grid): Anchor[] {
  const seen = new Set<Anchor>();
  const out: Anchor[] = [];
  for (const line of grid.slot) {
    for (const s of line) {
      if (seen.has(s.anchor)) continue;
      seen.add(s.anchor);
      out.push(s.anchor);
    }
  }
  return out;
}

function firstSlotOf(grid: Grid, a: Anchor): [number, number] {
  for (let r = 0; r < grid.rows; r++) {
    for (let c = 0; c < grid.cols; c++) {
      if (grid.slot[r][c].anchor === a) return [r, c];
    }
  }
  return [0, 0];
}

/**
 * 规范化：span 钳制进表内、锚点连通域与 span 一致。
 * 行列删除后的矩阵可能残留悬空覆盖，统一按「左上角 + span」重铺。
 */
function normalize(grid: Grid): Grid {
  const out: Slot[][] = Array.from({ length: grid.rows }, () =>
    Array.from({ length: grid.cols }, () => ({
      anchor: { text: "", colspan: 1, rowspan: 1, header: false },
    })),
  );
  const placed = new Set<Anchor>();
  for (let r = 0; r < grid.rows; r++) {
    for (let c = 0; c < grid.cols; c++) {
      const a = grid.slot[r][c].anchor;
      if (placed.has(a)) continue;
      placed.add(a);
      const [ar, ac] = originRC(grid, r, c);
      const rowspan = Math.max(1, Math.min(a.rowspan, grid.rows - ar));
      const colspan = Math.max(1, Math.min(a.colspan, grid.cols - ac));
      const anchor: Anchor = { text: a.text, colspan, rowspan, header: a.header };
      for (let rr = ar; rr < ar + rowspan; rr++) {
        for (let cc = ac; cc < ac + colspan; cc++) out[rr][cc] = { anchor };
      }
    }
  }
  const align: Align[] = Array.from(
    { length: grid.cols },
    (_, c) => grid.align[c] ?? "none",
  );
  return { rows: grid.rows, cols: grid.cols, slot: out, align };
}
