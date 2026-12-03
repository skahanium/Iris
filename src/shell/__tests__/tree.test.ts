import { describe, expect, it } from "vitest";
import {
  buildFolderTree,
  fileBadge,
  filesInFolder,
  fileTitle,
  flattenFolders,
  parseSearchQuery,
} from "../tree";
import type { FileEntry } from "../../ipc/bindings/FileEntry";

function entry(
  rel_path: string,
  kind: FileEntry["kind"] = "md",
  size = 1,
  mtime_ms = 0,
  tags: string[] = [],
): FileEntry {
  return { rel_path, kind, size, mtime_ms, tags };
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

describe("tag: 过滤（M2 S4）", () => {
  const tagged: FileEntry[] = [
    entry("lit-000.md", "md", 1, 0, ["注意力", "架构"]),
    entry("lit-001.md", "md", 1, 0, ["综述", "注意力"]),
    entry("lit-002.md", "md", 1, 0, ["图"]),
    entry("plain.md"),
    entry("notes/lit-003.md", "md", 1, 0, ["注意力"]),
  ];

  it("parseSearchQuery 拆 all:/tag:/文件名词", () => {
    expect(parseSearchQuery("all: tag:注意力 lit")).toEqual({
      all: true,
      tags: ["注意力"],
      terms: [{ neg: false, raw: "lit" }],
    });
    // 空值 `tag:` 忽略；`-草稿` 是取反文件名词
    expect(parseSearchQuery("tag:图 -草稿")).toEqual({
      all: false,
      tags: ["图"],
      terms: [{ neg: true, raw: "草稿" }],
    });
    expect(parseSearchQuery("tag:")).toEqual({
      all: false,
      tags: [],
      terms: [],
    });
    // `-tag:x` 不是标签语法：按取反文件名词处理（spec 只定义正向 `tag:`）
    expect(parseSearchQuery("-tag:x")).toEqual({
      all: false,
      tags: [],
      terms: [{ neg: true, raw: "tag:x" }],
    });
  });

  it("tag: 精确成员判断，区分大小写", () => {
    expect(
      filesInFolder(tagged, "", { query: "tag:注意力" }).map((f) => f.rel_path),
    ).toEqual(["lit-000.md", "lit-001.md"]);
    // 精确成员：子串「注意」不命中；空值 tag: 忽略（仅根层 4 条）
    expect(filesInFolder(tagged, "", { query: "tag:注意" })).toEqual([]);
    expect(filesInFolder(tagged, "", { query: "tag:" }).map((f) => f.rel_path)).toEqual([
      "lit-000.md",
      "lit-001.md",
      "lit-002.md",
      "plain.md",
    ]);
    // 大小写敏感（ASCII 标签）
    const ascii = [entry("x.md", "md", 1, 0, ["Focus"]), entry("y.md", "md", 1, 0, ["focus"])];
    expect(
      filesInFolder(ascii, "", { query: "tag:Focus" }).map((f) => f.rel_path),
    ).toEqual(["x.md"]);
    expect(
      filesInFolder(ascii, "", { query: "tag:focus" }).map((f) => f.rel_path),
    ).toEqual(["y.md"]);
  });

  it("多个 tag: 为 AND；与文件名过滤共存；all: 全库", () => {
    expect(
      filesInFolder(tagged, "", { query: "tag:注意力 tag:架构" }).map((f) => f.rel_path),
    ).toEqual(["lit-000.md"]);
    expect(
      filesInFolder(tagged, "", { query: "tag:注意力 lit-00" }).map((f) => f.rel_path),
    ).toEqual(["lit-000.md", "lit-001.md"]);
    // 当前文件夹 notes/ 只见 notes/lit-003；all: 见全部命中
    expect(
      filesInFolder(tagged, "notes", { query: "tag:注意力" }).map((f) => f.rel_path),
    ).toEqual(["notes/lit-003.md"]);
    expect(
      filesInFolder(tagged, "notes", { query: "all: tag:注意力" }).map((f) => f.rel_path),
    ).toEqual(["lit-000.md", "lit-001.md", "notes/lit-003.md"]);
  });
});
