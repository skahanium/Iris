// M3 S5 表格组件：GFM/HTML 表格块的视口渲染（widget）与编辑命令。
//
// 文本是真相：widget 只读渲染；一切编辑以**单条 CM6 事务**重写表块区间
// （spec §3.1 写入边界/撤销/IME 口径——撤销即该事务的逆，组合输入不触碰结构）。
// 升格/降格由操作结果决定（spec §2.7）：出现合并 → HTML table 块；拆除最后一个
// 合并且可由 GFM 表达 → 回 GFM；任何丢合并的转换拒绝执行（tableGrid 层把关）。
// 坏 HTML 表 fail-closed（§2.7 v0.36 口径）：不替换、显示原文 + 标错徽记。

import { replacedRangesOf, type Span } from "./replacedRanges";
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
import { renderCellInline } from "./tableCellInline";
import { dialectField } from "./longformViews";
import { editorModelOf } from "./editorModel";
import {
  canDowngrade,
  deleteCol,
  deleteRow,
  hasMerges,
  htmlSubsetViolation,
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

/** 容量上限：与 `longformViews.ts` 的 `ASSET_CACHE_LIMIT` 同款有界范式。 */
const COL_WIDTH_CACHE_LIMIT = 256;

/**
 * 列宽缓存键：表块文本的稳定哈希。
 *
 * 此前用 `String(block.from)`（doc 偏移）做键：在表格上方插入/删除任何字符都会让
 * `block.from` 变化 → 缓存键失配、列宽静默丢失；而**另一个表若恰好落在该偏移，会
 * 继承错误的列宽**。切换文档（同一 EditorView 复用）后同偏移同样串表。
 */
function colWidthKey(text: string): string {
  let h = 5381;
  for (let i = 0; i < text.length; i++) h = ((h << 5) + h + text.charCodeAt(i)) | 0;
  return `${text.length}:${h}`;
}

/** 表块网格：解析文本 + 表块定位信息。 */
interface TableContext {
  block: TableBlockDialect;
  grid: Grid;
  /** 表块文本（用于重写） */
  text: string;
  /**
   * BOM 偏移：dialect 区间是「已剥 BOM」坐标（dialect.ts:823-825），doc 含 BOM。
   * 此前 tableViews 是唯一未做补偿的方言消费方（longformViews.ts:439/445 的 `at()`
   * 与 :695/708/709 都补了），BOM 文档下 widget 替换区间与命令重写区间整体左移 1。
   */
  bom: number;
}

function parseBlock(block: TableBlockDialect, raw: string, bom = 0): Grid {
  // dialect 区间是「已剥 BOM」坐标（dialect.ts:823-825），raw 含 BOM，必须补偿。
  const text = raw.slice(block.from + bom, block.to + bom);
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
    // 选区（ui）**不参与** widget 身份。
    //
    // 此前 eq() 含 selKey(other.ui)，于是每次选区变化都销毁并重建 widget DOM，而
    // 拖选状态机（dragFrom / dragged / colDrag）是 bindEvents 的闭包变量，随 DOM
    // 一起销毁：mousedown 置 dragFrom → 第一次 mousemove dispatch → DOM 重建 →
    // 新闭包 dragFrom=null、dragged=false → 后续 mousemove 全部早退 → mouseup 命中
    // 「单击」分支把光标跳进表块源码并 setTableUi.of(null) 清空选区。拖选与 shift
    // 扩选因此都产不出可存活的选区，`table.mergeCells`（唯一需要 ui.sel 的命令）
    // 经鼠标不可达——这正是 ADR-0017 主观判据所指的「选中」，而裁定记录写的是
    // 「已交付为全量实现本体」。
    //
    // 选区样式改为原地更新（applySelection），不再经 toDOM 重绘。
    return other.ctx.block.from === this.ctx.block.from && other.ctx.text === this.ctx.text;
  }
  ignoreEvent(): boolean {
    return true; // 选中/点击自持处理
  }
  get estimatedHeight(): number {
    // 表块离屏时按行数估算（32px 行高 + 上下边框）。缺 estimatedHeight 时 CM6 按
    // 一行行高估算，N 行表格被当成 1 行 → 文档总高度低估、滚动条错位、滚到底部
    // 随渲染跳变。范式见 longformDecor.ts:94-96。
    return this.ctx.grid.rows * 32 + 2;
  }

  /** 拖选状态：必须跨 DOM 重建存活，故放实例字段而非 bindEvents 闭包。 */
  private dragFrom: { r: number; c: number } | null = null;
  private dragged = false;
  private colDrag: { c: number; startX: number; widths: number[] } | null = null;
  /** 键盘 shift+方向键的选区锚点（表格光标 active 是移动端，锚点另记）。 */
  private kbAnchor: { r: number; c: number } | null = null;

  toDOM(view: EditorView): HTMLElement {
    const g = this.ctx.grid;
    const wrap = document.createElement("span");
    wrap.className = "cm-table-wrap";
    const table = document.createElement("table");
    table.className = "cm-table";
    table.setAttribute("data-longform", "table");
    table.setAttribute("data-longform-state", "rendered");
    // 键盘可达 + 读屏语义：此前零 role / 零 tabIndex / 零 aria-*（全仓唯一），
    // 键盘与读屏用户完全无法使用表格组件。role="grid" 会覆盖原生 table 语义，
    // 故 row / gridcell / columnheader 必须显式声明。
    table.setAttribute("role", "grid");
    table.setAttribute("aria-label", `表格，${g.rows} 行 ${g.cols} 列`);
    table.tabIndex = 0;
    for (let r = 0; r < g.rows; r++) {
      const tr = document.createElement("tr");
      tr.setAttribute("role", "row");
      tr.setAttribute("aria-rowindex", String(r + 1));
      for (let c = 0; c < g.cols; c++) {
        const a = g.slot[r][c].anchor;
        const origin = anchorOrigin(g, r, c);
        if (origin[0] !== r || origin[1] !== c) continue; // 续格不输出
        const td = document.createElement(a.header ? "th" : "td");
        // v0.7.0 S5：单元格内联子集（strong / em / 行内代码 / 删除线 / 链接）；
        // 块级构造与公式按原文显示并给显式提示（spec §2.7.1）。
        td.appendChild(renderCellInline(a.text));
        td.setAttribute("role", a.header ? "columnheader" : "gridcell");
        td.setAttribute("aria-colindex", String(c + 1));
        if (a.header) td.setAttribute("scope", "col");
        if (a.colspan > 1) td.colSpan = a.colspan;
        if (a.rowspan > 1) td.rowSpan = a.rowspan;
        // v0.49 表格列对齐：按列设 inline text-align（样式表 .cm-table td, th 的
        // text-align:left 是无 inline 对齐时的回退）；none 不设。
        const align = g.align?.[c];
        if (align === "left" || align === "center" || align === "right") {
          td.style.textAlign = align;
        }
        td.dataset.r = String(r);
        td.dataset.c = String(c);
        tr.appendChild(td);
      }
      table.appendChild(tr);
    }
    wrap.appendChild(table);
    applySelection(table, g, this.ui, this.ctx.block.from);
    this.bindEvents(wrap, view, g);
    return wrap;
  }

  private bindEvents(root: HTMLElement, view: EditorView, g: Grid): void {
    const table = root.querySelector("table") as HTMLTableElement;
    const blockFrom = this.ctx.block.from;
    const cellAt = (target: EventTarget | null): { r: number; c: number } | null => {
      // mouseup 挂 window 后 target 可能是 window 本身（无 closest），必须先判 Element。
      if (!(target instanceof Element)) return null;
      const el = target.closest("td,th") as HTMLElement | null;
      if (!el || !root.contains(el)) return null;
      return { r: Number(el.dataset.r), c: Number(el.dataset.c) };
    };
    const currentUi = () => view.state.field(tableUiField);
    const sync = () => applySelection(table, g, currentUi(), blockFrom);
    const setUi = (ui: TableUi | null) => {
      view.dispatch({ effects: setTableUi.of(ui) });
      sync();
    };
    const enterSource = (cell: { r: number; c: number }) => {
      // 单击 / Enter：光标进单元格源码（选中态清空，编辑走文本）
      const a = g.slot[cell.r][cell.c].anchor;
      const base = blockFrom + this.ctx.bom;
      const pos = a.from !== undefined ? base + a.from : base;
      view.dispatch({ selection: { anchor: pos }, effects: setTableUi.of(null) });
      sync();
    };

    // mousemove / mouseup 挂 window：挂 root 时指针离开表格就收不到 mouseup，
    // colDrag 永久保留 → 下次指针移回表格会继续改列宽（卡死态）。
    const onMove = (ev: MouseEvent) => {
      if (this.colDrag) {
        ev.preventDefault();
        const w = Math.max(32, this.colDrag.widths[this.colDrag.c] + (ev.clientX - this.colDrag.startX));
        this.colDrag.widths[this.colDrag.c] = w;
        applyWidths(table, g, this.colDrag.widths);
        // 缓存键按表块文本算、跨文档切换不失效，此前整个会话只增不减。
        if (colWidthCache.size >= COL_WIDTH_CACHE_LIMIT) colWidthCache.clear();
        colWidthCache.set(colWidthKey(this.ctx.text), [...this.colDrag.widths]);
        return;
      }
      if (!this.dragFrom || ev.buttons === 0) return;
      const cell = cellAt(ev.target);
      if (!cell) return;
      this.dragged = true;
      setUi({ blockFrom, sel: normSel(this.dragFrom, cell), active: this.dragFrom });
    };
    const onUp = (ev: MouseEvent) => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      if (this.colDrag) {
        this.colDrag = null;
        return;
      }
      const cell = cellAt(ev.target) ?? this.dragFrom;
      const wasDragged = this.dragged;
      this.dragFrom = null;
      this.dragged = false;
      if (!cell || wasDragged) return;
      enterSource(cell);
    };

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
        this.colDrag = { c: Number(el.dataset.c), startX: ev.clientX, widths };
        window.addEventListener("mousemove", onMove);
        window.addEventListener("mouseup", onUp);
        return;
      }
      const cell = cellAt(ev.target);
      if (!cell) return;
      ev.preventDefault();
      this.dragFrom = cell;
      this.dragged = false;
      this.kbAnchor = null;
      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
      if (ev.shiftKey) {
        // shift+点选：扩选区（不移光标）
        const ui = currentUi();
        const prev = ui?.blockFrom === blockFrom ? ui.active : null;
        const from = prev ?? cell;
        this.dragged = true;
        setUi({ blockFrom, sel: normSel(from, cell), active: from });
      }
    });

    // 键盘导航：方向键移动 active（表格光标），shift+方向键从锚点扩选，
    // Enter/Space 进源码，Escape 清选区。此前完全无键盘入口。
    table.addEventListener("keydown", (ev) => {
      const ui = currentUi();
      const active = ui?.blockFrom === blockFrom ? ui.active : null;
      const move = (dr: number, dc: number) => {
        const base = active ?? { r: 0, c: 0 };
        const next = {
          r: Math.min(g.rows - 1, Math.max(0, base.r + dr)),
          c: Math.min(g.cols - 1, Math.max(0, base.c + dc)),
        };
        if (ev.shiftKey) {
          const anchor = this.kbAnchor ?? base;
          this.kbAnchor = anchor;
          setUi({ blockFrom, sel: normSel(anchor, next), active: next });
        } else {
          this.kbAnchor = next;
          setUi({ blockFrom, sel: null, active: next });
        }
      };
      switch (ev.key) {
        case "ArrowUp":
          move(-1, 0);
          break;
        case "ArrowDown":
          move(1, 0);
          break;
        case "ArrowLeft":
          move(0, -1);
          break;
        case "ArrowRight":
          move(0, 1);
          break;
        case "Escape":
          this.kbAnchor = null;
          setUi(null);
          break;
        case "Enter":
        case " ":
          if (!active) return;
          enterSource(active);
          break;
        default:
          return;
      }
      ev.preventDefault();
      ev.stopPropagation();
    });

    // 应用会话内缓存列宽（装饰重建后不丢）
    const cached = colWidthCache.get(colWidthKey(this.ctx.text));
    if (cached) {
      table.style.tableLayout = "fixed";
      applyWidths(table, g, cached);
    }
  }
}

