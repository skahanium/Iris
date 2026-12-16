import { describe, expect, it } from "vitest";
import { FENCE_RENDERERS, fenceRendererFor } from "../fenceRenderers";

describe("围栏渲染器注册表（spec §2.7.2 / v0.12.14）", () => {
  it("首批注册项是 mermaid 与 iris", () => {
    expect(FENCE_RENDERERS.map((d) => d.id)).toEqual(["mermaid", "iris"]);
  });

  it("mermaid：前缀 + 大小写不敏感（与导出侧 mermaid_body 同口径）", () => {
    expect(fenceRendererFor("mermaid")?.id).toBe("mermaid");
    expect(fenceRendererFor("  mermaid  ")?.id).toBe("mermaid");
    expect(fenceRendererFor("mermaid foo")?.id).toBe("mermaid");
    expect(fenceRendererFor("MERMAID")?.id).toBe("mermaid");
  });

  it("iris：trim 后全等且大小写敏感（spec §2.6 / 内核 syntax::iris::scan）", () => {
    expect(fenceRendererFor("iris")?.id).toBe("iris");
    expect(fenceRendererFor("  iris ")?.id).toBe("iris");
    expect(fenceRendererFor("iris foo")).toBeNull();
    expect(fenceRendererFor("IRIS")).toBeNull();
  });

  it("未知 info string 一律退化为代码块", () => {
    expect(fenceRendererFor("")).toBeNull();
    expect(fenceRendererFor("ts")).toBeNull();
    expect(fenceRendererFor("irisx")).toBeNull();
  });
});
