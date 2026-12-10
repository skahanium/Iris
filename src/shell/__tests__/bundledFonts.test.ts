import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const h = vi.hoisted(() => ({
  resourceDir: vi.fn<() => Promise<string>>(),
  convertFileSrc: vi.fn((p: string) => `asset://localhost${p}`),
}));

vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: h.convertFileSrc }));
vi.mock("@tauri-apps/api/path", () => ({ resourceDir: h.resourceDir }));

/** 模块级 `started` 只跑一次，每个用例都要拿到新实例。 */
async function load() {
  vi.resetModules();
  return await import("../bundledFonts");
}

type Face = { family: string; source: string };

let added: Face[];
let loadBehavior: (family: string) => Promise<void>;

beforeEach(() => {
  added = [];
  h.resourceDir.mockReset();
  h.convertFileSrc.mockClear();
  loadBehavior = async () => {};

  class FakeFontFace {
    constructor(
      readonly family: string,
      readonly source: string,
    ) {}
    async load() {
      await loadBehavior(this.family);
      return this;
    }
  }
  vi.stubGlobal("FontFace", FakeFontFace);
  Object.defineProperty(document, "fonts", {
    configurable: true,
    value: { add: (face: Face) => added.push(face) },
  });
  vi.spyOn(console, "warn").mockImplementation(() => {});
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("随包字体注册（v0.11.4）", () => {
  it("解析资源目录的绝对路径并注册随包衬线字体", async () => {
    h.resourceDir.mockResolvedValue("/Applications/Iris.app/Contents/Resources");
    const { registerBundledFonts, BUNDLED_FONTS } = await load();

    await registerBundledFonts();

    expect(added.map((f) => f.family)).toEqual(BUNDLED_FONTS.map((f) => f.family));
    // 必须是**绝对路径**转出的 asset URL——相对路径会按进程 CWD 解析（打包后 404）。
    expect(h.convertFileSrc).toHaveBeenCalledWith(
      "/Applications/Iris.app/Contents/Resources/fonts/NotoSerifSC-VF.ttf",
    );
    expect(added.every((f) => f.source.includes("asset://localhost/Applications/"))).toBe(true);
    // 随包无衬线字体是**导出依赖**（typst-template.typ 的第二选择），屏内不注册：
    // spec §3.5「字体栈」写明「界面用系统字体栈……正文与标题用衬线」。
    expect(added.map((f) => f.family)).not.toContain("Noto Sans SC");
  });

  it("资源目录带尾斜杠时不产生双斜杠", async () => {
    h.resourceDir.mockResolvedValue("/R/");
    const { registerBundledFonts } = await load();

    await registerBundledFonts();

    expect(h.convertFileSrc).toHaveBeenCalledWith("/R/fonts/NotoSerifSC-VF.ttf");
  });

  it("非 Tauri 环境（resourceDir 抛错）静默返回，不阻塞启动", async () => {
    h.resourceDir.mockRejectedValue(new Error("not in tauri"));
    const { registerBundledFonts } = await load();

    await expect(registerBundledFonts()).resolves.toBeUndefined();
    expect(added).toEqual([]);
  });

  it("加载失败不抛进组件树，并给出可诊断的告警", async () => {
    h.resourceDir.mockResolvedValue("/R");
    loadBehavior = async () => {
      throw new Error("404");
    };
    const { registerBundledFonts } = await load();

    await expect(registerBundledFonts()).resolves.toBeUndefined();
    expect(added).toEqual([]);
    expect(console.warn).toHaveBeenCalled();
  });

  it("重复调用只注册一次", async () => {
    h.resourceDir.mockResolvedValue("/R");
    const { registerBundledFonts, BUNDLED_FONTS } = await load();

    await registerBundledFonts();
    await registerBundledFonts();

    expect(h.resourceDir).toHaveBeenCalledTimes(1);
    expect(added).toHaveLength(BUNDLED_FONTS.length);
  });
});
