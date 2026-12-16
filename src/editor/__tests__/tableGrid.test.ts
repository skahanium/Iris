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
  htmlSubsetViolation,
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

describe("表格网格：列对齐与列数（spec §2.7.1 / v0.49）", () => {
  const ALIGNED = `| 左 | 中 | 右 | 无 |
|:--|:-:|--:|---|
| a | b | c | d |
| e | f | g | h |`;

  it("解析分隔行四种对齐，toGfm 按列写回 canonical 分隔单元格并往返", () => {
    const g = parseGfm(ALIGNED);
    expect(g.align).toEqual(["left", "center", "right", "none"]);
    const out = toGfm(g);
    // 写回用 canonical 形态（不要求字节级保留原分隔单元格）
    expect(out.split("\n")[1]).toBe("|:--|:-:|--:|---|");
    const again = parseGfm(out);
    expect(again.align).toEqual(["left", "center", "right", "none"]);
    expect(gridEquals(g, again)).toBe(true);
    // 组件内编辑写回后再写一次逐字节稳定：对齐与列数都不变
    expect(toGfm(again)).toBe(out);
  });

  it("无对齐 / 无分隔行：align 全 none，写回仍为 --- canonical 形态", () => {
    const g = parseGfm(GFM);
    expect(g.align).toEqual(["none", "none"]);
    expect(toGfm(g).split("\n")[1]).toBe("|---|---|");
    // 只有表头、缺分隔行：不误判对齐
    const noDelim = parseGfm("| a | b |\n| c | d |");
    expect(noDelim.align).toEqual(["none", "none"]);
    expect(noDelim.rows).toBe(2);
  });

  it("列数由表头决定：数据行多出单元格丢弃、少则补空", () => {
    const g = parseGfm("| a | b |\n|---|---|\n| 1 | 2 | 多 |\n| 3 |");
    expect(g.cols).toBe(2);
    expect(g.rows).toBe(3);
    expect(g.slot[1].map((s) => s.anchor.text)).toEqual(["1", "2"]);
    expect(g.slot[2].map((s) => s.anchor.text)).toEqual(["3", ""]);
    // 写回按 GFM 丢弃语义：多出的单元格不落盘
    const out = toGfm(g);
    expect(out).not.toContain("多");
    expect(out.split("\n")[2]).toBe("| 1 | 2 |");
    // 表头比数据短时也不会被数据行撑宽
    const wider = parseGfm("| a |\n|---|\n| 1 | 2 | 3 |");
    expect(wider.cols).toBe(1);
    expect(toGfm(wider)).toBe("| a |\n|---|\n| 1 |");
  });

  it("对齐无法用 HTML table 子集表达：toHtml 拒绝升格（防御性）", () => {
    const g = parseGfm(ALIGNED);
    expect(() => toHtml(g)).toThrow(/对齐/);
    // 无对齐的网格仍可升格
    expect(toHtml(parseGfm(GFM))).toContain("<table>");
  });

  it("行/列命令存活对齐：插列默认 none、删列丢掉对应 align；合并/拆分保留", () => {
    const g = parseGfm(ALIGNED);
    expect(insertCol(g, 1).align).toEqual(["left", "none", "center", "right", "none"]);
    expect(insertCol(g, 4).align).toEqual(["left", "center", "right", "none", "none"]);
    expect(deleteCol(g, 1).align).toEqual(["left", "right", "none"]);
    expect(deleteCol(g, 3).align).toEqual(["left", "center", "right"]);
    expect(insertRow(g, 1).align).toEqual(["left", "center", "right", "none"]);
    expect(deleteRow(g, 2).align).toEqual(["left", "center", "right", "none"]);
    const merged = mergeCells(g, 1, 0, 2, 0);
    expect(merged.align).toEqual(["left", "center", "right", "none"]);
    expect(splitCell(merged, 1, 0).align).toEqual(["left", "center", "right", "none"]);
  });

  it("存在合并或列对齐时拒绝降格/升格（丢合并或对齐的转换必须拒绝）", () => {
    // 合并 → 不能降格 GFM（旧用例保留其普通测试地位）
    const merged = mergeCells(parseGfm(GFM), 0, 0, 0, 1);
    expect(() => toGfm(merged)).toThrow(/合并不丢/);
    // 列对齐 → 不能升格 HTML table 子集（子集外构造拒绝改写口径）
    const aligned = parseGfm(ALIGNED);
    expect(() => toHtml(aligned)).toThrow(/对齐/);
    // 无合并且无对齐才允许两种转换
    expect(toHtml(parseGfm(GFM))).toContain("<table>");
    expect(toGfm(parseGfm(GFM))).toContain("|---|");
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

describe("表格网格：共享语料形态（toGridShape）", () => {  it("合并表压缩行形态：覆盖段一个 continue、行宽合计等于 columns", () => {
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

describe("表格网格：GFM 单元格锚点偏移（v0.5.1 S2-2）", () => {
  // splitGfmRow 的 base 必须在裁掉前导竖线**之后**同步推进。此前在裁剪前算
  // `line.length - s.length`，于是每个单元格的 from/to 整体偏移 −1。后果：
  // resolveCell 用 `at >= a.from && at <= a.to` 定位，光标停在格末（刚打完字的最
  // 自然位置）时落在区间外 → 返回 null → 命令**静默失效**；紧凑写法下更糟，光标会
  // 落进**下一格**的区间，命令作用在错误的列。toGfm 恒定输出前导 `|`，所以组件
  // 自己写出的每张表都带此缺陷。
  it("带空格写法：锚点等于真实字符位置", () => {
    const g = parseGfm("| 3 | 4 |\n|---|---|");
    expect(g.slot[0][0].anchor.text).toBe("3");
    expect(g.slot[0][0].anchor.from).toBe(2);
    expect(g.slot[0][0].anchor.to).toBe(3);
    expect(g.slot[0][1].anchor.text).toBe("4");
    expect(g.slot[0][1].anchor.from).toBe(6);
    expect(g.slot[0][1].anchor.to).toBe(7);
  });

  it("紧凑写法：锚点等于真实字符位置（此前会落进下一格）", () => {
    const g = parseGfm("|abc|def|\n|---|---|");
    expect(g.slot[0][0].anchor.text).toBe("abc");
    expect(g.slot[0][0].anchor.from).toBe(1);
    expect(g.slot[0][0].anchor.to).toBe(4);
    expect(g.slot[0][1].anchor.text).toBe("def");
    expect(g.slot[0][1].anchor.from).toBe(5);
    expect(g.slot[0][1].anchor.to).toBe(8);
  });

  it("toGfm 自己写出的表，格末光标落在本格区间内", () => {
    const text = toGfm(parseGfm("| a | b |\n|---|---|\n| c | d |"));
    const g = parseGfm(text);
    for (let r = 0; r < g.rows; r++) {
      for (let c = 0; c < g.cols; c++) {
        const a = g.slot[r][c].anchor;
        if (a.from === undefined || a.to === undefined) continue;
        // 刚在格内打完字：光标在 a.from + a.text.length，必须仍在 [from, to] 内
        const afterTyping = a.from + a.text.length;
        expect(afterTyping).toBeGreaterThanOrEqual(a.from);
        expect(afterTyping).toBeLessThanOrEqual(a.to);
      }
    }
  });
});

describe("表格网格：数字实体往返（v0.5.1 S2-2）", () => {
  // 此前 decodeEntities 只认 lt/gt/quot/#39/nbsp/amp，于是手写表里的 `&#8212;` /
  // `&#x2014;` 解析后文本仍是字面实体，toHtml 的 escapeHtmlText 又把 `&` 转成
  // `&amp;` → 写盘变成 `&amp;#8212;`，渲染结果从「—」变成字面 `&#8212;` 且不可逆。
  it("十进制与十六进制数字实体解码后再序列化不二次转义", () => {
    const html = "<table><tr><td>&#8212;</td><td>&#x2014;</td></tr></table>";
    const g = parseHtml(html);
    expect(g.slot[0][0].anchor.text).toBe("—");
    expect(g.slot[0][1].anchor.text).toBe("—");
    const out = toHtml(g);
    expect(out).not.toContain("&amp;#");
    expect(out).toContain("—");
  });

  it("未闭合 <tr> 显式失败，不静默丢后续行", () => {
    expect(() => parseHtml("<table><tr><td>A</td></tr><tr><td>B</td></table>")).toThrow();
  });

  it("越界码点 fail-closed（不静默丢内容）", () => {
    expect(() => parseHtml("<table><tr><td>&#999999999;</td></tr></table>")).toThrow();
  });

  it("命名实体完整解码，二次重写不再转义 &（v0.11.21）", () => {
    const html = "<table><tr><td>&copy; &mdash; &NotEqualTilde;</td></tr></table>";
    const g = parseHtml(html);
    expect(g.slot[0][0].anchor.text).toBe("© — ≂̸");
    const out = toHtml(g);
    expect(out).not.toContain("&amp;copy;");
    expect(parseHtml(out).slot[0][0].anchor.text).toBe("© — ≂̸");
    // 第二次重写逐字节稳定
    expect(toHtml(parseHtml(out))).toBe(out);
  });

  it("&#0; / 孤立代理项 fail-closed（不产出 NUL）", () => {
    expect(() => parseHtml("<table><tr><td>&#0;</td></tr></table>")).toThrow();
    expect(() => parseHtml("<table><tr><td>&#xD800;</td></tr></table>")).toThrow();
  });
});

describe("表格网格：HTML 子集外构造必须拒绝改写（v0.5.1 S2-2）", () => {
  // parseHtmlRows 只扫 <tr>、toHtml 只输出 <table>/<tr>/<td|th> + colspan/rowspan、
  // parseHtmlRow 用 stripTags 剥掉内嵌标签——对这样一张表执行任何结构命令都会整块
  // 重写并**静默丢弃** caption / colgroup / thead / tbody / 属性 / 单元格内联标签。
  // spec §2.7：「任何会丢失合并或表结构的转换必须拒绝执行并保持原形态」。
  it("单元格属性 tokenizer 与导出同口径（v0.11.23 / A4）", () => {
    expect(htmlSubsetViolation('<table><tr><td colspan = 2>x</td></tr></table>')).toBeNull();
    expect(htmlSubsetViolation("<table><tr><td colspan='2'>x</td></tr></table>")).toBeNull();
    expect(htmlSubsetViolation('<table><tr><td colspan="1 2">x</td></tr></table>')).not.toBeNull();
    expect(htmlSubsetViolation("<table><tr><td colspan>x</td></tr></table>")).not.toBeNull();
    expect(htmlSubsetViolation('<table><tr><td colspan="+2">x</td></tr></table>')).not.toBeNull();
    expect(htmlSubsetViolation('<table><tr><td colspan="1-2">x</td></tr></table>')).not.toBeNull();
    expect(
      htmlSubsetViolation("<table><tr><td colspan=2\u00a0rowspan=1>x</td></tr></table>"),
    ).not.toBeNull();
    expect(htmlSubsetViolation('<table><tr><td align="right">x</td></tr></table>')).not.toBeNull();
  });

  it("子集内的表不报违规", () => {
    expect(
      htmlSubsetViolation(
        '<table>\n  <tr><th>模型</th><th colspan="2">参数量</th></tr>\n  <tr><td rowspan="2">A</td><td>7B</td><td>13B</td></tr>\n</table>',
      ),
    ).toBeNull();
  });

  it("caption / colgroup / thead / tbody / 属性 / 内联标签都判违规", () => {
    expect(htmlSubsetViolation("<table><caption>题注</caption><tr><td>x</td></tr></table>"))
      .toContain("caption");
    expect(htmlSubsetViolation("<table><colgroup><col></colgroup><tr><td>x</td></tr></table>"))
      .toContain("colgroup");
    expect(htmlSubsetViolation("<table><thead><tr><td>x</td></tr></thead></table>"))
      .toContain("thead");
    expect(htmlSubsetViolation("<table><tbody><tr><td>x</td></tr></tbody></table>"))
      .toContain("tbody");
    expect(htmlSubsetViolation('<table class="wide"><tr><td>x</td></tr></table>'))
      .toContain("带属性");
    expect(htmlSubsetViolation("<table><tr><td align='right'>x</td></tr></table>"))
      .toContain("align");
    expect(htmlSubsetViolation("<table><tr><td><b>粗</b></td></tr></table>"))
      .toContain("b");
    expect(htmlSubsetViolation("<table><tr><td>a<br>b</td></tr></table>"))
      .toContain("br");
  });
});
