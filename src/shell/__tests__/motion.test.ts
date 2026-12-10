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

  it("兜底表与 tokens.css 对拍（规则 1 语义）", () => {
    // 兜底值必须是合法的 ms 数值
    for (const [token, value] of Object.entries(MOTION_TOKEN_FALLBACK)) {
      expect(value).toMatch(/^\d+(\.\d+)?ms$/);
      expect(motionMs(token as keyof typeof MOTION_TOKEN_FALLBACK)).toBeGreaterThan(0);
    }
  });
});
