// M3 S5 表格组件：GFM/HTML 表格块的视口渲染（widget）与编辑命令。
//
// 文本是真相：widget 只读渲染；一切编辑以**单条 CM6 事务**重写表块区间
// （spec §3.1 写入边界/撤销/IME 口径——撤销即该事务的逆，组合输入不触碰结构）。
// 升格/降格由操作结果决定（spec §2.7）：出现合并 → HTML table 块；拆除最后一个
// 合并且可由 GFM 表达 → 回 GFM；任何丢合并的转换拒绝执行（tableGrid 层把关）。
// 坏 HTML 表 fail-closed（§2.7 v0.36 口径）：不替换、显示原文 + 标错徽记。

import {
  EditorState,
  StateEffect,
  StateField,
  type Extension,
  type Range,
} from "@codemirror/state";
import {
  Decoration,
  EditorView,
  WidgetType,
  type DecorationSet,
} from "@codemirror/view";

import { sourceMode } from "./blockIds";
import { preserveRaw } from "./linkDisplay";
import { type TableBlockDialect } from "./dialect";
import { dialectField } from "./longformViews";
import {
  canDowngrade,
  deleteCol,
  deleteRow,
  hasMerges,
  insertCol,
  insertRow,
  mergeCells,
  parseGfm,
  parseHtml,
  splitCell,
  toGfm,
  toHtml,
  type Anchor,
  type Grid,
} from "./tableGrid";

// ==================== UI 状态（widget 选区 / 活动单元格） ====================

export interface TableUi {
  /** 所属表块起点（doc 偏移） */
  blockFrom: number;
  /** 选区（网格坐标，含端点）；null = 未选 */
  sel: { r0: number; c0: number; r1: number; c1: number } | null;
  /** 最近点选的单元格（行列命令的「当前」） */
  active: { r: number; c: number } | null;
}

export const setTableUi = StateEffect.define<TableUi | null>();

const tableUiField = StateField.define<TableUi | null>({
  create: () => null,
  update: (value, tr) => {
    if (tr.docChanged) return null;
    for (const e of tr.effects) if (e.is(setTableUi)) return e.value;
    // 光标移动即离开 widget 交互（避免残留选区改错表）
    return tr.selection ? null : value;
  },
});

// ==================== 渲染 ====================

/** 列宽拖拽（渲染视图本地状态，不写盘）：会话内按表块缓存，装饰重建后复位不丢。 */
const colWidthCache = new Map<string, number[]>();

/** 表块网格：解析文本 + 表块定位信息。 */
interface TableContext {
  block: TableBlockDialect;
  grid: Grid;
  /** 表块文本（用于重写） */
  text: string;
}

function parseBlock(block: TableBlockDialect, raw: string): Grid {
  const text = raw.slice(block.from, block.to);
  return block.kind === "gfm" ? parseGfm(text) : parseHtml(text);
}

class TableBlockWidget extends WidgetType {
  constructor(
    readonly ctx: TableContext,
    readonly ui: TableUi | null,
  ) {
    super();
  }
  eq(other: TableBlockWidget): boolean {
    return (
      other.ctx.block.from === this.ctx.block.from &&
      other.ctx.text === this.ctx.text &&
      selKey(other.ui) === selKey(this.ui)
    );
  }
  ignoreEvent(): boolean {
    return true; // 选中/点击自持处理
  }
  toDOM(view: EditorView): HTMLElement {
    const g = this.ctx.grid;
    const wrap = document.createElement("span");
    wrap.className = "cm-table-wrap";
    const table = document.createElement("table");
    table.className = "cm-table";
    table.setAttribute("data-longform", "table");
    table.setAttribute("data-longform-state", "rendered");
    const sel = this.ui?.blockFrom === this.ctx.block.from ? this.ui.sel : null;
    const active = this.ui?.blockFrom === this.ctx.block.from ? this.ui.active : null;
    for (let r = 0; r < g.rows; r++) {
      const tr = document.createElement("tr");
      for (let c = 0; c < g.cols; c++) {
        const a = g.slot[r][c].anchor;
        const origin = anchorOrigin(g, r, c);
        if (origin[0] !== r || origin[1] !== c) continue; // 续格不输出
        const td = document.createElement(a.header ? "th" : "td");
        td.textContent = a.text;
        if (a.colspan > 1) td.colSpan = a.colspan;
        if (a.rowspan > 1) td.rowSpan = a.rowspan;
        td.dataset.r = String(r);
        td.dataset.c = String(c);
        if (inSel(sel, r, c, a)) td.classList.add("cm-table-sel");
        if (active && active.r === r && active.c === c) td.classList.add("cm-table-active");
        tr.appendChild(td);
      }
      table.appendChild(tr);
    }
    wrap.appendChild(table);
    this.bindEvents(wrap, view, g);
    return wrap;
  }

