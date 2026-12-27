// 命令面板的分组与可见性模型（v0.10.2，ADR-0034）。
//
// 为什么需要这一层：`command_list` 只按 `when` 谓词过滤，34 条命令里有 6 条
// 「点了必报错」——它们需要必填参数，面板给不出，于是把内核参数名抛给用户
// （「需要在对应位置操作（需要参数：name）」）。docs/commands.md:53 早已写下原则
// 「避免出现看似可用但执行报错」，但没有任何机制强制执行。
//
// 这里做三件事，全部是**外壳渲染策略**，不动 IPC 契约、不动内核 `when` 谓词：
//   1. 隐藏 6 条死入口（它们各有正确位置：侧栏菜单 / 属性面板 / 视图工具条）；
//   2. 按命令 ID 的命名空间分组（docs/commands.md 的功能域，零新增元数据）；
//   3. 把「宿主 UI 意图」之外的 internal 命令收进默认折叠的「内部」组——
//      其中 4 条（冻结块 / 重载 / 重建索引 / 校验索引）已有更好的入口。
//
// v0.11.19（ADR-0038）追加：**面板精简**。11 条命令不是死入口，而是各有更直接的常驻
// 入口（设置齿轮 / 文件行菜单 / 统一搜索 / 顶栏开关 / 侧栏视图分区 / 右缘导出按钮），
// 面板里再列一份只是重复——一并归入下方的隐藏集合。

import type { CommandDescriptor } from "../ipc/bindings/CommandDescriptor";

/**
 * 面板不展示的命令。两类：
 *   · 死入口——缺必填参数、只能从各自的上下文触发（v0.10.2 起的 7 条；v0.15.0 追加 `doc.saveAsset`）；
 *   · 入口收敛（v0.11.19，ADR-0038）——不是死入口，而是各有更直接的常驻入口。
 *     其中只有 `doc.openQuickly` 仍经命令层（它是返回宿主意图的命令；⌘P 与侧栏搜索
 *     入口走 `App.tsx` 的 `runCommand` 分支）。`search.fullText` 是「执行检索」的命令
 *     （必填 query）而非宿主意图：⌘⇧F 直接开浮层，检索在浮层里按 IPC 发起。
 *     其余几条的入口也不经命令层。注册表 ID / 参数 / 可见性一律不动。
 */
export const PALETTE_HIDDEN_IDS: ReadonlySet<string> = new Set([
  "folder.create", // 侧栏「排序与更多 › 新建文件夹…」
  "links.rewrite", // doc.rename / doc.move 的内核步骤
  "view.state", // ViewPane 列宽/排序落盘
  "view.addRow", // 视图工具条「＋ 新建行」
  "export.typst", // 调试/黄金样例，无用户入口
  "property.set", // 属性面板单键写回
  // v0.15.0（阶段 3）：粘贴剪贴板图片时由编辑器上下文调用（doc / ext / data 必填），
  // 面板给不出参数，也不该出现裸调入口。
  "doc.saveAsset",
  // v0.11.4：doc.delete 的必填参数（path + expectedHash）面板给不出，runCommand 也没有
  // 专属分支——落到兜底只会弹「需要在对应位置操作（需要参数：path、expectedHash）」。
  // ADR-0037 声明的「⌘K 命令面板」入口因此是死入口；正确入口是文件行右键菜单。
  "doc.delete",
  // —— v0.11.19（ADR-0038）：入口收敛 ——
  "app.about", // 设置面板「关于」页（版本 / 构建 / 平台）
  "app.openSettings", // 状态栏齿轮
  "doc.save", // 自动保存 + ⌘S
  "doc.rename", // 文件行 ⋯ 菜单「重命名…」
  "doc.move", // 文件行 ⋯ 菜单「移动…」
  "doc.openQuickly", // 统一搜索（⌘P / 侧栏搜索入口），仍经命令层
  "search.fullText", // 统一搜索内容区（⌘⇧F 别名，直接开浮层）
  "panel.toggleBacklinks", // 顶栏右栏开关 + ⌘⇧B
  "view.create", // 侧栏视图分区「＋ 新建视图」
  "export.docx", // 编辑区右缘悬浮导出按钮 → 导出浮层
  "export.pdf", // 同上（格式在导出浮层内选）
  // —— M6-8B 宿主管理面：入口是设置页的插件管理，不进 ⌘K（隐藏后不改面板内部命令计数）——
  "app.pluginList",
  "app.pluginSetEnabled",
  "app.pluginGrant",
  "app.pluginRevoke",
]);

/**
 * 标 internal 但**保留在面板主区**的命令：它们是宿主 UI 意图且有快捷键，
 * 藏起来会连带藏掉快捷键的发现入口。
 * v0.11.19 起 `app.openSettings` / `doc.save` / `doc.openQuickly` / `panel.toggleBacklinks`
 * 各有常驻入口、砍出面板（见上），只剩 `app.openVault`（⌘O）。
 */
