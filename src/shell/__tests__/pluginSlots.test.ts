import { describe, expect, it } from "vitest";
import type { PluginAdmission } from "../../ipc/bindings/PluginAdmission";
import type { PluginSlotDecl } from "../../ipc/bindings/PluginSlotDecl";
import { HOST_SLOTS, statusBarSlotsFromAdmission } from "../pluginSlots";

function admission(over: Partial<PluginAdmission> = {}): PluginAdmission {
  return {
    enabledPluginIds: [],
    admittedPluginIds: [],
    grants: [],
    renderers: [],
    slots: [],
    ...over,
  };
}

function slot(over: Partial<PluginSlotDecl> = {}): PluginSlotDecl {
  return {
    pluginId: "com.example.alpha",
    contributionId: "com.example.alpha.item",
    slot: "statusbar",
    label: "项",
    icon: null,
    ...over,
  };
}

describe("statusBarSlotsFromAdmission", () => {
  it("宿主命名过状态栏插槽", () => {
    expect(HOST_SLOTS).toContain("statusbar");
  });

  it("只保留启用 ∩ 准入 ∩ 已授 ui:slot 的插槽项", () => {
    const alpha = slot();
    const disabled = slot({ pluginId: "com.example.disabled", contributionId: "com.example.disabled.x" });
    const notAdmitted = slot({ pluginId: "com.example.unadmitted", contributionId: "com.example.unadmitted.x" });
    const noGrant = slot({ pluginId: "com.example.nogrant", contributionId: "com.example.nogrant.x" });
    const wrongSlot = slot({ slot: "sidebar", contributionId: "com.example.alpha.side" });
    const out = statusBarSlotsFromAdmission(
      admission({
        enabledPluginIds: ["com.example.alpha", "com.example.unadmitted", "com.example.nogrant"],
        admittedPluginIds: ["com.example.alpha", "com.example.disabled", "com.example.nogrant"],
        grants: [
          { pluginId: "com.example.alpha", capabilities: ["ui:slot"] },
          { pluginId: "com.example.disabled", capabilities: ["ui:slot"] },
          { pluginId: "com.example.unadmitted", capabilities: ["ui:slot"] },
          { pluginId: "com.example.nogrant", capabilities: ["fs-read"] },
        ],
        slots: [alpha, disabled, notAdmitted, noGrant, wrongSlot],
      }),
    );
    expect(out.map((s) => s.contributionId)).toEqual(["com.example.alpha.item"]);
  });

  it("按 pluginId 再 contributionId 升序（不靠快照自带顺序）", () => {
    const out = statusBarSlotsFromAdmission(
      admission({
        enabledPluginIds: ["com.example.beta", "com.example.alpha"],
        admittedPluginIds: ["com.example.beta", "com.example.alpha"],
        grants: [
          { pluginId: "com.example.beta", capabilities: ["ui:slot"] },
          { pluginId: "com.example.alpha", capabilities: ["ui:slot"] },
        ],
        slots: [
          slot({ pluginId: "com.example.beta", contributionId: "com.example.beta.z", label: "Bz" }),
          slot({ pluginId: "com.example.alpha", contributionId: "com.example.alpha.z", label: "Az" }),
          slot({ pluginId: "com.example.beta", contributionId: "com.example.beta.a", label: "Ba" }),
          slot({ pluginId: "com.example.alpha", contributionId: "com.example.alpha.a", label: "Aa" }),
        ],
      }),
    );
    expect(out.map((s) => s.label)).toEqual(["Aa", "Az", "Ba", "Bz"]);
  });

  it("空快照与空 slots 得到空数组（零插件不占位）", () => {
    expect(statusBarSlotsFromAdmission(admission())).toEqual([]);
    expect(
      statusBarSlotsFromAdmission(
        admission({
          enabledPluginIds: ["p"],
          admittedPluginIds: ["p"],
          grants: [{ pluginId: "p", capabilities: ["ui:slot"] }],
          slots: [],
        }),
      ),
    ).toEqual([]);
  });

  it("空白 pluginId 的贡献不呈现；icon 原样透传（token → 图标由宿主映射）", () => {
    const out = statusBarSlotsFromAdmission(
      admission({
        enabledPluginIds: ["", "com.example.alpha"],
        admittedPluginIds: ["", "com.example.alpha"],
        grants: [{ pluginId: "com.example.alpha", capabilities: ["ui:slot"] }],
        slots: [
          slot({ pluginId: " ", contributionId: "com.example.x.blank", icon: "gear" }),
          slot({ icon: "info", label: "信息" }),
        ],
      }),
    );
    expect(out).toEqual([
      {
        pluginId: "com.example.alpha",
        contributionId: "com.example.alpha.item",
        label: "信息",
        icon: "info",
      },
    ]);
  });
});
