// 表格网格模型的编辑操作（纯函数）：合并/拆分/行列增删，只改槽位矩阵、不改文本。
// 由 tableGrid.ts 门面 re-export，对外路径不变。

import { originRC, type Anchor, type Grid, type Slot } from "./tableGridModel";
import type { Align } from "./ir";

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
