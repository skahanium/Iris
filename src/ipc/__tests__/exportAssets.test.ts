import { describe, expect, it, vi } from "vitest";
import { collectExportAssets, sanitizeMermaidSvgForExport } from "../exportAssets";
import corpusRaw from "../../../tests/corpus/m3-mermaid.json?raw";

// 内核 `export_assets_get` 的真实载荷形态由语料固定（剥掉围栏的裸 mermaid
// 源码 + 内容哈希 key）：这里用真实 expect 形态驱动外壳通道，验证 source 逐字
// 传给渲染器、key 原样保留——不 mock 掉这条接缝。

type CorpusCase = {
  name: string;
  markdown: string;
  expect: Array<{ key: string; source: string }>;
};
const corpus = JSON.parse(corpusRaw) as { version: number; cases: CorpusCase[] };

describe("导出 SVG 预渲染通道（M3 S3，spec §2.8）", () => {
  const sources = [
    { key: "#1/¶2", source: "flowchart LR\n  A --> B" },
    { key: "#3/¶1", source: "sequenceDiagram\n  A->>B: hi" },
  ];
  const list = vi.fn(async () => sources);

  it("逐块渲染组装 assets（key 原样传递，不靠文本匹配）", async () => {
    const render = vi.fn(async (source: string) => ({
      ok: true as const,
      svg: `<svg xmlns="http://www.w3.org/2000/svg"><!--${source.length}--></svg>`,
    }));
    const r = await collectExportAssets("doc.md", render, list);
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.assets.map((a) => a.key)).toEqual(["#1/¶2", "#3/¶1"]);
      expect(r.assets[0].svg).toContain("<!--");
    }
    expect(render).toHaveBeenCalledTimes(2);
  });

  it("渲染失败显式中断（不落空图、不静默降级）", async () => {
    let calls = 0;
    const render = vi.fn(async () => {
      calls += 1;
      return calls === 1
        ? ({ ok: true as const, svg: "<svg xmlns='http://www.w3.org/2000/svg'></svg>" } as const)
        : ({ ok: false as const, message: "mock 解析失败" } as const);
    });
    const r = await collectExportAssets("doc.md", render, list);
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.message).toContain("#3/¶1");
      expect(r.message).toContain("mock 解析失败");
    }
  });

  it("非 SVG 产出同样显式失败", async () => {
    const render = vi.fn(async () => ({ ok: true as const, svg: "not svg" }));
    const r = await collectExportAssets("doc.md", render, list);
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.message).toContain("非 SVG");
  });

  it("无 mermaid：空资源（零开销）", async () => {
    const emptyList = vi.fn(async () => [] as Array<{ key: string; source: string }>);
    const render = vi.fn();
    const r = await collectExportAssets("doc.md", render, emptyList);
    expect(r).toEqual({ ok: true, assets: [] });
    expect(render).not.toHaveBeenCalled();
  });

  it("清单读取失败显式中断（不抛错、不产出缺图导出）", async () => {
    const failing = vi.fn(async () => {
      throw new Error("索引不可用");
    });
    const render = vi.fn();
    const r = await collectExportAssets("doc.md", render, failing);
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.message).toContain("读取导出资源清单失败");
      expect(r.message).toContain("索引不可用");
    }
    expect(render).not.toHaveBeenCalled();
  });

  it("语料驱动：内核清单的裸源码逐字传给渲染器，key 原样保留", async () => {
    expect(corpus.version).toBe(1);
    expect(corpus.cases.length).toBeGreaterThan(0);
    for (const c of corpus.cases) {
      const seen: string[] = [];
      const render = vi.fn(async (source: string) => {
        seen.push(source);
        return {
          ok: true as const,
          svg: "<svg xmlns='http://www.w3.org/2000/svg'></svg>",
        };
      });
      const corpusList = vi.fn(async () => c.expect);
      const r = await collectExportAssets(c.name, render, corpusList);
      expect(r.ok).toBe(true);
      if (!r.ok) continue;
      // 逐字相等：外壳不得再剥围栏、trim 或改写源码
      expect(seen).toEqual(c.expect.map((e) => e.source));
      expect(r.assets.map((a) => a.key)).toEqual(c.expect.map((e) => e.key));
      for (const e of c.expect) {
        expect(e.source).not.toContain("```");
        // key = mm-<fnv1a64(裸源码)>；同源码第 n 次出现带 -n
        expect(e.key).toMatch(/^mm-[0-9a-f]{16}(-\d+)?$/);
      }
    }
  });
});

describe("导出 SVG 改写（S6：foreignObject → 纯 text，Typst 拒收 foreignObject）", () => {
  const foSvg = [
    '<svg xmlns="http://www.w3.org/2000/svg">',
    '<g class="label" transform="translate(68, 20)">',
    '<foreignObject width="0" height="0"><div xmlns="http://www.w3.org/1999/xhtml">',
    '<span class="nodeLabel"><p>长文档输入</p><p>第二行</p></span>',
    "</div></foreignObject></g></svg>",
  ].join("");

  it("foreignObject 标签改写为居中 <text>/<tspan>，实体解码", () => {
    const out = sanitizeMermaidSvgForExport(foSvg);
    expect(out).not.toContain("foreignObject");
    expect(out).toContain('<text text-anchor="middle"');
    expect(out).toContain('<tspan x="0">长文档输入</tspan>');
    expect(out).toContain('<tspan x="0" dy="1.2em">第二行</tspan>');
    expect(sanitizeMermaidSvgForExport(foSvg.replace("长文档输入", "a &amp; b"))).toContain(
      "a &amp; b",
    );
  });

  it("真实 mermaid 的带尺寸 foreignObject：按 width/height 居中（S7 DoD 首验）", () => {
    // 真实 mermaid 11 的节点标签组在 translate(-w/2,-h/2)，foreignObject 带尺寸；
    // 只写 x=0 会让文字落在标签框左上角并溢出（S6 彩排 PDF 的观感缺陷）。
    const real = [
      '<svg xmlns="http://www.w3.org/2000/svg">',
      '<g class="node" transform="translate(68, 20)">',
      '<rect x="-30" y="-15" width="60" height="30"/>',
      '<g class="label" transform="translate(-32.5, -9.75)">',
      '<foreignObject width="65" height="19.5"><div xmlns="http://www.w3.org/1999/xhtml">',
      '<span class="nodeLabel"><p>长文档输入</p></span>',
      "</div></foreignObject></g></g></svg>",
    ].join("");
    const out = sanitizeMermaidSvgForExport(real);
    expect(out).not.toContain("foreignObject");
    expect(out).toContain(
      '<text text-anchor="middle" font-size="13" fill="#1b1a18" stroke="none">',
    );
    // x = 65/2；y = 19.5/2 + 13*0.35 = 9.75 + 4.55 = 14.3
    expect(out).toContain('<tspan x="32.5" y="14.3">长文档输入</tspan>');
  });

  it("collectExportAssets 提交的资源不含 foreignObject（防线：残留即显式失败）", async () => {
    const render = vi.fn(async () => ({ ok: true as const, svg: foSvg }));
    const list = vi.fn(async () => [{ key: "#1/¶1", source: "flowchart LR\n  A --> B" }]);
    const r = await collectExportAssets("doc.md", render, list);
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.assets[0].svg).not.toContain("foreignObject");
      expect(r.assets[0].svg).toContain("长文档输入");
    }
  });
});
