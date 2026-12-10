import { describe, expect, it } from "vitest";
import type { CommandDescriptor } from "../../ipc/bindings/CommandDescriptor";
import {
  groupCommands,
  isInternalCommand,
  paletteCommands,
  PALETTE_HIDDEN_IDS,
} from "../commandPaletteModel";

function cmd(
  id: string,
  visibility: "public" | "internal" = "public",
): CommandDescriptor {
  return {
    id,
    title: id,
    description: "",
    visibility,
    milestone: "test",
    shortcut: null,
    when: null,
    params: [],
    cancelable: false,
  };
}

describe("命令面板模型（v0.10.2）", () => {
  it("隐藏 7 条缺参数的死入口（它们各有正确位置）", () => {
    const all = [
      cmd("folder.create"),
      cmd("links.rewrite"),
      cmd("view.state"),
      cmd("view.addRow"),
      cmd("export.typst"),
      cmd("property.set"),
      // v0.11.4：doc.delete 的必填参数（path + expectedHash）面板给不出，runCommand 也
      // 没有专属分支——ADR-0037 声明的「⌘K 命令面板」入口此前是死入口。
      cmd("doc.delete"),
      cmd("doc.create"),
    ];
    const shown = paletteCommands(all).map((c) => c.id);
    expect(shown).toEqual(["doc.create"]);
    expect(PALETTE_HIDDEN_IDS.size).toBe(7);
  });

  it("宿主 UI 意图的 internal 命令留在主区，其余收进内部组", () => {
    expect(isInternalCommand(cmd("app.openSettings", "internal"))).toBe(false);
    expect(isInternalCommand(cmd("doc.save", "internal"))).toBe(false);
    expect(isInternalCommand(cmd("index.rebuild", "internal"))).toBe(true);
    expect(isInternalCommand(cmd("doc.create", "public"))).toBe(false);
  });

  it("按命名空间分组，内部组排最后且合并为一组", () => {
    const groups = groupCommands([
      cmd("index.rebuild", "internal"),
      cmd("doc.create"),
      cmd("app.about"),
      cmd("table.deleteRow"),
      cmd("doc.save", "internal"),
    ]);
    expect(groups.map((g) => g.label)).toEqual(["应用", "文档", "表格", "内部"]);
    const internal = groups.at(-1)!;
    expect(internal.internal).toBe(true);
    expect(internal.items.map((c) => c.id)).toEqual(["index.rebuild"]);
    // 宿主 UI 的 doc.save 归文档组而不是内部组
    expect(groups[1].items.map((c) => c.id)).toEqual(["doc.create", "doc.save"]);
  });

  it("未登记的命名空间不丢（未来功能域按字母序追加）", () => {
    const groups = groupCommands([cmd("future.doThing"), cmd("app.about")]);
    expect(groups.map((g) => g.key)).toEqual(["app", "future"]);
  });
});
