import { describe, expect, it, vi, afterEach } from "vitest";
import { motionMs, MOTION_TOKEN_FALLBACK } from "../motion";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("motionMs", () => {
  it("返回兜底值（jsdom 不加载 CSS）", () => {
    expect(motionMs("--dur-enter")).toBe(160);
    expect(motionMs("--dur-exit")).toBe(120);
    expect(motionMs("--dur-caret")).toBe(1200);
  });

  it("prefers-reduced-motion 下返回 0", () => {
    vi.spyOn(window, "matchMedia").mockReturnValue({
      matches: true,
      media: "(prefers-reduced-motion: reduce)",
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    } as unknown as MediaQueryList);
    expect(motionMs("--dur-enter")).toBe(0);
  });

  it("解析 CSS 自定义属性（ms 后缀）", () => {
    vi.spyOn(window, "matchMedia").mockReturnValue({
      matches: false,
      media: "",
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    } as unknown as MediaQueryList);
    vi.spyOn(window, "getComputedStyle").mockReturnValue({
      getPropertyValue: (token: string) => {
        if (token === "--dur-enter") return "200ms";
        return "";
      },
    } as unknown as CSSStyleDeclaration);
    expect(motionMs("--dur-enter")).toBe(200);
  });

  it("解析 CSS 自定义属性（s 后缀，转换为 ms）", () => {
    vi.spyOn(window, "matchMedia").mockReturnValue({
      matches: false,
      media: "",
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    } as unknown as MediaQueryList);
    vi.spyOn(window, "getComputedStyle").mockReturnValue({
      getPropertyValue: (token: string) => {
        if (token === "--dur-enter") return "0.2s";
        return "";
      },
    } as unknown as CSSStyleDeclaration);
    expect(motionMs("--dur-enter")).toBe(200);
  });

  // v0.11.4：本用例此前名为「兜底表与 tokens.css 对拍（规则 1 语义）」，但**完全不读
  // tokens.css**——只断言兜底值形如 `\d+ms` 且 motionMs > 0。真正的对拍在
  // `scripts/check-design-consistency.sh` 规则 1b（已核实存在），所以没有实际缺口，
  // 但名字让读者以为单测已覆盖 token 漂移。改为名实相符。
  it("兜底表的值形态合法（与 tokens.css 的真对拍在 check-design-consistency 规则 1b）", () => {
    for (const [token, value] of Object.entries(MOTION_TOKEN_FALLBACK)) {
      expect(value).toMatch(/^\d+(\.\d+)?ms$/);
      expect(motionMs(token as keyof typeof MOTION_TOKEN_FALLBACK)).toBeGreaterThan(0);
    }
  });
});
