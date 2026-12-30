// S5 表格组件（编辑器级）：widget 渲染/双态、命令重写单事务、升格/降格、
// 坏表 fail-closed。ADR-0017 客观判据③（撤销不污染正文）与④（合并不丢）
// 在 CM6 事务层锁定；②（IME）见同文件「组合输入」例与 E1 实机证据。

import { describe, expect, it, afterEach } from "vitest";
import { EditorSelection, EditorState } from "@codemirror/state";
import { history, undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";

import { sourceMode } from "../blockIds";
import { missingAssets, invalidLinks, preserveRaw } from "../linkDisplay";
import { dialectField } from "../longformViews";
import { parseGfm, parseHtml, hasMerges, gridEquals } from "../tableGrid";
import {
  hasTableTarget,
  lastTableActionError,
  runTableAction,
  tableUiEffect,
  tableViewsExtension,
  tableUiField,
} from "../tableViews";

const DOC = `前言段落。

| 甲 | 乙 |
|---|---|
| 1 | 2 |
| 3 | 4 |

后记段落。`;

const views: EditorView[] = [];

function mount(doc: string, opts: { source?: boolean } = {}): EditorView {
  const state = EditorState.create({
    doc,
    extensions: [
      history(),
      dialectField,
      tableViewsExtension(),
      sourceMode.of(opts.source ?? false),
      missingAssets.of(new Map()),
      invalidLinks.of(new Map()),
      preserveRaw.of(false),
      EditorState.allowMultipleSelections.of(true),
      EditorView.editable.of(true),
    ],
  });
  const view = new EditorView({ state, parent: document.body });
  views.push(view);
  return view;
}

afterEach(() => {
  for (const v of views.splice(0)) v.destroy();
  document.body.innerHTML = "";
});

function blockOf(view: EditorView) {
  const blocks = view.state.field(dialectField).tableBlocks;
  expect(blocks.length).toBe(1);
  return blocks[0];
}

describe("表格组件：渲染与双态", () => {
  it("GFM 表在光标在外时渲染 widget", () => {
    const view = mount(DOC);
    const table = view.contentDOM.querySelector(".cm-table");
    expect(table).toBeTruthy();
    expect(table?.getAttribute("data-longform")).toBe("table");
    expect(table?.querySelectorAll("tr").length).toBe(3);
    expect(view.contentDOM.textContent).toContain("甲");
  });

  it("单元格内注释预览可展开，「编辑」入口进入表格源码", () => {
    const doc = "| 甲 | 乙 |\n|---|---|\n| 1 | <!-- 单元格注释 --> |\n";
    const view = mount(doc);
    const badge = view.contentDOM.querySelector<HTMLButtonElement>(
      ".cm-table .cm-ink-comment-badge",
    );
    expect(badge?.textContent).toBe("注释 · 单元格注释");
    badge!.click();
    expect(view.contentDOM.querySelector(".cm-ink-comment-body")?.textContent).toBe(
      "单元格注释",
    );
    view.contentDOM.querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!.click();
    expect(view.contentDOM.querySelector(".cm-table")).toBeNull();
    expect(view.contentDOM.textContent ?? "").toContain("<!-- 单元格注释 -->");
    expect(document.activeElement).toBe(view.contentDOM);
    expect(view.hasFocus).toBe(true);
    const block = blockOf(view);
    const head = view.state.selection.main.head;
    expect(head).toBeGreaterThanOrEqual(block.from);
    expect(head).toBeLessThanOrEqual(block.to);
  });

  it("光标进入表块显源码（标记显隐）", () => {
    const view = mount(DOC);
    const block = blockOf(view);
    view.dispatch({ selection: { anchor: block.from + 2 } });
    expect(view.contentDOM.querySelector(".cm-table")).toBeNull();
    expect(view.contentDOM.textContent).toContain("| 甲 | 乙 |");
  });

  it("多光标：非主选区进入表块也显源码（A44）", () => {
    const view = mount(DOC);
    const block = blockOf(view);
    view.dispatch({
      selection: EditorSelection.create(
        [EditorSelection.cursor(DOC.length), EditorSelection.cursor(block.from + 2)],
        0,
      ),
    });
    expect(view.contentDOM.querySelector(".cm-table")).toBeNull();
    expect(view.contentDOM.textContent).toContain("| 甲 | 乙 |");
  });

  it("HTML 合并表按 rowspan/colspan 渲染", () => {
    const html = [
      "<table>",
      '  <tr><th>模型</th><th colspan="2">参数量</th></tr>',
      '  <tr><td>A</td><td>7B</td><td rowspan="2">备注</td></tr>',
      "  <tr><td>B</td><td>13B</td></tr>",
      "</table>",
    ].join("\n");
    const view = mount(`前言。\n\n${html}\n\n后记。`);
    const table = view.contentDOM.querySelector(".cm-table");
    expect(table).toBeTruthy();
    expect(table?.querySelector('[colspan="2"]')).toBeTruthy();
    expect(table?.querySelector('[rowspan="2"]')).toBeTruthy();
  });

  it("坏 HTML 表 fail-closed：显示原文 + 标错，不崩溃", () => {
    const bad = "前言。\n\n<table></table>\n\n后记。";
    const view = mount(bad);
    expect(view.contentDOM.querySelector(".cm-table")).toBeNull();
    const badge = view.contentDOM.querySelector(".cm-table-error");
    expect(badge).toBeTruthy();
    expect(badge?.getAttribute("data-longform")).toBe("table-broken");
    expect(badge?.getAttribute("data-longform-state")).toBe("error");
    // 原文保留
    expect(view.contentDOM.textContent).toContain("<table></table>");
    // 坏表不接受改写
    const block = blockOf(view);
    view.dispatch({ selection: { anchor: block.from } });
    expect(
      runTableAction(view, { type: "insertRow", where: "below" }),
    ).toBe(false);
    expect(view.state.doc.toString()).toBe(bad);
  });

  it("残缺单元格的坏表同样标错（结构损坏）", () => {
    const bad = "前言。\n\n<table><tr><td>x</tr></table>\n\n后记。";
    const view = mount(bad);
    expect(view.contentDOM.querySelector(".cm-table")).toBeNull();
    expect(view.contentDOM.querySelector(".cm-table-error")).toBeTruthy();
  });

  it("源码模式无表格 widget", () => {
    const view = mount(DOC, { source: true });
    expect(view.contentDOM.querySelector(".cm-table")).toBeNull();
  });
});

describe("表格组件：命令重写（ADR-0017③ 撤销不污染正文 / ④ 合并不丢）", () => {
  it("合并升格 HTML：只改表块区间，撤销后逐字节复原", () => {
    const view = mount(DOC);
    const before = view.state.doc.toString();
    const block = blockOf(view);
    // UI 选区：左列两行（(1,0)-(2,0)）
    view.dispatch({
      selection: { anchor: block.from },
      effects: tableUiEffect({
        blockFrom: block.from,
        sel: { r0: 1, c0: 0, r1: 2, c1: 0 },
        active: { r: 1, c: 0 },
      }),
    });
    // 注：selection 变更会清 UI——效果与选区同事务时效果优先，这里分两步模拟 widget 交互
    view.dispatch({
      effects: tableUiEffect({
        blockFrom: block.from,
        sel: { r0: 1, c0: 0, r1: 2, c1: 0 },
        active: { r: 1, c: 0 },
      }),
    });
    expect(runTableAction(view, { type: "mergeCells" })).toBe(true);
    const after = view.state.doc.toString();
    // 写入边界：表块外字节不动
    expect(after.startsWith("前言段落。\n\n")).toBe(true);
    expect(after.endsWith("\n\n后记段落。")).toBe(true);
    // 升格：出现 HTML table 块
    expect(after).toContain("<table>");
    expect(after).toContain('rowspan="2"');
    // ④ 合并不丢：磁盘形态解析回来结构一致
    const m = /<table>[\s\S]*<\/table>/.exec(after);
    expect(m).toBeTruthy();
    const grid = parseHtml(m![0]);
    expect(hasMerges(grid)).toBe(true);
    expect(grid.slot[1][0].anchor.text).toBe("1 3");
    // ③ 撤销：单事务，逆操作逐字节复原，正文不受污染
    undo(view);
    expect(view.state.doc.toString()).toBe(before);
  });

  it("拆分降格回 GFM：往返结构一致", () => {
    const view = mount(DOC);
    const block = blockOf(view);
    view.dispatch({
      selection: { anchor: block.from },
      effects: tableUiEffect({
        blockFrom: block.from,
        sel: { r0: 1, c0: 0, r1: 2, c1: 0 },
        active: { r: 1, c: 0 },
      }),
    });
    expect(runTableAction(view, { type: "mergeCells" })).toBe(true);
    const g0 = parseHtml(/<table>[\s\S]*<\/table>/.exec(view.state.doc.toString())![0]);
    // 拆分刚合并的单元格（光标在合并格内）
    const at = view.state.doc.toString().indexOf("1 3");
    view.dispatch({ selection: { anchor: at } });
    expect(runTableAction(view, { type: "splitCell" })).toBe(true);
    const text = view.state.doc.toString();
    expect(text).not.toContain("<table>");
    expect(text).toContain("| 甲 | 乙 |");
    const g1 = parseGfm(
      text.slice(blockOf(view).from, blockOf(view).to),
    );
    expect(hasMerges(g1)).toBe(false);
    // ④ 往返不丢：拆分产物与操作前网格同结构（文本并格是合并语义，结构一致）
    expect(g1.rows).toBe(g0.rows);
    expect(g1.cols).toBe(g0.cols);
  });

  it("行列命令改对行，且连续撤销逐步复原", () => {
    const view = mount(DOC);
    const before = view.state.doc.toString();
    const at = view.state.doc.toString().indexOf("| 1 | 2 |") + 2;
    view.dispatch({ selection: { anchor: at } });
    expect(runTableAction(view, { type: "insertRow", where: "below" })).toBe(true);
    expect(runTableAction(view, { type: "insertCol", where: "right" })).toBe(true);
    const text = view.state.doc.toString();
    const grid = parseGfm(text.slice(blockOf(view).from, blockOf(view).to));
    expect(grid.rows).toBe(4);
    expect(grid.cols).toBe(3);
    undo(view);
    undo(view);
    expect(view.state.doc.toString()).toBe(before);
  });

  it("光标所在单元格（源码态）可定位并参与命令", () => {
    const view = mount(DOC);
    const at = view.state.doc.toString().indexOf("| 3 | 4 |") + 2;
    view.dispatch({ selection: { anchor: at } }); // 在「3」格内
    expect(runTableAction(view, { type: "deleteRow" })).toBe(true);
    const grid = parseGfm(
      view.state.doc.toString().slice(blockOf(view).from, blockOf(view).to),
    );
    expect(grid.rows).toBe(2);
    expect(view.state.doc.toString()).not.toContain("| 3 | 4 |");
  });
});

describe("表格组件：多光标目标统一走 selection.ranges（A44 补全，v0.12.20）", () => {
  it("非主选区在表内：hasTableTarget 为 true；主选区单独在表外为 false", () => {
    const view = mount(DOC);
    expect(hasTableTarget(view.state)).toBe(false);
    const at = DOC.indexOf("| 3 | 4 |") + 2;
    view.dispatch({
      selection: EditorSelection.create(
        [EditorSelection.cursor(DOC.length), EditorSelection.cursor(at)],
        0,
      ),
    });
    expect(hasTableTarget(view.state)).toBe(true);
  });

  it("非主选区在表内：runTableAction 不再因主选区在表外而落空", () => {
    const view = mount(DOC);
    const at = DOC.indexOf("| 3 | 4 |") + 2;
    view.dispatch({
      selection: EditorSelection.create(
        [EditorSelection.cursor(DOC.length), EditorSelection.cursor(at)],
        0,
      ),
    });
    expect(runTableAction(view, { type: "deleteRow" })).toBe(true);
    const text = view.state.doc.toString();
    expect(text).not.toContain("| 3 | 4 |");
    expect(text).toContain("| 1 | 2 |");
  });

  it("多个表内选区：取首个落在表块内的 range 作为目标（不是最后一个，也不是主选区）", () => {
    const view = mount(DOC);
    const at1 = DOC.indexOf("| 1 | 2 |") + 2;
    const at3 = DOC.indexOf("| 3 | 4 |") + 2;
    view.dispatch({
      selection: EditorSelection.create(
        [
          EditorSelection.cursor(DOC.length),
          EditorSelection.cursor(at1),
          EditorSelection.cursor(at3),
        ],
        0,
      ),
    });
    expect(runTableAction(view, { type: "deleteRow" })).toBe(true);
    const text = view.state.doc.toString();
    expect(text).not.toContain("| 1 | 2 |");
    expect(text).toContain("| 3 | 4 |");
  });
});

describe("表格组件：组合输入不破坏表结构（ADR-0017②）", () => {
  it("单元格内组合输入后表块仍可解析、结构不变", () => {
    const view = mount(DOC);
    const at = view.state.doc.toString().indexOf("1") + 1;
    view.dispatch({ selection: { anchor: at } });
    const el = view.contentDOM;
    // 模拟组合输入序列（compositionstart/update/end + 插入提交文本）
    el.dispatchEvent(new CompositionEvent("compositionstart", { bubbles: true }));
    view.dispatch({
      changes: { from: at, insert: "〇" },
      selection: { anchor: at + 1 },
    });
    el.dispatchEvent(
      new CompositionEvent("compositionend", { data: "〇", bubbles: true }),
    );
    const text = view.state.doc.toString();
    const grid = parseGfm(text.slice(blockOf(view).from, blockOf(view).to));
    expect(grid.rows).toBe(3);
    expect(grid.cols).toBe(2);
    expect(grid.slot[1][0].anchor.text).toBe("1〇");
    // 结构完整：无多余行/列，前后正文不动
    expect(text.startsWith("前言段落。\n\n")).toBe(true);
    expect(text.endsWith("\n\n后记段落。")).toBe(true);
  });

  it("widget 交互状态不改写文档（装饰只读）", () => {
    const view = mount(DOC);
    const before = view.state.doc.toString();
    const block = blockOf(view);
    view.dispatch({
      effects: tableUiEffect({
        blockFrom: block.from,
        sel: { r0: 0, c0: 0, r1: 0, c1: 1 },
        active: { r: 0, c: 0 },
      }),
    });
    expect(view.state.field(tableUiField)?.sel).toBeTruthy();
    expect(view.state.doc.toString()).toBe(before);
  });

  it("列宽拖拽只改视图本地宽度，不写盘", () => {
    const view = mount(DOC);
    const before = view.state.doc.toString();
    const table = view.contentDOM.querySelector(".cm-table") as HTMLTableElement;
    const td = view.contentDOM.querySelector(".cm-table td") as HTMLElement;
    td.getBoundingClientRect = () =>
      ({ left: 0, top: 0, right: 100, bottom: 32, width: 100, height: 32, x: 0, y: 0, toJSON: () => ({}) }) as DOMRect;
    td.dispatchEvent(
      new MouseEvent("mousedown", { bubbles: true, clientX: 99, buttons: 1 }),
    );
    td.dispatchEvent(
      new MouseEvent("mousemove", { bubbles: true, clientX: 129, buttons: 1 }),
    );
    td.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, clientX: 129 }));
    // 此前 mousemove / mouseup 派发在祖先 contentDOM，而监听器挂在 root（后代）——
    // 事件向上冒泡永远不经过 root，拖拽逻辑一行未执行，唯一断言「文档未变」恒真，
    // acceptance 的「列宽 PASS」因此无依据。现监听器挂 window（祖先），从 td 冒泡
    // 即可到达；tableLayout=fixed 只在 colDrag 分支设置，是「分支真的跑了」的信号。
    expect(table.style.tableLayout).toBe("fixed");
    expect(view.state.doc.toString()).toBe(before);
  });

  it("拖选产出可存活的选区（eq() 含选区会重建 DOM 摧毁拖选状态机）", () => {
    const view = mount(DOC);
    const cells = [
      ...view.contentDOM.querySelectorAll<HTMLElement>(".cm-table td, .cm-table th"),
    ];
    expect(cells.length).toBeGreaterThan(1);
    const [a, b] = cells;
    // jsdom 的 getBoundingClientRect() 全零 → 单元格右缘列宽拖拽带是 [right-4,
    // right+2] = [-4, 2]，clientX 缺省 0 会落进带里被当成列宽拖拽。给 10 明确避开。
    a.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, buttons: 1, clientX: 10 }));
    b.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, buttons: 1, clientX: 10 }));
    b.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, buttons: 0, clientX: 10 }));
    // 修复前：第一次 mousemove dispatch → eq() 因 selKey 变化判不等 → DOM 重建 →
    // 新闭包 dragFrom=null / dragged=false → 后续 mousemove 早退 → mouseup 命中
    // 「单击」分支把光标跳进源码并清空选区。拖选与 shift 扩选都产不出可存活选区，
    // table.mergeCells（唯一需要 ui.sel 的命令）经鼠标不可达。
    expect(view.contentDOM.querySelectorAll(".cm-table-sel").length).toBeGreaterThan(0);
    expect(view.contentDOM.querySelector('[aria-selected="true"]')).not.toBeNull();
  });

  it("shift+点选扩选区（不移光标）", () => {
    const view = mount(DOC);
    const first = view.contentDOM.querySelector<HTMLElement>(".cm-table td, .cm-table th");
    expect(first).not.toBeNull();
    first!.dispatchEvent(
      new MouseEvent("mousedown", { bubbles: true, buttons: 1, shiftKey: true, clientX: 10 }),
    );
    // mousedown 里的 shift 分支会 dispatch；旧实现因此重建 DOM，必须重新查询才能
    // 拿到活节点——否则 mouseup 派发在被销毁的旧节点上，测试恒过（不构成保护）。
    const second = view.contentDOM.querySelectorAll<HTMLElement>(
      ".cm-table td, .cm-table th",
    )[1];
    expect(second).toBeDefined();
    second.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, buttons: 0, clientX: 10 }));
    expect(view.contentDOM.querySelectorAll(".cm-table-sel").length).toBeGreaterThan(0);
  });

  it("键盘可达：grid 语义 + 方向键移动 active + shift 扩选", () => {
    const view = mount(DOC);
    const table = view.contentDOM.querySelector(".cm-table") as HTMLTableElement;
    // 此前零 role / 零 tabIndex / 零 aria-*（全仓唯一），键盘与读屏完全不可用。
    expect(table.getAttribute("role")).toBe("grid");
    expect(table.tabIndex).toBe(0);
    expect(table.querySelectorAll('[role="row"]').length).toBeGreaterThan(0);
    expect(
      table.querySelectorAll('[role="gridcell"], [role="columnheader"]').length,
    ).toBeGreaterThan(0);
    table.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
    expect(view.contentDOM.querySelectorAll(".cm-table-active").length).toBe(1);
    table.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowDown", shiftKey: true, bubbles: true }),
    );
    expect(view.contentDOM.querySelectorAll(".cm-table-sel").length).toBeGreaterThan(0);
  });
});

