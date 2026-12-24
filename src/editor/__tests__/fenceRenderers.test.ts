import { describe, expect, it } from "vitest";
import {
  FENCE_RENDERERS,
  fenceRendererFor,
  loadFenceRendererRegistry,
  type FencePluginAdmission,
  type FenceRendererDef,
} from "../fenceRenderers";

describe("围栏渲染器注册表（spec §2.7.2 / v0.12.14）", () => {
  it("首批注册项是 mermaid 与 iris", () => {
    expect(FENCE_RENDERERS.map((d) => d.id)).toEqual(["mermaid", "iris"]);
    expect(FENCE_RENDERERS.every((d) => d.owner.kind === "host")).toBe(true);
    expect(
      FENCE_RENDERERS.every((d) => d.requires.includes("editor:decorate")),
    ).toBe(true);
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

  it("零插件贡献时，宿主加载器仍只准入两个内建项", () => {
    const loaded = loadFenceRendererRegistry([]);
    expect(loaded.refusals).toEqual([]);
    expect(loaded.renderers.map((d) => d.id)).toEqual(["mermaid", "iris"]);
  });

  it("插件贡献未获批能力或未启用时不进入注册表", () => {
    const contribution = pluginRenderer();
    const missing = loadFenceRendererRegistry(
      [contribution],
      admission(["com.example.plugin"], []),
    );
    expect(missing.renderers.map((d) => d.id)).toEqual(["mermaid", "iris"]);
    expect(missing.refusals).toMatchObject([
      {
        rendererId: "com.example.plugin.chart",
        pluginId: "com.example.plugin",
        reason: "capability_not_granted",
        missingCapabilities: ["editor:decorate"],
      },
    ]);
    expect(fenceRendererFor("chart", missing.renderers)).toBeNull();

    const disabled = loadFenceRendererRegistry(
      [contribution],
      admission([], [["com.example.plugin", ["editor:decorate"]]]),
    );
    expect(disabled.refusals[0]?.reason).toBe("plugin_disabled");
    expect(fenceRendererFor("chart", disabled.renderers)).toBeNull();
  });

  it("能力已授权且已启用的插件贡献经同一加载器进入注册表", () => {
    const loaded = loadFenceRendererRegistry(
      [pluginRenderer()],
      admission(["com.example.plugin"], [
        ["com.example.plugin", ["editor:decorate"]],
      ]),
    );
    expect(loaded.refusals).toEqual([]);
    expect(fenceRendererFor("  CHART  ", loaded.renderers)?.id).toBe(
      "com.example.plugin.chart",
    );
  });

  it("插件不能以重复 ID 或重叠的匹配范围遮蔽内建项", () => {
    const loaded = loadFenceRendererRegistry(
      [pluginRenderer({ info: "mermaid", match: "exact" })],
      admission(["com.example.plugin"], [
        ["com.example.plugin", ["editor:decorate"]],
      ]),
    );
    expect(loaded.refusals[0]?.reason).toBe("renderer_conflict");
    expect(fenceRendererFor("mermaid", loaded.renderers)?.id).toBe("mermaid");
  });

  it("贡献不能自证宿主身份，也不能用别人的命名空间", () => {
    const admitted = admission(["com.example.plugin"], [
      ["com.example.plugin", ["editor:decorate"]],
    ]);

    const impostor = loadFenceRendererRegistry(
      [pluginRenderer({ id: "com.example.plugin.chart", owner: { kind: "host" } })],
      admitted,
    );
    expect(impostor.renderers.map((d) => d.id)).toEqual(["mermaid", "iris"]);
    expect(impostor.refusals[0]?.reason).toBe("invalid_declaration");

    const foreign = loadFenceRendererRegistry(
      [pluginRenderer({ id: "com.other.chart" })],
      admitted,
    );
    expect(foreign.renderers.map((d) => d.id)).toEqual(["mermaid", "iris"]);
    expect(foreign.refusals[0]?.reason).toBe("id_not_namespaced");
    expect(fenceRendererFor("chart", foreign.renderers)).toBeNull();
  });

  it("已启用但未通过准入的插件渲染器被拒（not_admitted）", () => {
    const snapshot = admission(["com.example.plugin"], [
      ["com.example.plugin", ["editor:decorate"]],
    ]);
    const loaded = loadFenceRendererRegistry([pluginRenderer()], {
      ...snapshot,
      admittedPluginIds: [],
    });
    expect(loaded.renderers.map((d) => d.id)).toEqual(["mermaid", "iris"]);
    expect(loaded.refusals[0]?.reason).toBe("not_admitted");
  });

  it("空能力声明不能绕开能力校验", () => {
    const loaded = loadFenceRendererRegistry(
      [pluginRenderer({ requires: [] })],
      admission(["com.example.plugin"], [
        ["com.example.plugin", ["editor:decorate"]],
      ]),
    );
    expect(loaded.renderers.map((d) => d.id)).toEqual(["mermaid", "iris"]);
    expect(loaded.refusals[0]?.reason).toBe("invalid_declaration");
  });
});

function pluginRenderer(
  overrides: Partial<FenceRendererDef> = {},
): FenceRendererDef {
  return {
    id: "com.example.plugin.chart",
    info: "chart",
    match: "prefix",
    caseSensitive: false,
    owner: { kind: "plugin", pluginId: "com.example.plugin" },
    requires: ["editor:decorate"],
    ...overrides,
  };
}

function admission(
  enabledPluginIds: string[],
  grants: [string, FenceRendererDef["requires"]][],
): FencePluginAdmission {
  return {
    enabledPluginIds: [...enabledPluginIds],
    // 缺省：已启用的插件也已通过准入；需要「启用但未准入」的用例单独覆盖这个字段。
    admittedPluginIds: [...enabledPluginIds],
    // 绑定类型（PluginAdmission）用可变数组；这里复制一份，避免 readonly 不兼容。
    grants: grants.map(([pluginId, capabilities]) => ({
      pluginId,
      capabilities: [...capabilities],
    })),
    // M6-8G：声明快照的渲染器 / 插槽字段（本文件只测渲染器准入）。
    renderers: [],
    slots: [],
  };
}
