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

/**
 * 拆分文件树搜索词（M2 S4，spec §3.2）：
 * - `all:` 前缀 → 全库；
 * - `tag:<值>` 段 → `tags`（multi_select）精确成员判断（区分大小写）；
 *   多个 `tag:` 为 AND。空值 `tag:` 忽略。
 * - 其余按文件名/路径过滤（大小写不敏感；`~` 子序列；`-` 取反）。
 */
export function parseSearchQuery(rawQuery: string): {
  all: boolean;
  tags: string[];
  terms: { neg: boolean; raw: string }[];
} {
  let rest = (rawQuery ?? "").trim();
  let all = false;
  if (rest.toLowerCase().startsWith("all:")) {
    all = true;
    rest = rest.slice(4).trim();
  }
  const tags: string[] = [];
  const terms: { neg: boolean; raw: string }[] = [];
  for (const t of rest.split(/\s+/).filter(Boolean)) {
    // 仅正向 `tag:<值>` 提取（spec §3.2）；`-tag:x` 不是标签语法，按取反文件名词处理
    if (t.startsWith("tag:")) {
      const value = t.slice(4);
      if (value.length > 0) tags.push(value);
      continue;
    }
    const neg = t.startsWith("-") && t.length > 1;
    const body = neg ? t.slice(1) : t;
    if (body.length > 0) terms.push({ neg, raw: body });
  }
  return { all, tags, terms };
}

/** 当前文件夹（可选递归）的文件清单；搜索按 basename/路径，`all:` 搜全库。
 *  `tag:<值>` 精确匹配 `tags` 成员（区分大小写），与文件名过滤 AND。 */
export function filesInFolder(
  entries: FileEntry[],
  folder: string,
  options: FileListOptions = {},
): FileEntry[] {
  const { all, tags, terms } = parseSearchQuery(options.query ?? "");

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
    // `tag:` 段：精确成员判断，区分大小写（spec §3.2）
    for (const tag of tags) {
      if (!(entry.tags ?? []).includes(tag)) return false;
    }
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
