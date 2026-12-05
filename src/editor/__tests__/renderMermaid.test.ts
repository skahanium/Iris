import { beforeEach, describe, expect, it } from "vitest";
import {
  MERMAID_MAX_TEXT_SIZE,
  clearMermaidCache,
  currentMermaidTheme,
  mermaidSourceRejection,
  renderMermaidSvg,
} from "../renderMermaid";

// 真实 mermaid 渲染（jsdom 的 SVG 度量桩见 src/testSetup.ts）。
// 守卫类断言全部走纯函数/入口前置路径，不依赖 mermaid 内部行为。

describe("mermaid 渲染封装（M3 S3）", () => {
  beforeEach(() => {
    clearMermaidCache();
    document.documentElement.dataset.theme = "light";
  });

  it("真实渲染：flowchart → SVG", async () => {
    const r = await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.svg.trimStart().startsWith("<svg")).toBe(true);
      expect(r.svg).toContain("flowchart");
    }
  });

  it("渲染失败显式（语法错误不落空图）", async () => {
    const r = await renderMermaidSvg("flowchart LR\n  A --\n");
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.message.length).toBeGreaterThan(0);
  });

  it("超长源码：入口拦截，绝不产出 mermaid 的静默占位图", async () => {
    const source = `flowchart LR\n  A --> B\n${"%% padding\n".repeat(6000)}`;
    expect(source.length).toBeGreaterThan(MERMAID_MAX_TEXT_SIZE);
    expect(mermaidSourceRejection(source)).toContain("超过上限");
    const r = await renderMermaidSvg(source);
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.message).toContain("超过上限");
  });

  it("长度边界：恰好等于上限不拦截", () => {
    const source = "a".repeat(MERMAID_MAX_TEXT_SIZE);
    expect(mermaidSourceRejection(source)).toBeNull();
    expect(mermaidSourceRejection("a".repeat(MERMAID_MAX_TEXT_SIZE + 1))).toContain(
      "超过上限",
    );
  });

  it("图内指令试图覆盖安全级别 → 显式拒绝", async () => {
    const cases = [
      "%%{init: {'securityLevel':'loose'}}%%\nflowchart LR\n  A --> B",
      '%%{init: {"securityLevel": "loose"}}%%\nflowchart LR\n  A --> B',
      "%%{initialize: {'securityLevel':'loose'}}%%\nflowchart LR\n  A --> B",
      "%%{init: {'secure': []}}%%\nflowchart LR\n  A --> B",
      "%%{init: {'startOnLoad': true}}%%\nflowchart LR\n  A --> B",
      "%%{init: {'maxTextSize': 10}}%%\nflowchart LR\n  A --> B",
      "%%{init: {'suppressErrorRendering': true}}%%\nflowchart LR\n  A --> B",
    ];
    for (const source of cases) {
      const rejected = mermaidSourceRejection(source);
      expect(rejected).not.toBeNull();
      const r = await renderMermaidSvg(source);
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.message).toContain("受保护配置");
    }
  });

  it("普通指令与注释不受影响", () => {
    expect(mermaidSourceRejection("%%{init: {'theme':'forest'}}%%\nflowchart LR")).toBeNull();
    expect(mermaidSourceRejection("%% 普通注释\nflowchart LR\n  A --> B")).toBeNull();
  });

  it("主题：深色用 dark 主题，且与浅色结果不串缓存", async () => {
    expect(currentMermaidTheme()).toBe("default");
    const light = await renderMermaidSvg("flowchart LR\n  A --> B");
    document.documentElement.dataset.theme = "dark";
    expect(currentMermaidTheme()).toBe("dark");
    const dark = await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(light.ok && dark.ok).toBe(true);
    if (light.ok && dark.ok) expect(dark.svg).not.toBe(light.svg);
  });
});