  private bindEvents(root: HTMLElement, view: EditorView, g: Grid): void {
    const table = root.querySelector("table") as HTMLTableElement;
    const cellAt = (ev: MouseEvent): { r: number; c: number } | null => {
      const el = (ev.target as HTMLElement | null)?.closest("td,th") as HTMLElement | null;
      if (!el || !root.contains(el)) return null;
      return { r: Number(el.dataset.r), c: Number(el.dataset.c) };
    };
    let dragFrom: { r: number; c: number } | null = null;
    let dragged = false;
    let colDrag: { c: number; startX: number; widths: number[] } | null = null;
    root.addEventListener("mousedown", (ev) => {
      const el = (ev.target as HTMLElement | null)?.closest("td,th") as HTMLElement | null;
      if (!el) return;
      // 单元格右缘窄条 = 列宽拖拽（渲染视图本地态，不写盘）
      const rect = el.getBoundingClientRect();
      if (ev.clientX >= rect.right - 4 && ev.clientX <= rect.right + 2) {
        ev.preventDefault();
        ev.stopPropagation();
        const widths = measureWidths(table, g);
        table.style.tableLayout = "fixed";
        applyWidths(table, g, widths);
        colDrag = { c: Number(el.dataset.c), startX: ev.clientX, widths };
        return;
      }
      const cell = cellAt(ev);
      if (!cell) return;
      ev.preventDefault();
      dragFrom = cell;
      dragged = false;
      if (ev.shiftKey) {
        // shift+点选：扩选区（不移光标）
        const prev = this.ui?.blockFrom === this.ctx.block.from ? this.ui.active : null;
        const from = prev ?? cell;
        dragged = true;
        view.dispatch({
          effects: setTableUi.of({
            blockFrom: this.ctx.block.from,
            sel: normSel(from, cell),
            active: from,
          }),
        });
      }
    });
    root.addEventListener("mousemove", (ev) => {
      if (colDrag) {
        ev.preventDefault();
        const w = Math.max(32, colDrag.widths[colDrag.c] + (ev.clientX - colDrag.startX));
        colDrag.widths[colDrag.c] = w;
        applyWidths(table, g, colDrag.widths);
        colWidthCache.set(String(this.ctx.block.from), [...colDrag.widths]);
        return;
      }
      if (!dragFrom || ev.buttons === 0) return;
      const cell = cellAt(ev);
      if (!cell) return;
      dragged = true;
      view.dispatch({
        effects: setTableUi.of({
          blockFrom: this.ctx.block.from,
          sel: normSel(dragFrom, cell),
          active: dragFrom,
        }),
      });
    });
    root.addEventListener("mouseup", (ev) => {
      if (colDrag) {
        colDrag = null;
        return;
      }
      const cell = cellAt(ev);
      dragFrom = null;
      if (!cell) return;
      if (!dragged) {
        // 单击：光标进单元格源码（选中态清空，编辑走文本）
        const a = g.slot[cell.r][cell.c].anchor;
        const at = this.ctx.block.from;
        const pos = a.from !== undefined ? at + a.from : at;
        view.dispatch({
          selection: { anchor: pos },
          effects: setTableUi.of(null),
        });
      }
    });
    // 应用会话内缓存列宽（装饰重建后不丢）
    const cached = colWidthCache.get(String(this.ctx.block.from));
    if (cached) {
      table.style.tableLayout = "fixed";
      applyWidths(table, g, cached);
    }
  }
}

function selKey(ui: TableUi | null): string {
  if (!ui) return "none";
  return `${ui.blockFrom}:${ui.active?.r},${ui.active?.c}:${ui.sel ? `${ui.sel.r0},${ui.sel.c0},${ui.sel.r1},${ui.sel.c1}` : "-"}`;
}

function normSel(
  a: { r: number; c: number },
  b: { r: number; c: number },
): { r0: number; c0: number; r1: number; c1: number } {
  return {
    r0: Math.min(a.r, b.r),
    c0: Math.min(a.c, b.c),
    r1: Math.max(a.r, b.r),
    c1: Math.max(a.c, b.c),
  };
}

