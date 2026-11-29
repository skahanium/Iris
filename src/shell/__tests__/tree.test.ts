import { describe, expect, it } from "vitest";
import {
  buildFolderTree,
  fileBadge,
  filesInFolder,
  fileTitle,
  flattenFolders,
} from "../tree";
import type { FileEntry } from "../../ipc/bindings/FileEntry";

function entry(rel_path: string, kind: FileEntry["kind"] = "md", size = 1): FileEntry {
  return { rel_path, kind, size };
}

const entries: FileEntry[] = [
  entry("a.md"),
  entry("notes/b.md"),
  entry("notes/assets/fig.png", "attachment"),
  entry("notes/paper.pdf", "attachment"),
  entry("c.md"),
];

describe("file_list 纯逻辑（S5）", () => {
  it("按 / 分组嵌套并递归计数（md/附件分开）", () => {
    const root = buildFolderTree(entries);
    expect(root.mdCount).toBe(3);
    expect(root.attachmentCount).toBe(2);
    expect(root.children.map((c) => c.name)).toEqual(["notes"]);
    const notes = root.children[0];
    expect(notes.mdCount).toBe(1);
    expect(notes.attachmentCount).toBe(2);
    expect(notes.children.map((c) => c.name)).toEqual(["assets"]);
  });

  it("当前文件夹只列直接文件：md 在前附件在后", () => {
    const files = filesInFolder(entries, "notes");
    expect(files.map((f) => f.rel_path)).toEqual([
      "notes/b.md",
      "notes/paper.pdf",
    ]);
    expect(filesInFolder(entries, "").map((f) => f.rel_path)).toEqual([
      "a.md",
      "c.md",
    ]);
  });

  it("折叠过滤：展开后才出现子文件夹", () => {
    const root = buildFolderTree(entries);
    const none = flattenFolders(root, new Set());
    expect(none.map((r) => r.node.name)).toEqual(["notes"]);
    const open = flattenFolders(root, new Set(["notes"]));
    expect(open.map((r) => r.node.name)).toEqual(["notes", "assets"]);
    expect(open[1].depth).toBe(1);
  });

  it("显示名与格式徽标", () => {
    expect(fileTitle("notes/b.md")).toBe("b");
    expect(fileTitle("notes/paper.pdf")).toBe("paper.pdf");
    expect(fileBadge(entry("x.PNG", "attachment"))).toBe("png");
    expect(fileBadge(entry("x.md"))).toBe("");
  });
});
