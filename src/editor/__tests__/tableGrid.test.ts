// S5 表格网格模型测试（tableGrid）：GFM/HTML 往返、合并/拆分、升格/降格、
// 行列操作不劈合并、坏 HTML 容错。ADR-0017 客观判据①（20 次随机合并/拆分往返
// 结构一致）与④（升格/降格不丢合并）在此锁定。

import { describe, expect, it } from "vitest";

import {
  canDowngrade,
  deleteCol,
  deleteRow,
  gridEquals,
  hasMerges,
  insertCol,
  insertRow,
  mergeCells,
  parseGfm,
  parseHtml,
  setCellText,
  splitCell,
  toGfm,
  toGridShape,
  toHtml,
  type Grid,
} from "../tableGrid";

const GFM = `| 模型 | 参数量 |
|---|---|
| A | 7B |
| B | 13B |`;

/** 确定性 PRNG（ADR-0017 随机往返用例可复现）。 */
function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function roundTrip(grid: Grid): Grid {
  // 有合并走 HTML，无合并走 GFM——即组件实际落盘的两种形态
  return hasMerges(grid) || !canDowngrade(grid)
    ? parseHtml(toHtml(grid))
    : parseGfm(toGfm(grid));
}

describe("表格网格：GFM/HTML 解析与序列化", () => {
  it("GFM 往返结构与文本不变", () => {
    const g = parseGfm(GFM);
    expect(g.rows).toBe(3);
    expect(g.cols).toBe(2);
    const again = parseGfm(toGfm(g));
    expect(gridEquals(g, again)).toBe(true);
  });

  it("GFM 竖线转义往返", () => {
    const src = `| a \\| b | c |
|---|---|
| d | e |`;
    const g = parseGfm(src);
    expect(g.slot[0][0].anchor.text).toBe("a | b");
    expect(parseGfm(toGfm(g)).slot[0][0].anchor.text).toBe("a | b");
  });

  it("HTML 合并单元格往返结构不变", () => {
    const html = [
      "<table>",
      '  <tr><th>模型</th><th colspan="2">参数量</th></tr>',
      '  <tr><td>A</td><td>7B</td><td rowspan="2">备注</td></tr>',
      "  <tr><td>B</td><td>13B</td></tr>",
      "</table>",
    ].join("\n");
    const g = parseHtml(html);
    expect(g.cols).toBe(3);
    expect(hasMerges(g)).toBe(true);
    const again = parseHtml(toHtml(g));
    expect(gridEquals(g, again)).toBe(true);
  });

  it("HTML 实体与内嵌标签取纯文本（内核同口径）", () => {
    const g = parseHtml(
      "<table><tr><td>a &amp; b <em>x</em></td><td>&lt;v&gt;</td></tr></table>",
    );
    expect(g.slot[0][0].anchor.text).toBe("a & b x");
    expect(g.slot[0][1].anchor.text).toBe("<v>");
  });
});

