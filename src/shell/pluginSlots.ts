// 状态栏插槽贡献的准入筛选（M6-8G）。
//
// 契约（docs/plugins.md §6）：插槽**只由宿主命名**（`HOST_SLOTS`，首个 = 状态栏项）；
// 插件只贡献声明式描述，不决定布局。真正点击时的「现场准入」在内核（已启用、已准入、
// 已授权 `ui:slot`、贡献属该插件）；这里只做**呈现面**的过滤与排序，让不该出现的项
// 不占位：
//   - 插件必须同时出现在 `enabledPluginIds` 与 `admittedPluginIds`；
//   - 授权表里该插件必须含 `ui:slot`；
//   - `slot` 必须是宿主命名的插槽（目前只有 `statusbar`）。
// 顺序：同插槽多个贡献按 `pluginId` 再 `contributionId` 升序（与内核 `admission_snapshot`
// 相同口径；这里不依赖宿主排序，快照来源变化也不改变呈现顺序）。

import type { PluginAdmission } from "../ipc/bindings/PluginAdmission";
import type { PluginSlotDecl } from "../ipc/bindings/PluginSlotDecl";

/** 宿主命名过的插槽（`crates/iris-core/src/plugin/mod.rs` 的 `HOST_SLOTS`）。 */
export const HOST_SLOTS = ["statusbar"] as const;
export type HostSlotName = (typeof HOST_SLOTS)[number];

/**
 * 状态栏要渲染的一条插件插槽贡献。`icon` 是 manifest 的 token 字符串（可能为 null）；
 * token → 图标的映射在 StatusBar（属于宿主呈现）。
 */
export type StatusBarSlot = Pick<
  PluginSlotDecl,
  "pluginId" | "contributionId" | "label" | "icon"
>;

/** 一条插槽贡献是否可呈现：启用 ∩ 已准入 ∩ 已授 `ui:slot`。 */
function slotAdmissible(admission: PluginAdmission, decl: PluginSlotDecl): boolean {
  const pluginId = decl.pluginId.trim();
  if (!pluginId) return false;
  const enabled = admission.enabledPluginIds.some((id) => id.trim() === pluginId);
  if (!enabled) return false;
  const admitted = admission.admittedPluginIds.some((id) => id.trim() === pluginId);
  if (!admitted) return false;
  const grant = admission.grants.find((g) => g.pluginId.trim() === pluginId);
  return grant !== undefined && grant.capabilities.includes("ui:slot");
}

/**
 * 从内核准入快照取出状态栏项：过滤 + 按 `pluginId` → `contributionId` 升序。
 * 快照是内核给的；这里仍按规范形式（trim）比对，空白差异不造成「看起来已授权却不显示」。
 */
export function statusBarSlotsFromAdmission(admission: PluginAdmission): StatusBarSlot[] {
  const slots = (admission.slots ?? [])
    .filter((decl) => decl.slot === "statusbar" && slotAdmissible(admission, decl))
    .map((decl) => ({
      pluginId: decl.pluginId.trim(),
      contributionId: decl.contributionId.trim(),
      label: decl.label,
      icon: decl.icon,
    }));
  // 与内核 `admission_snapshot` 的 `sort_by` 同口径：按码位比（不用 localeCompare，
  // 否则不同运行环境的排序不同，呈现顺序会随系统语言漂移）。
  slots.sort((a, b) => {
    if (a.pluginId !== b.pluginId) return a.pluginId < b.pluginId ? -1 : 1;
    if (a.contributionId !== b.contributionId) {
      return a.contributionId < b.contributionId ? -1 : 1;
    }
    return 0;
  });
  return slots;
}
