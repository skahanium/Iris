import { describe, expect, it } from "vitest";
import { buildTree, defaultExpanded, flattenTree } from "../tree";
import type { DocMeta } from "../../ipc/bindings/DocMeta";

const doc = (rel_path: string): DocMeta => ({
  rel_path,
  title: rel_path.split("/").pop()!.replace(/\.md$/, ""),
  size: 1,
  mtime_ms: 0,
});

describe("buildTree", () => {
  it("按 / 分组嵌套，根层文档保留在 root.docs", () => {
    const root = buildTree([
      doc("a.md"),
      doc("sub/x.md"),
      doc("sub/deep/y.md"),
    ]);
    expect(root.children.map((c) => c.name)).toEqual(["sub"]);
    expect(root.docs.map((d) => d.rel_path)).toEqual(["a.md"]);
    const sub = root.children[0];
    expect(sub.path).toBe("sub");
    expect(sub.docs.map((d) => d.rel_path)).toEqual(["sub/x.md"]);
    expect(sub.children.map((c) => c.path)).toEqual(["sub/deep"]);
  });

  it("层内文件夹在前并按名称排序", () => {
    const root = buildTree([
      doc("zeta.md"),
      doc("b/t.md"),
      doc("a/t.md"),
    ]);
    expect(root.children.map((c) => c.name)).toEqual(["a", "b"]);
    expect(root.docs.map((d) => d.rel_path)).toEqual(["zeta.md"]);
  });
});

describe("flattenTree", () => {
  it("默认展开一级：根层文件夹展开、深层折叠", () => {
    const root = buildTree([
      doc("a.md"),
      doc("sub/x.md"),
      doc("sub/deep/y.md"),
    ]);
    const expanded = defaultExpanded(root);
    expect([...expanded]).toEqual(["sub"]);
    const items = flattenTree(root, expanded);
    const kinds = items.map((i) =>
      i.kind === "folder" ? `f:${i.node.path}` : `d:${i.doc.rel_path}`,
    );
    // 折叠的子文件夹仍显示为条目，但其内容不展开
    expect(kinds).toEqual(["f:sub", "f:sub/deep", "d:sub/x.md", "d:a.md"]);
  });

  it("展开深层后子文件夹出现", () => {
    const root = buildTree([doc("sub/deep/y.md"), doc("sub/x.md")]);
    const expanded = new Set(["sub", "sub/deep"]);
    const kinds = flattenTree(root, expanded).map((i) =>
      i.kind === "folder" ? `f:${i.node.path}` : `d:${i.doc.rel_path}`,
    );
    expect(kinds).toEqual(["f:sub", "f:sub/deep", "d:sub/deep/y.md", "d:sub/x.md"]);
  });

  it("折叠后文档不出现", () => {
    const root = buildTree([doc("sub/x.md")]);
    const kinds = flattenTree(root, new Set()).map((i) =>
      i.kind === "folder" ? `f:${i.node.path}` : `d:${i.doc.rel_path}`,
    );
    expect(kinds).toEqual(["f:sub"]);
  });
});
