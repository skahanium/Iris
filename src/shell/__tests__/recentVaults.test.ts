import { describe, expect, it, beforeEach, vi } from "vitest";
import {
  forgetVault,
  loadRecentVaults,
  rememberVault,
  recentLabel,
  RECENT_VAULTS_KEY,
  RECENT_VAULTS_MAX,
} from "../recentVaults";

beforeEach(() => {
  localStorage.clear();
});

describe("recentVaults", () => {
  it("空 localStorage 返回空列表", () => {
    expect(loadRecentVaults()).toEqual([]);
  });

  it("JSON 损坏回退空列表", () => {
    localStorage.setItem(RECENT_VAULTS_KEY, "not json");
    expect(loadRecentVaults()).toEqual([]);
  });

  it("非数组 JSON 回退空列表", () => {
    localStorage.setItem(RECENT_VAULTS_KEY, '{"foo":1}');
    expect(loadRecentVaults()).toEqual([]);
  });

  it("过滤无效条目（缺 path/name/openedAt）", () => {
    localStorage.setItem(
      RECENT_VAULTS_KEY,
      JSON.stringify([
        { path: "/a", name: "A", openedAt: 100 },
        { path: "", name: "B", openedAt: 200 },
        { path: "/c", name: "", openedAt: 300 },
        { path: "/d", name: "D", openedAt: "bad" },
        { path: "/e", name: "E", openedAt: Infinity },
      ]),
    );
    expect(loadRecentVaults()).toEqual([{ path: "/a", name: "A", openedAt: 100 }]);
  });

  it("rememberVault 写入并返回列表", () => {
    const result = rememberVault("/vault", "MyVault");
    expect(result).toHaveLength(1);
    expect(result[0].path).toBe("/vault");
    expect(result[0].name).toBe("MyVault");
    // localStorage 已写入
    const stored = JSON.parse(localStorage.getItem(RECENT_VAULTS_KEY)!);
    expect(stored).toHaveLength(1);
  });

  it("去重（后出现者为准）", () => {
    localStorage.setItem(
      RECENT_VAULTS_KEY,
      JSON.stringify([
        { path: "/a", name: "Old", openedAt: 100 },
        { path: "/a", name: "New", openedAt: 200 },
      ]),
    );
    const result = loadRecentVaults();
    expect(result).toHaveLength(1);
    expect(result[0].name).toBe("New");
  });

  it("按时间倒序，截到上限", () => {
    const items = Array.from({ length: RECENT_VAULTS_MAX + 3 }, (_, i) => ({
      path: `/v${i}`,
      name: `V${i}`,
      openedAt: i * 100,
    }));
    localStorage.setItem(RECENT_VAULTS_KEY, JSON.stringify(items));
    const result = loadRecentVaults();
    expect(result).toHaveLength(RECENT_VAULTS_MAX);
    // 最新的在前
    expect(result[0].path).toBe(`/v${RECENT_VAULTS_MAX + 2}`);
  });

  it("forgetVault 移除指定项，保留顺序与其它条目", () => {
    localStorage.setItem(
      RECENT_VAULTS_KEY,
      JSON.stringify([
        { path: "/a", name: "A", openedAt: 300 },
        { path: "/b", name: "B", openedAt: 200 },
        { path: "/c", name: "C", openedAt: 100 },
      ]),
    );
    const result = forgetVault("/b");
    expect(result.map((item) => item.path)).toEqual(["/a", "/c"]);
    expect(loadRecentVaults().map((item) => item.path)).toEqual(["/a", "/c"]);
  });

  it("forgetVault 未知路径无副作用，上限保持", () => {
    const items = Array.from({ length: RECENT_VAULTS_MAX }, (_, i) => ({
      path: `/v${i}`,
      name: `V${i}`,
      openedAt: (i + 1) * 100,
    }));
    localStorage.setItem(RECENT_VAULTS_KEY, JSON.stringify(items));
    const before = loadRecentVaults();
    const result = forgetVault("/missing");
    expect(result).toEqual(before);
    expect(result).toHaveLength(RECENT_VAULTS_MAX);
  });

  it("forgetVault 写入失败时仍返回过滤后的列表", () => {
    localStorage.setItem(
      RECENT_VAULTS_KEY,
      JSON.stringify([
        { path: "/a", name: "A", openedAt: 200 },
        { path: "/b", name: "B", openedAt: 100 },
      ]),
    );
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota");
    });
    try {
      expect(forgetVault("/a").map((item) => item.path)).toEqual(["/b"]);
    } finally {
      spy.mockRestore();
    }
  });

  it("recentLabel：今天/昨天/MM-DD/YYYY-MM-DD", () => {
    const now = new Date("2026-12-10T12:00:00").getTime();
    expect(recentLabel(now, now)).toBe("今天");
    expect(recentLabel(now - 86400000, now)).toBe("昨天");
    expect(recentLabel(new Date("2026-06-15").getTime(), now)).toBe("06-15");
    expect(recentLabel(new Date("2025-06-15").getTime(), now)).toBe("2025-06-15");
  });
});
