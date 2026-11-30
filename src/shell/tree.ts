// S5/v0.2.3：双栏文件浏览器纯逻辑。
// 数据源是 `file_list` 的只读清单（md + 常见附件 + 文件夹）；不是 documents 表。

import type { FileEntry } from "../ipc/bindings/FileEntry";
import { isSubsequence } from "./fuzzy";

export type FolderSort = "name" | "count";
export type FileSort = "kind" | "name" | "size" | "mtime";

export interface TreeOptions {
  folderSort?: FolderSort;
  folderReverse?: boolean;
}

export interface FileListOptions {
  /** 包含当前文件夹子目录下的文件（眼睛按钮）。 */
  recursive?: boolean;
  /** 文件名搜索；`all:` 前缀搜索全库。 */
  query?: string;
  sort?: FileSort;
  reverse?: boolean;
}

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

/** 按 `/` 分组为文件夹树；`folders` 用于补出空目录。 */
export function buildFolderTree(
  entries: FileEntry[],
  folders: string[] = [],
  options: TreeOptions = {},
): FolderNode {
  const root: FolderNode = {
    name: "",
    path: "",
    children: [],
    mdCount: 0,
    attachmentCount: 0,
  };
  const ensureNode = (segments: string[]): FolderNode => {
    let node = root;
    let acc = "";
    for (const seg of segments) {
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
    return node;
  };

  for (const path of folders) {
    if (!path) continue;
    ensureNode(path.split("/"));
  }
  for (const entry of entries) {
    const segments = entry.rel_path.split("/");
    const node = ensureNode(segments.slice(0, -1));
    if (entry.kind === "md") node.mdCount += 1;
    else node.attachmentCount += 1;
  }
  countUp(root);
  sortTree(root, options);
  return root;
}

function countUp(node: FolderNode): void {
  for (const child of node.children) {
    countUp(child);
    node.mdCount += child.mdCount;
    node.attachmentCount += child.attachmentCount;
  }
}

function sortTree(node: FolderNode, options: TreeOptions): void {
  const byName = (a: FolderNode, b: FolderNode) =>
    a.name < b.name ? -1 : a.name > b.name ? 1 : 0;
  node.children.sort((a, b) => {
    let cmp = 0;
    if (options.folderSort === "count") {
      cmp =
        b.mdCount + b.attachmentCount - (a.mdCount + a.attachmentCount);
    }
    if (cmp === 0) cmp = byName(a, b);
    return options.folderReverse ? -cmp : cmp;
  });
  for (const c of node.children) sortTree(c, options);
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

function entryMtime(entry: FileEntry): number {
  return (entry as FileEntry & { mtime_ms?: number }).mtime_ms ?? 0;
}

function parentOf(relPath: string): string {
  const idx = relPath.lastIndexOf("/");
  return idx < 0 ? "" : relPath.slice(0, idx);
}

/** 当前文件夹（可选递归）的文件清单；搜索按 basename/路径，`all:` 搜全库。 */
export function filesInFolder(
  entries: FileEntry[],
  folder: string,
  options: FileListOptions = {},
): FileEntry[] {
  let rawQuery = (options.query ?? "").trim();
  let all = false;
  if (rawQuery.toLowerCase().startsWith("all:")) {
    all = true;
    rawQuery = rawQuery.slice(4).trim();
  }
  const terms = rawQuery
    .split(/\s+/)
    .filter(Boolean)
    .map((t) => ({ neg: t.startsWith("-") && t.length > 1, raw: t.replace(/^-/, "") }));

  const matchTerm = (entry: FileEntry, term: string): boolean => {
    const hay = `${fileTitle(entry.rel_path)} ${entry.rel_path}`
      .normalize("NFC")
      .toLowerCase();
    const needle = term.normalize("NFC").toLowerCase();
    if (needle.startsWith("~")) {
      return isSubsequence(needle.slice(1), hay);
    }
    return hay.includes(needle);
  };

  const filtered = entries.filter((entry) => {
    const parent = parentOf(entry.rel_path);
    const inScope = all
      ? true
      : options.recursive
        ? folder === ""
          ? true
          : parent === folder || parent.startsWith(`${folder}/`)
        : parent === folder;
    if (!inScope) return false;
    for (const term of terms) {
      if (term.neg) {
        if (matchTerm(entry, term.raw)) return false;
      } else if (!matchTerm(entry, term.raw)) {
        return false;
      }
    }
    return true;
  });

  const sorted = [...filtered];
  sorted.sort((a, b) => {
    const sort = options.sort ?? "kind";
    let cmp: number;
    if (sort === "kind") {
      cmp = a.kind === b.kind ? 0 : a.kind === "md" ? -1 : 1;
      if (cmp === 0) cmp = a.rel_path.localeCompare(b.rel_path);
    } else if (sort === "size") {
      cmp = a.size - b.size;
    } else if (sort === "mtime") {
      cmp = entryMtime(a) - entryMtime(b);
    } else {
      cmp = fileTitle(a.rel_path).localeCompare(fileTitle(b.rel_path));
      if (cmp === 0) cmp = a.rel_path.localeCompare(b.rel_path);
    }
    return options.reverse ? -cmp : cmp;
  });
  return sorted;
}

/** 收集全部文件夹路径（用于全部展开/折叠与持久化剪枝）。 */
export function collectFolderPaths(root: FolderNode): Set<string> {
  const out = new Set<string>();
  const visit = (node: FolderNode) => {
    for (const child of node.children) {
      out.add(child.path);
      visit(child);
    }
  };
  visit(root);
  return out;
}

export function findNode(node: FolderNode, path: string): FolderNode | null {
  if (node.path === path) return node;
  for (const child of node.children) {
    if (path === child.path || path.startsWith(`${child.path}/`)) {
      return findNode(child, path);
    }
  }
  return null;
}

/** 文件面板标题：根用库名，子目录用最后一段。 */
export function folderTitle(path: string, rootName: string): string {
  if (!path) return rootName;
  return path.slice(path.lastIndexOf("/") + 1);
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