export const HOST_UI_INTERNAL: ReadonlySet<string> = new Set(["app.openVault"]);

/**
 * 有必填参数、但 `runCommand` 有专属分支（弹对话框 / 用当前上下文补齐）因而**可以**
 * 从面板触发的命令。
 *
 * 导出供单测核对：`src/shell/__tests__/commandPaletteModel.test.ts` 的「命令面板必填参数
 * 归类（规则 26）」断言「注册表里每条有必填参数的命令，都必须出现在
 * `PALETTE_HIDDEN_IDS` / `PALETTE_DIALOG_IDS` / `HOST_UI_INTERNAL` 三者之一」——新增带
 * 必填参数的命令若忘了归类，`pnpm test` 会红（v0.12.21 起由 `xtask doc-check` 规则 26 迁来）。这比「从 descriptor 推导
 * `params.some(p => p.required)` 就隐藏」更准确：`doc.create` / `doc.reload` / `block.*` /
 * `link.insert` 都有必填参数，却都能由面板用当前上下文补齐（v0.11.19 前
 * `doc.rename` / `doc.move` / `view.create` / `export.*` / `search.fullText` 也在此列，
 * 随入口收敛移入 `PALETTE_HIDDEN_IDS`）。
 */
export const PALETTE_DIALOG_IDS: ReadonlySet<string> = new Set([
  "app.openVault", // 打开文件夹…（系统对话框）
  "doc.create", // 新建文档对话框
  "doc.reload", // 用当前选中文档
  "block.freeze", // 编辑器上下文
  "block.copyLink", // 编辑器上下文
  "link.insert", // 编辑器上下文
]);

/** 命名空间 → 中文分组名（顺序即渲染顺序）。 */
const GROUP_ORDER: readonly (readonly [string, string])[] = [
  ["app", "应用"],
  ["doc", "文档"],
  ["folder", "文件夹"],
  ["editor", "编辑器"],
  ["search", "检索"],
  ["view", "视图"],
  ["export", "导出"],
  ["table", "表格"],
  ["block", "块"],
  ["link", "链接"],
  ["panel", "面板"],
  ["index", "索引"],
];

export interface CommandGroup {
  key: string;
  label: string;
  /** 内部命令组：默认折叠，搜索时自动展开。 */
  internal: boolean;
  items: CommandDescriptor[];
}

function namespaceOf(id: string): string {
  const dot = id.indexOf(".");
  return dot < 0 ? id : id.slice(0, dot);
}

/**
 * 过滤掉面板不该展示的命令。
 *
 * 插件贡献的命令（`origin === "plugin"`）不进 ⌘K：它们加载后动态并入命令清单，但
 * manifest 只声明命令 ID，没有参数 schema 与用户可读的说明（descriptor 的 title /
 * description 是宿主兜底生成的），面板既给不出参数也无从判断是否可裸调——把死入口
 * 放回用户面前。它们的正式入口随 M6-8G 的声明式 UI 落地；在此之前外壳不展示。
 * 这是外壳展示策略，不改命令清单契约（`command_list` 仍包含它们）。
 */
export function paletteCommands(commands: readonly CommandDescriptor[]): CommandDescriptor[] {
  return commands.filter((c) => c.origin !== "plugin" && !PALETTE_HIDDEN_IDS.has(c.id));
}

/** 是否属于「内部」折叠组。 */
export function isInternalCommand(command: CommandDescriptor): boolean {
  return command.visibility === "internal" && !HOST_UI_INTERNAL.has(command.id);
}

/**
 * 分组：公共命令按命名空间分组，内部命令合并为一组排在末尾。
 * 保持注册表顺序（组内顺序 = 注册表顺序），不做相关性排序——面板是「找命令」，
 * 排序会让位置随状态漂移（S4 §4.3 的原判据保留）。
 */
export function groupCommands(commands: readonly CommandDescriptor[]): CommandGroup[] {
  const byNs = new Map<string, CommandDescriptor[]>();
  const internal: CommandDescriptor[] = [];
  for (const c of commands) {
    if (isInternalCommand(c)) {
      internal.push(c);
      continue;
    }
    const ns = namespaceOf(c.id);
    const list = byNs.get(ns);
    if (list) list.push(c);
    else byNs.set(ns, [c]);
  }
  const groups: CommandGroup[] = [];
  for (const [ns, label] of GROUP_ORDER) {
    const items = byNs.get(ns);
    if (items && items.length > 0) {
      groups.push({ key: ns, label, internal: false, items });
      byNs.delete(ns);
    }
  }
  // 未登记的命名空间（未来新增功能域）不丢：按字母序追加，避免「注册了但看不见」。
  for (const ns of [...byNs.keys()].sort()) {
    const items = byNs.get(ns)!;
    groups.push({ key: ns, label: ns, internal: false, items });
  }
  if (internal.length > 0) {
    groups.push({ key: "__internal", label: "内部", internal: true, items: internal });
  }
  return groups;
}
