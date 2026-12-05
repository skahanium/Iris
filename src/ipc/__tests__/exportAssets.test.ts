import { describe, expect, it, vi } from "vitest";
import { collectExportAssets } from "../exportAssets";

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
});
