import { afterEach, describe, expect, it } from "vitest";

import {
  isWindowsChrome,
  normalizePlatform,
  readPlatform,
} from "../platform";

afterEach(() => {
  delete document.documentElement.dataset.platform;
});

describe("platform 判据（ADR-0026）", () => {
  it("真机与回归 mock 的 platform 归一", () => {
    expect(normalizePlatform("windows-x86_64")).toBe("windows");
    expect(normalizePlatform("macos-aarch64")).toBe("macos");
    // 视觉回归的 mock 钉 darwin：必须归一到 macOS，否则 55 张基线会翻到 Windows 分支。
    expect(normalizePlatform("darwin")).toBe("macos");
  });

  it("未知与缺失值回退 macOS（保持既有形态）", () => {
    expect(normalizePlatform("linux-x86_64")).toBe("macos");
    expect(normalizePlatform(undefined)).toBe("macos");
    expect(normalizePlatform(null)).toBe("macos");
    expect(normalizePlatform(42)).toBe("macos");
  });

  it("readPlatform 优先读 documentElement.dataset.platform", () => {
    expect(readPlatform()).toBe("macos");
    document.documentElement.dataset.platform = "windows";
    expect(readPlatform()).toBe("windows");
    expect(isWindowsChrome()).toBe(true);
    document.documentElement.dataset.platform = "macos";
    expect(isWindowsChrome()).toBe(false);
  });

  it("dataset 为未知值时回退模块状态（macOS）", () => {
    document.documentElement.dataset.platform = "plan9";
    expect(readPlatform()).toBe("macos");
    expect(isWindowsChrome()).toBe(false);
  });
});
