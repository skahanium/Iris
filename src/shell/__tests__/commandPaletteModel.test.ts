import { describe, expect, it } from "vitest";
import registrySrc from "../../../crates/iris-core/src/commands.rs?raw";
import type { CommandDescriptor } from "../../ipc/bindings/CommandDescriptor";
import {
  groupCommands,
  isInternalCommand,
  paletteCommands,
  PALETTE_DIALOG_IDS,
  PALETTE_HIDDEN_IDS,
  HOST_UI_INTERNAL,
} from "../commandPaletteModel";

function cmd(
  id: string,
  visibility: "public" | "internal" = "public",
  origin: "host" | "plugin" = "host",
): CommandDescriptor {
  return {
    id,
    title: id,
    description: "",
    visibility,
    origin,
    milestone: "test",
    shortcut: null,
    when: null,
    params: [],
    cancelable: false, long_running: false,
  };
}

describe("命令面板模型（v0.10.2）", () => {
  it("隐藏 8 条缺参数的死入口（它们各有正确位置）", () => {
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
      // v0.15.0：doc.saveAsset 的必填参数（doc / ext / data）只能由编辑器粘贴上下文补齐。
      cmd("doc.saveAsset"),
      cmd("doc.create"),
    ];
    const shown = paletteCommands(all).map((c) => c.id);
    expect(shown).toEqual(["doc.create"]);
  });

  // v0.11.19（ADR-0038）：这 11 条不是死入口，而是各有更直接的常驻入口（设置齿轮 /
  // 文件行菜单 / 统一搜索 / 顶栏开关 / 侧栏视图分区 / 右缘导出按钮）——面板里再列一份
  // 只是重复。注册表 ID / 参数 / 可见性不动，只砍面板可见性。
  it("入口收敛：11 条各有常驻入口的命令砍出面板（v0.11.19）", () => {
    const pruned = [
      "app.about",
      "app.openSettings",
      "doc.save",
      "doc.rename",
      "doc.move",
      "doc.openQuickly",
      "search.fullText",
      "panel.toggleBacklinks",
      "view.create",
      "export.docx",
      "export.pdf",
      // M6-8B 宿主管理面（入口是设置页）
      "app.pluginList",
      "app.pluginSetEnabled",
      "app.pluginGrant",
      "app.pluginRevoke",
    ];
    for (const id of pruned) expect(PALETTE_HIDDEN_IDS.has(id), id).toBe(true);
    expect(PALETTE_HIDDEN_IDS.size).toBe(8 + pruned.length);
    expect(paletteCommands(pruned.map((id) => cmd(id)))).toEqual([]);
    // 真正的命令型动作（无常驻专属 UI）仍在面板里
    const kept = [
      "app.openVault",
      "doc.create",
      "doc.reload",
      "editor.focusMode",
      "link.insert",
      "table.addRow",
    ];
    expect(paletteCommands(kept.map((id) => cmd(id))).map((c) => c.id)).toEqual(kept);
  });

  it("三个归类集合互不重叠，内容即当前的分类画像", () => {
    expect([...HOST_UI_INTERNAL]).toEqual(["app.openVault"]);
    expect([...PALETTE_DIALOG_IDS].sort()).toEqual(
      [
        "app.openVault",
        "block.copyLink",
        "block.freeze",
        "doc.create",
        "doc.reload",
        "link.insert",
      ].sort(),
    );
    for (const id of PALETTE_HIDDEN_IDS) {
      expect(PALETTE_DIALOG_IDS.has(id), id).toBe(false);
      expect(HOST_UI_INTERNAL.has(id), id).toBe(false);
    }
  });

  it("宿主 UI 意图的 internal 命令留在主区，其余收进内部组", () => {
    expect(isInternalCommand(cmd("app.openVault", "internal"))).toBe(false);
    expect(isInternalCommand(cmd("index.rebuild", "internal"))).toBe(true);
    expect(isInternalCommand(cmd("doc.create", "public"))).toBe(false);
  });

  it("插件命令（origin = plugin）不进 ⌘K 面板，宿主命令照常展示", () => {
    const shown = paletteCommands([
      cmd("doc.create"),
      cmd("com.example.plugin.hello", "public", "plugin"),
      cmd("com.example.plugin.export", "public", "plugin"),
      cmd("doc.save"),
    ]).map((c) => c.id);
    expect(shown).toEqual(["doc.create"]);
  });

  it("按命名空间分组，内部组排最后且合并为一组；砍出面板的命令不进任何组", () => {
    const groups = groupCommands(
      paletteCommands([
        cmd("index.rebuild", "internal"),
        cmd("doc.create"),
        cmd("app.about"), // v0.11.19 起砍出面板
        cmd("table.deleteRow"),
        cmd("doc.save", "internal"), // v0.11.19 起砍出面板
        cmd("app.openVault", "internal"),
      ]),
    );
    expect(groups.map((g) => g.label)).toEqual(["应用", "文档", "表格", "内部"]);
    const internal = groups.at(-1)!;
    expect(internal.internal).toBe(true);
    expect(internal.items.map((c) => c.id)).toEqual(["index.rebuild"]);
    // 宿主 UI 的 app.openVault 归应用组而不是内部组
    expect(groups[0].items.map((c) => c.id)).toEqual(["app.openVault"]);
  });

  it("groupCommands 对原始清单仍按命名空间分组（PALETTE_HIDDEN_IDS 不被丢弃）", () => {
    const groups = groupCommands([
      cmd("doc.save"), // 面板隐藏，但原始清单要留在「文档」组
      cmd("index.rebuild", "internal"),
      cmd("app.about"), // 面板隐藏，但原始清单要留在「应用」组
      cmd("doc.create"),
    ]);
    expect(groups.map((g) => g.label)).toEqual(["应用", "文档", "内部"]);
    expect(groups[0].items.map((c) => c.id)).toEqual(["app.about"]);
    expect(groups[1].items.map((c) => c.id)).toEqual(["doc.save", "doc.create"]);
    expect(groups[2].items.map((c) => c.id)).toEqual(["index.rebuild"]);
    expect(groups[2].internal).toBe(true);
  });

  it("未登记的命名空间不丢（未来功能域按字母序追加）", () => {
    const groups = groupCommands([cmd("future.doThing"), cmd("app.openVault")]);
    expect(groups.map((g) => g.key)).toEqual(["app", "future"]);
  });
});

