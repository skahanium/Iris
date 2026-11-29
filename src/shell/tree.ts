// S5：双栏文件浏览器纯逻辑 —— 文件夹树（含计数/焦点模式）与当前文件夹清单。
// 数据源是 `file_list` 的只读清单（md + 常见附件），不是 documents 表。

import type { FileEntry } from "../ipc/bindings/FileEntry";

export interface FolderNode {
  /** 显示名（路径段） */
  name: string;
  /** vault 相对路径（"" = 根层） */
  path: string;
  children: FolderNode[];
  /** 递归 md 数（设计屏「笔记数」） */
  mdCount: number;
  /** 递归附件数 */
  attachmentCount: number;
}

export interface FlatRow {
  node: FolderNode;
  depth: number;
}

/** 按 `/` 分组为文件夹树；层内按名称码点序。 */
export function buildFolderTree(entries: FileEntry[]): FolderNode {
  const root: FolderNode = {
    name: "",
    path: "",
    children: [],
    mdCount: 0,
    attachmentCount: 0,
  };
  for (const entry of entries) {
    const segments = entry.rel_path.split("/");
    let node = root;
    let acc = "";
    for (const seg of segments.slice(0, -1)) {
      acc = acc ? `${acc}/${seg}` : seg;
      let child = node.children.find((c) => c.name === seg);
      if (!child) {
        child = {
          name: seg,
          path: acc,
          children: [],
          mdCount: 0,
          attachmentCount: 0,
        };
        node.children.push(child);
      }
      node = child;
    }
    if (entry.kind === "md") node.mdCount += 1;
    else node.attachmentCount += 1;
  }
  countUp(root);
  sortTree(root);
  return root;
}

function countUp(node: FolderNode): void {
  for (const child of node.children) {
    countUp(child);
    node.mdCount += child.mdCount;
    node.attachmentCount += child.attachmentCount;
  }
}

function sortTree(node: FolderNode): void {
  node.children.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  for (const c of node.children) sortTree(c);
}

/** 展开集合下可见的文件夹行（含根层伪行由调用方决定是否显示）。 */
export function flattenFolders(
  node: FolderNode,
  expanded: ReadonlySet<string>,
  depth = 0,
): FlatRow[] {
  const out: FlatRow[] = [];
  for (const child of node.children) {
    out.push({ node: child, depth });
    if (expanded.has(child.path)) {
      out.push(...flattenFolders(child, expanded, depth + 1));
    }
  }
  return out;
}

/** 当前文件夹的直接文件清单：md 在前、附件在后，各自按 NFC 路径序。 */
export function filesInFolder(entries: FileEntry[], folder: string): FileEntry[] {
  const direct = entries.filter((e) => {
    const idx = e.rel_path.lastIndexOf("/");
    return (idx < 0 ? "" : e.rel_path.slice(0, idx)) === folder;
  });
  return direct.sort((a, b) => {
    const kindDiff =
      a.kind === b.kind ? 0 : a.kind === "md" ? -1 : 1;
    if (kindDiff !== 0) return kindDiff;
    return a.rel_path < b.rel_path ? -1 : a.rel_path > b.rel_path ? 1 : 0;
  });
}

/** 文件显示名：md 去扩展名，附件保留全名（徽标另带扩展）。 */
export function fileTitle(relPath: string): string {
  const name = relPath.slice(relPath.lastIndexOf("/") + 1);
  return name.endsWith(".md") ? name.slice(0, -3) : name;
}

/** 附件格式徽标文字（小写扩展名；非附件返回空）。 */
export function fileBadge(entry: FileEntry): string {
  if (entry.kind !== "attachment") return "";
  const dot = entry.rel_path.lastIndexOf(".");
  return dot < 0 ? "" : entry.rel_path.slice(dot + 1).toLowerCase();
}
