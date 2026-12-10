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

import type { CommandDescriptor } from "../ipc/bindings/CommandDescriptor";

/**
 * 面板不展示的命令：缺必填参数、只能从它们各自的上下文触发。
 * 与 `App.tsx` 的 `runCommand` 分支一一对应（那里保留执行能力，供其它入口调用）。
 */
export const PALETTE_HIDDEN_IDS: ReadonlySet<string> = new Set([
  "folder.create", // 侧栏「排序与更多 › 新建文件夹…」
  "links.rewrite", // doc.rename / doc.move 的内核步骤
  "view.state", // ViewPane 列宽/排序落盘
  "view.addRow", // 视图工具条「＋ 新建行」
  "export.typst", // 调试/黄金样例，无用户入口
  "property.set", // 属性面板单键写回
  // v0.11.4：doc.delete 的必填参数（path + expectedHash）面板给不出，runCommand 也没有
  // 专属分支——落到兜底只会弹「需要在对应位置操作（需要参数：path、expectedHash）」。
  // ADR-0037 声明的「⌘K 命令面板」入口因此是死入口；正确入口是文件行右键菜单。
  "doc.delete",
]);

/**
 * 标 internal 但**保留在面板主区**的命令：它们是宿主 UI 意图且有快捷键，
 * 藏起来会连带藏掉 ⌘O / ⌘P / ⌘S / ⌘⇧B 的发现入口。
 */
export const HOST_UI_INTERNAL: ReadonlySet<string> = new Set([
  "app.openSettings",
  "app.openVault",
  "doc.openQuickly",
  "doc.save",
  "panel.toggleBacklinks",
]);

/**
 * 有必填参数、但 `runCommand` 有专属分支（弹对话框 / 用当前上下文补齐）因而**可以**
 * 从面板触发的命令。
 *
 * 导出供门禁核对：`scripts/check-doc-sync.sh` 规则 26 断言「注册表里每条有必填参数的
 * 命令，都必须出现在 `PALETTE_HIDDEN_IDS` / `PALETTE_DIALOG_IDS` / `HOST_UI_INTERNAL`
 * 三者之一」——新增带必填参数的命令若忘了归类，门禁会红。这比「从 descriptor 推导
 * `params.some(p => p.required)` 就隐藏」更准确：`doc.create` / `doc.rename` / `doc.move`
 * / `view.create` / `export.docx` 都有必填参数，却都能由面板弹对话框补齐。
 */
export const PALETTE_DIALOG_IDS: ReadonlySet<string> = new Set([
  "app.openVault", // 打开文件夹…（系统对话框）
  "search.fullText", // ⌘⇧F 全库检索面板
  "doc.create", // 新建文档对话框
  "doc.rename", // 重命名对话框
  "doc.move", // 移动对话框
  "doc.reload", // 用当前选中文档
  "block.freeze", // 编辑器上下文
  "block.copyLink", // 编辑器上下文
  "link.insert", // 编辑器上下文
  "export.docx", // 导出浮层
  "export.pdf", // 导出浮层
  "view.create", // 新建视图对话框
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

/** 过滤掉面板不该展示的命令。 */
export function paletteCommands(commands: readonly CommandDescriptor[]): CommandDescriptor[] {
  return commands.filter((c) => !PALETTE_HIDDEN_IDS.has(c.id));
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