function inSel(
  sel: { r0: number; c0: number; r1: number; c1: number } | null,
  r: number,
  c: number,
  a: Anchor,
): boolean {
  if (!sel) return false;
  const [ar, ac] = [r, c]; // 传入已是锚点左上角
  return (
    ar + a.rowspan - 1 >= sel.r0 &&
    ar <= sel.r1 &&
    ac + a.colspan - 1 >= sel.c0 &&
    ac <= sel.c1
  );
}

function anchorOrigin(g: Grid, r: number, c: number): [number, number] {
  const a = g.slot[r][c].anchor;
  for (let rr = 0; rr < g.rows; rr++) {
    for (let cc = 0; cc < g.cols; cc++) {
      if (g.slot[rr][cc].anchor === a) return [rr, cc];
    }
  }
  return [r, c];
}

function measureWidths(table: HTMLTableElement, g: Grid): number[] {
  const widths = Array.from({ length: g.cols }, () => 0);
  for (const row of Array.from(table.rows)) {
    for (const el of Array.from(row.cells) as HTMLElement[]) {
      const c = Number(el.dataset.c);
      const a = g.slot[Number(el.dataset.r)]?.[c]?.anchor;
      if (a && a.colspan === 1 && widths[c] === 0) widths[c] = el.offsetWidth;
    }
  }
  return widths.map((w) => (w > 0 ? w : 80));
}

function applyWidths(table: HTMLTableElement, g: Grid, widths: number[]): void {
  for (const row of Array.from(table.rows)) {
    for (const el of Array.from(row.cells) as HTMLElement[]) {
      const c = Number(el.dataset.c);
      const a = g.slot[Number(el.dataset.r)]?.[c]?.anchor;
      if (!a) continue;
      let w = 0;
      for (let k = 0; k < a.colspan; k++) w += widths[c + k] ?? 80;
      el.style.width = `${w}px`;
    }
  }
}

/** 坏 HTML 表徽记（fail-closed：原文保留、标错）。 */
class TableErrorWidget extends WidgetType {
  eq(): boolean {
    return true;
  }
  ignoreEvent(): boolean {
    return false;
  }
  toDOM(): HTMLElement {
    const el = document.createElement("span");
    el.className = "cm-table-error";
    el.setAttribute("data-longform", "table-broken");
    el.setAttribute("data-longform-state", "rendered");
    el.textContent = "〔表格无法解析〕";
    return el;
  }
}

function buildTables(state: EditorState): DecorationSet {
  if (state.facet(sourceMode) || state.facet(preserveRaw)) return Decoration.none;
  const raw = state.doc.toString();
  const d = state.field(dialectField);
  const sel = state.selection.main;
  const ui = state.field(tableUiField);
  const ranges: Array<{ from: number; to: number; deco: Range<Decoration> }> = [];
  for (const block of d.tableBlocks) {
    // 标记显隐：光标进入表块 → 显源码（严格重叠才算「进入」）
    if (sel.from < block.to && sel.to > block.from) continue;
    let grid: Grid;
    try {
      grid = parseBlock(block, raw);
    } catch {
      // 坏表：不替换（显示原文）+ 标错
      const line = state.doc.lineAt(block.from);
      ranges.push({
        from: line.from,
        to: line.from,
        deco: Decoration.widget({ widget: new TableErrorWidget(), side: -1 }).range(line.from),
      });
      continue;
    }
    ranges.push({
      from: block.from,
      to: block.to,
      deco: Decoration.replace({
        block: true,
        widget: new TableBlockWidget({ block, grid, text: raw.slice(block.from, block.to) }, ui),
      }).range(block.from, block.to),
    });
  }
  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  return Decoration.set(ranges.map((r) => r.deco), true);
}

const tablesField = StateField.define<DecorationSet>({
  create: (state) => buildTables(state),
  update: (value, tr) => {
    const uiTouched = tr.effects.some((e) => e.is(setTableUi));
    const facetTouched =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw);
    return tr.docChanged || tr.selection || uiTouched || facetTouched
      ? buildTables(tr.state)
      : value;
  },
});

export function tableViewsExtension(): Extension {
  return [
    tableUiField,
    tablesField,
    EditorView.decorations.from(tablesField, (v) => v),
  ];
}

// ==================== 编辑命令 ====================

export type TableAction =
  | { type: "mergeCells" }
  | { type: "splitCell" }
  | { type: "insertRow"; where: "above" | "below" }
  | { type: "deleteRow" }
  | { type: "insertCol"; where: "left" | "right" }
  | { type: "deleteCol" };

