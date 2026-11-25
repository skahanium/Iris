import type { DocMeta } from "../ipc/bindings/DocMeta";

export interface TreeNode {
  /** 显示名（文件夹段） */
  name: string;
  /** 文件夹的 vault 相对路径（"" = 根层） */
  path: string;
  children: TreeNode[];
  /** 直接属于该层的文档 */
  docs: DocMeta[];
}

export type TreeItem =
  | { kind: "folder"; node: TreeNode }
  | { kind: "doc"; doc: DocMeta };

/** 扁平 docs[] 按 `/` 分组为树。层内排序：文件夹在前（名称码点序），随后文档（保持内核排序）。 */
export function buildTree(docs: DocMeta[]): TreeNode {
  const root: TreeNode = { name: "", path: "", children: [], docs: [] };

  for (const doc of docs) {
    const segments = doc.rel_path.split("/");
    let node = root;
    let acc = "";
    for (const seg of segments.slice(0, -1)) {
      acc = acc ? `${acc}/${seg}` : seg;
      let child = node.children.find((c) => c.name === seg);
      if (!child) {
        child = { name: seg, path: acc, children: [], docs: [] };
        node.children.push(child);
      }
      node = child;
    }
    node.docs.push(doc);
  }

  sortTree(root);
  return root;
}

function sortTree(node: TreeNode) {
  node.children.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  for (const c of node.children) sortTree(c);
}

/** 展开集合下可见项的扁平序列（供键盘导航）。层内：子文件夹（含展开内容）在前，随后本层文档。 */
export function flattenTree(root: TreeNode, expanded: Set<string>): TreeItem[] {
  const out: TreeItem[] = [];
  const walk = (node: TreeNode) => {
    for (const child of node.children) {
      out.push({ kind: "folder", node: child });
      if (expanded.has(child.path)) walk(child);
    }
    for (const doc of node.docs) out.push({ kind: "doc", doc });
  };
  walk(root);
  return out;
}

/** 默认展开一级：根层文件夹全部展开，更深层折叠。 */
export function defaultExpanded(root: TreeNode): Set<string> {
  return new Set(root.children.map((c) => c.path));
}