/**
 * 原 `check-doc-sync.sh` 规则 26（v0.12.21 大清理迁入 TS 单测，ADR-0054）：
 * 「注册表里每条有必填参数的命令，必须出现在 PALETTE_HIDDEN_IDS / PALETTE_DIALOG_IDS /
 * HOST_UI_INTERNAL 三者之一」+「归类集合里不得有注册表不存在的命令（清单腐化）」。
 * 注册表用 `?raw` 读源码（src 内禁 node:*，见 boundaries R2）。
 */
describe("命令面板必填参数归类（规则 26）", () => {
  const bodies = [...registrySrc.matchAll(/CommandDescriptor\s*\{([\s\S]*?)\n\s*\}/g)].map(
    (m) => m[1],
  );
  const registryIds = bodies
    .map((b) => b.match(/id:\s*"([^"]+)"/)?.[1])
    .filter((id): id is string => Boolean(id));
  const required = bodies
    .map((body) => {
      const id = body.match(/id:\s*"([^"]+)"/)?.[1];
      const req = [...body.matchAll(/param\("([^"]+)",\s*"[^"]*",\s*(true|false)\)/g)]
        .filter((p) => p[2] === "true")
        .map((p) => p[1]);
      return { id, req };
    })
    .filter((x): x is { id: string; req: string[] } => Boolean(x.id) && x.req.length > 0);

  it("解析非空（正则失效即红，避免断言空转）", () => {
    expect(registryIds.length).toBeGreaterThan(0);
    expect(required.length).toBeGreaterThan(0);
  });

  it("注册表里每条有必填参数的命令都已归类", () => {
    const classified = new Set([
      ...PALETTE_HIDDEN_IDS,
      ...PALETTE_DIALOG_IDS,
      ...HOST_UI_INTERNAL,
    ]);
    const missing = required.filter((x) => !classified.has(x.id));
    expect(
      missing.map((x) => `${x.id}（必填 ${x.req.join(", ")}）`),
      "未归类：面板会展示它但点了必报错——加入 PALETTE_HIDDEN_IDS 或 PALETTE_DIALOG_IDS",
    ).toEqual([]);
  });

  it("三个归类集合里没有注册表不存在的命令（清单腐化）", () => {
    const known = new Set(registryIds);
    const stale = [
      ...PALETTE_HIDDEN_IDS,
      ...PALETTE_DIALOG_IDS,
      ...HOST_UI_INTERNAL,
    ].filter((id) => !known.has(id));
    expect(stale).toEqual([]);
  });
});