/** 命令 ID → 表格动作（commands.md M3 登记的 8 条）。 */
export const TABLE_COMMAND_ACTIONS: Record<string, TableAction> = {
  "table.mergeCells": { type: "mergeCells" },
  "table.splitCell": { type: "splitCell" },
  "table.insertRowAbove": { type: "insertRow", where: "above" },
  "table.insertRowBelow": { type: "insertRow", where: "below" },
  "table.deleteRow": { type: "deleteRow" },
  "table.insertColLeft": { type: "insertCol", where: "left" },
  "table.insertColRight": { type: "insertCol", where: "right" },
  "table.deleteCol": { type: "deleteCol" },
};

/**
 * 执行表格命令：以单条事务重写表块区间（写入边界）。
 * 当前单元格取 UI 选区/活动格，或光标所在的单元格（源码态）。
 * 无可操作目标返回 false（不发事务）。
 */
export function runTableAction(view: EditorView, action: TableAction): boolean {
  const state = view.state;
  const raw = state.doc.toString();
  const d = state.field(dialectField);
  const ui = state.field(tableUiField);
  const sel = state.selection.main;
  const block =
    d.tableBlocks.find(
      (b) =>
        ui?.blockFrom === b.from ||
        (sel.from <= b.to && sel.to >= b.from),
    ) ?? null;
  if (!block) return false;
  let grid: Grid;
  try {
    grid = parseBlock(block, raw);
  } catch {
    return false; // 坏表 fail-closed：不改写
  }
  const target = resolveCell(grid, block, ui, sel.from);
  if (!target) return false;

  const before = grid;
  let after: Grid;
  switch (action.type) {
    case "mergeCells": {
      const s = ui?.sel;
      if (!s || ui?.blockFrom !== block.from) return false; // 合并需要选区
      after = mergeCells(grid, s.r0, s.c0, s.r1, s.c1);
      break;
    }
    case "splitCell":
      after = splitCell(grid, target.r, target.c);
      break;
    case "insertRow":
      after = insertRow(grid, action.where === "above" ? target.r : target.r + 1);
      break;
    case "deleteRow":
      after = deleteRow(grid, target.r);
      break;
    case "insertCol":
      after = insertCol(grid, action.where === "left" ? target.c : target.c + 1);
      break;
    case "deleteCol":
      after = deleteCol(grid, target.c);
      break;
  }

  let text: string;
  try {
    text = serializeAfter(block.kind, before, after);
  } catch {
    // 合并不丢：结果无法安全落盘 → 拒绝执行、保持原形态
    return false;
  }
  view.dispatch({
    changes: { from: block.from, to: block.to, insert: text },
    // 操作后光标留在表块内（可连续操作）；UI 选区清空
    selection: {
      anchor: block.from + Math.max(0, Math.min(sel.from - block.from, text.length)),
    },
    effects: setTableUi.of(null),
  });
  return true;
}

/** 落盘形态（spec §2.7）：合并 → 升格 HTML；拆掉最后一个合并且可表达 → 降格 GFM。 */
function serializeAfter(kind: "gfm" | "html", before: Grid, after: Grid): string {
  const beforeM = hasMerges(before);
  const afterM = hasMerges(after);
  if (kind === "gfm" && afterM) return toHtml(after);
  if (kind === "html" && beforeM && !afterM && canDowngrade(after)) return toGfm(after);
  return kind === "gfm" ? toGfm(after) : toHtml(after);
}

/** 解析「当前单元格」：UI 选区/活动格优先，否则光标所在单元格（按内容区间）。 */
function resolveCell(
  grid: Grid,
  block: TableBlockDialect,
  ui: TableUi | null,
  cursor: number,
): { r: number; c: number } | null {
  if (ui && ui.blockFrom === block.from) {
    if (ui.sel) return { r: ui.sel.r0, c: ui.sel.c0 };
    if (ui.active) return ui.active;
  }
  const at = cursor - block.from;
  for (let r = 0; r < grid.rows; r++) {
    for (let c = 0; c < grid.cols; c++) {
      const a = grid.slot[r][c].anchor;
      if (a.from !== undefined && a.to !== undefined && at >= a.from && at <= a.to) {
        const [ar, ac] = anchorOrigin(grid, r, c);
        return { r: ar, c: ac };
      }
    }
  }
  return null;
}

// ==================== 测试钩子 ====================

/** 供测试/上层构造 UI 状态（真实交互走 widget DOM 事件）。 */
export function tableUiEffect(ui: TableUi | null): StateEffect<TableUi | null> {
  return setTableUi.of(ui);
}

export { tableUiField };