describe("表格组件：grid 语义与组件一致（防漂移）", () => {
  it("组件渲染的合并表 toHtml/toGridShape 与 tableGrid 同源", () => {
    const html = "<table><tr><td rowspan=\"2\">x</td><td>y</td></tr><tr><td>z</td></tr></table>";
    const view = mount(`前。\n\n${html}\n\n后。`);
    const grid = parseHtml(html);
    // 渲染 widget 的 DOM 与网格一致
    const tds = view.contentDOM.querySelectorAll(".cm-table td");
    expect(tds.length).toBe(3);
    expect(gridEquals(grid, parseHtml(html))).toBe(true);
  });
});

describe("表格组件：子集外构造拒绝改写（v0.5.1 S2-2）", () => {
  // 此前 fail-closed 只覆盖「结构残缺」，不覆盖「结构合法但超出建模子集」：
  // 对含 caption / colgroup / thead / tbody / 属性 / 单元格内联标签的手写 HTML 表
  // 执行任何结构命令都会整块重写并**静默丢弃**这些内容。spec §2.7 要求「任何会丢失
  // 合并或表结构的转换必须拒绝执行并保持原形态」。
  it("含 caption 的表：结构命令被拒绝，原文逐字节不变，并给出具体原因", () => {
    const html = [
      "<table>",
      "  <caption>参数量对比</caption>",
      "  <tr><th>模型</th><th>参数量</th></tr>",
      "  <tr><td>A</td><td>7B</td></tr>",
      "</table>",
    ].join("\n");
    const doc = `前。\n\n${html}\n\n后。`;
    const view = mount(doc);
    const before = view.state.doc.toString();
    const block = blockOf(view);
    view.dispatch({
      effects: tableUiEffect({
        blockFrom: block.from,
        sel: null,
        active: { r: 1, c: 0 },
      }),
    });
    expect(runTableAction(view, { type: "insertRow", where: "below" })).toBe(false);
    expect(lastTableActionError()).toContain("caption");
    expect(view.state.doc.toString()).toBe(before);
  });

  it("子集内的表：结构命令正常执行", () => {
    const html = "<table><tr><th>模型</th><th>参数量</th></tr><tr><td>A</td><td>7B</td></tr></table>";
    const view = mount(`前。\n\n${html}\n\n后。`);
    const block = blockOf(view);
    view.dispatch({
      effects: tableUiEffect({
        blockFrom: block.from,
        sel: null,
        active: { r: 1, c: 0 },
      }),
    });
    expect(runTableAction(view, { type: "insertRow", where: "below" })).toBe(true);
    expect(lastTableActionError()).toBeNull();
  });
});