describe("表格网格：合并/拆分（ADR-0017④：合并不丢）", () => {
  it("合并区域扩张到不动点：不劈开相邻跨度（反例回归）", () => {
    // 行0：X(rowspan2) V(colspan2)；行1：D F。
    // 合并 (1,0)-(1,1) 被 X 拉上一行后，新行里的 V 跨到第 2 列——必须一并纳入，
    // 否则 V 被劈半（一趟扫描的漏检反例）。
    const html =
      '<table><tr><td rowspan="2">X</td><td colspan="2">V</td></tr><tr><td>D</td><td>F</td></tr></table>';
    const m = mergeCells(parseHtml(html), 1, 0, 1, 1);
    expect(m.rows).toBe(2);
    expect(m.cols).toBe(3);
    expect(m.slot[0][0].anchor).toBe(m.slot[1][2].anchor);
    expect(m.slot[0][0].anchor.rowspan).toBe(2);
    expect(m.slot[0][0].anchor.colspan).toBe(3);
    expect(m.slot[0][0].anchor.text).toBe("X V D F");
  });

  it("合并区域文本合并不丢（非空按行序拼接）", () => {
    const g = parseGfm(GFM);
    const m = mergeCells(g, 1, 0, 2, 0);
    expect(m.slot[1][0].anchor.text).toBe("A B");
    expect(m.slot[1][0].anchor.rowspan).toBe(2);
  });

  it("插到表头之上换班、删表头行晋升（GFM 表头不变量）", () => {
    const g = parseGfm(GFM);
    const ins = insertRow(g, 0);
    expect(ins.slot[0].every((s) => s.anchor.header)).toBe(true);
    expect(ins.slot[1].every((s) => !s.anchor.header)).toBe(true);
    expect(canDowngrade(ins)).toBe(true);
    const del = deleteRow(ins, 0);
    expect(del.slot[0].every((s) => s.anchor.header)).toBe(true);
    expect(canDowngrade(del)).toBe(true);
  });

  it("拆分后文本留左上角、其余为空", () => {
    const g = parseGfm(GFM);
    const m = splitCell(mergeCells(g, 1, 0, 2, 0), 1, 0);
    expect(hasMerges(m)).toBe(false);
    expect(m.slot[1][0].anchor.text).toBe("A B");
    expect(m.slot[2][0].anchor.text).toBe("");
  });

  it("存在合并时拒绝降格 GFM（丢合并的转换必须拒绝）", () => {
    const g = mergeCells(parseGfm(GFM), 0, 0, 0, 1);
    expect(() => toGfm(g)).toThrow(/合并不丢/);
  });

  it("含 GFM 无法表达的表头形态/多行文本时拒绝降格", () => {
    const html = "<table><tr><td>x</td><td>y</td></tr></table>";
    const g = parseHtml(html);
    expect(hasMerges(g)).toBe(false);
    expect(canDowngrade(g)).toBe(false);
    expect(() => toGfm(g)).toThrow(/合并不丢/);
    // `<br>` 被剥成纯文本（内核同口径）；真实换行文本 GFM 无法表达 → 拒绝降格
    expect(parseHtml("<table><tr><td>a<br>b</td></tr></table>").slot[0][0].anchor.text).toBe("ab");
    const multi = parseHtml("<table><tr><td>a\nb</td></tr></table>");
    expect(multi.slot[0][0].anchor.text).toBe("a\nb");
    expect(canDowngrade(multi)).toBe(false);
    expect(() => toGfm(multi)).toThrow(/合并不丢/);
  });
});

describe("表格网格：升格/降格往返", () => {
  it("GFM 合并升格 HTML、拆完降格回 GFM，结构全程一致", () => {
    const g0 = parseGfm(GFM);
    const g1 = mergeCells(g0, 1, 0, 2, 0); // 表体纵向合并 → 升格触发点
    const html = toHtml(g1);
    expect(html).toContain('rowspan="2"');
    const g2 = parseHtml(html);
    expect(gridEquals(g1, g2)).toBe(true);
    const g3 = splitCell(g2, 1, 0); // 拆掉唯一合并 → 可降格
    expect(canDowngrade(g3)).toBe(true);
    const g4 = parseGfm(toGfm(g3));
    expect(gridEquals(g3, g4)).toBe(true);
  });

  it("表头跨行合并后拆分：表体新格继承表头属性，不可降格（spec「可转回」保持 HTML）", () => {
    const g0 = parseGfm(GFM);
    const g1 = splitCell(mergeCells(g0, 0, 0, 1, 0), 0, 0);
    expect(hasMerges(g1)).toBe(false);
    expect(g1.slot[1][0].anchor.header).toBe(true);
    expect(canDowngrade(g1)).toBe(false);
  });

  it("手写的无合并 HTML 表不自动降格（没有可拆除的合并）", () => {
    const html = "<table><tr><td>x</td><td>y</td></tr></table>";
    const g = parseHtml(html);
    // 升格形态维持 HTML：只有「拆除合并」触发降格，parse/serialize 不主动改写
    expect(toHtml(g)).toContain("<td>");
  });
});

describe("表格网格：行列操作不劈开合并", () => {
  it("在合并中段插行：合并长入新行而不是被劈开", () => {
    const g = parseGfm(GFM);
    const m = mergeCells(g, 0, 0, 2, 0); // 第一列纵向合并三行
    const ins = insertRow(m, 1);
    expect(ins.rows).toBe(4);
    expect(ins.slot[0][0].anchor.rowspan).toBe(4);
    expect(ins.slot[1][0].anchor).toBe(ins.slot[0][0].anchor);
  });

  it("在合并中段插列：合并长入新列", () => {
    const g = parseGfm(GFM);
    const m = mergeCells(g, 1, 0, 1, 1); // 第二行横向合并
    const ins = insertCol(m, 1);
    expect(ins.cols).toBe(3);
    expect(ins.slot[1][0].anchor.colspan).toBe(3);
  });

  it("删除合并覆盖行：跨度收缩、文本随锚点保留", () => {
    const g = parseGfm(GFM);
    const m = mergeCells(g, 1, 0, 2, 0); // A/B 两行合并
    const del = deleteRow(m, 1); // 删锚点行（含 A）
    expect(del.rows).toBe(2);
    expect(del.slot[1][0].anchor.text).toBe("A B");
    expect(del.slot[1][0].anchor.rowspan).toBe(1);
  });

  it("删除普通行/列与文本编辑", () => {
    const g = setCellText(parseGfm(GFM), 1, 1, "70B");
    const del = deleteCol(deleteRow(g, 2), 1);
    expect(del.rows).toBe(2);
    expect(del.cols).toBe(1);
    expect(del.slot[1][0].anchor.text).toBe("A");
    const one = deleteRow(del, 0); // 还剩一行时可删
    expect(one.rows).toBe(1);
    expect(() => deleteRow(one, 0)).toThrow();
    expect(() => deleteCol(one, 0)).toThrow();
  });
});