/**
 * 选区样式原地更新（不重建 DOM）：`.cm-table-sel` / `.cm-table-active` 与
 * `aria-selected`。widget 身份不含选区（见 eq()），故选区变化只能走这里。
 */
function applySelection(
  table: HTMLTableElement,
  g: Grid,
  ui: TableUi | null,
  blockFrom: number,
): void {
  const mine = ui?.blockFrom === blockFrom ? ui : null;
  const sel = mine?.sel ?? null;
  const active = mine?.active ?? null;
  for (const el of table.querySelectorAll<HTMLElement>("td,th")) {
    const r = Number(el.dataset.r);
    const c = Number(el.dataset.c);
    const a = g.slot[r]?.[c]?.anchor;
    if (!a) continue;
    const isSel = inSel(sel, r, c, a);
    const isActive = !!active && active.r === r && active.c === c;
    el.classList.toggle("cm-table-sel", isSel);
    el.classList.toggle("cm-table-active", isActive);
    if (isSel) el.setAttribute("aria-selected", "true");
    else el.removeAttribute("aria-selected");
  }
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
    el.setAttribute("data-longform-state", "error");
    el.setAttribute("role", "alert");
    el.setAttribute("aria-label", "表格无法解析，已保留原文");
    el.title = "表格结构损坏，组件不改写；请在源码模式修正";
    el.textContent = "〔表格无法解析〕";
    return el;
  }
}