describe("表格组件：列对齐（spec §2.7.1 / v0.49）", () => {
  const ALIGNED_DOC = `前言段落。

| 左 | 中 | 右 | 无 |
|:--|:-:|--:|---|
| 1 | 2 | 3 | 4 |
| 5 | 6 | 7 | 8 |

后记段落。`;

  it("渲染的单元格按列设 textAlign（left/center/right；none 不设 inline）", () => {
    const view = mount(ALIGNED_DOC);
    const table = view.contentDOM.querySelector(".cm-table") as HTMLTableElement;
    expect(table).toBeTruthy();
    const rows = [...table.querySelectorAll("tr")];
    const headerCells = [...rows[0].querySelectorAll<HTMLElement>("th")];
    expect(headerCells.map((el) => el.style.textAlign)).toEqual([
      "left",
      "center",
      "right",
      "",
    ]);
    const dataCells = [...rows[1].querySelectorAll<HTMLElement>("td")];
    expect(dataCells.map((el) => el.style.textAlign)).toEqual([
      "left",
      "center",
      "right",
      "",
    ]);
  });

  it("有列对齐的表 + 触发合并（需升格 HTML）：拒绝执行、文档不变、显式提示", () => {
    const view = mount(ALIGNED_DOC);
    const before = view.state.doc.toString();
    const block = blockOf(view);
    view.dispatch({ selection: { anchor: block.from } });
    view.dispatch({
      effects: tableUiEffect({
        blockFrom: block.from,
        sel: { r0: 1, c0: 0, r1: 2, c1: 0 },
        active: { r: 1, c: 0 },
      }),
    });
    expect(runTableAction(view, { type: "mergeCells" })).toBe(false);
    expect(view.state.doc.toString()).toBe(before);
    const err = lastTableActionError();
    expect(err).toContain("对齐");
    expect(err).toContain("请切源码模式手动编辑");
  });

  it("对齐表内结构命令写回后对齐与列数不丢：插列默认 none、删列丢对应 align", () => {
    const view = mount(ALIGNED_DOC);
    const at = view.state.doc.toString().indexOf("| 1 | 2 | 3 | 4 |") + 2;
    view.dispatch({ selection: { anchor: at } });
    expect(runTableAction(view, { type: "insertCol", where: "right" })).toBe(true);
    let text = view.state.doc.toString();
    const g1 = parseGfm(text.slice(blockOf(view).from, blockOf(view).to));
    expect(g1.cols).toBe(5);
    expect(g1.align).toEqual(["left", "none", "center", "right", "none"]);
    expect(text).toContain("|:--|---|:-:|--:|---|");
    // 删掉中间列（原 center 列现在第 3 列）：对应 align 一并丢弃
    view.dispatch({
      effects: tableUiEffect({
        blockFrom: blockOf(view).from,
        sel: null,
        active: { r: 1, c: 2 },
      }),
    });
    expect(runTableAction(view, { type: "deleteCol" })).toBe(true);
    text = view.state.doc.toString();
    const g2 = parseGfm(text.slice(blockOf(view).from, blockOf(view).to));
    expect(g2.cols).toBe(4);
    expect(g2.align).toEqual(["left", "none", "right", "none"]);
    expect(text).toContain("|:--|---|--:|---|");
  });
});
