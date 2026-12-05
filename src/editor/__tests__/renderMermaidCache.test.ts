import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  MERMAID_MAX_TEXT_SIZE,
  clearMermaidCache,
  renderMermaidSvg,
} from "../renderMermaid";

// 缓存/主题/失败重试用可控桩验证（真实渲染见 renderMermaid.test.ts）。

const mocks = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn(),
}));

vi.mock("mermaid", () => ({
  default: { initialize: mocks.initialize, render: mocks.render },
}));

function svgFor(source: string): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" data-source="${source.length}"></svg>`;
}

describe("mermaid 缓存与初始化（M3 S3）", () => {
  beforeEach(() => {
    clearMermaidCache();
    mocks.initialize.mockClear();
    mocks.render.mockReset();
    mocks.render.mockImplementation(async (_id: string, source: string) => ({
      svg: svgFor(source),
    }));
    document.documentElement.dataset.theme = "light";
  });

  it("同源命中缓存：渲染器只跑一次", async () => {
    const a = await renderMermaidSvg("flowchart LR\n  A --> B");
    const b = await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(a).toEqual(b);
    expect(mocks.render).toHaveBeenCalledTimes(1);
  });

  it("失败不入缓存：瞬时失败可重试", async () => {
    mocks.render
      .mockImplementationOnce(async () => {
        throw new Error("临时失败");
      })
      .mockImplementation(async (_id: string, source: string) => ({
        svg: svgFor(source),
      }));
    const first = await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(first.ok).toBe(false);
    const second = await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(second.ok).toBe(true);
    expect(mocks.render).toHaveBeenCalledTimes(2);
  });

  it("LRU 上限：超过 64 条后最久未用的条目被淘汰", async () => {
    for (let i = 0; i < 65; i++) {
      await renderMermaidSvg(`flowchart LR\n  A${i} --> B`);
    }
    expect(mocks.render).toHaveBeenCalledTimes(65);
    // 第 1 条已被淘汰，重渲染会再次调用渲染器
    await renderMermaidSvg("flowchart LR\n  A0 --> B");
    expect(mocks.render).toHaveBeenCalledTimes(66);
    // 最近一条仍在缓存
    await renderMermaidSvg("flowchart LR\n  A64 --> B");
    expect(mocks.render).toHaveBeenCalledTimes(66);
  });

  it("clearMermaidCache 后重新渲染", async () => {
    await renderMermaidSvg("flowchart LR\n  A --> B");
    clearMermaidCache();
    await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(mocks.render).toHaveBeenCalledTimes(2);
  });

  it("initialize 显式写入 maxTextSize / 安全级别 / 主题", async () => {
    await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(mocks.initialize).toHaveBeenCalledTimes(1);
    const config = mocks.initialize.mock.calls[0][0] as Record<string, unknown>;
    expect(config.maxTextSize).toBe(MERMAID_MAX_TEXT_SIZE);
    expect(config.securityLevel).toBe("strict");
    expect(config.startOnLoad).toBe(false);
    expect(config.theme).toBe("base");
    expect(config.themeVariables).toBeTruthy();
    expect(config.secure).toContain("securityLevel");

    document.documentElement.dataset.theme = "dark";
    await renderMermaidSvg("flowchart LR\n  A --> B");
    expect(mocks.initialize).toHaveBeenCalledTimes(2);
    const dark = mocks.initialize.mock.calls[1][0] as Record<string, unknown>;
    expect(dark.theme).toBe("base");
    // 主题进缓存键：深色不命中浅色条目
    expect(mocks.render).toHaveBeenCalledTimes(2);
  });

  it("前置拦截的源码不进入渲染器", async () => {
    const r = await renderMermaidSvg(
      "%%{init: {'securityLevel':'loose'}}%%\nflowchart LR\n  A --> B",
    );
    expect(r.ok).toBe(false);
    expect(mocks.render).not.toHaveBeenCalled();
    expect(mocks.initialize).not.toHaveBeenCalled();
  });
});
