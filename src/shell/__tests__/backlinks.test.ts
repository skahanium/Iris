import { describe, expect, it } from "vitest";
import type { LinkRecord } from "../../ipc/bindings/LinkRecord";
import {
  backlinkExcerpt,
  groupBacklinks,
  isCurrentBlock,
  sourceTitle,
} from "../backlinks";

function link(overrides: Partial<LinkRecord> = {}): LinkRecord {
  return {
    source_doc: "note.md",
    source_block: "#1/¶2",
    source_text: "原文块： [历史快照](target.md#^a1b2c) 被引用。 ^s1s1s",
    target_doc: "target.md",
    target_block: "a1b2c",
    kind: "block",
    raw: "[历史快照](target.md#^a1b2c)",
    snapshot: "历史快照",
    status: "ok",
    ...overrides,
  };
}

describe("groupBacklinks", () => {
  it("按来源文档分组并保持查询顺序", () => {
    const groups = groupBacklinks([
      link({ source_doc: "a.md" }),
      link({ source_doc: "a.md", source_block: "#1/¶3" }),
      link({ source_doc: "b.md" }),
    ]);
    expect(groups.map((g) => g.sourceDoc)).toEqual(["a.md", "b.md"]);
    expect(groups[0].items).toHaveLength(2);
    expect(groups[1].items).toHaveLength(1);
  });

  it("空集合返回空分组", () => {
    expect(groupBacklinks([])).toEqual([]);
  });
});

describe("backlinkExcerpt", () => {
  it("用快照标记替换原始链接并去掉块尾 ID", () => {
    const excerpt = backlinkExcerpt(link());
    expect(excerpt.before).toBe("原文块： ");
    expect(excerpt.ref).toBe("［历史快照］");
    expect(excerpt.after).toBe(" 被引用。");
    expect(excerpt.after).not.toContain("^s1s1s");
  });

  it("原始链接不在上下文时保留全文与标记", () => {
    const excerpt = backlinkExcerpt(
      link({ source_text: "找不到原始链接", raw: "[x](y.md)" }),
    );
    expect(excerpt.before).toBe("找不到原始链接");
    expect(excerpt.ref).toBe("［历史快照］");
    expect(excerpt.after).toBe("");
  });
});

describe("isCurrentBlock / sourceTitle", () => {
  it("只把同一目标块标记为当前块", () => {
    expect(isCurrentBlock(link(), "a1b2c")).toBe(true);
    expect(isCurrentBlock(link(), "zzzzz")).toBe(false);
    expect(isCurrentBlock(link({ target_block: null }), "a1b2c")).toBe(false);
    expect(isCurrentBlock(link(), null)).toBe(false);
  });

  it("标题缺失时退回来源路径", () => {
    expect(sourceTitle("a.md", { "a.md": "文献" })).toBe("文献");
    expect(sourceTitle("b.md", {})).toBe("b.md");
  });
});