interface TablesResult {
  deco: DecorationSet;
  /** 文档文本缓存：仅 doc 变更时重算。 */
  raw: string;
  /**
   * 表块起点 → 解析结果（`null` = 坏表）。仅 doc 变更时重算——此前每次选区变化都
   * 对**文档中每一张表**重跑 `parseBlock`，叠加 `state.doc.toString()`。
   */
  parsed: Map<number, Grid | null>;
}

function buildTables(
  state: EditorState,
  cached?: { raw: string; parsed: Map<number, Grid | null> },
): TablesResult {
  // B2：文档原文复用 EditorModel.raw，不再为表格层单独物化 state.doc。
  const raw = cached?.raw ?? editorModelOf(state).raw;
  const parsed = cached?.parsed ?? new Map<number, Grid | null>();
  if (state.facet(sourceMode) || state.facet(preserveRaw)) {
    return { deco: Decoration.none, raw, parsed };
  }
  const d = state.field(dialectField);
  const ui = state.field(tableUiField);
  const bom = raw.charCodeAt(0) === 0xfeff ? 1 : 0;
  const at = (p: number) => p + bom;
  const ranges: Array<{ from: number; to: number; deco: Range<Decoration> }> = [];
  for (const block of d.tableBlocks) {
    // 标记显隐：光标进入表块 → 显源码（严格重叠才算「进入」）
    if (state.selection.ranges.some((r) => r.from < at(block.to) && r.to > at(block.from))) {
      continue;
    }
    let grid = parsed.get(block.from);
    if (grid === undefined) {
      try {
        grid = parseBlock(block, raw, bom);
      } catch {
        grid = null;
      }
      parsed.set(block.from, grid);
    }
    if (grid === null) {
      // 坏表：不替换（显示原文）+ 标错
      const line = state.doc.lineAt(at(block.from));
      ranges.push({
        from: line.from,
        to: line.from,
        deco: Decoration.widget({ widget: new TableErrorWidget(), side: -1 }).range(line.from),
      });
      continue;
    }
    ranges.push({
      from: at(block.from),
      to: at(block.to),
      deco: Decoration.replace({
        block: true,
        widget: new TableBlockWidget(
          { block, grid, text: raw.slice(at(block.from), at(block.to)), bom },
          ui,
        ),
      }).range(at(block.from), at(block.to)),
    });
  }
  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  return { deco: Decoration.set(ranges.map((r) => r.deco), true), raw, parsed };
}

