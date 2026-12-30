// 表格组件的渲染层：GFM/HTML 表格块的视口 widget、列宽拖拽会话缓存、装饰字段与扩展入口。
// 编辑命令在 tableViewsCommands.ts；由 tableViews.ts 门面 re-export，对外路径不变。

import {
  EditorState,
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
  parseGfm,
  parseHtml,
  type Anchor,
  type Grid,
} from "./tableGrid";
import { setTableUi, tableUiField, type TableUi } from "./tableViewsUi";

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
export interface TableContext {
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

export function parseBlock(block: TableBlockDialect, raw: string, bom = 0): Grid {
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

  /** 把光标放回指定单元格的源码位置（点选单元格与注释预览的「编辑」入口同走这里）。 */
  private enterCellSource(view: EditorView, g: Grid, r: number, c: number): void {
    const a = g.slot[r][c].anchor;
    const base = this.ctx.block.from + this.ctx.bom;
    const pos = a.from !== undefined ? base + a.from : base;
    view.dispatch({ selection: { anchor: pos }, effects: setTableUi.of(null) });
    // 点「编辑」后 widget 被移除、焦点落回 body；不显式聚焦则用户直接打字不生效。
    view.focus();
  }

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
        td.appendChild(
          renderCellInline(a.text, {
            // 只读态不给「编辑」入口（避免死控件）；readOnly 切换由 tablesField 重建。
            onCommentEdit: view.state.readOnly
              ? undefined
              : () => this.enterCellSource(view, g, r, c),
          }),
        );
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
      this.enterCellSource(view, g, cell.r, cell.c);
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

export function anchorOrigin(g: Grid, r: number, c: number): [number, number] {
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

export const tablesField = StateField.define<TablesResult>({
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
      tr.startState.facet(preserveRaw) !== tr.state.facet(preserveRaw) ||
      // 只读态切换重建表格：注释「编辑」入口的可用性随之更新。
      tr.startState.readOnly !== tr.state.readOnly;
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
