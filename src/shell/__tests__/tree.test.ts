import { describe, expect, it } from "vitest";
import {
  buildFolderTree,
  fileBadge,
  filesInFolder,
  fileTitle,
  flattenFolders,
} from "../tree";
import type { FileEntry } from "../../ipc/bindings/FileEntry";

function entry(
  rel_path: string,
  kind: FileEntry["kind"] = "md",
  size = 1,
  mtime_ms = 0,
): FileEntry {
  return { rel_path, kind, size, mtime_ms };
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

  it("空目录由 folders 补出；按条目数排序/反向", () => {
    const root = buildFolderTree(
      [entry("big/1.md"), entry("big/2.md"), entry("small/1.md")],
      ["empty"],
      { folderSort: "count" },
    );
    expect(root.children.map((c) => c.name)).toEqual(["big", "small", "empty"]);
    expect(root.children.find((c) => c.name === "empty")?.mdCount).toBe(0);
    const reversed = buildFolderTree(
      [entry("big/1.md"), entry("big/2.md"), entry("small/1.md")],
      ["empty"],
      { folderSort: "count", folderReverse: true },
    );
    expect(reversed.children.map((c) => c.name)).toEqual(["empty", "small", "big"]);
  });

  it("递归/眼睛、搜索、all: 与修改时间排序", () => {
    const scoped = filesInFolder(entries, "notes", { recursive: true });
    expect(scoped.map((f) => f.rel_path)).toEqual([
      "notes/b.md",
      "notes/assets/fig.png",
      "notes/paper.pdf",
    ]);
    expect(filesInFolder(entries, "", { query: "a" }).map((f) => f.rel_path)).toEqual([
      "a.md",
    ]);
    expect(
      filesInFolder(entries, "notes", { query: "all: fig" }).map((f) => f.rel_path),
    ).toEqual(["notes/assets/fig.png"]);
    const timed = [
      entry("old.md", "md", 1, 100),
      entry("new.md", "md", 1, 300),
    ];
    expect(filesInFolder(timed, "", { sort: "mtime" }).map((f) => f.rel_path)).toEqual([
      "old.md",
      "new.md",
    ]);
    expect(
      filesInFolder(timed, "", { sort: "mtime", reverse: true }).map((f) => f.rel_path),
    ).toEqual(["new.md", "old.md"]);
  });

  it("显示名与格式徽标", () => {
    expect(fileTitle("notes/b.md")).toBe("b");
    expect(fileTitle("notes/paper.pdf")).toBe("paper.pdf");
    expect(fileBadge(entry("x.PNG", "attachment"))).toBe("png");
    expect(fileBadge(entry("x.md"))).toBe("");
  });
});
