import { describe, expect, it } from "vitest";
import { imeGraceActive } from "../../shared/ime";

describe("imeGraceActive", () => {
  it("组合中与 compositionend 宽限期内为 true", async () => {
    window.dispatchEvent(new CompositionEvent("compositionstart"));
    expect(imeGraceActive()).toBe(true);
    window.dispatchEvent(new CompositionEvent("compositionend"));
    expect(imeGraceActive()).toBe(true);
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(imeGraceActive()).toBe(false);
  });
});