describe("表格网格：ADR-0017① 二十次随机合并/拆分往返不丢结构", () => {
  it("随机合并/拆分序列后磁盘形态往返结构一致", () => {
    const rnd = mulberry32(20261205);
    let g = parseGfm(GFM);
    for (let i = 0; i < 20; i++) {
      const r0 = Math.floor(rnd() * g.rows);
      const c0 = Math.floor(rnd() * g.cols);
      const r1 = Math.min(g.rows - 1, r0 + Math.floor(rnd() * 2));
      const c1 = Math.min(g.cols - 1, c0 + Math.floor(rnd() * 2));
      if (rnd() < 0.5) {
        g = mergeCells(g, r0, c0, r1, c1);
      } else {
        g = splitCell(g, r0, c0);
      }
      // 每步：落盘形态（HTML/GFM）往返后结构必须一致
      expect(gridEquals(g, roundTrip(g)), `step ${i}`).toBe(true);
    }
  });

  it("同一操作序列施于等价网格得到等价网格（确定性）", () => {
    const walk = (seed: number): Grid => {
      const rnd = mulberry32(seed);
      let g = parseGfm(GFM);
      for (let i = 0; i < 20; i++) {
        const r0 = Math.floor(rnd() * g.rows);
        const c0 = Math.floor(rnd() * g.cols);
        const r1 = Math.min(g.rows - 1, r0 + Math.floor(rnd() * 2));
        const c1 = Math.min(g.cols - 1, c0 + Math.floor(rnd() * 2));
        g = rnd() < 0.5 ? mergeCells(g, r0, c0, r1, c1) : splitCell(g, r0, c0);
      }
      return g;
    };
    expect(gridEquals(walk(7), walk(7))).toBe(true);
  });
});

describe("表格网格：坏 HTML 容错（解析显式失败，不猜）", () => {
  it("结构性损坏（</table> 先于 <table>）报「HTML 表格结构损坏」", () => {
    expect(() => parseHtml("</table><table>")).toThrow(/结构损坏/);
  });

  it("无可解析行报「HTML 表格无可解析行」", () => {
    expect(() => parseHtml("<table></table>")).toThrow(/无可解析行/);
  });

  it("span 下限 1（0/负值不越界）", () => {
    const g = parseHtml(
      '<table><tr><td colspan="0" rowspan="-2">x</td><td>y</td></tr></table>',
    );
    expect(g.cols).toBe(2);
    expect(g.slot[0][0].anchor.colspan).toBe(1);
    expect(g.slot[0][0].anchor.rowspan).toBe(1);
  });
});

describe("表格网格：共享语料形态（toGridShape）", () => {
  it("合并表压缩行形态：覆盖段一个 continue、行宽合计等于 columns", () => {
    const html = [
      "<table>",
      '  <tr><th>模型</th><th colspan="2">参数量</th></tr>',
      '  <tr><td>A</td><td>7B</td><td rowspan="2">备注</td></tr>',
      "  <tr><td>B</td><td>13B</td></tr>",
      "</table>",
    ].join("\n");
    const shape = toGridShape(parseHtml(html));
    expect(shape.columns).toBe(3);
    expect(shape.rows).toEqual([
      [
        { kind: "cell", text: "模型", colspan: 1, rowspan: 1, header: true, span: 0 },
        { kind: "cell", text: "参数量", colspan: 2, rowspan: 1, header: true, span: 0 },
      ],
      [
        { kind: "cell", text: "A", colspan: 1, rowspan: 1, header: false, span: 0 },
        { kind: "cell", text: "7B", colspan: 1, rowspan: 1, header: false, span: 0 },
        { kind: "cell", text: "备注", colspan: 1, rowspan: 2, header: false, span: 0 },
      ],
      [
        { kind: "cell", text: "B", colspan: 1, rowspan: 1, header: false, span: 0 },
        { kind: "cell", text: "13B", colspan: 1, rowspan: 1, header: false, span: 0 },
        { kind: "continue", text: "", colspan: 1, rowspan: 1, header: false, span: 1 },
      ],
    ]);
  });
});