const tablesField = StateField.define<TablesResult>({
  create: (state) => buildTables(state),
  update: (value, tr) => {
    // 三段式（照 longformDecor.ts:174-191）：doc 变更 → 全量重扫（含 raw 物化与
    // 全部表块重解析）；选区 / ui / facet 变化 → 只重排装饰、复用缓存；其余原样返回。
    //
    // ⚠️ 原条件用 `tr.selection`（语义是「本事务**显式设置了**选区」）而非「选区变了」，
    // 且无论如何都整体重跑 buildTables——`architecture.md:221` 对同类缺口的既定缓解是
    // 「区间识别缓存进 StateField，仅 doc 变更重算」，这里把它违反了。
    if (tr.docChanged) return buildTables(tr.state);
    const uiTouched = tr.effects.some((e) => e.is(setTableUi));
    const facetTouched =
      tr.startState.facet(sourceMode) !== tr.state.facet(sourceMode) ||
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw);
    if (uiTouched || facetTouched || !tr.startState.selection.eq(tr.state.selection)) {
      return buildTables(tr.state, { raw: value.raw, parsed: value.parsed });
    }
    return value;
  },
});

export function tableViewsExtension(): Extension {
  return [
    tableUiField,
    tablesField,
    EditorView.decorations.from(tablesField, (v) => v.deco),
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

/** 最近一次 runTableAction 的失败原因（供宿主给出可执行提示）；成功或无特定原因时为 null。 */
let lastActionError: string | null = null;

/** 最近一次表格命令的失败原因（子集闸门等需要区别于「不在可编辑表格中」的场景）。 */
export function lastTableActionError(): string | null {
  return lastActionError;
}

/**
 * 光标是否落在可操作的表格上（widget 交互态或源码态光标在表块区间内）。
 * v0.10.2：命令面板用它把 `table.*` 标成 aria-disabled——此前这 8 条命令
 * 恒可点，点了只弹「不在可编辑表格中」，看起来像坏控件（debt C5 的入口侧）。
 *
 * v0.12.20 / A44：判据统一走 `selection.ranges`（与 `runTableAction` 同口径）；
 * 多光标下非主选区在表里时不得把命令置灰。
 */
export function hasTableTarget(state: EditorState): boolean {
  if (state.field(tableUiField, false)) return true;
  const raw = editorModelOf(state).raw;
  const bom = raw.charCodeAt(0) === 0xfeff ? 1 : 0;
  const ranges = state.selection.ranges;
  if (
    tablesReplacedRanges(state).some((tr) =>
      ranges.some((r) => r.from <= tr.to && r.to >= tr.from),
    )
  ) {
    return true;
  }
  // 光标在表块源码内时表块可能未被替换；runTableAction 仍可用，面板不得误禁用。
  const d = state.field(dialectField, false) ?? editorModelOf(state);
  return d.tableBlocks.some((b) => selectionRangeInBlock(state, b, bom) !== null);
}

/**
 * 首个落在表块内（含端点，与 `runTableAction` 的块判据同口径）的选区，doc 坐标。
 * 多光标下「非主选区在表里」也返回它——调用方不能再看 `selection.main`。
 */
function selectionRangeInBlock(
  state: EditorState,
  block: TableBlockDialect,
  bom: number,
): { from: number; to: number } | null {
  const from = block.from + bom;
  const to = block.to + bom;
  return state.selection.ranges.find((r) => r.from <= to && r.to >= from) ?? null;
}

/**
 * 执行表格命令：以单条事务重写表块区间（写入边界）。
 * 当前单元格取 UI 选区/活动格，或光标所在的单元格（源码态）。
 * 无可操作目标返回 false（不发事务）。
 */
export function runTableAction(view: EditorView, action: TableAction): boolean {
  lastActionError = null;
  const state = view.state;
  const raw = editorModelOf(state).raw;
  const bom = raw.charCodeAt(0) === 0xfeff ? 1 : 0;
  const at = (p: number) => p + bom;
  const d = state.field(dialectField);
  const ui = state.field(tableUiField);
  const block =
    d.tableBlocks.find(
      (b) => ui?.blockFrom === b.from || selectionRangeInBlock(state, b, bom) !== null,
    ) ?? null;
  if (!block) return false;
  // 子集闸门：结构合法但超出建模子集的 HTML 表，任何结构命令都会整块重写并静默丢弃
  // caption / colgroup / thead / tbody / 属性 / 单元格内联标签——spec §2.7 要求「丢表
  // 结构必须拒绝执行并保持原形态」。此前 fail-closed 只覆盖「结构残缺」。
  if (block.kind === "html") {
    const violation = htmlSubsetViolation(raw.slice(at(block.from), at(block.to)));
    if (violation) {
      lastActionError = `表格含组件不支持的构造（${violation}），改写会丢失内容；请切源码模式手动编辑`;
      return false;
    }
  }
  let grid: Grid;
  try {
    grid = parseBlock(block, raw, bom);
  } catch {
    return false; // 坏表 fail-closed：不改写
  }
  // A44：取首个落在表块内的 range 作为目标（非主选区进入表格时也按它解析单元格）。
  const targetRange = selectionRangeInBlock(state, block, bom) ?? state.selection.main;
  const target = resolveCell(grid, block, ui, targetRange.from, bom);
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
  } catch (e) {
    // 合并不丢：结果无法安全落盘 → 拒绝执行、保持原形态
    const reason = e instanceof Error ? e.message : String(e);
    lastActionError = `表格无法安全改写（${reason}）；请切源码模式手动编辑`;
    return false;
  }
  view.dispatch({
    changes: { from: at(block.from), to: at(block.to), insert: text },
    // 操作后光标留在表块内（可连续操作）；UI 选区清空
    selection: {
      anchor:
        at(block.from) +
        Math.max(0, Math.min(targetRange.from - at(block.from), text.length)),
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
  bom = 0,
): { r: number; c: number } | null {
  if (ui && ui.blockFrom === block.from) {
    if (ui.sel) return { r: ui.sel.r0, c: ui.sel.c0 };
    if (ui.active) return ui.active;
  }
  // cursor 是 doc 坐标、block.from 是已剥 BOM 的 dialect 坐标，必须先对齐
  const at = cursor - block.from - bom;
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

/** 本层当前**实际替换**的区间（v0.7.1 S3；供 markerHide / htmlBlocks 让位）。 */
export function tablesReplacedRanges(state: EditorState): Span[] {
  const v = state.field(tablesField, false);
  return v ? replacedRangesOf(v.deco, state.doc.length) : [];
}
